// smoothie-clicks: the socket core listens on, and the strikes sent over it.
#include "listeners.hpp"
#include "presses.hpp"

#include <hyprutils/os/FileDescriptor.hpp>

#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

#include <algorithm>
#include <cerrno>
#include <cstdio>
#include <cstring>
#include <stdexcept>

namespace smoothie_clicks {

    namespace {

        using Hyprutils::OS::CFileDescriptor;

        // shorter than Hyprland's own .socket2.sock, so they fit in a socket address wherever it does
        constexpr const char* SOCKET_NAME   = ".clicks.sock";
        constexpr const char* EARLY_NAME    = ".clicks.new";
        constexpr size_t      MAX_LISTENERS = 4;

        struct SListener {
            CFileDescriptor  fd;
            wl_event_source* source = nullptr;
        };

        CFileDescriptor        g_socket;
        wl_event_source*       g_source = nullptr;
        std::string            g_path;
        std::vector<SListener> g_listeners;

        [[noreturn]] void failed(const char* what) {
            throw std::runtime_error(std::string{"[smoothie-clicks] "} + what + ": " + std::strerror(errno));
        }

        // a listener never writes, so anything on its fd means it is gone
        int onListener(int fd, uint32_t, void*) {
            const auto IT = std::ranges::find_if(g_listeners, [fd](const SListener& l) { return l.fd.get() == fd; });
            if (IT == g_listeners.end())
                return 0;
            wl_event_source_remove(IT->source);
            g_listeners.erase(IT);
            if (g_listeners.empty())
                stopHearing();
            return 0;
        }

        int onConnection(int fd, uint32_t, void*) {
            CFileDescriptor peer{accept4(fd, nullptr, nullptr, SOCK_CLOEXEC | SOCK_NONBLOCK)};
            if (!peer.isValid() || g_listeners.size() >= MAX_LISTENERS || g_broken)
                return 0;
            guarded("a new listener", [&] {
                const int  FD     = peer.get();
                const auto SOURCE = wl_event_loop_add_fd(g_pCompositor->m_wlEventLoop, FD, WL_EVENT_READABLE, onListener, nullptr);
                if (!SOURCE)
                    return;
                g_listeners.push_back({.fd = std::move(peer), .source = SOURCE});
                hearPresses();
            });
            return 0;
        }

    }

    // bound under another name and moved into place once it listens, so whoever sees the name can connect
    void openSocket() {
        g_path           = g_pCompositor->m_instancePath + "/" + SOCKET_NAME;
        const auto EARLY = g_pCompositor->m_instancePath + "/" + EARLY_NAME;
        sockaddr_un address{};
        address.sun_family = AF_UNIX;
        if (EARLY.size() >= sizeof(address.sun_path)) {
            errno = ENAMETOOLONG;
            failed("the socket's path");
        }
        std::ranges::copy(EARLY, address.sun_path);

        g_socket = CFileDescriptor{socket(AF_UNIX, SOCK_SEQPACKET | SOCK_CLOEXEC | SOCK_NONBLOCK, 0)};
        if (!g_socket.isValid())
            failed("making a socket");
        unlink(EARLY.c_str());
        if (bind(g_socket.get(), reinterpret_cast<const sockaddr*>(&address), sizeof(address)) != 0)
            failed("binding the socket");
        if (listen(g_socket.get(), MAX_LISTENERS) != 0 || std::rename(EARLY.c_str(), g_path.c_str()) != 0) {
            unlink(EARLY.c_str());
            failed("opening the socket");
        }
        g_source = wl_event_loop_add_fd(g_pCompositor->m_wlEventLoop, g_socket.get(), WL_EVENT_READABLE, onConnection, nullptr);
        if (!g_source) {
            closeSocket();
            throw std::runtime_error("[smoothie-clicks] following the socket failed");
        }
    }

    void closeSocket() {
        stopHearing();
        for (auto& listener : g_listeners)
            wl_event_source_remove(listener.source);
        g_listeners.clear();
        if (g_source)
            wl_event_source_remove(g_source);
        g_source = nullptr;
        if (g_socket.isValid())
            unlink(g_path.c_str());
        g_socket.reset();
    }

    // a listener too slow to read misses strikes instead of holding the compositor up
    void tell(const SStrike& strike) {
        for (const auto& listener : g_listeners)
            send(listener.fd.get(), &strike, sizeof(strike), MSG_DONTWAIT | MSG_NOSIGNAL);
    }

}

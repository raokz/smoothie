// Tells the shell when the touchpad is touched after a pause, as smoothietouch>> lines on Hyprland's event socket.
#include "touch.hpp"
#include "common.hpp"
#include "pad.hpp"

#include <hyprland/src/ipc/s2/S2.hpp>

#include <chrono>

namespace smoothie_swipe {

namespace {

    using Clock = std::chrono::steady_clock;

    constexpr int  QUIET_AFTER_MS = 1000;
    constexpr auto LOOK_EVERY     = std::chrono::seconds(5);

    bool                g_awaited = false;
    wl_event_source*    g_quiet   = nullptr;
    Clock::time_point   g_looked;
    CHyprSignalListener g_moved;

    int await(void*) {
        g_awaited = true;
        padWatch();
        return 0;
    }

    void lookForPad() {
        const auto NOW = Clock::now();
        if (NOW - g_looked < LOOK_EVERY)
            return;
        g_looked = NOW;
        padFind();
    }

}

void touchStart() {
    g_quiet   = wl_event_loop_add_timer(g_pCompositor->m_wlEventLoop, await, nullptr);
    g_awaited = g_quiet != nullptr;
    g_moved   = Event::bus()->m_events.input.mouse.move.listen([](const Vector2D&, Event::SCallbackInfo&) {
        if (g_pad.fd < 0)
            lookForPad();
    });
    padFind();
}

void touchStop() {
    g_moved.reset();
    if (g_quiet)
        wl_event_source_remove(g_quiet);
    g_quiet   = nullptr;
    g_awaited = false;
}

bool touchAwaited() {
    return g_awaited;
}

void touched() {
    if (!g_awaited)
        return;
    g_awaited = false;
    wl_event_source_timer_update(g_quiet, QUIET_AFTER_MS);
    if (const auto& socket = IPC::Socket2::sock())
        socket->postEvent({.event = "smoothietouch", .data = "down"});
}

}

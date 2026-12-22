// Reads finger positions from the touchpad Hyprland already has open, for finger-exact swipes: finding it, its slots, its frames.
#include "pad.hpp"
#include "drive.hpp"
#include "rise.hpp"
#include "touch.hpp"

#include <filesystem>
#include <optional>

namespace smoothie_swipe {

namespace {

    constexpr const char* OPEN_FILES = "/proc/self/fd";

    uint64_t nowUs() {
        timespec t{};
        clock_gettime(CLOCK_MONOTONIC, &t);
        return sc<uint64_t>(t.tv_sec) * 1000000U + t.tv_nsec / 1000;
    }

    bool padNeeded() {
        return touchAwaited() || padDriving() || riseOnPad();
    }

    std::vector<STouch> padTouches() {
        std::vector<STouch> out;
        for (const auto& s : g_pad.slots) {
            if (s.id >= 0)
                out.push_back(s);
        }
        return out;
    }

    bool readSlots() {
        std::vector<int32_t> buf(g_pad.slots.size() + 1);
        for (const auto& [code, member] : std::array<std::pair<int, int STouch::*>, 3>{{{ABS_MT_TRACKING_ID, &STouch::id}, {ABS_MT_POSITION_X, &STouch::x}, {ABS_MT_POSITION_Y, &STouch::y}}}) {
            buf[0] = code;
            if (ioctl(g_pad.fd, EVIOCGMTSLOTS(buf.size() * sizeof(int32_t)), buf.data()) < 0)
                return false;
            for (size_t i = 0; i < g_pad.slots.size(); i++)
                g_pad.slots[i].*member = buf[i + 1];
        }
        return true;
    }

    std::optional<Vector2D> meanMm(std::vector<Vector2D> moves, uint32_t fingers) {
        if (moves.empty())
            return std::nullopt;
        const size_t KEEP = fingers ? std::min<size_t>(fingers, moves.size()) : moves.size();
        std::ranges::partial_sort(moves, moves.begin() + KEEP, std::ranges::greater{}, [](const Vector2D& v) { return v.size(); });
        Vector2D mean;
        for (size_t i = 0; i < KEEP; i++)
            mean = mean + moves[i] / KEEP;
        return mean;
    }

    int onPadReadable(int, uint32_t mask, void*) {
        if (mask & (WL_EVENT_HANGUP | WL_EVENT_ERROR)) {
            closePad();
            return 0;
        }
        touched();
        if (padDriving() || riseOnPad())
            samplePad();
        padWatch();
        return 0;
    }

    bool hasBit(const std::vector<unsigned long>& bits, int n) {
        constexpr int W = sizeof(unsigned long) * 8;
        return sc<size_t>(n / W) < bits.size() && (bits[n / W] >> (n % W)) & 1UL;
    }

    int sharedFd(const std::string& node) {
        std::error_code ec;
        for (std::filesystem::directory_iterator it{OPEN_FILES, ec}, end; !ec && it != end; it.increment(ec)) {
            std::error_code gone;
            if (std::filesystem::read_symlink(it->path(), gone) != node)
                continue;
            const int FD = std::stoi(it->path().filename().string());
            if ((fcntl(FD, F_GETFL) & O_ACCMODE) == O_RDWR)
                return fcntl(FD, F_DUPFD_CLOEXEC, 0);
        }
        return -1;
    }

    bool openPad(const std::string& node) {
        const int FD = sharedFd(node);
        if (FD < 0)
            return false;

        std::vector<unsigned long> abs((ABS_MAX + 1 + sizeof(unsigned long) * 8 - 1) / (sizeof(unsigned long) * 8));
        input_absinfo              x{}, y{}, slot{};
        const bool OK = ioctl(FD, EVIOCGBIT(EV_ABS, abs.size() * sizeof(unsigned long)), abs.data()) >= 0 && hasBit(abs, ABS_MT_SLOT) && hasBit(abs, ABS_MT_TRACKING_ID) &&
            hasBit(abs, ABS_MT_POSITION_X) && hasBit(abs, ABS_MT_POSITION_Y) && ioctl(FD, EVIOCGABS(ABS_MT_POSITION_X), &x) >= 0 && ioctl(FD, EVIOCGABS(ABS_MT_POSITION_Y), &y) >= 0 &&
            ioctl(FD, EVIOCGABS(ABS_MT_SLOT), &slot) >= 0 && x.resolution > 0 && y.resolution > 0 && slot.maximum >= 1 && slot.maximum < 64;
        auto* source = OK ? wl_event_loop_add_fd(g_pCompositor->m_wlEventLoop, FD, 0, onPadReadable, nullptr) : nullptr;
        if (!source) {
            close(FD);
            return false;
        }

        g_pad        = {};
        g_pad.fd     = FD;
        g_pad.source = source;
        g_pad.node   = node;
        g_pad.slots.resize(slot.maximum + 1);
        g_pad.resX = x.resolution;
        g_pad.resY = y.resolution;
        return true;
    }

    std::vector<std::string> padNodes() {
        std::vector<std::string> nodes;
        if (g_pad.fd >= 0)
            nodes.push_back(g_pad.node);
        for (const auto& p : g_pInputManager->m_pointers) {
            if (!p || !p->m_isTouchpad || p->isVirtual())
                continue;
            const auto  AQ   = p->aq();
            auto* const DEV  = AQ ? AQ->getLibinputHandle() : nullptr;
            const char* NAME = DEV ? libinput_device_get_sysname(DEV) : nullptr;
            if (NAME && std::ranges::find(nodes, std::string{"/dev/input/"} + NAME) == nodes.end())
                nodes.push_back(std::string{"/dev/input/"} + NAME);
        }
        return nodes;
    }

}

bool padDriving() {
    return g_swipe.evdev && g_pad.fd >= 0 && (g_swipe.onStrip ? g_swipe.active : sessionLive());
}

void padWatch() {
    const bool NEEDED = padNeeded();
    if (!g_pad.source || g_pad.watched == NEEDED)
        return;
    wl_event_source_fd_update(g_pad.source, NEEDED ? WL_EVENT_READABLE : 0);
    g_pad.watched = NEEDED;
}

void closePad() {
    if (g_pad.source)
        wl_event_source_remove(g_pad.source);
    if (g_pad.fd >= 0)
        close(g_pad.fd);
    g_pad = {};
}

bool samplePad() {
    if (!readSlots()) {
        closePad();
        return false;
    }
    const uint64_t        TIME = nowUs();
    auto                  now  = padTouches();
    std::vector<Vector2D> moves;
    for (const auto& n : now) {
        for (const auto& l : g_pad.last) {
            if (n.id == l.id)
                moves.emplace_back((n.x - l.x) / g_pad.resX, (n.y - l.y) / g_pad.resY);
        }
    }
    g_pad.last = std::move(now);

    if (padDriving() && g_swipe.gain != Vector2D{}) {
        if (const auto MM = meanMm(moves, g_swipe.fingers))
            follow((g_swipe.gain.x * MM->x + g_swipe.gain.y * MM->y) / pageMm() * swipeDistance(), sc<uint32_t>(TIME));
    }
    if (riseOnPad()) {
        if (const auto MM = meanMm(moves, riseFingers()))
            riseMoved(*MM, TIME);
    }
    return true;
}

bool padBegin() {
    for (const auto& node : padNodes()) {
        if (g_pad.node != node) {
            closePad();
            if (!openPad(node))
                continue;
        }
        if (!readSlots()) {
            closePad();
            continue;
        }
        g_pad.last = padTouches();
        if (g_pad.last.size() >= 2) {
            padWatch();
            return true;
        }
    }
    padWatch();
    return false;
}

void padFind() {
    for (const auto& node : padNodes()) {
        if (g_pad.node == node || openPad(node))
            break;
    }
    padWatch();
}

}

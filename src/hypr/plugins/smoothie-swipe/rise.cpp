// Follows three and four fingers moving up or down and tells the shell how far, as smoothierise>> lines on Hyprland's event socket.
#include "rise.hpp"
#include "pad.hpp"

#include <hyprland/src/ipc/s2/S2.hpp>

#include <format>

namespace smoothie_swipe {

namespace {

    constexpr double   AXIS_PICKED_MM    = 3.0;
    constexpr double   MM_PER_SWIPE_UNIT = 25.4 / 1000.0 / (0.9 * 0.2968);
    constexpr uint64_t SPEED_WINDOW_US   = 80000;

    enum class ePhase : uint8_t {
        NONE,
        PICKING_AXIS,
        FOLLOWING,
    };

    struct SRiseSample {
        uint64_t timeUs = 0;
        double   up     = 0;
    };

    struct SRise {
        ePhase                  phase     = ePhase::NONE;
        uint32_t                fingers   = 0;
        bool                    withSuper = false;
        bool                    onPad     = false;
        double                  sideways  = 0;
        double                  up        = 0;
        std::deque<SRiseSample> samples;
    };

    SRise               g_rise;
    uint64_t            g_serial = 0;
    CHyprSignalListener g_begin, g_update, g_end;

    void post(const char* what, const std::string& rest) {
        if (const auto& socket = IPC::Socket2::sock())
            socket->postEvent({.event = "smoothierise", .data = std::format("{},{},{},{:d},{}", what, g_serial, g_rise.fingers, g_rise.withSuper, rest)});
    }

    double speed() {
        if (g_rise.samples.size() < 2)
            return 0.0;
        const auto& LAST  = g_rise.samples.back();
        const auto& FIRST = g_rise.samples.front();
        if (LAST.timeUs <= FIRST.timeUs)
            return 0.0;
        return (LAST.up - FIRST.up) / (sc<double>(LAST.timeUs - FIRST.timeUs) / 1e6);
    }

    void began(uint32_t fingers) {
        g_rise = {};
        if (fingers != 3 && fingers != 4)
            return;
        g_serial++;
        g_rise.phase     = ePhase::PICKING_AXIS;
        g_rise.fingers   = fingers;
        g_rise.withSuper = bool(g_pInputManager->getModsFromAllKBs() & Input::HL_MODIFIER_META);
        g_rise.onPad     = padBegin();
        padWatch();
    }

    void ended() {
        if (riseOnPad())
            samplePad();
        if (g_rise.phase == ePhase::FOLLOWING)
            post("end", std::format("{:.3f},{:.1f}", g_rise.up, speed()));
        g_rise = {};
    }

}

bool riseOnPad() {
    return g_rise.phase != ePhase::NONE && g_rise.onPad && g_pad.fd >= 0;
}

uint32_t riseFingers() {
    return g_rise.fingers;
}

void riseMoved(const Vector2D& mm, uint64_t timeUs) {
    g_rise.sideways += mm.x;
    g_rise.up -= mm.y;
    if (g_rise.phase == ePhase::PICKING_AXIS) {
        if (std::max(std::abs(g_rise.sideways), std::abs(g_rise.up)) < AXIS_PICKED_MM)
            return;
        if (std::abs(g_rise.up) <= std::abs(g_rise.sideways)) {
            g_rise = {};
            return;
        }
        g_rise.phase = ePhase::FOLLOWING;
    }

    g_rise.samples.push_back({timeUs, g_rise.up});
    while (g_rise.samples.size() > 2 && timeUs - g_rise.samples.front().timeUs > SPEED_WINDOW_US)
        g_rise.samples.pop_front();
    post("move", std::format("{:.3f}", g_rise.up));
}

void riseStart() {
    auto& swipe = Event::bus()->m_events.gesture.swipe;
    g_begin     = swipe.begin.listen([](const IPointer::SSwipeBeginEvent& e, Event::SCallbackInfo&) { began(e.fingers); });
    g_update    = swipe.update.listen([](const IPointer::SSwipeUpdateEvent& e, Event::SCallbackInfo&) {
        if (g_rise.phase != ePhase::NONE && !riseOnPad())
            riseMoved(e.delta * MM_PER_SWIPE_UNIT, sc<uint64_t>(e.timeMs) * 1000U);
    });
    g_end       = swipe.end.listen([](const IPointer::SSwipeEndEvent&, Event::SCallbackInfo&) { ended(); });
}

void riseStop() {
    g_begin.reset();
    g_update.reset();
    g_end.reset();
    ended();
}

}

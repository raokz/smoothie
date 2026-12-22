// smoothie-swipe: three-finger workspace swipe that follows the fingers and settles with a spring.
#include "common.hpp"
#include "gesture.hpp"
#include "pad.hpp"
#include "report.hpp"
#include "rise.hpp"
#include "spring.hpp"
#include "strip.hpp"
#include "touch.hpp"
#include "smoothie_hypr/hooks.hpp"
#include "smoothie_hypr/version.hpp"

namespace smoothie_swipe {

CHyprSignalListener g_renderListener;

bool workspaceMoving(const PHLMONITOR& mon) {
    if (g_pUnifiedWorkspaceSwipe && g_pUnifiedWorkspaceSwipe->isGestureInProgress() && g_pUnifiedWorkspaceSwipe->m_monitor.lock() == mon)
        return true;
    for (const auto& ws : State::Workspace::state()->workspaces()) {
        if (ws->m_monitor.lock() != mon)
            continue;
        if ((ws->m_renderOffset && ws->m_renderOffset->isBeingAnimated()) || (ws->m_alpha && ws->m_alpha->isBeingAnimated()))
            return true;
    }
    return false;
}

}

using namespace smoothie_swipe;

APICALL EXPORT std::string PLUGIN_API_VERSION() {
    return HYPRLAND_API_VERSION;
}

APICALL EXPORT PLUGIN_DESCRIPTION_INFO PLUGIN_INIT(HANDLE handle) {
    PHANDLE = handle;

    smoothie_hypr::requireSameHyprland("smoothie-swipe");

    using namespace Config::Values;
    g_enabled      = makeShared<CBoolValue>("plugin:smoothie_swipe:enabled", "follow the fingers and settle workspace swipes with a spring", true);
    g_response     = makeShared<CFloatValue>("plugin:smoothie_swipe:response", "spring response in seconds (default: the shell's slide feel)", float(FEEL_SLIDE.response), SFloatValueOptions{.min = 0.05F, .max = 2.F});
    g_dampingRatio = makeShared<CFloatValue>("plugin:smoothie_swipe:damping_ratio", "spring damping ratio, 1 = no overshoot (default: the shell's slide feel)", float(FEEL_SLIDE.damping), SFloatValueOptions{.min = 0.1F, .max = 3.F});
    g_projection   = makeShared<CFloatValue>("plugin:smoothie_swipe:projection", "seconds of release velocity added before deciding to switch", 0.15F,
                                             SFloatValueOptions{.min = 0.F, .max = 1.F});
    g_stretch      = makeShared<CFloatValue>("plugin:smoothie_swipe:stretch", "farthest a swipe can pull past its end, as a share of the screen", 0.05F,
                                             SFloatValueOptions{.min = 0.01F, .max = 1.F});
    g_pageMm       = makeShared<CFloatValue>("plugin:smoothie_swipe:page_mm", "finger travel in mm that moves one whole workspace", DEFAULT_PAGE_MM,
                                             SFloatValueOptions{.min = 10.F, .max = 300.F});
    for (const auto& v : std::array<SP<Config::Values::IValue>, 6>{g_enabled, g_response, g_dampingRatio, g_projection, g_stretch, g_pageMm})
        HyprlandAPI::addConfigValueV2(PHANDLE, v);

    g_beginHook  = smoothie_hypr::createHook(PHANDLE, "smoothie-swipe", "begin", "CWorkspaceSwipeGesture::begin(", reinterpret_cast<void*>(&onBegin));
    g_updateHook = smoothie_hypr::createHook(PHANDLE, "smoothie-swipe", "update", "CWorkspaceSwipeGesture::update(", reinterpret_cast<void*>(&onUpdate));
    g_endHook    = smoothie_hypr::createHook(PHANDLE, "smoothie-swipe", "end", "CWorkspaceSwipeGesture::end(", reinterpret_cast<void*>(&onEnd));

    if (!smoothie_hypr::hookAll(PHANDLE, {g_beginHook, g_updateHook, g_endHook}))
        throw std::runtime_error("[smoothie-swipe] hooking failed");

    g_renderListener = Event::bus()->m_events.render.pre.listen([](PHLMONITOR mon) {
        if (mon && workspaceMoving(mon))
            g_pHyprRenderer->damageMonitor(mon);
        reportSwipe();
    });

    riseStart();
    touchStart();

    return {"smoothie-swipe", "workspace swipes follow the fingers and settle with a spring", "raokz", "0.1"};
}

APICALL EXPORT void PLUGIN_EXIT() {
    g_renderListener.reset();
    stripStop();
    g_swipe = {};
    reportOver();
    riseStop();
    touchStop();
    closePad();
    releaseTracked();
}

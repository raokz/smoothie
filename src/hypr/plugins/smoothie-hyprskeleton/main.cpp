// Plugin entry: config values, the hooks and the exported PLUGIN_* functions.
#include "common.hpp"
#include "cards.hpp"
#include "focus.hpp"
#include "hooks.hpp"
#include "lua.hpp"
#include "reserve.hpp"
#include "scroll.hpp"
#include "smoothie_hypr/hooks.hpp"
#include "smoothie_hypr/version.hpp"

namespace smoothie_hyprskeleton {

void registerConfig() {
    using namespace Config::Values;
    cfg.bg            = makeShared<CColorValue>("plugin:smoothie_hyprskeleton:bg", "glass tint, the scheme's background", 0xFF2D353B);
    cfg.fg            = makeShared<CColorValue>("plugin:smoothie_hyprskeleton:fg", "letter and caption, the scheme's foreground", 0xFFD3C6AA);
    cfg.glassAlpha    = makeShared<CFloatValue>("plugin:smoothie_hyprskeleton:glass_alpha", "tint alpha over the blur", 0.85F, SFloatValueOptions{.min = 0.F, .max = 1.F});
    cfg.font          = makeShared<CStringValue>("plugin:smoothie_hyprskeleton:font", "caption and letter font", "system-ui");
    for (const auto& v : std::initializer_list<SP<IValue>>{cfg.bg, cfg.fg, cfg.glassAlpha, cfg.font})
        HyprlandAPI::addConfigValueV2(PHANDLE, v);
}

}

using namespace smoothie_hyprskeleton;

APICALL EXPORT std::string PLUGIN_API_VERSION() {
    return HYPRLAND_API_VERSION;
}

APICALL EXPORT PLUGIN_DESCRIPTION_INFO PLUGIN_INIT(HANDLE handle) {
    PHANDLE = handle;

    smoothie_hypr::requireSameHyprland("smoothie-hyprskeleton");

    registerConfig();

    g_updateTiledAlgoHook = smoothie_hypr::createHook(PHANDLE, "smoothie-hyprskeleton", "updateTiledAlgo", "Layout::CAlgorithm::updateTiledAlgo(", rc<void*>(&onUpdateTiledAlgo));
    g_renderWindowsHook   = smoothie_hypr::createHook(PHANDLE, "smoothie-hyprskeleton", "renderWorkspaceWindows",
                                                  "Render::IHyprRenderer::renderWorkspaceWindows(Render::CRenderContext&, Hyprutils::Memory::CSharedPointer<Monitor::CMonitor>, "
                                                  "Hyprutils::Memory::CSharedPointer<Workspace::CHLWorkspace>, std::chrono::time_point<std::chrono::_V2::steady_clock, "
                                                  "std::chrono::duration<long, std::ratio<1l, 1000000000l> > > const&, Render::eSceneMode)",
                                                  rc<void*>(&onRenderWindows));
    g_commitWindowHook    = smoothie_hypr::createHook(PHANDLE, "smoothie-hyprskeleton", "commitWindow", "Desktop::View::CWindow::commitWindow(", rc<void*>(&onCommitWindow));
    g_predictSizeHook     = smoothie_hypr::createHook(PHANDLE, "smoothie-hyprskeleton", "predictSizeForNewTiledTarget", "Layout::CLayoutManager::predictSizeForNewTiledTarget(", rc<void*>(&onPredictSize));
    g_setGradientHook     = smoothie_hypr::createHook(PHANDLE, "smoothie-hyprskeleton", "setTarget", "CAnimatedDecorationGradient::setTarget(", rc<void*>(&onSetGradient));
    g_borderDrawHook      = smoothie_hypr::createHook(PHANDLE, "smoothie-hyprskeleton", "draw", "CHyprBorderDecoration::draw(", rc<void*>(&onBorderDraw));
    g_closeWindowHook     = smoothie_hypr::createHook(PHANDLE, "smoothie-hyprskeleton", "closeWindow", "Config::Actions::closeWindow(", rc<void*>(&onCloseWindow));
    g_readRulesHook       = smoothie_hypr::createHook(PHANDLE, "smoothie-hyprskeleton", "readStaticRules", "Desktop::Rule::CWindowRuleApplicator::readStaticRules(", rc<void*>(&onReadStaticRules));
    g_scrollingNewTargetHook =
        smoothie_hypr::createHook(PHANDLE, "smoothie-hyprskeleton", "newTarget", "Layout::Tiled::CScrollingAlgorithm::newTarget(", rc<void*>(&onScrollingNewTarget));
    if (!g_updateTiledAlgoHook->hook())
        throw std::runtime_error("[smoothie-hyprskeleton] could not hook updateTiledAlgo");

    HyprlandAPI::addLuaFunction(PHANDLE, "smoothie_hyprskeleton", "reserve", luaReserve);
    HyprlandAPI::addLuaFunction(PHANDLE, "smoothie_hyprskeleton", "claim_next", luaClaimNext);
    HyprlandAPI::addLuaFunction(PHANDLE, "smoothie_hyprskeleton", "set_caption", luaSetCaption);
    HyprlandAPI::addLuaFunction(PHANDLE, "smoothie_hyprskeleton", "release", luaRelease);
    HyprlandAPI::addLuaFunction(PHANDLE, "smoothie_hyprskeleton", "list", luaList);

    g_openEarlyListener        = Event::bus()->m_events.window.openEarly.listen([](PHLWINDOW w) { onOpenEarly(w); });
    g_workspaceRemovedListener = Event::bus()->m_events.workspace.removed.listen([](PHLWORKSPACEREF) { onWorkspaceRemoved(); });

    return {"smoothie-hyprskeleton", "reserves a layout slot for a window that is about to open", "raokz", "0.2"};
}

APICALL EXPORT void PLUGIN_EXIT() {
    g_openEarlyListener.reset();
    g_workspaceRemovedListener.reset();
    for (auto* hook : {g_updateTiledAlgoHook, g_renderWindowsHook, g_commitWindowHook, g_predictSizeHook, g_setGradientHook, g_borderDrawHook, g_closeWindowHook, g_readRulesHook, g_scrollingNewTargetHook})
        if (hook)
            HyprlandAPI::removeFunctionHook(PHANDLE, hook);
    g_updateTiledAlgoHook = g_renderWindowsHook = g_commitWindowHook = g_predictSizeHook = g_setGradientHook = g_borderDrawHook = g_closeWindowHook = g_readRulesHook = g_scrollingNewTargetHook = nullptr;
    g_hooked.clear();
    std::vector<std::string> tokens;
    for (const auto& r : g_reservations)
        tokens.push_back(r.token);
    for (const auto& t : tokens)
        drop(t, true);
    for (const auto& c : g_cards) {
        damageCard(*c);
        liftOpenStyle(*c);
    }
    stopHold();
    g_cards.clear();
    g_stageListener.reset();
    g_activeListener.reset();
    g_tidy.reset();
    g_holdTidy.reset();
    g_focusBack.reset();
    g_snapTidy.reset();
    g_lostTidy.reset();
    g_landingCheck.reset();
    forgetSizes();
    for (const auto* fn : {"reserve", "claim_next", "set_caption", "release", "list"})
        HyprlandAPI::removeLuaFunction(PHANDLE, "smoothie_hyprskeleton", fn);
}

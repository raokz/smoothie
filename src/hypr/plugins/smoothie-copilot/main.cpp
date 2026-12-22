// smoothie-copilot: plugin entry. The Lua table and the hooks, in and out.
#include "common.hpp"
#include "api.hpp"
#include "keys.hpp"
#include "smoothie_hypr/version.hpp"
#include "smoothie_hypr/status.hpp"

#include <stdexcept>

namespace smoothie_copilot {

    void disableAfterError(const char* where, const char* what) noexcept {
        smoothie_hypr::turnOffAfterError(PHANDLE, PLUGIN, g_broken, where, what, [] { rewrite("", std::nullopt); });
    }

}

using namespace smoothie_copilot;

APICALL EXPORT std::string PLUGIN_API_VERSION() {
    return HYPRLAND_API_VERSION;
}

namespace {

    bool g_luaIn = false;

    // undoes whatever PLUGIN_INIT got done, for PLUGIN_EXIT and for a failed load: no set{} can
    // hook back in, then held keys flushed, the target's keys let go, and the hooks removed
    void teardown() {
        if (g_luaIn)
            HyprlandAPI::removeLuaFunction(PHANDLE, LUA_NS, "set");
        g_luaIn = false;
        removeHooks();
    }

}

APICALL EXPORT PLUGIN_DESCRIPTION_INFO PLUGIN_INIT(HANDLE handle) {
    PHANDLE = handle;

    smoothie_hypr::requireSameHyprland(PLUGIN);
    smoothie_hypr::status::add(PHANDLE, PLUGIN, luaStatus);

    try {
        createHooks();
        if (!HyprlandAPI::addLuaFunction(PHANDLE, LUA_NS, "set", luaSet))
            throw std::runtime_error("[smoothie-copilot] registering hl.plugin.smoothie_copilot.set failed");
        g_luaIn = true;
    } catch (...) {
        teardown();
        throw;
    }

    return {PLUGIN, "the Copilot key as Right Ctrl or Super+Shift", "raokz", "0.1"};
}

APICALL EXPORT void PLUGIN_EXIT() {
    teardown();
}

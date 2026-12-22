// smoothie-capture: tells socket2 which process starts and stops capturing the screen, lists the
// captures under way and stops one, for the shell's privacy indicator.
#include "common.hpp"
#include "sessions.hpp"
#include "smoothie_hypr/version.hpp"

#include <stdexcept>

using namespace smoothie_capture;

namespace {

    int luaList(lua_State* L) {
        const auto lines = liveLines();
        lua_pushlstring(L, lines.data(), lines.size());
        return 1;
    }

    int luaStop(lua_State* L) {
        const auto id      = luaL_checkinteger(L, 1);
        bool       stopped = false;
        if (id > 0 && !g_broken)
            guarded("stopping a capture", [&] { stopped = stopCapture(uint64_t(id)); });
        lua_pushboolean(L, stopped);
        return 1;
    }

    void addLua(const char* name, PLUGIN_LUA_FN fn) {
        if (!HyprlandAPI::addLuaFunction(PHANDLE, LUA_SPACE, name, fn))
            throw std::runtime_error(std::string{"[smoothie-capture] registering hl.plugin.smoothie_capture."} + name + " failed");
    }

}

namespace smoothie_capture {

    void disableAfterError(const char* where, const char* what) noexcept {
        smoothie_hypr::turnOffAfterError(PHANDLE, PLUGIN, g_broken, where, what, stopFollowing);
    }

}

APICALL EXPORT std::string PLUGIN_API_VERSION() {
    return HYPRLAND_API_VERSION;
}

APICALL EXPORT PLUGIN_DESCRIPTION_INFO PLUGIN_INIT(HANDLE handle) {
    PHANDLE = handle;

    smoothie_hypr::requireSameHyprland(PLUGIN);
    addLua("list", luaList);
    addLua("stop", luaStop);
    followSessions();

    return {PLUGIN, "tells socket2 who starts and stops capturing the screen, and stops a capture", "raokz", "0.1"};
}

APICALL EXPORT void PLUGIN_EXIT() {
    if (!g_broken)
        stopFollowing();
}

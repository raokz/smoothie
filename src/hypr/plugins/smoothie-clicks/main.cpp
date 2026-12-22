// smoothie-clicks: tells core that a key or button went down or up, never which key, for key and click sounds.
#include "common.hpp"
#include "listeners.hpp"
#include "smoothie_hypr/version.hpp"

using namespace smoothie_clicks;

namespace smoothie_clicks {

    // the listeners' own callbacks can be on the stack here, so the socket closes with the plugin
    void disableAfterError(const char* where, const char* what) noexcept {
        smoothie_hypr::turnOffAfterError(PHANDLE, PLUGIN, g_broken, where, what, [] {});
    }

}

APICALL EXPORT std::string PLUGIN_API_VERSION() {
    return HYPRLAND_API_VERSION;
}

APICALL EXPORT PLUGIN_DESCRIPTION_INFO PLUGIN_INIT(HANDLE handle) {
    PHANDLE = handle;

    smoothie_hypr::requireSameHyprland(PLUGIN);
    openSocket();

    return {PLUGIN, "tells core that a key or button was pressed, never which key, for key and click sounds", "raokz", "0.1"};
}

APICALL EXPORT void PLUGIN_EXIT() {
    closeSocket();
}

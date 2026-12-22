// smoothie-clicks: shared includes, the plugin's handle and its guard.
#pragma once

#include <hyprland/src/includes.hpp>
#include <hyprland/src/Compositor.hpp>
#include <hyprland/src/plugins/PluginAPI.hpp>
#include <hyprland/src/event/EventBus.hpp>
#include <hyprland/src/devices/IKeyboard.hpp>
#include <hyprland/src/devices/IPointer.hpp>
#include <hyprland/src/managers/SessionLockManager.hpp>
#include <hyprland/src/managers/input/InputManager.hpp>
#include "smoothie_hypr/guard.hpp"

#include <cstdint>
#include <string>
#include <utility>
#include <vector>

namespace smoothie_clicks {

    inline constexpr const char* PLUGIN = "smoothie-clicks";

    inline HANDLE PHANDLE  = nullptr;
    inline bool   g_broken = false;

    void disableAfterError(const char* where, const char* what) noexcept;

    template <typename Fn>
    bool guarded(const char* where, Fn&& fn) noexcept {
        return smoothie_hypr::guarded(where, std::forward<Fn>(fn), disableAfterError);
    }

}

-- Smoothie's Hyprland settings (Hyprland 0.57+ reads only Lua; hypridle keeps its .conf), installed
-- in share/smoothie/hypr under SMOOTHIE_PREFIX. Hyprland loads them from ~/.config/hypr/hyprland.lua,
-- which only requires this file (written once per user when missing); the rest of ~/.config/hypr is the machine's and the user's, and updates never touch it.
-- Each part lives in its own file next to this one. source() runs a file the way
-- hyprlang's source= did: a broken file lands in the error bar, and the rest still loads.
-- It goes through require, not dofile: Hyprland reloads on save only the files it saw required.

smoothie_hypr_dir = debug.getinfo(1, "S").source:match("^@(.*/)")
-- where Smoothie is installed: the prefix the session names, else the one these settings were loaded
-- from (PREFIX/share/smoothie/hypr), else /usr
smoothie_prefix = os.getenv("SMOOTHIE_PREFIX") or ""
if smoothie_prefix == "" then
    smoothie_prefix = smoothie_hypr_dir:match("^(/.+)/share/smoothie/hypr/$") or "/usr"
end
smoothie_plugin_dir = smoothie_prefix .. "/lib/smoothie/plugins/"
smoothie_libexec_dir = smoothie_prefix .. "/lib/smoothie/libexec/"
local config_home = os.getenv("XDG_CONFIG_HOME") or ""
if config_home == "" then
    config_home = os.getenv("HOME") .. "/.config"
end
local user_dir = config_home .. "/hypr/"
-- A machine set up before the prefix loads these through ~/.local/share/smoothie/config/hypr (a link
-- into its checkout), or, older still, through links in ~/.config/hypr to each file of the
-- checkout, until setup.sh and smoothie-first-login move it: plugins and helpers where it has them.
-- The helpers' commands run through sh, which finds the checkout behind the older links.
if smoothie_hypr_dir == os.getenv("HOME") .. "/.local/share/smoothie/config/hypr/" then
    smoothie_plugin_dir = os.getenv("HOME") .. "/.local/share/smoothie/plugins/"
    smoothie_libexec_dir = smoothie_hypr_dir .. "../../../smoothie/.local/share/smoothie/libexec/"
elseif smoothie_hypr_dir == user_dir then
    smoothie_plugin_dir = os.getenv("HOME") .. "/.local/share/smoothie/plugins/"
    smoothie_libexec_dir = '"$(dirname "$(readlink -f \'' .. user_dir .. 'hyprland.lua\')")"/../../../smoothie/.local/share/smoothie/libexec/'
end
local errors = {}

local function run(path)
    local ok, err = pcall(require, path)
    if not ok then
        errors[#errors + 1] = tostring(err)
    end
end

function source(name)
    run(smoothie_hypr_dir .. name)
end

-- a file of the user's, if there is one
local function source_users(name)
    local file = io.open(user_dir .. name .. ".lua")
    if file then
        file:close()
        run(user_dir .. name)
    end
end

-- auto-HDR off
source("hdr")
-- the machine's screens: Settings > Arrangement writes it; without one, each screen at its
-- preferred mode
source_users("monitors")
source("input")
source("input-feel")
-- what the Copilot key sends and what it is for, for the dictation binds and smoothie-copilot
source("copilot-key")
-- before the bindings: lets the launcher find a binding by what it does, and run it
source("shortcuts")
source("bindings")

source("envs")
source("looknfeel")

source("windows")

source("autostart")

-- experimental: windows dent where you click (src/hypr/plugins/smoothie-press)
source("smoothie-press")
-- tells the shell when a drag starts and ends, for the Devices shelf (src/hypr/plugins/smoothie-drag)
source("smoothie-drag")
-- the cursor glides to where focus changes move it (src/hypr/plugins/smoothie-glide)
source("smoothie-glide")
-- a glass card holds the spot where a launched app will open (src/hypr/plugins/smoothie-hyprskeleton)
source("smoothie-hyprskeleton")
-- the three-finger workspace swipe follows the fingers and settles with a spring (src/hypr/plugins/smoothie-swipe)
source("smoothie-swipe")
-- a resized window waits for its app's new layout, then moves with it as one image (src/hypr/plugins/smoothie-resize)
source("smoothie-resize")
-- shake the pointer and the cursor grows so you can find it (src/hypr/plugins/smoothie-shake)
source("smoothie-shake")
-- throw a floating window: it glides, and parks at the edge it is thrown at (src/hypr/plugins/smoothie-fling2snap)
source("smoothie-fling2snap")
-- pinch four or five fingers and the desktop shrinks into the overview (src/hypr/plugins/smoothie-pinch)
source("smoothie-pinch")
-- blurred backdrops drawn as lens glass for Settings > Windows > Glass (src/hypr/plugins/smoothie-glass)
source("smoothie-glass")
-- floating workspaces: windows float in place, open where their app last sat, minimize (src/hypr/plugins/smoothie-float)
source("smoothie-float")
-- Settings > Windows (spacing, focus, the dent): last, so its choices win
source("window-choices")
-- hyprctl smoothiecaret: where the text caret is, for smoothie-emoji (src/hypr/plugins/smoothie-caret)
source("smoothie-caret")
-- tells the shell who starts and stops capturing the screen, for the bar's privacy indicator (src/hypr/plugins/smoothie-capture)
source("smoothie-capture")
-- tells core that a key or button was pressed, never which, for key and click sounds (src/hypr/plugins/smoothie-clicks)
source("smoothie-clicks")

-------------------
--- PERMISSIONS ---
-------------------

-- See https://wiki.hypr.land/configuring/core/advanced-configuration/permissions/
-- Please note permission changes here require a Hyprland restart and are not applied on-the-fly
-- for security reasons

-- hl.config({ ecosystem = { enforce_permissions = true } })

-- hl.permission({ binary = "/usr/(bin|local/bin)/grim", type = "screencopy", mode = "allow" })
-- hl.permission({ binary = "/usr/(lib|libexec|lib64)/xdg-desktop-portal-hyprland", type = "screencopy", mode = "allow" })
-- hl.permission({ binary = "/usr/(bin|local/bin)/hyprpm", type = "plugin", mode = "allow" })


-- last: the user's own lines, so they win
source_users("user")

-- Runs one of the files above again (a Settings change in smoothie-core, new colours from
-- smoothie-theme and setup.sh: hyprctl eval). A reload would too, but it also applies the monitors
-- again, and the screens can blink. user.lua isn't run again: its binds and hl.on handlers
-- would be added a second time.
function smoothie_run_again(file)
    dofile(smoothie_hypr_dir .. file)
end

if #errors > 0 then
    error(table.concat(errors, "\n"), 0)
end

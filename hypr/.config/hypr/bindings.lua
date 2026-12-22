-- The Apps shortcuts, then every other bindings file. Each described bind carries a permanent
-- `id` (shortcuts.lua); the user's own shortcuts are bound last.

smoothie_bind_group("Apps")

hl.bind({ "SUPER + RETURN", "SUPER + T" }, hl.dsp.exec_cmd("smoothie-app -t"), { id = "app.terminal", description = "Terminal", demo = "open-terminal" })
hl.bind("SUPER + F", hl.dsp.exec_cmd("smoothie-app -m inode/directory"), { id = "app.files", description = "File manager", demo = "open-files" })
hl.bind("SUPER + B", hl.dsp.exec_cmd("smoothie-app -m x-scheme-handler/http"), { id = "app.browser", description = "Web browser", demo = "open-browser" })
hl.bind("SUPER + C", hl.dsp.exec_cmd("smoothie-shell open messages"), { id = "app.inbox", description = "Inbox", demo = "open-chat" })

hl.bind("SUPER + SHIFT + N", hl.dsp.exec_cmd("smoothie-app -m text/plain"), { id = "app.editor", description = "Text editor", demo = "open-editor" })

local function password_manager()
    local home = os.getenv("HOME") or ""
    local data = os.getenv("XDG_DATA_HOME") or (home .. "/.local/share")
    local dirs = {
        data .. "/applications",
        "/usr/share/applications",
        "/usr/local/share/applications",
        data .. "/flatpak/exports/share/applications",
        "/var/lib/flatpak/exports/share/applications",
    }
    local apps = {
        { "bitwarden", { "bitwarden", "com.bitwarden.desktop" } },
        { "org.keepassxc.KeePassXC", { "org.keepassxc.KeePassXC" } },
        { "1password", { "1password" } },
        { "proton-pass", { "proton-pass", "me.proton.Pass" } },
        { "enpass", { "enpass" } },
        { "org.gnome.World.Secrets", { "org.gnome.World.Secrets" } },
    }
    for _, app in ipairs(apps) do
        for _, name in ipairs(app[2]) do
            for _, dir in ipairs(dirs) do
                local file = io.open(dir .. "/" .. name .. ".desktop", "r")
                if file then
                    file:close()
                    return name
                end
            end
        end
    end
end

local passwords = password_manager()
if passwords then
    hl.bind("SUPER + X", hl.dsp.exec_cmd("smoothie-app " .. passwords), { id = "app.passwords", description = "Password manager", demo = "open-vault" })
end

-- hl.bind("SUPER + M", hl.dsp.exec_cmd(music), { description = "Music player" })
-- hl.bind("SUPER + T", hl.dsp.exec_cmd("smoothie-app -- xdg-terminal-exec btop"), { description = "Top" })
-- hl.bind("SUPER + D", hl.dsp.exec_cmd("smoothie-app -- xdg-terminal-exec lazydocker"), { description = "Lazy Docker" })
-- hl.bind("SUPER + G", hl.dsp.exec_cmd(messenger), { description = "Messenger" })
-- hl.bind("SUPER + O", hl.dsp.exec_cmd("obsidian -disable-gpu"), { description = "Obsidian" })
-- hl.bind("SUPER + SLASH", hl.dsp.exec_cmd(passwordManager), { description = "Password manager" })

source("bindings/media")
source("bindings/tiling")
source("bindings/utilities")
source("bindings/dictate")
source("bindings/gestures")

-- last: the user's own shortcuts, then what went wrong with the user's changes, to the error bar
smoothie_bind_added()
if smoothie_shortcuts_problem then error(smoothie_shortcuts_problem, 0) end

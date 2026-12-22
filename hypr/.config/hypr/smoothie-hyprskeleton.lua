-- smoothie-hyprskeleton: a glass card holds the slot where a launched app's window will open
-- (smoothie-core reserves it at launch). Source + plan: src/hypr/plugins/smoothie-hyprskeleton
local plugin = smoothie_plugin_dir .. "smoothie-hyprskeleton.so"
local built = io.open(plugin, "r")
if not built then
    return
end
built:close()
hl.plugin.load(plugin)

local loaded = false
for _, p in pairs(hl.get_loaded_plugins()) do
    loaded = loaded or p.name == "smoothie-hyprskeleton"
end
if not loaded then
    return
end

local theme = dofile(os.getenv("HOME") .. "/.config/smoothie/theme/hypr.lua")
hl.config({
    plugin = {
        smoothie_hyprskeleton = {
            bg = theme.bg,
            fg = theme.fg,
        },
    },
})

-- smoothie-resize: a resized window waits until its app has drawn its new layout, then moves
-- there with that one frame scaled to the box (a band of one flat colour is narrowed or
-- widened instead, where there is one).
-- Plugin source + how to remove it: src/hypr/plugins/smoothie-resize/README.md
hl.plugin.load(smoothie_plugin_dir .. "smoothie-resize.so")

-- Hyprland loads plugins after the config runs, then runs it again: its options only
-- exist on that second pass.
local loaded = false
for _, p in pairs(hl.get_loaded_plugins()) do
    loaded = loaded or p.name == "smoothie-resize"
end
if not loaded then
    return
end

hl.config({
    plugin = {
        smoothie_resize = {
            enabled = true, -- false: Hyprland resizes windows its own way
            bands = true, -- narrow or widen a band of one flat colour instead of scaling, where there is one
            wait = 150, -- longest hold for an app's new layout, ms
            debug = false, -- true: a socket2 `smoothieresize>>` line for each step of each resize
        },
    },
})

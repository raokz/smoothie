-- smoothie-glide: when Hyprland moves the cursor for you (focusing a window from the overview,
-- SUPER+arrows), it glides there instead of jumping. Focus still changes at once.
hl.plugin.load(smoothie_plugin_dir .. "smoothie-glide.so")

local loaded = false
for _, p in pairs(hl.get_loaded_plugins()) do
    loaded = loaded or p.name == "smoothie-glide"
end
if not loaded then
    return
end

hl.config({
    plugin = {
        smoothie_glide = {
            duration = 90, -- ms; 0 jumps like before
        },
    },
})

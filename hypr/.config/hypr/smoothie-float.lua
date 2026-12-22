-- smoothie-float: floating workspaces. Their windows float where they were tiled, open where their app
-- last sat, and can be minimized. window-choices.lua sets `workspaces` from Settings > Windows.
-- Plugin source: src/hypr/plugins/smoothie-float/README.md
local plugin = smoothie_plugin_dir .. "smoothie-float.so"
local built = io.open(plugin, "r")
if not built then
    return
end
built:close()
hl.plugin.load(plugin)

-- Loads Smoothie's Neovim: LazyVim with Omarchy's plugins and keys (Space opens the key menu).
-- Yours: settings in lua/config, plugins in lua/plugins. They win over Smoothie's.
dofile((vim.env.SMOOTHIE_PREFIX or "/usr") .. "/share/smoothie/nvim/init.lua")

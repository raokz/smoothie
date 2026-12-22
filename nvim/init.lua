-- Smoothie's Neovim, which the init.lua in ~/.config/nvim runs: LazyVim with the plugins, keys and
-- settings Omarchy ships (nvim/NOTICE), in Smoothie's colours. What the person adds in
-- ~/.config/nvim (lua/config, lua/plugins) is loaded after it and wins.

local prefix = vim.env.SMOOTHIE_PREFIX or "/usr"
local here = prefix .. "/share/smoothie/nvim"

local lazy = vim.fn.stdpath("data") .. "/lazy/lazy.nvim"
if not vim.uv.fs_stat(lazy) then
  local source = "https://github.com/folke/lazy.nvim.git"
  local said = vim.fn.system({ "git", "clone", "--filter=blob:none", "--branch=stable", source, lazy })
  if vim.v.shell_error ~= 0 then
    -- plain Neovim until the plugins can be fetched
    vim.fn.delete(lazy, "rf")
    vim.schedule(function()
      vim.notify("Neovim's plugins weren't fetched, and are tried again next time:\n" .. said, vim.log.levels.WARN)
    end)
    return
  end
end
vim.opt.rtp:prepend(lazy)
-- lazy.nvim keeps only these of Neovim's folders: Smoothie's modules, and its colours
vim.opt.rtp:append(here)

require("smoothie.options")
require("smoothie.transparency")

require("lazy").setup({
  spec = {
    { "LazyVim/LazyVim", import = "lazyvim.plugins" },
    { import = "smoothie.plugins" },
    { import = "plugins" },
  },
  defaults = { lazy = false, version = false },
  install = { colorscheme = { "smoothie", "habamax" } },
  checker = { enabled = true, notify = false },
  performance = {
    rtp = {
      paths = { here, prefix .. "/share/nvim/site" },
      disabled_plugins = { "gzip", "tarPlugin", "tohtml", "tutor", "zipPlugin" },
    },
  },
})

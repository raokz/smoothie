-- Set right after LazyVim's own options, so ~/.config/nvim/lua/config/options.lua still wins.
vim.api.nvim_create_autocmd("User", {
  pattern = "LazyVimOptionsDefaults",
  once = true,
  callback = function()
    require("smoothie.remote_clipboard").setup()
    vim.opt.relativenumber = false
    vim.g.autoformat = false
  end,
})

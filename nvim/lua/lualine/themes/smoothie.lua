-- The status line in Smoothie's colours, which lualine's auto theme takes by the scheme's name.
local ok, c = pcall((loadfile(vim.fs.normalize("~/.config/smoothie/theme/nvim.lua"))))
if not ok or type(c) ~= "table" then
  return require("lualine.themes.16color")
end

local function mode(color)
  return {
    a = { fg = c.bg_deep, bg = c[color], gui = "bold" },
    b = { fg = c.fg, bg = c.surface },
    c = { fg = c.fg_3, bg = c.bg },
  }
end

return {
  normal = mode("accent"),
  insert = mode("green"),
  visual = mode("purple"),
  replace = mode("red"),
  command = mode("yellow"),
  terminal = mode("teal"),
  inactive = { a = { fg = c.comment, bg = c.bg }, b = { fg = c.comment, bg = c.bg }, c = { fg = c.comment, bg = c.bg } },
}

alias ls='eza -lh --group-directories-first --icons=auto'  # learn: Everyday: List files, with sizes and icons

alias open='xdg-open'  # learn: Everyday: Open a file or link in the app it belongs to

alias cd='z'  # learn: Everyday: Go to a folder; part of the name of one you've been to is enough

alias update=smoothie-update

alias gctm='smoothie-helper-git-date-commit'

# another machine seldom knows kitty's own terminal type
[[ $TERM == xterm-kitty ]] && alias ssh='TERM=xterm-256color ssh'

alias cat='bat'  # learn: Everyday: Show a file with colours and line numbers

# Oh My Zsh, in home. Its prompt theme until smoothie-theme's zsh file (below) names the one picked
export ZSH="$HOME/.oh-my-zsh"
ZSH_THEME="robbyrussell"

# History configuration
HISTSIZE=5000
SAVEHIST=$HISTSIZE
HISTFILE=~/.zsh_history
HISTDUP=erase
setopt appendhistory
setopt sharehistory
setopt hist_ignore_space
setopt hist_ignore_all_dups
setopt hist_save_no_dups
setopt hist_find_no_dups

# Completion configuration
zstyle ':completion:*' matcher-list 'm:{a-z}={A-Za-z}'
zstyle ':completion:*' list-colors "${(s.:.)LS_COLORS}"
zstyle ':fzf-tab:complete:cd:*' fzf-preview 'ls --color $realpath'
zstyle ':completion:*' menu no

# Colours: the terminal's own 16 are the theme's (smoothie-theme writes them for Ghostty, and
# changes them live). The prompt, ls and what you type already draw in those; these two
# bring colours of their own unless told to use them too.
export BAT_THEME=ansi
export FZF_DEFAULT_OPTS='--color=base16'
zstyle ':fzf-tab:*' use-fzf-default-opts yes

plugins=(git zoxide fzf-tab zsh-syntax-highlighting zsh-autosuggestions)
[[ "$TERM_PROGRAM" == "vscode" ]] && . "$(code --locate-shell-integration-path zsh)"

# zsh-completions only adds completion functions: on fpath before Oh My Zsh, which runs compinit
fpath+=${ZSH_CUSTOM:-${ZSH:-~/.oh-my-zsh}/custom}/plugins/zsh-completions/src

# smoothie-theme's zsh file: the prompt theme picked in Settings > Terminal (ZSH_THEME, so before
# Oh My Zsh) and the suggestion colour; read again before a prompt once the theme changes it
zmodload -F zsh/stat b:zstat
_smoothie_theme_zsh() {
  local file=${XDG_CONFIG_HOME:-$HOME/.config}/smoothie/theme/zsh mtime
  zstat -A mtime +mtime -- $file 2>/dev/null || return
  [[ $mtime == $_smoothie_theme_mtime ]] && return
  _smoothie_theme_mtime=$mtime
  source $file
}
_smoothie_theme_zsh
autoload -Uz add-zsh-hook
add-zsh-hook precmd _smoothie_theme_zsh

# Oh My Zsh is cloned into home (setup.sh, or smoothie-first-login on an installed system) and may
# not be there yet: a shell without it still completes
if [[ -r $ZSH/oh-my-zsh.sh ]]; then
  source $ZSH/oh-my-zsh.sh
else
  autoload -Uz compinit && compinit
fi

# Smoothie's scripts, then what pip, pipx and cargo install for this account, which comes first
export PATH="${SMOOTHIE_PREFIX:-/usr}/lib/smoothie/bin:$PATH"
export PATH="$HOME/.local/bin:$PATH"
export PATH="$HOME/.cargo/bin:$PATH"

# Builds (cargo, cmake, make, ninja, makepkg) run in background.slice so the desktop stays smooth
# while they work: last, so it is ahead of ~/.cargo/bin
export PATH="${SMOOTHIE_PREFIX:-/usr}/lib/smoothie/shims:$PATH"

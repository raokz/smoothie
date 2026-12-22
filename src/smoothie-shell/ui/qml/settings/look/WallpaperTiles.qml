pragma ComponentBehavior: Bound
import QtQuick

Grid {
    columns: Math.max(1, Math.floor((width + Tokens.wallpaperGap) / (Tokens.wallpaperThumbMin + Tokens.wallpaperGap)))
    spacing: Tokens.wallpaperGap
    topPadding: Tokens.settingsCardPad
    bottomPadding: Tokens.settingsCardPad
    readonly property real tileWidth: (width - (columns - 1) * spacing) / columns
    readonly property real tileHeight: Math.round(tileWidth / Tokens.wallpaperAspect)
}

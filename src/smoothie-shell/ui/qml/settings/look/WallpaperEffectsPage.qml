pragma ComponentBehavior: Bound
import QtQuick

SettingsSubpage {
    id: effects

    required property var wallpaper
    required property string depthModel
    required property var scheme
    required property list<string> colours
    required property bool recolour
    required property real strength
    required property var runFor

    required property bool parallaxOn
    readonly property var parallaxStates: ({ downloading: "Downloading…", offline: "Connection needed", failed: "Failed" })
    readonly property var strengthEnds: [[0, "Off"], [100, "Strong"]]
    readonly property var shownWallpaper: Object.assign({}, wallpaper, { darken: darkenRow.snappedValue, blur: blurRow.snappedValue })
    readonly property Window window: Window.window as Window
    readonly property var output: window ? window.screen : null
    readonly property real sceneWidth: output ? output.width : Tokens.settingsWidth
    readonly property real sceneHeight: output ? output.height : Tokens.settingsHeight
    readonly property real besideWidth: Math.round((column.width - Tokens.groupGap) * Tokens.effectsPreviewShare)
    readonly property bool beside: column.width - besideWidth - Tokens.groupGap >= Tokens.effectsControlsLeast

    function percent(value: real): string {
        return value === 0 ? "Off" : `${value}%`
    }
    function setEffect(name: string, value: real, done: var): void {
        runFor(`wallpaper.effects.${name}`, "wallpaper.effects", { [name]: value }, done)
    }

    name: "effects"
    title: "Wallpaper effects"

    Item {
        width: effects.column.width
        height: effects.beside ? Math.max(preview.height, controls.height) : preview.height + Tokens.groupGap + controls.height

        ScreenPreview {
            id: preview
            width: effects.beside ? effects.besideWidth : Math.min(effects.column.width, Math.round(effects.height * Tokens.previewShare * effects.sceneWidth / effects.sceneHeight))
            height: Math.round(width * effects.sceneHeight / effects.sceneWidth)
            x: effects.beside ? 0 : Math.round((effects.column.width - width) / 2)
            sceneWidth: effects.sceneWidth
            sceneHeight: effects.sceneHeight
            framed: Qt.rect(0, 0, effects.sceneWidth, effects.sceneHeight)
            caption: effects.wallpaper.name ?? ""
            PreviewScreen {
                width: effects.sceneWidth
                height: effects.sceneHeight
                connector: effects.output ? effects.output.name : ""
                wallpaper: effects.shownWallpaper
                recolour: effects.recolour
                colours: effects.colours
                strength: effects.strength
                panel: "none"
                windows: false
                scheme: effects.scheme
            }
        }

        Column {
            id: controls
            x: effects.beside ? preview.width + Tokens.groupGap : 0
            y: effects.beside ? 0 : preview.height + Tokens.groupGap
            width: effects.column.width - x
            SettingsGroup {
                SliderRow {
                    id: darkenRow
                    title: "Darken"
                    sub: "Dims the picture so windows stand out"
                    from: 0
                    to: 100
                    step: 1
                    marks: effects.strengthEnds
                    position: effects.wallpaper.darken ?? 0
                    value: effects.percent(darkenRow.snappedValue)
                    settle: (value, done) => effects.setEffect("darken", value, done)
                }
                SliderRow {
                    id: blurRow
                    title: "Blur"
                    sub: "Softens the picture behind windows"
                    from: 0
                    to: 100
                    step: 1
                    marks: effects.strengthEnds
                    position: effects.wallpaper.blur ?? 0
                    value: effects.percent(blurRow.snappedValue)
                    settle: (value, done) => effects.setEffect("blur", value, done)
                }
                SettingsRow {
                    title: "Parallax"
                    sub: effects.parallaxStates[effects.depthModel] ?? "Shifts a little with the pointer"
                    trail: Component {
                        Switch {
                            checked: effects.parallaxOn
                            act: (on, done) => effects.runFor("activity.feature.depth", "activity.feature", { id: "depth", on: on }, done)
                        }
                    }
                }
            }
            PageNote {
                topPadding: Tokens.pad
                text: "These apply to every wallpaper, including ones you add later."
            }
        }
    }
}

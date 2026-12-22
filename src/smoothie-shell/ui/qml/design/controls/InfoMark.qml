pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: mark

    required property string heading
    required property string text
    property Component demo: null
    property bool opened: false

    readonly property bool wanted: hover.hovered || mark.activeFocus
    readonly property real side: Tokens.explainerMark
    readonly property rect around: mark.opened ? Tip.boxAround(mark) : Qt.rect(0, 0, 0, 0)

    implicitWidth: side
    implicitHeight: side
    activeFocusOnTab: true
    Accessible.role: Accessible.StaticText
    Accessible.name: mark.heading
    Accessible.description: mark.text
    Keys.onEscapePressed: event => {
        event.accepted = mark.opened
        mark.opened = false
    }

    onWantedChanged: {
        if (wanted)
            delay.restart()
        else {
            delay.stop()
            mark.opened = false
        }
    }

    Timer {
        id: delay
        interval: Tokens.explainerHoverMs
        onTriggered: mark.opened = mark.wanted
    }
    HoverHandler {
        id: hover
        cursorShape: Qt.WhatsThisCursor
    }

    RoundedBox {
        anchors.fill: parent
        radius: width / 2
        color: hover.hovered || mark.opened ? Theme.alpha(Theme.fg, Tokens.hoverBare) : "transparent"
        Behavior on color { ColorAnimation { duration: Tokens.stateMs } }
    }
    Glyph {
        anchors.centerIn: parent
        text: Tokens.glyphInfo
        font.pixelSize: Tokens.explainerGlyph
        color: Theme.alpha(Theme.fg, hover.hovered || mark.opened ? 1 : Tokens.glyphAlpha)
        Behavior on color { ColorAnimation { duration: Tokens.stateMs } }
    }
    FocusRing {
        visible: mark.activeFocus
        around: mark
        cornerRadius: mark.width / 2
    }

    TipWindow {
        owner: mark
        anchorRect: mark.around
        shift: 0
        shown: mark.opened && ownerShown
        width: Math.ceil(card.width)
        height: Math.ceil(card.height)

        GlassFace {
            id: card
            width: Tokens.explainerWidth
            height: words.height + 2 * Tokens.explainerPad
            radius: Tokens.card
            ground: 1

            Column {
                id: words
                x: Tokens.explainerPad
                y: Tokens.explainerPad
                width: card.width - 2 * Tokens.explainerPad
                spacing: Tokens.explainerGap

                Txt {
                    width: parent.width
                    role: "strong"
                    wrapMode: Text.Wrap
                    text: mark.heading
                }
                Txt {
                    width: parent.width
                    role: "sub"
                    wrapMode: Text.Wrap
                    text: mark.text
                }
                Loader {
                    width: parent.width
                    height: Tokens.explainerDemoHeight
                    visible: mark.demo !== null
                    active: mark.demo !== null && mark.opened
                    sourceComponent: mark.demo
                }
            }
        }
    }
}

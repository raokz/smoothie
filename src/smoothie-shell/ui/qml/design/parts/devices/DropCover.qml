pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: cover

    property bool live: false
    property bool shownOnlyUnderDrag: false
    property string name
    property string offer: `Drop to send to ${name}`
    property alias keys: target.keys
    readonly property bool hot: target.containsDrag
    readonly property bool drawn: hot || !shownOnlyUnderDrag
    signal dropped(DragEvent drop)

    visible: live

    RoundedBox {
        visible: cover.drawn
        anchors.fill: parent
        Concentric.minimum: Tokens.control
        color: Theme.alpha(Theme.accent, cover.hot ? Tokens.dropTintHot : Tokens.dropTint)
        border.width: Tokens.dropEdge
        border.color: Theme.alpha(Theme.accent, Tokens.dropEdgeAlpha)
        Behavior on color { ColorAnimation { duration: Tokens.stateMs } }
    }
    RoundedBox {
        visible: cover.drawn
        anchors.centerIn: parent
        width: Math.min(cover.width, words.implicitWidth + 2 * Tokens.dropPillPadX)
        height: words.implicitHeight + 2 * Tokens.dropPillPadY
        radius: height / 2
        color: cover.hot ? Theme.accent : Theme.alpha(Theme.bg, Tokens.stickyAlpha)
        Txt {
            id: words
            anchors.centerIn: parent
            width: Math.min(implicitWidth, cover.width - 2 * Tokens.dropPillPadX)
            elide: Text.ElideRight
            role: "strong"
            color: cover.hot ? Theme.bg : Theme.fg
            text: cover.hot ? cover.offer : cover.name
        }
    }
    DropArea {
        id: target
        anchors.fill: parent
        enabled: cover.live
        onDropped: drop => cover.dropped(drop)
    }
}

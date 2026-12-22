pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: frame

    property string label
    property bool chosen: false
    property bool hovered: false
    property bool late: false
    property real corner: Tokens.control
    readonly property bool marked: chosen || hovered
    readonly property color tint: late ? Theme.fg : Theme.accent
    readonly property int ring: 3
    readonly property real hoveredAlpha: 0.6
    readonly property int labelPadX: 12
    readonly property int labelHeight: 30

    RoundedBox {
        anchors.fill: parent
        radius: frame.corner
        color: "transparent"
        border.width: frame.ring
        border.color: Theme.alpha(frame.tint, frame.chosen ? 1 : frame.hovered ? frame.hoveredAlpha : 0)
        Behavior on border.color { ColorAnimation { duration: Tokens.stateMs } }
    }

    RoundedBox {
        visible: frame.label !== "" && frame.marked
        anchors.centerIn: parent
        width: Math.min(frame.width - 2 * frame.ring, words.implicitWidth + 2 * frame.labelPadX)
        height: frame.labelHeight
        radius: Tokens.pillCorner(height)
        color: frame.chosen ? frame.tint : Theme.alpha(frame.tint, frame.hoveredAlpha)
        Txt {
            id: words
            anchors.centerIn: parent
            width: Math.min(implicitWidth, parent.width - 2 * frame.labelPadX)
            elide: Text.ElideRight
            text: frame.label
            color: Theme.bg
            font.weight: Font.DemiBold
        }
    }
}

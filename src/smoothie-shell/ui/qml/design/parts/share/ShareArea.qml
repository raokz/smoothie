pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: area

    property rect hole
    readonly property real shadeAlpha: 0.35
    readonly property int ring: 2

    Spotlight {
        anchors.fill: parent
        hole: area.hole
        shade: Theme.alpha("black", area.shadeAlpha)
    }
    RoundedBox {
        x: area.hole.x - area.ring
        y: area.hole.y - area.ring
        width: area.hole.width + 2 * area.ring
        height: area.hole.height + 2 * area.ring
        color: "transparent"
        border.width: area.ring
        border.color: Theme.accent
    }
}

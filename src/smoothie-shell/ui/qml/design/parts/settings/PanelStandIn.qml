pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: panel

    required property Item behind
    required property rect seen
    default property alias card: holder.data

    implicitWidth: holder.childrenRect.width
    implicitHeight: holder.childrenRect.height

    BackdropStandIn {
        width: panel.seen.width
        height: panel.seen.height
        behind: panel.behind
        seen: panel.seen
        corner: Tokens.heldCorner(Tokens.card, Tokens.defaultCard, Math.min(panel.seen.width, panel.seen.height))
        look: Tokens.panelGlass
        ground: Tokens.glassAlpha
    }
    Item {
        id: holder
        anchors.fill: parent
    }
}

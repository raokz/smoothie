pragma ComponentBehavior: Bound
import QtQuick

LayerSurface {
    id: barCard

    property bool up: false
    property var extension: null
    default property alias body: card.body

    signal cameUp()

    layer: LayerSurface.Overlay
    anchors: LayerSurface.AnchorTop | LayerSurface.AnchorLeft | LayerSurface.AnchorRight
    keyboard: LayerSurface.KeyboardNone
    exclusiveZone: Tokens.overlaysBar
    marginTop: Tokens.barReach
    implicitHeight: card.height + Tokens.gap + Tokens.shadowPackedRoom[2]

    function place(): void {
        const span = extension ? extension.iconSpan(screenName) : ({})
        if (!span.width) {
            presence.x = span.end ? barCard.width - Tokens.gap - card.width : Tokens.gap
            presence.origin = Qt.point(span.end ? 1 : 0, 0)
            return
        }
        const x = Math.max(Tokens.gap, Math.min(Math.round(span.left + span.width / 2 - card.width / 2), Math.round(span.screen - card.width - Tokens.gap)))
        presence.x = x
        presence.origin = Qt.point(Math.min(1, Math.max(0, (span.aim - x) / card.width)), 0)
    }
    function takeClicksOnCard(): void {
        if (shown)
            setInputItems([presence])
    }

    onUpChanged: {
        if (up) {
            shown = true
            place()
            presence.enter()
            cameUp()
        } else if (shown) {
            presence.leave(() => { if (!barCard.up) barCard.shown = false })
        }
    }
    onShownChanged: Qt.callLater(takeClicksOnCard)

    Presence {
        id: presence
        y: Tokens.gap
        lift: Tokens.lift
        origin: Qt.point(0, 0)
        width: implicitWidth
        height: implicitHeight
        onWidthChanged: Qt.callLater(barCard.takeClicksOnCard)
        onHeightChanged: Qt.callLater(barCard.takeClicksOnCard)
        onXChanged: Qt.callLater(barCard.takeClicksOnCard)
        PanelCard {
            id: card
            packed: true
            cardWidth: Tokens.popupWidth
        }
    }
}

pragma ComponentBehavior: Bound
import QtQuick

TapHandler {
    id: click

    property bool holds: true
    property TapHandler hold: null
    signal asked(real x, real y)

    gesturePolicy: TapHandler.ReleaseWithinBounds
    acceptedButtons: Qt.RightButton
    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
    onTapped: (point, button) => asked(point.position.x, point.position.y)

    readonly property Component holdMaker: Component {
        TapHandler {
            id: touch
            enabled: click.enabled && click.holds
            acceptedDevices: PointerDevice.TouchScreen
            onLongPressed: click.asked(touch.point.position.x, touch.point.position.y)
        }
    }

    property bool _placed: false

    function placeHold(): void {
        if (hold)
            hold.destroy()
        hold = parent ? holdMaker.createObject(parent) : null
    }

    onParentChanged: if (_placed) placeHold()
    Component.onCompleted: {
        _placed = true
        placeHold()
    }
    Component.onDestruction: hold?.destroy()
}

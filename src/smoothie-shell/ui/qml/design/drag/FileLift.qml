pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: lift

    property bool fingers: true
    readonly property bool active: mouse.active || touch.active

    anchors.fill: parent

    HoverHandler { id: pointer }
    PointHandler {
        id: press
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        enabled: active || pointer.hovered
    }
    DragHandler {
        id: mouse
        target: null
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        enabled: active || press.active || pointer.hovered
    }
    DragHandler {
        id: touch
        target: null
        acceptedDevices: PointerDevice.TouchScreen
        enabled: lift.fingers
    }
}

pragma ComponentBehavior: Bound
import QtQuick

ShaderEffect {
    id: marks

    property rect area
    property color color: Theme.fgBright
    readonly property real room: 4
    readonly property real roundest: 16
    readonly property real armLongest: 34
    readonly property real armShare: 2.5
    readonly property real shorter: Math.min(area.width, area.height)
    property real corner: Math.min(roundest, shorter / 2)
    property real arm: Math.max(corner, Math.min(armLongest, shorter / armShare))
    property size size: Qt.size(width, height)
    property rect box: Qt.rect(room, room, area.width, area.height)

    x: area.x - room
    y: area.y - room
    width: Math.max(area.width, 1) + 2 * room
    height: Math.max(area.height, 1) + 2 * room
    fragmentShader: "qrc:/shaders/cornermarks.frag.qsb"
}

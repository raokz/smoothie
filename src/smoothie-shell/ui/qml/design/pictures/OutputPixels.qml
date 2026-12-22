pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: outputPixels

    required property string output
    readonly property Topic monitors: Topic { name: !Shell.inBrowser && outputPixels.output !== "" ? "hypr.monitors" : "" }
    readonly property var row: monitors.list.find(monitor => monitor.id === outputPixels.output) ?? null
    readonly property bool sideways: row !== null && row.transform % 2 === 1
    readonly property var screen: Qt.application.screens[0]
    readonly property size screenPixels: screen ? Qt.size(screen.width * screen.devicePixelRatio, screen.height * screen.devicePixelRatio) : Qt.size(0, 0)
    readonly property size size: Shell.inBrowser ? screenPixels
        : row === null ? Qt.size(0, 0)
        : sideways ? Qt.size(row.height, row.width) : Qt.size(row.width, row.height)
    readonly property bool known: Shell.inBrowser || size.width > 0
}

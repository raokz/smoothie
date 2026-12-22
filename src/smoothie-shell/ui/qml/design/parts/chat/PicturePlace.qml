pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    readonly property real tallest: 1.3
    readonly property real widest: 0.45
    readonly property real unknownShare: 0.75
    readonly property real sticker: 150
    property real zoom: 1

    function of(message: var, across: real, most: real): size {
        const sentWidth = message.width ?? 0, sentHeight = message.height ?? 0
        const known = sentWidth > 0 && sentHeight > 0
        if (message.kind === "sticker") {
            const side = Math.min(sticker * zoom, across)
            const fit = known ? side / Math.max(sentWidth, sentHeight) : 1
            return known ? Qt.size(Math.round(sentWidth * fit), Math.round(sentHeight * fit)) : Qt.size(side, side)
        }
        const share = known ? Math.min(tallest, Math.max(widest, sentHeight / sentWidth)) : unknownShare
        const width = Math.min(across, most / share)
        return Qt.size(Math.round(width), Math.round(width * share))
    }
}

pragma ComponentBehavior: Bound
import QtQuick

Loader {
    id: extensionItem

    required property string key
    property bool slideRight: true
    readonly property var extension: (installed.data.installed ?? []).find(each => each.surface === key) ?? null
    readonly property bool turnedOn: extension?.on === true
    readonly property var parts: turnedOn ? extension.parts ?? [] : []
    readonly property var barPart: parts.find(part => part.layer === "bar") ?? null
    readonly property var hungFromIt: parts.filter(part => part.layer !== "bar").map(part => part.surface)
    readonly property bool iconShown: status === Loader.Ready && (extensionItem.item.revealed ?? extensionItem.item.visible)

    active: barPart !== null
    source: active ? Shell.fileUrl(barPart.file) : ""
    BarLayout.extraBefore: status === Loader.Ready ? (extensionItem.item.roomBefore ?? 0) : 0
    onLoaded: {
        if ("slideRight" in extensionItem.item)
            extensionItem.item.slideRight = Qt.binding(() => extensionItem.slideRight)
    }
    onStatusChanged: {
        if (status === Loader.Error)
            Shell.log(`${key}: its bar item couldn't be loaded (the QML warning above says why)`)
    }

    Topic { id: installed; name: "ext" }
}

pragma ComponentBehavior: Bound
import QtQuick

FileDrag {
    id: carry

    required property FileBrowser browser
    property var file: null
    property string into: ""
    property bool choosable: true
    readonly property bool hot: target.containsDrag && browser.refusedOver !== carry
    readonly property bool packed: browser.inArchive && (file?.path ?? "").startsWith(browser.archive.path + "/")

    lifted: lift.active
    paths: !file || !lift.active ? [] : browser.isChosen(file.path) ? browser.chosen : [file.path]
    files: lift.active ? carriedFiles() : []
    count: paths.length

    function carriedFiles(): list<var> {
        const others = paths.length > 1 ? browser.chosenFiles.filter(row => row.path !== file.path) : []
        return [file].concat(others)
    }

    Drag.supportedActions: packed ? Qt.CopyAction : Qt.CopyAction | Qt.MoveAction | Qt.LinkAction
    Drag.proposedAction: packed ? Qt.CopyAction : Qt.LinkAction

    FileLift {
        id: lift
        enabled: carry.browser.lifts && carry.file !== null && carry.browser.renaming !== carry.file.path
        onActiveChanged: {
            if (active && carry.choosable && !carry.browser.isChosen(carry.file.path))
                carry.browser.chosen = [carry.file.path]
        }
    }
    DropArea {
        id: target
        anchors.fill: parent
        enabled: carry.browser.carries && carry.into !== ""
        keys: ["text/uri-list"]
        onEntered: drag => carry.browser.dropHovered(carry.into, drag, carry)
        onPositionChanged: drag => carry.browser.dropHovered(carry.into, drag, carry)
        onExited: carry.browser.dropLeft(carry)
        onDropped: drop => carry.browser.droppedOn(carry.into, drop)
    }
}

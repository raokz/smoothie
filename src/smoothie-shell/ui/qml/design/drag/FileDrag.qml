pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: drag

    property bool lifted: false
    property list<string> paths
    property alias files: picture.files
    property alias count: picture.count

    Drag.dragType: Drag.Automatic
    Drag.supportedActions: Qt.CopyAction | Qt.MoveAction | Qt.LinkAction
    Drag.proposedAction: Qt.CopyAction
    Drag.mimeData: ({ "text/uri-list": paths.map(path => Shell.fileUrl(path).toString()).join("\r\n") })
    Drag.imageSource: picture.url
    Drag.hotSpot: picture.hotSpot
    Drag.active: lifted && picture.ready

    CarriedPicture {
        id: picture
        wanted: drag.lifted
    }
}

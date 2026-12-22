pragma ComponentBehavior: Bound
import QtQuick

FileDrag {
    id: carry

    required property ChatView chatView
    property var message: null
    property string path
    property string liftedFrom
    property bool flying: false
    readonly property var documentKinds: ({ sheet: "spreadsheet" })

    function lift(lifted: var): void {
        message = lifted
        liftedFrom = chatView.place
        Core.call("inbox.named_file", chatView.placeArgs({ message: lifted.id }), (ok, answer) => {
            if (!ok)
                Core.logged("inbox: name a dragged file")(ok, answer)
            else if (carry.message?.id === lifted.id)
                carry.path = answer.path
        })
    }
    function letGo(): void {
        path = ""
        message = null
        if (!flying)
            liftedFrom = ""
    }

    lifted: path !== ""
    paths: lifted ? [path] : []
    files: lifted ? [({
        path: path,
        name: Format.baseName(path),
        image: media.photo,
        thumb: media.film ? media.still : "",
        kind: media.film ? "video" : documentKinds[message.doc_kind] ?? message.doc_kind ?? ""
    })] : []
    Drag.supportedActions: Qt.CopyAction
    Drag.onDragStarted: flying = true
    Drag.onDragFinished: {
        flying = false
        letGo()
    }

    MessageMedia { id: media; message: carry.message ?? ({}) }
}

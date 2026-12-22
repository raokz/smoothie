pragma ComponentBehavior: Bound
import QtQuick

FileLift {
    id: lift

    required property var message
    required property ChatView chatView
    readonly property bool downloaded: (message.media ?? "") !== ""

    fingers: false
    enabled: !chatView.selecting
    onActiveChanged: {
        if (active && downloaded)
            chatView.carry.lift(message)
        else if (!active)
            chatView.carry.letGo()
    }
    Component.onDestruction: if (active) chatView.carry.letGo()
}

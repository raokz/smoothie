pragma ComponentBehavior: Bound
import QtQuick

Appear {
    id: note

    required property SharePicker picker
    readonly property bool picked: picker.chosen !== null
    readonly property int iconSize: 20
    readonly property int around: 6
    readonly property int lead: 8

    origin: Qt.point(0.5, 0)
    lift: -16

    MouseArea {
        anchors.fill: pill
        acceptedButtons: Qt.AllButtons
        hoverEnabled: true
    }
    Glass {
        id: pill
        pill: true
        blurred: false
        ground: 1
        inset: note.around
        Row {
            id: row
            spacing: Tokens.gap
            leftPadding: note.lead

            AppIcon {
                anchors.verticalCenter: parent.verticalCenter
                visible: !note.picked && (note.picker.requester?.icon ?? "") !== ""
                name: note.picker.requester?.icon ?? ""
                size: note.iconSize
            }
            Txt {
                anchors.verticalCenter: parent.verticalCenter
                role: "strong"
                text: note.picked ? `Share ${note.picker.labelOf(note.picker.chosen)} with ${note.picker.who}?` : `${note.picker.who} wants to share.`
            }
            Txt {
                anchors.verticalCenter: parent.verticalCenter
                visible: !note.picked
                role: "sub"
                text: "Click a window, drag over any part, or"
            }
            Button {
                anchors.verticalCenter: parent.verticalCenter
                visible: !note.picker.screenChosen
                filled: true
                rounded: true
                glyph: Tokens.glyphShareScreen
                text: "Whole screen"
                onClicked: note.picker.chooseScreen()
            }
            Button {
                anchors.verticalCenter: parent.verticalCenter
                objectName: "share.cancel"
                text: "Cancel"
                onClicked: note.picker.cancel()
            }
            Button {
                anchors.verticalCenter: parent.verticalCenter
                objectName: "share.share"
                visible: note.picked
                kind: "primary"
                text: "Share"
                onClicked: note.picker.share()
            }
        }
    }
}

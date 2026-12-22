pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: typing

    required property var typist
    required property ChatView chatView
    readonly property MessageRoom room: chatView.room

    implicitHeight: typing.room.zoomed(Tokens.messageGap) + body.implicitHeight

    Row {
        id: body
        y: typing.room.zoomed(Tokens.messageGap)
        spacing: typing.room.zoomed(Tokens.messageFaceGap)
        Avatar {
            visible: typing.chatView.group
            anchors.verticalCenter: parent.verticalCenter
            size: typing.room.zoomed(Tokens.faceS)
            name: typing.typist.who ?? ""
            picture: typing.typist.avatar ?? ""
            ink: typing.chatView.inkOf(typing.typist)
        }
        MessageBubble {
            anchors.verticalCenter: parent.verticalCenter
            contentWidth: dots.implicitWidth
            DotsLoader {
                id: dots
                small: true
                color: Theme.alpha(Theme.fg, Tokens.secondaryAlpha)
            }
        }
    }
}

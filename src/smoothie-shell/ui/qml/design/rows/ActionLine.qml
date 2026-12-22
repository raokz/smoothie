pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: line

    property string glyph
    property string text
    property string action
    property real inset: 0
    readonly property Item control: button
    signal acted()

    implicitHeight: Math.max(button.implicitHeight, words.implicitHeight)

    Glyph {
        id: mark
        x: line.inset
        height: parent.height
        text: line.glyph
        color: Theme.alpha(Theme.fg, Tokens.secondaryAlpha)
    }
    Txt {
        id: words
        x: mark.x + mark.width + Tokens.controlGap
        width: Math.max(0, (button.visible ? button.x - Tokens.controlGap : line.width - line.inset) - x)
        height: parent.height
        elide: Text.ElideRight
        role: "sub"
        text: line.text
    }
    Button {
        id: button
        anchors.right: parent.right
        anchors.rightMargin: line.inset
        anchors.verticalCenter: parent.verticalCenter
        visible: line.action !== ""
        text: line.action
        onClicked: line.acted()
    }
}

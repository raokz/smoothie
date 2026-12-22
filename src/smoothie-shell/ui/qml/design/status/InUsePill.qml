pragma ComponentBehavior: Bound
import QtQuick

RoundedBox {
    id: pill

    required property bool camera
    required property bool microphone
    required property bool screen
    property int glyphSize: Tokens.glyph
    property real side: glyphSize + 2 * Tokens.inUseInset
    readonly property list<Item> parts: [cameraPart, microphonePart, screenPart]
    readonly property real partsShare: Math.min(1, ...parts.filter(part => part.visible).map(part => part.share))

    component Part: Reveal {
        id: part
        required property string glyph
        keepRoom: false
        InkGlyph {
            width: pill.glyphSize
            height: pill.side
            text: part.glyph
            color: Tokens.inUseInk
            size: pill.glyphSize
        }
    }

    implicitWidth: Math.max(side, glyphs.implicitWidth + side - glyphSize)
    implicitHeight: side
    width: implicitWidth
    height: implicitHeight
    radius: Tokens.pillCorner(height)
    color: Tokens.inUseGround

    Row {
        id: glyphs
        anchors.centerIn: parent
        spacing: Tokens.inUseGap * pill.partsShare

        Part {
            id: cameraPart
            open: pill.camera
            glyph: Tokens.glyphCamera
        }
        Part {
            id: microphonePart
            open: pill.microphone
            glyph: Tokens.glyphMic
        }
        Part {
            id: screenPart
            open: pill.screen
            glyph: Tokens.glyphShareScreen
        }
    }
}

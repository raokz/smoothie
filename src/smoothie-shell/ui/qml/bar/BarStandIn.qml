pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: standIn

    required property var face
    readonly property color tone: Theme.alpha(Theme.fg, Tokens.secondaryAlpha)
    readonly property string glyph: face.glyph ?? ""

    width: look.width
    height: Tokens.barModuleHeight

    BarModule {
        id: look
        status: standIn.glyph !== "" && text === ""
        glyph: standIn.glyph
        glyphColor: standIn.tone
        text: standIn.face.text ?? (standIn.glyph === "" ? standIn.face.name : "")
        textColor: standIn.tone
        hasText: text !== ""
    }
}

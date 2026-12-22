pragma ComponentBehavior: Bound
import QtQuick

SettingsRow {
    id: row

    required property string family
    required property string paragraph
    required property string letters
    property string source: ""
    property string words: ""
    property string note: ""
    property bool near: true
    property bool removable: false
    property bool applying: false
    property bool chosen: false
    signal removed()

    property bool seen: false
    readonly property string shownFace: source === "" ? family : loaded.status === FontLoader.Ready ? loaded.name : ""

    onNearChanged: seen = seen || near
    Component.onCompleted: seen = near

    title: words !== "" ? words : family
    titleRole: "specimen"
    face: shownFace === "" ? Tokens.fontText : shownFace
    value: words !== "" ? family : note
    clickable: true
    busy: waiting.shown
    expanded: chosen
    detailChevron: false
    Accessible.name: family
    Accessible.role: Accessible.RadioButton
    Accessible.checked: chosen

    leadControl: Component {
        RadioDot { chosen: row.chosen }
    }

    trail: row.removable ? removeButton : null
    detail: Component {
        Column {
            x: 2 * Tokens.pad + row.leadWidth
            width: row.width - x - Tokens.pad
            bottomPadding: Tokens.pad
            spacing: Tokens.controlGap
            Txt {
                width: Math.min(parent.width, Tokens.readWidth)
                role: "body"
                size: Tokens.headline
                font.family: row.face
                wrapMode: Text.Wrap
                text: row.paragraph
            }
            Txt {
                width: Math.min(parent.width, Tokens.readWidth)
                role: "sub"
                size: Tokens.body
                font.family: row.face
                wrapMode: Text.Wrap
                text: row.letters
            }
        }
    }

    Component {
        id: removeButton
        GlyphButton {
            glyph: Tokens.glyphClose
            glyphSize: Tokens.secondary
            glyphAlpha: Tokens.secondaryAlpha
            tip: "Remove"
            onClicked: row.removed()
        }
    }
    FontLoader {
        id: loaded
        source: row.seen ? row.source : ""
    }
    Pending { id: waiting; active: row.applying || loaded.status === FontLoader.Loading }
}

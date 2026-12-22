pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: updates

    required property var rows
    required property FirmwareRun run
    required property list<string> openNotes
    property string makerNote
    signal menuAsked(FirmwareRow shownRow, real x, real y)
    signal notesToggled(string id)

    Repeater {
        model: updates.rows

        FirmwareRow {
            id: shownRow
            width: updates.width
            run: updates.run
            notesOpen: updates.openNotes.includes(shownRow.row.id)
            onMenuAsked: (x, y) => updates.menuAsked(shownRow, x, y)
            onNotesToggled: updates.notesToggled(shownRow.row.id)
        }
    }
    Txt {
        x: Tokens.storeRowPad
        width: updates.width - 2 * Tokens.storeRowPad
        visible: text !== ""
        topPadding: Tokens.storeRowPad
        bottomPadding: Tokens.storeRowPad
        role: "sub"
        wrapMode: Text.Wrap
        text: updates.makerNote
    }
}

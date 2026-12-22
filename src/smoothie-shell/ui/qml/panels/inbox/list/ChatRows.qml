pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: chatRows
    required property var rows
    property string chosenId: ""
    property var drafts: ({})
    property string topic: ""
    property int current: -1
    property bool takesFiles: false
    readonly property var listings: ["mail-draft", "threads", "activity", "scheduled"]
    signal picked(var chat)
    signal filesDropped(var chat, var urls)
    signal menuAsked(var chat, Item row, real x, real y)

    width: parent ? parent.width : implicitWidth
    onTopicChanged: current = -1

    function step(by: int): void {
        for (let at = current + by; at >= 0 && at < lines.count; at += by) {
            if (chatAt(at)) {
                current = at
                return
            }
        }
        if (by < 0)
            current = -1
    }
    function chatAt(at: int): var {
        const row = (lines.itemAt(at) as Loader)?.item as ChatRow
        return row ? row.chat : null
    }

    Repeater {
        id: lines
        model: chatRows.rows
        delegate: Loader {
            id: slot
            required property var modelData
            required property int index
            readonly property var entry: modelData.row ?? modelData
            width: chatRows.width
            sourceComponent: entry.type === "chat" ? chatLine
                           : entry.type === "heading" ? headingLine
                           : entry.type === "vacancy" ? vacancyLine : null
            Component {
                id: chatLine
                ChatRow {
                    id: line
                    objectName: "inbox.chat." + slot.entry.chat
                    chat: slot.entry
                    draft: chatRows.drafts[slot.entry.id] ?? (chosen ? "" : slot.entry.draft ?? "")
                    chosen: chatRows.chosenId === slot.entry.id
                    held: chatRows.current === slot.index || underDrag
                    takesFiles: chatRows.takesFiles && !slot.entry.opens && !chatRows.listings.includes(slot.entry.kind)
                    onPicked: chatRows.picked(slot.entry)
                    onFilesDropped: urls => chatRows.filesDropped(slot.entry, urls)
                    onMenuAsked: (x, y) => chatRows.menuAsked(slot.entry, line, x, y)
                }
            }
            Component {
                id: headingLine
                Header { first: slot.y === 0; text: slot.entry.text ?? "" }
            }
            Component {
                id: vacancyLine
                Txt {
                    role: "sub"
                    width: chatRows.width
                    topPadding: Tokens.inboxVacancyAbove
                    leftPadding: Tokens.inboxVacancySide
                    rightPadding: Tokens.inboxVacancySide
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                    text: slot.entry.text ?? ""
                }
            }
        }
    }
}

pragma ComponentBehavior: Bound
import QtQuick

FocusScope {
    id: pairList

    required property var rows
    property Component header
    signal aimed(Item source, list<Item> parts, real corner, string id)
    signal picked(Item source, list<Item> parts, real corner, string id)
    signal installAsked(string id)

    property int cursor: -1
    readonly property int shownCount: rows ? rows.count : 0
    readonly property real columnWidth: Math.min(Tokens.storePageWidth, width - 2 * Tokens.storePageX)
    readonly property real columnX: (width - columnWidth) / 2
    readonly property int across: columnWidth >= 2 * Tokens.storeRowLeast + Tokens.storeGap ? 2 : 1
    readonly property real cellWidth: (columnWidth - (across - 1) * Tokens.storeGap) / across

    function cursorStep(event: var): int {
        if (event.key === Qt.Key_Left)
            return -1
        if (event.key === Qt.Key_Right)
            return 1
        const sideways = event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab
        return ListKeys.step(event) * (sideways ? 1 : across)
    }
    function moveCursor(to: int): void {
        if (shownCount === 0)
            return
        cursor = Math.max(0, Math.min(shownCount - 1, to))
        const pairIndex = Math.floor(cursor / across)
        rowList.reveal(pairIndex)
        const pair = rowList.itemAt(pairIndex) as RowPair
        pair?.rowAt(cursor % across)?.forceActiveFocus()
    }
    function toTop(): void { rowList.toTop() }

    Keys.onPressed: event => {
        const step = pairList.cursorStep(event)
        if (step === 0)
            return
        event.accepted = true
        pairList.moveCursor(pairList.cursor < 0 ? 0 : pairList.cursor + step)
    }

    RowLines {
        id: lines
        rows: pairList.rows
        across: pairList.across
    }

    ScrollList {
        id: rowList
        anchors.fill: parent
        indent: pairList.columnX
        reuseItems: true
        model: lines
        header: pairList.header
        footer: Item { height: Tokens.storePageBottom }
        delegate: RowPair {
            cellWidth: pairList.cellWidth
            onReached: rowIndex => pairList.cursor = rowIndex
            onAimed: (source, parts, corner, id) => pairList.aimed(source, parts, corner, id)
            onPicked: (source, parts, corner, id) => pairList.picked(source, parts, corner, id)
            onInstallAsked: id => pairList.installAsked(id)
        }
    }
}

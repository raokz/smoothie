pragma ComponentBehavior: Bound
import QtQuick

FocusScope {
    id: installedPage

    signal aimed(Item source, list<Item> parts, real corner, string id)
    signal picked(Item source, list<Item> parts, real corner, string id)
    signal installAsked(string id)
    signal updateAllAsked()
    signal removeAsked(string id)
    signal installAnywayAsked(string id)
    signal firmwareResultShown(real at)
    signal firmwareResultAnswered()

    property int cursor: -1
    property var firmwareResult: null
    property list<string> openNotes
    readonly property var installed: installedTopic.data
    readonly property int updatesCount: installed.updates?.count ?? 0
    readonly property int appUpdates: installed.updates?.apps ?? 0
    readonly property int systemUpdates: installed.updates?.system ?? 0
    readonly property int heldApps: installed.held?.apps ?? 0
    readonly property int heldSystem: installed.held?.system ?? 0
    readonly property int updatesSection: appUpdates + heldApps
    readonly property bool systemShown: systemUpdates + heldSystem > 0
    readonly property var firmware: installed.firmware ?? ({})
    readonly property bool firmwareRead: firmware.state === "ready"
    readonly property int firmwareCount: firmware.count ?? 0
    readonly property string makerNote: firmware.maker_note ?? ""
    readonly property bool firmwareUnchecked: firmwareRead && firmware.checked === null
    readonly property bool firmwareShown: firmwareRead && (firmwareTopic.rows.count > 0 || makerNote !== "")
    readonly property bool firmwareAlone: firmwareShown && rowsTopic.ready && rowsTopic.rows.count === 0
    readonly property bool updatesShown: updatesSection > 0 || systemShown || firmwareShown
    property bool systemOpen: false
    readonly property var job: jobTopic.data
    readonly property bool updatingAll: job.kind === "update_all" && !["done", "failed", "canceled"].includes(job.stage)
    readonly property bool updateAllFailed: job.kind === "update_all" && job.stage === "failed"
    readonly property string summaryLine: summaryNow()
    readonly property real columnWidth: Math.min(Tokens.storePageWidth, width - 2 * Tokens.storePageX)
    readonly property real columnX: (width - columnWidth) / 2

    function summaryNow(): string {
        if (updatesCount + firmwareCount + heldApps + heldSystem > 0)
            return installed.summary ?? ""
        if ((installed.count ?? 0) === 0)
            return ""
        return firmwareUnchecked ? "Firmware updates haven't been checked yet. Everything else is up to date." : "Everything is up to date"
    }
    function headingAt(index: int): string {
        return updatesShown && index === 0 ? "Updates" : ""
    }
    function headingAfterFoldAt(index: int): string {
        return updatesShown && index === updatesSection ? "All apps" : ""
    }
    function systemFoldText(): string {
        if (systemUpdates === 0)
            return Format.count(heldSystem, "system package skipped", "system packages skipped")
        const updates = Format.count(systemUpdates, "system package", "system packages")
        return heldSystem > 0 ? `${updates} · ${heldSystem} skipped` : updates
    }
    function moveCursor(to: int): void {
        if (rowsTopic.rows.count === 0)
            return
        cursor = Math.max(0, Math.min(rowsTopic.rows.count - 1, to))
        rowList.reveal(cursor)
        const line = rowList.itemAt(cursor) as InstalledLine
        line?.appRow.forceActiveFocus()
    }
    function offerChoices(shownRow: AppRow, x: real, y: real): void {
        const choices = []
        const held = shownRow.row.held ?? null
        if (held !== null && held.undone !== null) {
            const id = shownRow.row.id
            choices.push([[Tokens.glyphUpdated, `Install ${held.offered} Anyway…`], () => installedPage.installAnywayAsked(id)])
        }
        if (shownRow.row.removable === true)
            choices.push([[Tokens.glyphDelete, "Remove"], () => Qt.callLater(() => installedPage.askRemove(shownRow)), "danger"])
        if (choices.length === 0)
            return
        rowMenu.held = shownRow
        rowMenu.popup(shownRow, x, y, choices, "")
    }
    function offerFirmwareChoices(shownRow: FirmwareRow, x: real, y: real): void {
        if (!shownRow.skipped)
            return
        rowMenu.held = null
        const row = shownRow.row
        rowMenu.popup(shownRow, x, y, [[[Tokens.glyphUpdated, `Install ${row.to} Anyway`], () => firmwareRun.start(row, true)]], "")
    }
    function toggleNotes(id: string): void {
        openNotes = openNotes.includes(id) ? openNotes.filter(open => open !== id) : [...openNotes, id]
    }
    function askRemove(shownRow: AppRow): void {
        const id = shownRow.row.id
        rowMenu.confirm(shownRow, "Remove", `Remove ${shownRow.row.name} from this computer?`, () => installedPage.removeAsked(id))
    }

    Keys.onPressed: event => {
        const step = ListKeys.step(event)
        if (step === 0)
            return
        event.accepted = true
        installedPage.moveCursor(installedPage.cursor < 0 ? 0 : installedPage.cursor + step)
    }

    Topic { id: installedTopic; name: "store.installed" }
    Topic { id: rowsTopic; name: "store.installed.rows" }
    Topic { id: systemTopic; name: "store.installed.system" }
    Topic { id: jobTopic; name: "store.job" }
    Topic { id: firmwareTopic; name: "store.installed.firmware" }
    FirmwareRun { id: firmwareRun }

    onFirmwareResultChanged: if (firmwareResult !== null) firmwareResultShown(firmwareResult.at)
    Component.onCompleted: if (firmwareResult !== null) firmwareResultShown(firmwareResult.at)

    ScrollList {
        id: rowList
        anchors.fill: parent
        indent: installedPage.columnX
        model: rowsTopic.rows
        header: Column {
            width: installedPage.columnWidth
            topPadding: Tokens.storePageTop
            bottomPadding: Tokens.storeTitleBelow
            spacing: Tokens.controlGap

            Item {
                width: parent.width
                implicitHeight: Math.max(words.implicitHeight, updateAll.implicitHeight)

                Column {
                    id: words
                    width: updateAll.visible ? Math.max(0, updateAll.x - Tokens.storeGap) : parent.width

                    Txt { role: "display"; text: "Installed" }
                    Txt {
                        width: parent.width
                        visible: text !== ""
                        role: "sub"
                        wrapMode: Text.Wrap
                        text: installedPage.summaryLine
                    }
                }
                Button {
                    id: updateAll
                    x: parent.width - width
                    anchors.verticalCenter: parent.verticalCenter
                    visible: installedPage.updatesCount > 0 && !installedPage.updatingAll
                    kind: "primary"
                    text: "Update all"
                    onClicked: installedPage.updateAllAsked()
                }
            }
            Loader {
                id: updateProgress
                width: parent.width
                active: installedPage.updatingAll
                visible: active
                sourceComponent: ProgressLine {
                    width: updateProgress.width
                    progress: installedPage.job.fraction ?? 0
                }
            }
            Txt {
                width: parent.width
                visible: installedPage.updateAllFailed
                role: "danger"
                wrapMode: Text.Wrap
                text: installedPage.job.error?.msg ?? ""
            }
            FirmwareNews {
                width: parent.width
                result: installedPage.firmwareResult
                job: installedPage.job
                rows: firmwareTopic.list
                run: firmwareRun
                menu: rowMenu
                onResultAnswered: installedPage.firmwareResultAnswered()
            }
            Header {
                visible: installedPage.firmwareAlone
                first: true
                inset: 0
                below: Tokens.storeHeadingBelow
                role: "headline"
                text: "Updates"
            }
            Loader {
                width: parent.width
                active: installedPage.firmwareAlone
                visible: active
                sourceComponent: firmwareUpdates
            }
            EmptyState {
                visible: rowsTopic.ready && rowsTopic.rows.count === 0
                glyph: Tokens.glyphApps
                text: "No apps are installed yet"
            }
        }
        footer: Item { height: Tokens.storePageBottom }
        delegate: InstalledLine {
            id: shownLine
            width: installedPage.columnWidth
            waiting: shownLine.index < installedPage.appUpdates
            heading: installedPage.headingAt(shownLine.index)
            fold: shownLine.index === installedPage.updatesSection && installedPage.systemShown ? systemFold : null
            firmware: shownLine.index === installedPage.updatesSection && installedPage.firmwareShown ? firmwareUpdates : null
            headingAfterFold: installedPage.headingAfterFoldAt(shownLine.index)
            onReached: installedPage.cursor = shownLine.index
            onAimed: (source, parts, corner, id) => installedPage.aimed(source, parts, corner, id)
            onPicked: (source, parts, corner, id) => installedPage.picked(source, parts, corner, id)
            onInstallAsked: id => installedPage.installAsked(id)
            onMenuAsked: (x, y) => installedPage.offerChoices(shownLine.appRow, x, y)
        }
    }

    Component {
        id: systemFold
        PackageFold {
            id: shownFold
            topPadding: Tokens.pad
            bottomPadding: Tokens.pad
            text: installedPage.systemFoldText()
            open: installedPage.systemOpen
            model: systemTopic.rows
            onToggled: installedPage.systemOpen = !installedPage.systemOpen
            delegate: PlanPackage {
                required property var row
                width: shownFold.lineWidth
                piece: row
            }
        }
    }

    Component {
        id: firmwareUpdates
        FirmwareUpdates {
            rows: firmwareTopic.rows
            run: firmwareRun
            openNotes: installedPage.openNotes
            makerNote: installedPage.makerNote
            onNotesToggled: id => installedPage.toggleNotes(id)
            onMenuAsked: (shownRow, x, y) => installedPage.offerFirmwareChoices(shownRow, x, y)
        }
    }

    Menu { id: rowMenu }
}

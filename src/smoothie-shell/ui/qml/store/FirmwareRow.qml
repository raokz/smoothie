pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: firmwareRow

    required property var row
    required property FirmwareRun run
    required property bool notesOpen
    signal menuAsked(real x, real y)
    signal notesToggled()

    readonly property var job: jobTopic.data
    readonly property bool joined: job.kind === "firmware" && (job.apps ?? []).includes(row.id)
    readonly property bool working: joined && !["done", "failed", "canceled"].includes(job.stage ?? "")
    readonly property bool skipped: row.skipped === true
    readonly property bool asked: run.askedDevice === row.id
    readonly property bool skippedShown: skipped && !working && !asked
    readonly property string unavailable: row.unavailable ?? ""
    readonly property string failure: joined && job.stage === "failed" && job.error?.code !== "canceled" ? job.error?.msg ?? "" : ""
    readonly property string refusal: run.refusedDevice === row.id ? run.refusal : ""
    readonly property string problem: failure !== "" ? failure : refusal
    readonly property string restartTag: ({ to_finish: "Restart to finish", shutdown: "Shut down to finish" })[row.restart ?? ""] ?? ""
    readonly property list<string> notes: row.notes ?? []
    readonly property bool problemShown: problem !== "" && !working
    readonly property bool unavailableShown: unavailable !== "" && !working
    readonly property real wordsIndent: lockup.iconSize + Tokens.storeLockupGap

    function versionLine(): string {
        if (working)
            return Format.storeStage(job)
        if (skipped)
            return `${row.to} didn't install the last two times · ${row.from} installed`
        const versions = `${row.from} → ${row.to}`
        const size = row.size ?? 0
        return size > 0 ? `${versions} · ${Format.bytes(size)}` : versions
    }
    function progressNow(): real {
        return working && typeof job.fraction === "number" ? job.fraction : -1
    }

    implicitHeight: Math.max(words.y + words.implicitHeight, trail.y + trail.implicitHeight) + Tokens.storeRowPad
    activeFocusOnTab: true
    Keys.onPressed: event => {
        if (ListKeys.asksMenu(event)) {
            event.accepted = true
            firmwareRow.menuAsked(Tokens.pad, firmwareRow.height)
        }
    }
    Accessible.role: Accessible.ListItem
    Accessible.name: `${row.name ?? ""}, ${versionLine()}`

    Topic { id: jobTopic; name: "store.job" }

    Column {
        id: words
        x: Tokens.storeRowPad
        y: Tokens.storeRowPad
        width: Math.max(0, trail.x - Tokens.storeLockupGap - x)
        spacing: Tokens.controlGap

        AppLockup {
            id: lockup
            width: parent.width
            height: implicitHeight
            glyph: Tokens.glyphChip
            name: firmwareRow.row.name ?? ""
            summary: firmwareRow.versionLine()
            summaryTrail: StatusPill {
                visible: firmwareRow.restartTag !== ""
                text: firmwareRow.restartTag
            }
        }
        Column {
            x: firmwareRow.wordsIndent
            width: parent.width - x
            visible: firmwareRow.problemShown || firmwareRow.unavailableShown || firmwareRow.notes.length > 0
            spacing: Tokens.controlGap

            Txt {
                width: parent.width
                visible: firmwareRow.problemShown
                role: "danger"
                wrapMode: Text.Wrap
                text: firmwareRow.problem
            }
            FailureDetails {
                visible: firmwareRow.failure !== "" && (firmwareRow.job.error?.lines ?? []).length > 0
                failure: firmwareRow.job.error
            }
            Txt {
                width: parent.width
                visible: firmwareRow.unavailableShown
                role: "sub"
                wrapMode: Text.Wrap
                text: firmwareRow.unavailable
            }
            DisclosureLine {
                width: parent.width
                visible: firmwareRow.notes.length > 0
                text: "What's new"
                open: firmwareRow.notesOpen
                onToggled: firmwareRow.notesToggled()
            }
            Reveal {
                vertical: true
                keepRoom: false
                open: firmwareRow.notesOpen && firmwareRow.notes.length > 0

                Txt {
                    width: words.width - firmwareRow.wordsIndent
                    role: "body"
                    wrapMode: Text.Wrap
                    text: firmwareRow.notes.join("\n\n")
                }
            }
        }
    }

    Column {
        id: trail
        x: firmwareRow.width - width - Tokens.storeRowPad
        y: Tokens.storeRowPad + Math.max(0, Math.round((lockup.height - (firmwareRow.skippedShown ? skippedPill.height : button.height)) / 2))
        spacing: Tokens.controlGap

        ProgressButton {
            id: button
            anchors.right: parent.right
            visible: !firmwareRow.skippedShown
            label: "Update"
            busy: firmwareRow.working || firmwareRow.asked
            progress: firmwareRow.progressNow()
            cancellable: firmwareRow.working && firmwareRow.job.cancellable === true
            blocked: firmwareRow.unavailable
            onClicked: firmwareRow.run.start(firmwareRow.row, false)
            onCancelled: Core.call("store.cancel", { job: firmwareRow.job.id }, Core.logged("store: cancel a firmware update"))
        }
        StatusPill {
            id: skippedPill
            anchors.right: parent.right
            visible: firmwareRow.skippedShown
            text: "Skipped"
        }
        Txt {
            anchors.right: parent.right
            visible: !firmwareRow.skippedShown
            role: "caption"
            text: "Can't be undone from Update History"
        }
    }

    SecondaryTap {
        onAsked: (x, y) => firmwareRow.menuAsked(x, y)
    }
}

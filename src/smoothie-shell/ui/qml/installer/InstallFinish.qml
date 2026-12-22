pragma ComponentBehavior: Bound
import QtQuick

InstallStep {
    id: page

    readonly property var failure: flow.failure ?? ({})
    readonly property string shows: flow.failed ? "fail" : flow.done ? "ready" : "wait"
    readonly property var offered: failure.actions ?? []
    readonly property string primary: offered.includes("retry") ? "retry" : offered.includes("cancel") ? "cancel" : "power_off"
    readonly property bool copyStopped: failure.step === "write_image"
    readonly property var changes: (failure.disk_effect?.changes ?? [])
        .filter(change => InstallerCodeWords.change(change) !== "")
    readonly property var detail: failure.detail ?? ({})
    readonly property var errorLines: (detail.stderr_tail ?? []).slice(-Tokens.installerErrorLinesShown)
    readonly property var report: flow.logReport
    property bool reading: false
    readonly property bool failing: shows === "fail" && !reading

    title: reading ? InstallerWords.finish.logTitle
         : shows === "fail" ? (copyStopped ? InstallerWords.finish.failCopy : InstallerWords.finish.failOther)
         : shows === "ready" ? InstallerWords.finish.ready : ""
    line: reading ? InstallerWords.finish.logLine
        : shows === "fail" ? InstallerCodeWords.failureLine(failure)
        : shows === "ready" ? InstallerWords.finish.readyLine(flow.plan?.encrypt === true) : ""
    backShown: false
    nextShown: shows !== "wait"
    nextText: reading ? InstallerWords.finish.done
            : shows === "ready" ? InstallerWords.finish.restart : InstallerWords.finish.actions[primary]
    nextTone: failing && primary === "cancel" ? "danger" : ""
    actions: reading ? (offered.includes("save_log") ? [{ id: "save_log", text: InstallerWords.finish.saveToStick }] : [])
        : shows !== "fail" ? []
        : ["cancel", "show_log"].filter(action => (action === "show_log" || page.offered.includes(action)) && action !== page.primary)
            .map(action => ({ id: action, text: InstallerWords.finish.actions[action] }))
    onActed: (action, button) => {
        if (action === "save_log")
            flow.saveLogFrom(button)
        else if (action === "show_log")
            showLog()
        else
            flow.request(step, action, {}, "")
    }
    onShowsChanged: reading = false

    function showLog(): void {
        reading = true
        flow.readLog()
    }

    onProceeded: {
        if (reading)
            reading = false
        else if (shows === "ready")
            flow.sendFinal("restart")
        else if (primary === "power_off")
            flow.sendFinal("power_off")
        else
            flow.request(step, primary, {}, "")
    }

    Fade {
        parent: page
        anchors.fill: parent
        current: page.shows === "wait"

        Pending {
            id: slow
            active: page.shows === "wait"
        }
        Row {
            anchors.centerIn: parent
            visible: slow.shown
            spacing: Tokens.gap
            Accessible.role: Accessible.StaticText
            Accessible.name: InstallerWords.finish.waiting
            Spinner {
                anchors.verticalCenter: parent.verticalCenter
                spinning: parent.visible
            }
            Txt {
                role: "sub"
                text: InstallerWords.finish.waiting
            }
        }
    }

    Column {
        id: card
        width: page.bodyWidth
        visible: page.shows !== "wait"
        spacing: Tokens.gap

        Txt {
            width: parent.width
            visible: page.shows === "ready" && page.flow.secureBoot
            role: "strong"
            wrapMode: Text.Wrap
            text: InstallerWords.finish.secureBoot
        }
        Group {
            width: parent.width
            visible: page.shows === "ready"
            SettingsRow {
                visible: page.flow.doneAt > 0 && page.flow.lockedAt > 0
                title: InstallerWords.finish.took
                value: page.flow.doneAt > 0 && page.flow.lockedAt > 0 ? Format.duration((page.flow.doneAt - page.flow.lockedAt) / 1000) : ""
                valueNum: true
            }
            SettingsRow {
                title: InstallerWords.finish.checked
                value: InstallerWords.finish.checks(page.flow.plan?.encrypt === true)
            }
        }
        Txt {
            width: parent.width
            visible: page.shows === "ready"
            role: "caption"
            wrapMode: Text.Wrap
            text: InstallerWords.finish.private_
        }
        Group {
            width: parent.width
            visible: page.failing
            SettingsRow {
                title: InstallerWords.finish.answersKept
                value: InstallerWords.finish.kept
            }
            Repeater {
                model: page.changes.slice(0, Tokens.installerLostShown)
                SettingsRow {
                    required property var modelData
                    lead: Tokens.glyphDrive
                    title: InstallerCodeWords.change(modelData)
                }
            }
        }
        Group {
            width: parent.width
            visible: page.failing && (page.detail.tool ?? "") !== ""
            SettingsRow {
                title: InstallerWords.finish.stopped
                sub: page.detail.tool ?? ""
                value: page.detail.exit_code !== undefined && page.detail.exit_code !== null ? InstallerWords.finish.exited(page.detail.exit_code) : ""
                valueNum: true
            }
        }
        Txt {
            width: parent.width
            visible: page.failing && page.errorLines.length > 0
            role: "caption"
            mono: true
            wrapMode: Text.WrapAnywhere
            maximumLineCount: 2 * Tokens.installerErrorLinesShown
            elide: Text.ElideRight
            text: page.errorLines.join("\n")
        }
        Txt {
            width: parent.width
            visible: page.failing
            role: "caption"
            wrapMode: Text.Wrap
            text: InstallerWords.finish.hint(page.failure.code ?? "")
        }
        InstallLogView {
            width: parent.width
            visible: page.reading
            report: page.report
            maxHeight: page.bodyHeight
        }
        Txt {
            width: parent.width
            visible: page.problem !== ""
            role: "danger"
            wrapMode: Text.Wrap
            text: page.problem
        }
    }
}

pragma ComponentBehavior: Bound
import QtQuick

InstallStep {
    id: page

    readonly property var task: flow.repairs.repair?.task ?? null
    readonly property string job: task?.job ?? ""
    readonly property string shows: task ? flow.repairs.taskState : "running"
    readonly property var soFar: task?.status?.progress ?? null
    readonly property bool restarting: flow.repairs.restarting
    property bool reading: false

    title: reading ? InstallerWords.finish.logTitle
         : shows === "running" ? InstallerCodeWords.jobs.running[job] ?? InstallerWords.repair.working
         : shows === "done" ? InstallerCodeWords.jobs.done[job] ?? ""
         : shows === "failed" ? InstallerCodeWords.jobs.failed[job] ?? ""
         : ""
    line: reading ? InstallerWords.finish.logLine
        : shows === "done" ? (restarting ? InstallerWords.repair.restarting : InstallerCodeWords.jobs.doneLines[job] ?? "")
        : shows === "failed" ? InstallerCodeWords.failureLine(task.status.failure)
        : ""
    nextShown: reading || (shows === "done" && !restarting)
    nextText: reading ? InstallerWords.finish.done : InstallerWords.repair.restart
    actions: reading ? [{ id: "save_log", text: InstallerWords.finish.saveToStick }]
        : shows === "failed" ? [{ id: "show_log", text: InstallerWords.finish.actions.show_log }]
        : []
    onActed: (action, button) => {
        if (action === "save_log")
            flow.saveLogFrom(button)
        else
            showLog()
    }
    onProceeded: {
        if (reading)
            reading = false
        else
            flow.repairs.askRestart()
    }
    onShowsChanged: reading = false

    function showLog(): void {
        reading = true
        flow.readLog()
    }

    Column {
        width: page.bodyWidth
        visible: page.shows === "running"
        spacing: Tokens.gap

        Row {
            spacing: Tokens.gap
            Spinner {
                anchors.verticalCenter: parent.verticalCenter
                spinning: page.shows === "running"
            }
            Txt {
                role: "sub"
                text: InstallerWords.repair.taskWait
            }
        }
        ProgressLine {
            width: parent.width
            visible: page.soFar !== null
            progress: page.soFar ? page.soFar.done / Math.max(1, page.soFar.total) : 0
        }
    }

    InstallLogView {
        width: page.bodyWidth
        visible: page.reading
        report: page.flow.logReport
        maxHeight: page.bodyHeight
    }
}

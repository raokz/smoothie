pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: news

    property var result: null
    required property var job
    required property var rows
    required property FirmwareRun run
    required property Menu menu
    property string restartProblem
    signal resultAnswered()

    readonly property var retryRow: result !== null && result.ok !== true
                                    ? rows.find(row => row.id === result.device && row.action === "install") ?? null : null
    readonly property string restartWhen: job.kind === "firmware" && job.stage === "done" ? job.outcome?.restart_when ?? "" : ""

    function resultWords(): string {
        if (result === null)
            return ""
        return result.ok === true ? `The ${result.name} update worked.` : `The ${result.name} update didn't install.`
    }
    function restartWords(): string {
        return restartWhen === "shutdown" ? `Shut down to finish the ${job.title} update.` : `Restart to finish the ${job.title} update.`
    }

    visible: result !== null || restartWhen !== ""
    spacing: Tokens.controlGap

    ActionLine {
        width: news.width
        visible: news.result !== null
        glyph: news.result?.ok === true ? Tokens.glyphCheck : Tokens.glyphError
        text: news.resultWords()
        action: news.retryRow !== null ? "Try again" : ""
        onActed: news.run.start(news.retryRow, false)
    }
    ActionLine {
        id: restartLine
        width: news.width
        visible: news.restartWhen !== ""
        glyph: Tokens.glyphRestart
        text: news.restartWords()
        action: news.restartWhen === "to_finish" ? "Restart Now" : ""
        onActed: {
            news.restartProblem = ""
            restart.ask(restartLine.control)
        }
    }
    Txt {
        width: news.width
        visible: text !== "" && news.restartWhen !== ""
        role: "danger"
        wrapMode: Text.Wrap
        text: news.restartProblem
    }

    Connections {
        target: news.run
        function onAskedDeviceChanged(): void {
            if (news.result !== null && news.run.askedDevice === news.result.device)
                news.resultAnswered()
        }
    }
    RestartAsk {
        id: restart
        menu: news.menu
        onFailed: problem => news.restartProblem = problem
    }
}

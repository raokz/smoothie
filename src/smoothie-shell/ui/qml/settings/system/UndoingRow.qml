pragma ComponentBehavior: Bound
import QtQuick

SettingsRow {
    id: row

    required property UpdateHistoryState history
    required property Menu menu
    required property var run
    signal restartFailed(string problem)

    function keep(): void {
        keeping.run(null, done => row.run("history.cancel", {}, done))
    }

    InFlight { id: keeping }
    RestartAsk {
        id: restart
        menu: row.menu
        onFailed: problem => row.restartFailed(problem)
    }

    visible: history.armed
    titleLines: 2
    title: history.armedWords
    busy: keeping.running
    trail: Component {
        Row {
            spacing: Tokens.controlGap
            Button {
                anchors.verticalCenter: parent.verticalCenter
                filled: true
                enabled: !keeping.running
                text: row.history.keepAction
                onClicked: row.keep()
            }
            Button {
                id: restartButton
                anchors.verticalCenter: parent.verticalCenter
                kind: "primary"
                enabled: !keeping.running
                text: "Restart Now"
                onClicked: restart.ask(restartButton)
            }
        }
    }
}

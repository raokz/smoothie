pragma ComponentBehavior: Bound
import QtQuick

ProgressButton {
    id: driverButton

    required property DriverChanges changes
    required property string device
    required property var choice
    property string installNote
    readonly property string choiceId: choice.id ?? ""
    readonly property bool working: changes.works(device, choiceId)
    readonly property var job: changes.jobOf(device, choiceId)
    readonly property var actionWords: ({ use: "Use", install: "Install", remove: "Remove" })

    label: actionWords[choice.action] ?? ""
    primary: choice.recommended === true && (choice.action === "install" || choice.action === "use")
    busy: working
    progress: working && job.fraction !== null && job.fraction !== undefined ? job.fraction : -1
    cancellable: working && job.cancellable === true
    blocked: changes.blockedWords(working, choice)
    onClicked: changes.change(device, choice, installNote)
    onCancelled: changes.cancel()
}

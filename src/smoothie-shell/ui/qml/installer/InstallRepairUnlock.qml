pragma ComponentBehavior: Bound
import QtQuick

InstallStep {
    id: page

    readonly property var smoothie: flow.repairs.smoothie
    readonly property bool typed: secret.text !== ""

    title: InstallerWords.repair.unlockTitle(smoothie?.model ?? "")
    line: InstallerWords.repair.unlockLine
    nextText: InstallerWords.repair.unlock
    nextEnabled: typed && smoothie !== null && Engine.connected
    nextWhy: InstallerWords.repair.typeFirst
    first: secret
    onProceeded: {
        const typedSecret = secret.text
        secret.text = ""
        flow.repairs.send({ kind: "unlock", disk: smoothie.disk, secret: typedSecret }, "repairActions")
    }

    Pending {
        id: slow
        active: page.busy
    }

    Column {
        width: page.bodyWidth
        spacing: Tokens.gap

        InstallField {
            id: secret
            width: parent.width
            label: InstallerWords.repair.secret
            password: true
            bad: page.problem !== ""
            note: page.problem
            onEdited: page.flow.setProblem(page.step, "")
        }
        Row {
            visible: slow.shown
            spacing: Tokens.gap
            Spinner {
                anchors.verticalCenter: parent.verticalCenter
                spinning: parent.visible
            }
            Txt {
                role: "sub"
                text: InstallerWords.repair.unlocking
            }
        }
    }
}

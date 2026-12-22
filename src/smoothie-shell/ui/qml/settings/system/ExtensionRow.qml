pragma ComponentBehavior: Bound
import QtQuick

SettingsRow {
    id: extensionRow

    required property var extension
    required property SettingsPage host
    required property ExtensionRemoval removal
    required property RowAccordion accordion
    required property ExtensionUses uses
    required property bool seen
    readonly property string extensionId: extension.id ?? ""
    readonly property string pkg: extension.package ?? ""
    readonly property string name: extension.name ?? extensionId
    readonly property string summary: extension.summary ?? ""
    readonly property var lines: uses.linesOf(extension.uses ?? ({}))
    readonly property bool removable: appTopic.data.removable === true
    readonly property bool removing: removal.works(name)
    readonly property string stage: removal.stageOf(name)

    function setOn(on: bool, done: var): void {
        host.runFor(`ext.${extensionId}`, "ext.switch", { id: extensionId, on: on }, done)
    }

    size: "tall"
    lead: Tokens.glyphExtensions
    iconNames: pkg !== "" ? [pkg] : null
    title: name
    sub: stage !== "" ? stage : expanded ? "" : summary
    clickable: summary !== "" || lines.length > 0
    expanded: accordion.opened === extensionId
    onClicked: accordion.toggle(extensionRow, extensionId)
    detail: clickable ? aboutIt : null
    trail: Component {
        Row {
            spacing: Tokens.controlGap
            ProgressButton {
                id: removeButton
                anchors.verticalCenter: parent.verticalCenter
                visible: extensionRow.removable || extensionRow.removing
                label: "Remove…"
                busy: extensionRow.removing
                blocked: extensionRow.removal.blockedWords(extensionRow.name)
                progress: extensionRow.removal.progressOf(extensionRow.name)
                cancellable: extensionRow.stage !== "" && extensionRow.removal.job.cancellable === true
                onClicked: extensionRow.removal.ask(removeButton, extensionRow.pkg, extensionRow.name)
                onCancelled: extensionRow.removal.cancel()
            }
            Switch {
                anchors.verticalCenter: parent.verticalCenter
                checked: extensionRow.extension.on === true
                act: (on, done) => extensionRow.setOn(on, done)
            }
        }
    }

    Topic {
        id: appTopic
        name: extensionRow.seen && extensionRow.pkg !== "" ? `store.app/pkg:${extensionRow.pkg}` : ""
    }
    Component {
        id: aboutIt
        Column {
            SettingsRow {
                nested: true
                visible: extensionRow.summary !== ""
                title: extensionRow.summary
                titleLines: 4
            }
            SettingsRow {
                nested: true
                visible: extensionRow.lines.length > 0
                title: "It can"
                titleColor: Theme.alpha(Theme.fg, Tokens.secondaryAlpha)
            }
            Repeater {
                model: extensionRow.lines
                SettingsRow {
                    required property var modelData
                    nested: true
                    title: modelData.title
                    sub: modelData.sub
                }
            }
        }
    }
}

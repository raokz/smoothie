pragma ComponentBehavior: Bound
import QtQuick

SettingsRow {
    id: deviceRow

    required property var device
    required property RowAccordion accordion
    required property DriverChanges changes
    property string installNote

    readonly property string deviceId: device.id ?? ""
    readonly property var choices: device.choices ?? []
    readonly property list<string> tags: deviceTags()

    function waitsToBeChosen(choice: var): bool {
        if (choice.recommended !== true || choice.in_use || choice.unavailable)
            return false
        return !choice.installed || choice.action === "use"
    }
    function choiceTags(choice: var): list<string> {
        const tags = []
        if (choice.in_use)
            tags.push("In use")
        else if (waitsToBeChosen(choice))
            tags.push("Recommended")
        if (choice.restart === "to_use")
            tags.push("Restart to use")
        else if (choice.restart === "to_finish")
            tags.push("Restart to finish")
        if (choice.part_of_smoothie)
            tags.push("Part of Smoothie")
        return tags
    }
    function deviceTags(): list<string> {
        const tags = []
        if (choices.some(choice => deviceRow.waitsToBeChosen(choice)))
            tags.push("Recommended")
        const waiting = choices.find(choice => choice.restart !== "none")
        if (waiting)
            tags.push(waiting.restart === "to_use" ? "Restart to use" : "Restart to finish")
        return tags
    }

    component Tags: Row {
        id: tagRow
        required property list<string> tags
        spacing: Tokens.controlGap
        Repeater {
            model: tagRow.tags
            Chip {
                required property string modelData
                text: modelData
            }
        }
    }

    title: device.name ?? ""
    titleLines: 2
    sub: device.driver ?? ""
    clickable: choices.length > 0
    expanded: accordion.opened === device.id
    onClicked: accordion.toggle(deviceRow, device.id)
    titleTrail: tags.length > 0 ? deviceTagsComponent : null
    below: (device.note ?? "") !== "" ? noteComponent : null
    detail: choices.length > 0 ? choicesComponent : null

    Component {
        id: deviceTagsComponent
        Tags { tags: deviceRow.tags }
    }
    Component {
        id: noteComponent
        RowNote {
            text: deviceRow.device.note ?? ""
        }
    }
    Component {
        id: choicesComponent
        Column {
            Repeater {
                model: deviceRow.choices.length
                SettingsRow {
                    id: choiceRow
                    required property int index
                    readonly property var choice: deviceRow.choices[index] ?? ({})
                    readonly property list<string> tags: deviceRow.choiceTags(choice)
                    readonly property string stage: deviceRow.changes.stageOf(deviceRow.deviceId, choice.id ?? "")
                    readonly property string link: choice.link ?? ""
                    readonly property string warn: choice.warn ?? ""
                    nested: true
                    title: choice.label ?? ""
                    titleLines: 2
                    sub: stage !== "" ? stage : choice.unavailable ? choice.unavailable : choice.why ?? ""
                    faded: !!choice.unavailable
                    fadeTrail: false
                    titleTrail: tags.length > 0 ? choiceTagsComponent : null
                    below: warn !== "" || link !== "" ? notesComponent : null
                    trail: choice.action ? actionComponent : null

                    Component {
                        id: choiceTagsComponent
                        Tags { tags: choiceRow.tags }
                    }
                    Component {
                        id: notesComponent
                        Column {
                            spacing: Tokens.gap
                            RowNote {
                                visible: choiceRow.warn !== ""
                                width: parent.width
                                tone: "attention"
                                text: choiceRow.warn
                            }
                            Button {
                                visible: choiceRow.link !== ""
                                kind: "link"
                                text: "Project page"
                                tip: choiceRow.link
                                onClicked: Launch.call("spawn.open", { uri: choiceRow.link }, Core.logged("drivers: open a driver's page"))
                            }
                        }
                    }
                    Component {
                        id: actionComponent
                        DriverButton {
                            changes: deviceRow.changes
                            device: deviceRow.deviceId
                            choice: choiceRow.choice
                            installNote: deviceRow.installNote
                        }
                    }
                }
            }
        }
    }
}

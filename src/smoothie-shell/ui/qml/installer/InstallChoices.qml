pragma ComponentBehavior: Bound
import QtQuick

InstallStep {
    id: page

    readonly property InstallerChoices choices: flow.choices
    readonly property var swaps: [[InstallerWords.choices.swapAuto, "auto"], [InstallerWords.choices.swapNone, "none"]]
        .concat(Tokens.installerSwapGib.map(gib => [InstallerWords.choices.swapSize(gib), `${gib * Tokens.gibBytes}`]))

    title: choices.manual ? InstallerWords.choices.manualTitle : InstallerWords.choices.title
    line: choices.manual ? InstallerWords.choices.manualLine : InstallerWords.choices.line
    nextEnabled: Engine.connected && (!choices.manual || (choices.here !== null && choices.roomy))
    nextWhy: choices.here === null ? InstallerWords.choices.pickPlace : InstallerWords.choices.tooSmall(Format.bytes(Tokens.installerRootLeastBytes))
    onProceeded: {
        flow.bitlockerTick = false
        choices.request(step)
    }

    ScrollBox {
        width: page.bodyWidth
        maxHeight: page.bodyHeight
        spacing: Tokens.gap

        Group {
            width: page.bodyWidth
            visible: page.choices.manual
            Repeater {
                model: page.choices.manual ? page.choices.slots : []
                SettingsRow {
                    id: slotRow
                    required property var modelData
                    readonly property bool isFree: modelData.number < 0
                    lead: Tokens.glyphDrive
                    title: modelData.name
                    sub: Format.bytes(modelData.size)
                    subNum: true
                    destructive: !isFree && pickChosen !== "keep"
                    pickMenu: page.flow.menu
                    pickOptions: isFree ? [[InstallerWords.choices.leaveFree, "keep"], [InstallerWords.choices.here, "here"]]
                        : [[InstallerWords.choices.keep, "keep"], [InstallerWords.choices.remove, "delete"], [InstallerWords.choices.replace, "here"]]
                    pickChosen: page.choices.stateOf(modelData)
                    onPickMade: state => page.choices.put(slotRow.modelData, state)
                }
            }
        }
        Group {
            width: page.bodyWidth
            SliderRow {
                visible: page.choices.sized && page.choices.roomy
                title: InstallerWords.disk.size
                value: InstallerWords.choices.sizeOf(Format.bytes(page.choices.smoothieBytes), Format.bytes(page.choices.room - page.choices.smoothieBytes),
                                                     page.choices.rootBytes > 0)
                focusable: true
                position: page.choices.smoothieBytes
                from: Tokens.installerRootLeastBytes
                to: Math.max(page.choices.room, from + step)
                step: Tokens.installerDiskStepBytes
                pageStep: Tokens.installerDiskPageBytes
                onSlid: at => page.choices.resize(at)
            }
            SettingsRow {
                title: InstallerWords.choices.home
                sub: InstallerWords.choices.homeSub[page.choices.homeKind] ?? ""
                titleLines: 2
                enabled: page.choices.homes.length > 1
                pickMenu: page.flow.menu
                pickOptions: page.choices.homes
                pickChosen: page.choices.home
                onPickMade: home => page.choices.home = home
            }
            SettingsRow {
                title: InstallerWords.choices.swap
                sub: InstallerWords.choices.swapSub[page.choices.swap] ?? InstallerWords.choices.swapSized
                pickMenu: page.flow.menu
                pickOptions: page.swaps
                pickChosen: page.choices.swap
                onPickMade: swap => page.choices.swap = swap
            }
        }
        Txt {
            width: page.bodyWidth
            visible: page.problem !== ""
            role: "danger"
            wrapMode: Text.Wrap
            text: page.problem
        }
    }
}

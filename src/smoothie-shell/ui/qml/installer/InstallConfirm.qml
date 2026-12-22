pragma ComponentBehavior: Bound
import QtQuick

InstallStep {
    id: page

    readonly property var message: Engine.plan
    readonly property var plan: message.plan ?? null
    readonly property string word: plan?.typed_word ?? ""
    readonly property bool asksTick: !!message.bitlocker_ack
    readonly property var shrink: flow.plannedShrink
    readonly property bool shrinking: shrink !== null
    readonly property bool erasing: !!plan && !plan.beside
    readonly property bool replacing: flow.replacing
    readonly property bool homeErased: flow.homeErased && ((home.volume.lost ?? []).length > 0 || !!home.volume.signature)
    readonly property bool erasesListed: word === InstallerWords.confirm.eraseWord && (homeErased || replacing)
    readonly property var home: flow.plannedHome
    readonly property var swap: plan?.choices?.swap ?? ({ kind: "auto" })
    readonly property string shrunkName: flow.shrunkName
    readonly property real smoothieBytes: flow.plannedSmoothieBytes
    readonly property var lost: flow.plannedLost
    readonly property var lostShown: lost.length <= Tokens.installerLostShown ? lost : lost.slice(0, Tokens.installerLostShown - 1)
    readonly property string typed: typedField.text
    readonly property bool near: typed !== "" && typed !== word && typed.toUpperCase() === word
    property string typedBefore: ""
    property bool pasteRefused: false
    readonly property string medium: flow.state.medium ?? ""
    readonly property string encrypted: plan?.encrypt ? InstallerWords.confirm.encrypted : InstallerWords.confirm.notEncrypted

    function barParts(): var {
        const smoothie = { name: InstallerWords.disk.smoothie, value: smoothieBytes, text: Format.bytes(smoothieBytes), look: "strong" }
        if (!shrinking)
            return [smoothie]
        return [{ name: shrunkName, value: shrink.new_size_bytes, text: Format.bytes(shrink.new_size_bytes), look: "medium" }, smoothie]
    }
    function refusePaste(event: var): void {
        if (event.matches(StandardKey.Paste) || (event.key === Qt.Key_Insert && (event.modifiers & Qt.ShiftModifier))) {
            event.accepted = true
            pasteRefused = true
        }
    }
    function edited(text: string): void {
        if (text.length > typedBefore.length + 1) {
            typedField.field.setText(typedBefore)
            pasteRefused = true
            return
        }
        typedBefore = text
        pasteRefused = false
        flow.setProblem(step, "")
    }

    title: !plan ? "" : erasing ? InstallerWords.confirm.erase(plan.model)
         : shrinking ? InstallerWords.confirm.shrink(shrunkName) : replacing ? InstallerWords.confirm.replace(plan.model)
         : homeErased ? InstallerWords.confirm.freeAndErase(home.model) : InstallerWords.confirm.free
    line: !plan ? "" : homeErased ? InstallerWords.confirm.homeSub : erasing ? InstallerWords.confirm.eraseSub
        : shrinking ? InstallerWords.confirm.shrinkSub(shrunkName) : replacing ? InstallerWords.confirm.replaceSub : InstallerWords.confirm.freeSub
    nextText: erasing ? InstallerWords.confirm.eraseNext : shrinking ? InstallerWords.confirm.shrinkNext(shrunkName)
        : replacing || homeErased ? InstallerWords.confirm.replaceNext : InstallerWords.confirm.freeNext
    nextTone: erasing || replacing || homeErased ? "danger" : ""
    nextEnabled: !!plan && typed === word && (!asksTick || flow.bitlockerTick) && medium === "passed"
    nextWhy: medium === "checking" ? InstallerWords.confirm.mediumChecking
           : medium === "failed" ? InstallerCodeWords.refused.medium_failed
           : typed !== word ? InstallerWords.confirm.typeFirst(word) : InstallerWords.confirm.tickFirst
    first: word !== "" ? typedField : null
    onProceeded: flow.request(step, "confirm", { plan_id: message.plan_id, plan_digest: plan.digest, typed: typed,
                                                 bitlocker_key_ack: asksTick && flow.bitlockerTick }, "keyboard")

    Row {
        visible: !page.plan
        spacing: Tokens.gap
        Spinner {
            anchors.verticalCenter: parent.verticalCenter
            spinning: parent.visible
        }
        Txt {
            role: "sub"
            text: InstallerWords.confirm.planning
        }
    }

    Column {
        id: body
        width: page.bodyWidth
        visible: !!page.plan
        spacing: Tokens.gap

        SplitBar {
            id: splitBar
            width: parent.width
            parts: page.barParts()
        }
        ScrollBox {
            width: parent.width
            maxHeight: page.bodyHeight - page.roomOf([splitBar, powerLine, bitlockerLine, typedField, mediumRow, mediumLine, problemLine], body.spacing)
            spacing: Tokens.gap

            Txt {
                visible: page.lost.length > 0
                role: "header"
                text: InstallerWords.confirm.lost
            }
            Group {
                width: page.bodyWidth
                visible: page.lost.length > 0
                Repeater {
                    model: page.lostShown
                    SettingsRow {
                        required property var modelData
                        lead: Tokens.glyphDrive
                        title: InstallerCodeWords.contentsName(modelData)
                        value: Format.bytes(modelData.size_bytes)
                        destructive: true
                    }
                }
                SettingsRow {
                    visible: page.lostShown.length < page.lost.length
                    title: Format.count(page.lost.length - page.lostShown.length, "more part", "more parts")
                    value: Format.bytes(page.lost.slice(page.lostShown.length).reduce((sum, part) => sum + part.size_bytes, 0))
                    destructive: true
                }
            }
            Group {
                width: page.bodyWidth
                SettingsRow {
                    visible: page.shrinking
                    lead: Tokens.glyphDrive
                    title: page.shrinking ? InstallerWords.confirm.shrinks(page.shrunkName, Format.bytes(page.shrink.old_size_bytes),
                                                                   Format.bytes(page.shrink.new_size_bytes)) : ""
                }
                SettingsRow {
                    lead: Tokens.glyphLocked
                    title: InstallerWords.confirm.gets(Format.bytes(page.smoothieBytes))
                    sub: page.flow.disks.length > 1 && !page.erasing ? InstallerWords.confirm.onDisk(page.plan?.model ?? "") : ""
                    value: page.encrypted
                }
                SettingsRow {
                    visible: page.home !== null
                    lead: Tokens.glyphDrive
                    title: !page.home ? "" : page.flow.homeErased ? InstallerWords.confirm.homeDisk(page.home.model)
                        : InstallerWords.confirm.homeKept(InstallerCodeWords.contentsName(page.home.volume.partition), page.home.model)
                    value: page.homeErased ? InstallerWords.confirm.erased : page.flow.homeErased ? "" : InstallerWords.confirm.kept
                }
                SettingsRow {
                    visible: page.swap.kind !== "auto"
                    lead: Tokens.glyphChip
                    title: InstallerWords.confirm.swap
                    value: page.swap.kind === "size" ? InstallerWords.choices.swapSize(page.swap.bytes / Tokens.gibBytes) : InstallerWords.confirm.noSwap
                }
                SettingsRow {
                    visible: page.plan?.choices?.starts_windows === true
                    lead: Tokens.glyphPower
                    title: InstallerWords.confirm.startsWindows
                    titleLines: 2
                }
            }
        }
        Txt {
            id: powerLine
            width: parent.width
            visible: page.shrinking
            role: "caption"
            wrapMode: Text.Wrap
            text: InstallerWords.confirm.power
        }
        CheckLine {
            id: bitlockerLine
            visible: page.asksTick
            text: InstallerWords.confirm.bitlocker
            chosen: page.flow.bitlockerTick
            onToggled: page.flow.bitlockerTick = !page.flow.bitlockerTick
            Accessible.description: InstallerWords.confirm.bitlockerSub
        }
        InstallField {
            id: typedField
            width: parent.width
            visible: page.word !== ""
            label: InstallerWords.confirm.typeTo(page.word, page.erasesListed ? InstallerWords.confirm.replaceVerb
                                                 : page.erasing ? InstallerWords.confirm.eraseVerb(page.plan?.model ?? "")
                                                 : page.shrinking ? InstallerWords.confirm.shrinkVerb(page.shrunkName)
                                                 : InstallerWords.confirm.freeVerb)
            mono: true
            bad: page.near || page.problem !== ""
            note: page.problem !== "" ? page.problem
                : page.pasteRefused ? InstallerWords.confirm.noPaste
                : page.near ? InstallerWords.confirm.capitals(page.word)
                : InstallerWords.confirm.backKeeps
            onKeyPressed: event => page.refusePaste(event)
            onEdited: text => page.edited(text)
        }
        Row {
            id: mediumRow
            visible: page.medium === "checking"
            spacing: Tokens.gap
            Spinner {
                anchors.verticalCenter: parent.verticalCenter
                spinning: parent.visible
            }
            Txt {
                role: "caption"
                text: InstallerWords.confirm.mediumChecking
            }
        }
        Txt {
            id: mediumLine
            width: parent.width
            visible: page.medium === "failed"
            role: "danger"
            wrapMode: Text.Wrap
            text: InstallerCodeWords.refused.medium_failed
        }
        Txt {
            id: problemLine
            width: parent.width
            visible: page.word === "" && page.problem !== ""
            role: "danger"
            wrapMode: Text.Wrap
            text: page.problem
        }
    }
}

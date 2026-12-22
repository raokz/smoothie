pragma ComponentBehavior: Bound
import QtQuick

SettingsPage {
    id: page

    readonly property var catalog: catalogTopic.data
    readonly property var fonts: fontsTopic.data
    readonly property var textSize: fonts.size ?? ({})
    readonly property var sizeSteps: textSize.steps ?? []

    function sizeStepAt(factor: real): int {
        const at = sizeSteps.findIndex(step => step.factor === factor)
        return at < 0 ? sizeSteps.findIndex(step => step.factor === 1) : at
    }

    Topic { id: catalogTopic; name: "fonts.catalog" }
    Topic { id: fontsTopic; name: "fonts" }

    component FontGroup: SettingsGroup {
        id: group

        required property string kind
        required property string paragraph
        required property string letters
        property bool asksWords: false
        readonly property string words: asksWords ? ownWords.text.trim() : ""
        readonly property var entries: page.catalog[kind] ?? []
        readonly property var yours: page.fonts.yours?.[kind] ?? []
        readonly property string appliedId: page.fonts[kind]?.id ?? ""
        readonly property bool elsewhereBusy: page.fonts.busy === kind && !fontPick.holding && !fileChoice.running

        function pick(id: string): void {
            if (fileChoice.running)
                return
            fontPick.choose(id, (font, done) => page.run("fonts.set", { kind: group.kind, id: font }, done))
        }
        function add(path: string): void {
            if (fontPick.holding)
                return
            const args = path === "" ? { kind: group.kind } : { kind: group.kind, path: path }
            fileChoice.run(path, done => page.run("fonts.choose", args, done))
        }
        function remove(id: string): void {
            removal.run(id, done => page.run("fonts.yours_remove", { kind: group.kind, id: id }, done))
        }

        HeldPick { id: fontPick; inEffect: group.appliedId; oneAtATime: true }
        InFlight { id: fileChoice }
        InFlight { id: removal }

        Item {
            visible: group.asksWords
            width: group.width
            height: visible ? ownWords.height + Tokens.settingsCardPad + Tokens.pad : 0
            Field {
                id: ownWords
                x: Tokens.settingsCardPad
                y: Tokens.settingsCardPad
                width: parent.width - 2 * Tokens.settingsCardPad
                placeholder: "Type your own words to compare the fonts"
            }
        }
        Repeater {
            model: group.entries
            FontRow {
                id: listed
                required property var modelData
                required property int index
                family: modelData.family
                source: modelData.preview ?? ""
                words: group.words
                paragraph: group.paragraph
                letters: group.letters
                note: index === 0 ? "Default" : ""
                near: listedNear.near
                chosen: fontPick.shown === modelData.id
                applying: fontPick.holds(modelData.id)
                onClicked: group.pick(modelData.id)
                NearView {
                    id: listedNear
                    box: page.scroller
                    item: listed
                    ahead: Tokens.fontSeenAhead
                }
            }
        }
        Repeater {
            model: group.yours
            FontRow {
                required property var modelData
                family: modelData.family
                source: Tokens.fileUrl(modelData.file)
                words: group.words
                paragraph: group.paragraph
                letters: group.letters
                chosen: fontPick.shown === modelData.id
                applying: fontPick.holds(modelData.id) || removal.runsFor(modelData.id)
                removable: true
                onClicked: group.pick(modelData.id)
                onRemoved: group.remove(modelData.id)
            }
        }
        Item {
            width: group.width
            height: fileZone.height + 2 * Tokens.settingsCardPad
            DropZone {
                id: fileZone
                x: Tokens.settingsCardPad
                y: Tokens.settingsCardPad
                width: parent.width - 2 * Tokens.settingsCardPad
                text: "Font file…"
                busy: fileChoice.running
                onClicked: group.add("")
                onDropped: path => group.add(path)
            }
        }
    }

    SettingsGroup {
        visible: page.sizeSteps.length > 0
        SliderRow {
            id: sizeRow
            title: "Text size"
            sub: "Browsers and some apps grow as whole windows. To make everything bigger, use Arrangement > Size."
            valueNum: false
            from: 0
            to: Math.max(1, page.sizeSteps.length - 1)
            step: 1
            marks: page.sizeSteps.map((_, index) => [index, ""])
            position: page.sizeStepAt(page.textSize.factor ?? 1)
            value: page.sizeSteps[sizeRow.snappedValue]?.name ?? ""
            preview: at => Core.send("fonts.size.preview", { factor: page.sizeSteps[at].factor })
            settle: (at, done) => page.run("fonts.size", { factor: page.sizeSteps[at].factor }, done)
        }
    }
    Header { text: "Text"; above: Tokens.groupGap; busy: textGroup.elsewhereBusy }
    FontGroup {
        id: textGroup
        kind: "text"
        asksWords: true
        paragraph: "Blend 150 g of frozen raspberries, half a mango and a handful of blueberries with 200 ml of milk. Pour it into a tall glass, and drink it cold."
        letters: "Aa Gg Jj Qq Rr   0123456789   & ? !"
    }
    Header { text: "Code"; above: Tokens.groupGap; busy: codeGroup.elsewhereBusy }
    FontGroup {
        id: codeGroup
        kind: "code"
        paragraph: "if (count >= 10) => items[0]\nlet total = sizes.sum() / 2;"
        letters: "0O 1lI {} [] != === -> =>"
    }
}

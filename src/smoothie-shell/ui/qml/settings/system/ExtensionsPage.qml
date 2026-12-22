pragma ComponentBehavior: Bound
import QtQuick

SettingsPage {
    id: page

    readonly property bool seen: OnScreen.shown
    readonly property var extensions: extTopic.data.installed ?? []

    Topic { id: extTopic; name: "ext" }
    ExtensionUses { id: uses }
    RowAccordion {
        id: accordion
        box: page.scroller
    }
    aside: [
        Menu { id: menu },
        ExtensionRemoval {
            id: removal
            menu: menu
            shown: page.seen
            names: page.extensions.map(extension => extension.name ?? extension.id ?? "")
            onStarted: page.showFailure("", "")
            onFailed: problem => page.showFailure("ext.remove", problem)
        }
    ]
    titleTrail: Button {
        text: "Get Extensions"
        filled: true
        onClicked: page.run("store.open", { page: "extensions" }, null)
    }

    listShown: extTopic.ready

    PageNote { text: "An extension that's off doesn't run. It keeps its settings." }
    PageNote { visible: removal.jobNotice !== ""; text: removal.jobNotice }
    Gap {}
    SettingsGroup {
        visible: page.extensions.length > 0
        Repeater {
            model: page.extensions.length
            ExtensionRow {
                required property int index
                extension: page.extensions[index] ?? ({ id: "", package: "", name: "", summary: "", on: false, parts: [], uses: {} })
                host: page
                removal: removal
                accordion: accordion
                uses: uses
                seen: page.seen
            }
        }
    }
    PageNote {
        visible: page.extensions.length === 0
        role: "empty"
        text: "No extensions installed"
    }
}

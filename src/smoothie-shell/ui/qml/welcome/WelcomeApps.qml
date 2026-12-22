pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: appsPage

    required property Welcome welcome
    required property bool here
    property var found: ({})
    readonly property bool backendReady: storeTopic.data.backend === "ready"
    readonly property bool catalogReady: storeTopic.data.catalog?.ready === true
    readonly property bool offline: storeTopic.data.online === false
    readonly property bool catalogWanted: here && backendReady && !catalogReady && !offline
    property bool catalogAsked: false
    readonly property var groups: [
        { title: "Need an office suite?", sub: "For Word, Excel and PowerPoint files. ArtCraft's three are new and still in alpha.", whole: true,
          apps: [{ id: "ai.storyteller.wordcraft", name: "WordCraft", summary: "Like Word" }, { id: "ai.storyteller.gridcraft", name: "GridCraft", summary: "Like Excel" },
              { id: "ai.storyteller.deckcraft", name: "DeckCraft", summary: "Like PowerPoint" }, { id: "org.libreoffice.LibreOffice", name: "LibreOffice", summary: "All three, tried and tested" }] },
        { title: "Need a code editor?", sub: "For code and plain text.",
          apps: [{ id: "com.visualstudio.code", name: "Visual Studio Code" }, { id: "dev.zed.Zed", name: "Zed" }] },
        { title: "Play games?", sub: "Most Windows games run too.",
          apps: [{ id: "com.valvesoftware.Steam", name: "Steam" }, { id: "com.heroicgameslauncher.hgl", name: "Heroic" }] }
    ]
    readonly property var apps: groups.reduce((all, group) => all.concat(group.apps), [])
    readonly property var ids: apps.map(app => app.id)
    readonly property string installingName: {
        const job = flow.job
        if (!flow.followed || flow.jobEnded)
            return ""
        const app = appsPage.apps.find(app => (job.apps ?? []).includes(app.id) && appsPage.found[app.id] !== undefined)
        return app ? appsPage.found[app.id].name : ""
    }

    function keep(id: string, row: var): void {
        const all = Object.assign({}, found)
        all[id] = row
        found = all
    }
    function rowsOf(group: var): var {
        return group.apps.map(app => found[app.id] ? Object.assign({}, found[app.id], { summary: app.summary ?? "" }) : app).filter(row => row.gone !== true)
    }

    function fetchCatalog(): void {
        if (!catalogWanted || catalogAsked)
            return
        catalogAsked = true
        Core.call("store.catalog", {}, Core.logged("welcome: fetch the Store's catalog"))
    }

    onCatalogWantedChanged: fetchCatalog()

    Topic { id: storeTopic; name: appsPage.here ? "store" : "" }
    Instantiator {
        model: appsPage.here ? appsPage.ids : []
        delegate: Topic {
            required property string modelData
            name: "store.app/" + modelData
            onChanged: if (data.ready === true) appsPage.keep(modelData, data)
        }
    }

    PlanFlow {
        id: flow
        follows: appsPage.here || flow.asked > 0
        seeing: appsPage.here
    }

    Column {
        x: Tokens.welcomeInset
        y: Tokens.welcomeTitleAbove
        width: appsPage.width - 2 * Tokens.welcomeInset
        spacing: Tokens.welcomeActionsAbove

        Column {
            width: parent.width
            spacing: Tokens.welcomeLineAbove
            Txt {
                role: "display"
                text: "Your apps"
            }
            Txt {
                width: Tokens.welcomeLineWidth
                role: "body"
                wrapMode: Text.Wrap
                text: "One click each, and they update with everything else. The rest is in the Store."
            }
        }

        Flow {
            id: cards
            width: parent.width
            spacing: Tokens.welcomeCardGap
            readonly property real half: Math.floor((width - spacing) / 2)

            Repeater {
                model: appsPage.groups
                ListCard {
                    required property var modelData
                    readonly property bool whole: modelData.whole === true
                    width: whole ? cards.width : cards.half
                    columns: whole ? 2 : 1
                    title: modelData.title
                    sub: modelData.sub
                    iconSize: Tokens.welcomeAppIcon
                    inlineFrom: Tokens.welcomeAppInlineFrom
                    rows: appsPage.here ? appsPage.rowsOf(modelData) : []
                    onInstallAsked: id => flow.ask("install", id)
                }
            }
        }

        Txt {
            visible: appsPage.offline && !appsPage.catalogReady
            width: parent.width
            role: "sub"
            wrapMode: Text.Wrap
            text: "Connect to the internet to see these apps."
        }
    }
}

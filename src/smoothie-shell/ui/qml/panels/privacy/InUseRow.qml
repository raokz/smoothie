pragma ComponentBehavior: Bound
import QtQuick

SettingsRow {
    id: row

    required property var app
    required property string doing
    required property string glyph
    property string refusal: ""
    property bool stopping: false
    readonly property var tabs: app.tabs ?? []

    signal tabShown()

    function stop(): void {
        refusal = ""
        stopping = true
        Core.call("capture.stop", { key: app.key }, (ok, reply) => {
            row.stopping = false
            if (!ok)
                row.refusal = Format.failure(reply)
        })
    }

    function showTab(): void {
        refusal = ""
        Core.call("launcher.focus_tab", { zen: app.browser, tab: tabs[0] }, (ok, reply) => {
            if (ok)
                row.tabShown()
            else
                row.refusal = Format.failure(reply)
        })
    }

    title: Format.inUseName(app)
    clickable: app.live && tabs.length > 0
    onClicked: showTab()
    icon: app.site_icon ?? ""
    iconNames: app.icon ? [app.icon] : null
    lead: app.icon ? "" : glyph
    sub: refusal !== "" ? refusal : doing
    subTone: refusal !== "" ? "danger" : ""
    trail: app.stoppable ? stopButton : null

    Component {
        id: stopButton
        Button {
            objectName: "privacy.stop." + row.app.key
            text: "Stop"
            enabled: !row.stopping
            Accessible.name: `Stop ${Format.inUseName(row.app)}`
            onClicked: row.stop()
        }
    }
}

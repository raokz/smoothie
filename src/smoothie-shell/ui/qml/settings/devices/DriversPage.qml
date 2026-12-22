pragma ComponentBehavior: Bound
import QtQuick

SettingsPage {
    id: page

    readonly property bool seen: OnScreen.shown
    readonly property var drivers: driverChanges.drivers
    readonly property var groups: driverChanges.groups
    readonly property var trial: drivers.trial ?? null
    readonly property var off: drivers.off ?? null
    readonly property var groupNames: ({ graphics: "Graphics", network: "Wi-Fi & Bluetooth", sound: "Sound", fingerprint: "Fingerprint", camera: "Camera", processor: "Processor" })
    readonly property string darkScreenNote: "After the restart you'll be asked to keep it. If the screen stays dark, restart once more and Smoothie goes back to the built-in driver."
    readonly property bool busy: driverChanges.busy
    property bool keeping: false
    readonly property int firmwareWaiting: firmwareTopic.data.count ?? 0

    function goBack(): void {
        driverChanges.change(trial.device, { id: "builtin", action: "remove" }, "")
    }
    function keep(): void {
        keeping = true
        run("drivers.keep", {}, () => page.keeping = false)
    }
    function offWords(): string {
        switch (off?.why) {
        case "unkept": return "Smoothie went back to the built-in driver because NVIDIA's driver wasn't kept after a restart."
        case "session_failed": return "Smoothie went back to the built-in driver because the desktop couldn't start with NVIDIA's driver."
        case "no_module": return `Smoothie went back to the built-in driver because NVIDIA's driver isn't built for ${off.kernel ?? "the new kernel"}.`
        case "by_hand": return "It was turned off from a terminal. smoothie-drivers on turns it back on."
        }
        return ""
    }

    aside: DriverChanges {
        id: driverChanges
        shown: page.seen
        onAsked: page.showFailure("", "")
        onFailed: problem => page.showFailure("drivers.job", problem)
    }

    listShown: driverChanges.ready

    Topic { id: firmwareTopic; name: page.seen ? "store.firmware_waiting" : "" }

    Gap {}
    PageNote { text: page.drivers.summary ?? "" }
    Button {
        x: Tokens.pad
        visible: page.firmwareWaiting > 0
        kind: "link"
        text: page.firmwareWaiting === 1 ? "A firmware update is ready in the Store" : "Firmware updates are ready in the Store"
        onClicked: page.run("store.open", { page: "installed" }, null)
    }
    PageNote { visible: driverChanges.jobNotice !== ""; text: driverChanges.jobNotice }

    Header { text: "Trying a driver"; above: Tokens.groupGap; visible: page.trial !== null }
    SettingsGroup {
        visible: page.trial !== null
        SettingsRow {
            readonly property bool started: page.trial?.bound === true
            title: started ? "Trying NVIDIA's driver. Keep it?" : "NVIDIA's driver didn't start."
            sub: started ? "Go back returns to the built-in driver." : "Go back returns to the built-in driver. Nothing else changes."
            titleLines: 2
            trail: Component {
                Row {
                    spacing: Tokens.controlGap
                    Button {
                        anchors.verticalCenter: parent.verticalCenter
                        text: "Go back"
                        filled: true
                        enabled: !page.busy && !page.keeping
                        onClicked: page.goBack()
                    }
                    Button {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: page.trial?.bound === true
                        kind: "primary"
                        text: "Keep"
                        enabled: !page.busy && !page.keeping
                        onClicked: page.keep()
                    }
                }
            }
        }
    }

    Header { text: "NVIDIA's driver is off"; above: Tokens.groupGap; visible: page.off !== null }
    PageNote { visible: page.off !== null; text: page.offWords() }

    Repeater {
        model: page.groups.length
        Column {
            id: section
            required property int index
            readonly property var group: page.groups[index] ?? ({})
            readonly property var devices: group.devices ?? []
            width: page.contentWidth
            Header { text: page.groupNames[section.group.kind] ?? ""; above: Tokens.groupGap }
            SettingsGroup {
                Repeater {
                    model: section.devices.length
                    DriverRow {
                        required property int index
                        device: section.devices[index] ?? ({})
                        accordion: rowAccordion
                        changes: driverChanges
                        installNote: section.group.kind === "graphics" ? page.darkScreenNote : ""
                    }
                }
            }
        }
    }

    RowAccordion {
        id: rowAccordion
        box: page.scroller
    }
}

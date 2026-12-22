pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: secureBoot

    property var told: ({})
    required property Menu menu
    property string trouble: ""
    readonly property bool applies: told.applies === true
    readonly property string bootState: told.state ?? ""
    readonly property bool enrolling: told.enrolling === true
    readonly property bool opensFirmware: told.firmware_setup === true
    readonly property bool besideWindows: told.other_os === true
    readonly property string failure: told.message ?? ""
    readonly property bool unfinished: told.unfinished === true
    readonly property bool fwupdUnsigned: told.fwupd_unsigned === true
    readonly property string fwupdFailure: told.fwupd_message ?? ""
    readonly property bool signsFwupdAgain: fwupdUnsigned && bootState === "on"
    readonly property bool signsUpdates: told.sbctl !== false
    readonly property string unreadable: told.unavailable ?? ""
    readonly property bool troubled: trouble !== "" || (failure !== "" || unreadable !== "") && !enrolling
    readonly property string words: wordsNow()
    readonly property string note: trouble === "" && !enrolling && applies ? noteNow() : ""
    readonly property string action: actionNow()
    readonly property Component below: note !== "" ? noting : null
    readonly property Component trail: action !== "" ? acting : null
    readonly property RestartAsk restart: RestartAsk {
        menu: secureBoot.menu
        onFailed: problem => secureBoot.trouble = problem
    }

    readonly property Component noting: Component {
        RowNote {
            text: secureBoot.note
        }
    }
    readonly property Component acting: Component {
        Button {
            id: actButton
            text: secureBoot.action
            onClicked: secureBoot.act(actButton)
        }
    }

    onBootStateChanged: trouble = ""

    function act(from: Item): void {
        trouble = ""
        if (unfinished || signsFwupdAgain) {
            turnOn()
            return
        }
        switch (bootState) {
        case "off":
        case "switch_off":
            restart.askIntoFirmwareSettings(from)
            break
        case "setup_mode":
            turnOn()
            break
        case "pending":
            restart.ask(from)
            break
        }
    }
    function turnOn(): void {
        Core.call("secureboot.enroll", {}, (ok, reply) => {
            Core.logged("secure boot: turn on")(ok, reply)
            if (!ok && reply.code !== "denied" && reply.code !== "failed")
                secureBoot.trouble = Format.failure(reply)
        })
    }
    function wordsNow(): string {
        if (trouble !== "")
            return trouble
        if (enrolling)
            return "Turning on…"
        if (failure !== "")
            return failure
        if (unreadable !== "")
            return unreadable
        if (!signsUpdates)
            return "Updates won't be signed until sbctl is installed again."
        if (unfinished)
            return "Some boot files still need signing. Don't restart until they are."
        switch (bootState) {
        case "setup_mode":
            return besideWindows ? "Ready to turn on. It asks for your password, and Windows may ask once for its BitLocker recovery key."
                                 : "Ready to turn on. It asks for your password."
        case "pending":
            return "Restart to finish. If it isn't on afterwards, the steps show here."
        case "switch_off":
            return "Almost on. It needs turning on in the firmware settings."
        case "on":
            return fwupdUnsigned ? "On. Firmware updates that install during a restart need one more step."
                                 : "On. Only software you trust can start this computer."
        }
        return "Only lets software you trust start this computer."
    }
    function noteNow(): string {
        if (unfinished || !signsUpdates)
            return ""
        return stepsNow() || fwupdFailure
    }
    function stepsNow(): string {
        const opening = opensFirmware ? "1. Restart into the firmware settings with the button."
                                      : "1. Restart, and while it starts press the key that opens the firmware settings, often F2, F10, F12 or Delete."
        switch (bootState) {
        case "off":
            return `${opening}\n2. Find Secure Boot, often under Security or Boot.\n3. Choose the option that resets or clears the keys, often called Setup Mode.\n4. Save and restart, then come back here.`
        case "switch_off":
            return `${opening}\n2. Find Secure Boot and turn it on.\n3. Save and restart.`
        }
        return ""
    }
    function actionNow(): string {
        if (enrolling || !applies || !signsUpdates)
            return ""
        if (unfinished && (bootState === "pending" || bootState === "switch_off" || bootState === "on"))
            return "Try again"
        if (signsFwupdAgain)
            return fwupdFailure !== "" ? "Try again" : "Finish"
        switch (bootState) {
        case "off":
        case "switch_off":
            return opensFirmware ? "Restart to firmware settings" : ""
        case "setup_mode":
            return failure !== "" ? "Try again" : "Turn on"
        case "pending":
            return failure !== "" ? "" : "Restart"
        }
        return ""
    }
}

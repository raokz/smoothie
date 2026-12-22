pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: restart

    required property Menu menu
    signal failed(string problem)

    function ask(from: Item): void {
        menu.confirm(from, "Restart", "Restart now? Save your work first.", () => restart.send("session.reboot"))
    }
    function askIntoFirmwareSettings(from: Item): void {
        menu.confirm(from, "Restart", "Restart into the firmware settings? Save your work first.", () => restart.send("session.reboot_firmware"))
    }
    function send(verb: string): void {
        Core.call(verb, {}, (ok, reply) => {
            Core.logged("restart: " + verb)(ok, reply)
            if (!ok)
                restart.failed(Format.failure(reply))
        })
    }
}

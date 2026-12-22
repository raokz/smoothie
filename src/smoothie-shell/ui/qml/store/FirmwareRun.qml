pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: firmwareRun

    property string askedDevice
    property string refusedDevice
    property string refusal

    function start(row: var, anyway: bool): void {
        refusedDevice = ""
        refusal = ""
        askedDevice = row.id
        const args = { kind: "firmware", device: row.id, version: row.to, anyway: anyway }
        Core.call("store.run", args, (ok, reply) => {
            Core.logged("store: install a firmware update")(ok, reply)
            if (firmwareRun.askedDevice === args.device)
                firmwareRun.askedDevice = ""
            if (ok)
                return
            firmwareRun.refusedDevice = args.device
            firmwareRun.refusal = Format.failure(reply)
        })
    }
}

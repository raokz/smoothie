pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    readonly property var byId: ({
        notifications: { name: "Smoothie logo" },
        workspaces: { name: "Workspaces" },
        calendar: { name: "Clock" },
        media: { name: "Now Playing", glyph: Tokens.glyphMusic, text: "Now Playing" },
        privacy: { name: "Camera, microphone and screen use", glyph: Tokens.glyphCamera },
        recording: { name: "Screen recording", glyph: Tokens.glyphRecord },
        inbox: { name: "Inbox", glyph: Tokens.glyphInbox },
        fileops: { name: "File copies", glyph: Tokens.glyphArriving },
        devices: { name: "Phones & Tablets", glyph: Tokens.glyphPhone },
        vpn: { name: "VPN", glyph: Tokens.glyphVpnOff },
        wifi: { name: "Wi-Fi" },
        sound: { name: "Sound" },
        bluetooth: { name: "Bluetooth" },
        cpu: { name: "Processor" },
        power: { name: "Battery", glyph: Tokens.glyphBattery }
    })

    property Topic installed: Topic { name: "ext" }

    function of(id: string): var {
        const extension = (installed.data.installed ?? []).find(each => each.surface === id)
        return byId[id] ?? { name: extension ? extension.name : id }
    }
}

pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: breath

    property bool listening: false
    property real precision: 0.001
    readonly property real value: Math.max(0, push.value)
    readonly property real bassShare: 0.35
    readonly property real beatSpeed: 7

    Topic { id: wave; name: breath.listening ? "media.wave" : "" }
    Topic {
        name: breath.listening ? "media.now" : ""
        onEvent: (name, data) => {
            if (name === "media.beat")
                push.speed += data.strength * breath.beatSpeed
        }
    }
    Envelope {
        id: bass
        feel: Feels.voice
        target: breath.listening ? (wave.value?.[0] ?? 0) : 0
    }
    Spring {
        id: push
        feel: Feels.breath
        precision: breath.precision
        target: bass.value * breath.bassShare
    }
}

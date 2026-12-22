pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: line

    required property var call
    required property var cameraNote
    required property real now
    required property string service
    readonly property bool group: !!call.group
    readonly property bool phone: !!call.phone
    readonly property string number: phone ? (call.line ?? "") : ""
    readonly property bool here: phone && !!call.here
    readonly property string place: here ? "on this laptop" : phone && service !== "" ? `on ${service}` : service
    readonly property string kind: phone ? "Call" : group ? (call.video ? "Group video call" : "Group voice call") : (call.video ? "Video call" : "Voice call")
    readonly property string hint: !phone ? "" : call.taking ? "Answering…" : call.ending ? "Declining…" : call.answer ? "" : "Answer on your phone"
    readonly property string brief: call.state === "active" ? Format.clock(now - (call.since ?? now)) : stateWords()
    readonly property string text: [stateWords(), call.state === "active" && call.muted ? "muted" : "", cameraNote?.line ?? "", phone ? (call.note ?? "") : ""].filter(part => part !== "").join(" · ")

    function inCall(): int {
        return 1 + (call.people ?? []).filter(person => person[2] === "connected").length
    }
    function stateWords(): string {
        if (call.state === "ringing")
            return [`Incoming ${kind.toLowerCase()}`, number, hint === "" ? place : "", hint].filter(part => part !== "").join(" · ")
        if (call.state === "calling")
            return "Calling…"
        if (call.state === "connecting")
            return "Connecting…"
        const elapsed = Format.clock(now - (call.since ?? now))
        if (phone)
            return [call.ending ? "Hanging up…" : (call.status ?? kind), number, place, elapsed].filter(part => part !== "").join(" · ")
        return group ? `${kind} · ${inCall()} in the call · ${elapsed}` : `${kind} · ${elapsed}`
    }
}

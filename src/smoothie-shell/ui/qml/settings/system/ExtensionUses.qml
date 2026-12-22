pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    readonly property var phrases: ({
        "power.inhibit": "Keep the laptop awake",
        "power.release": "Keep the laptop awake",
        "hypr.clients": "See your open windows",
        "hypr.active": "See your open windows",
        "hypr.focus_window": "Bring a window to the front",
        "arrangement.lid": "Know when the lid closes",
        "notify.incoming": "Read and quiet notifications"
    })

    function linesOf(uses: var): var {
        const named = [...(uses.topics ?? []), ...(uses.commands ?? [])].map(name => ({ title: phrases[name] ?? name, sub: "" }))
        const hooked = (uses.hooks ?? []).map(hook => ({ title: phrases[hook.point] ?? hook.point, sub: fromWords(hook.apps ?? []) }))
        const lines = named.concat(hooked)
        return lines.filter((line, at) => lines.findIndex(other => other.title === line.title && other.sub === line.sub) === at)
    }
    function fromWords(apps: list<string>): string {
        return apps.length === 0 ? "From every app" : "From some apps"
    }
}

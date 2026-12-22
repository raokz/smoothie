pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: choices

    required property InstallerFlow flow
    readonly property var disk: flow.disks.find(entry => entry.id === flow.diskId) ?? null
    readonly property bool manual: flow.option === "manual"
    readonly property bool open: wanted || manual
    readonly property bool sized: kind.kind !== "shrink"
    readonly property real room: manual ? (here ? regionAt(hereAt) : 0) : flow.smoothieBytes
    readonly property bool roomy: room > Tokens.installerRootLeastBytes
    readonly property bool resizable: sized && room - Tokens.installerRootLeastBytes >= Tokens.installerDiskStepBytes
    readonly property real smoothieBytes: rootBytes > 0 ? Math.min(rootBytes, room) : room
    readonly property var slots: disk ? slotsOf(disk) : []
    readonly property var here: slots.find(slot => slot.start === hereAt) ?? null
    property bool wanted: false
    property var kind: ({ kind: "whole" })
    property real hereAt: -1
    property list<int> deleted: []
    property real rootBytes: 0
    property string swap: "auto"
    property string home: "inside"
    readonly property var homes: homesOf()
    readonly property string homeKind: home.split("\n")[0]

    function slotsOf(entry: var): var {
        const parts = (entry.partitions ?? []).filter(part => part.number !== undefined && part.number !== null)
            .map(part => ({ start: part.start_bytes, size: part.size_bytes, number: part.number, name: InstallerCodeWords.contentsName(part) }))
        const free = (entry.beside ?? []).filter(offer => offer.kind === "free_space")
            .map(offer => ({ start: offer.region.start_bytes, size: offer.region.size_bytes, number: -1, name: InstallerWords.choices.free }))
        return parts.concat(free).sort((one, other) => one.start - other.start)
    }
    function regionAt(at: real): real {
        const kept = slots.filter(slot => slot.number >= 0 && !deleted.includes(slot.number))
        const from = kept.filter(slot => slot.start < at).reduce((end, slot) => Math.max(end, slot.start + slot.size), 0)
        const to = kept.filter(slot => slot.start > at).reduce((start, slot) => Math.min(start, slot.start), disk.size_bytes)
        return Math.max(0, to - from)
    }
    function stateOf(slot: var): string {
        return slot.start === hereAt ? "here" : slot.number >= 0 && deleted.includes(slot.number) ? "delete" : "keep"
    }
    function put(slot: var, state: string): void {
        const others = deleted.filter(number => number !== slot.number)
        deleted = state === "keep" || slot.number < 0 ? others : others.concat([slot.number])
        if (state === "here")
            hereAt = slot.start
        else if (slot.start === hereAt)
            hereAt = -1
        rootBytes = 0
    }
    function goesAway(number: int): bool {
        return manual ? deleted.includes(number) : kind.kind === "whole" || kind.partition === number
    }
    function homesOf(): var {
        const found = [[InstallerWords.choices.homeInside, "inside"]]
        for (const entry of flow.disks) {
            const target = entry.id === flow.diskId
            if (!target && entry.whole?.state === "available")
                found.push([InstallerWords.choices.homeDisk(entry.model, Format.bytes(entry.size_bytes)), `disk\n${entry.id}`])
            for (const part of entry.partitions ?? [])
                if (part.can_be_home && !(target && goesAway(part.number)))
                    found.push([InstallerWords.choices.homeKeep(InstallerCodeWords.contentsName(part), Format.bytes(part.size_bytes)), `keep\n${entry.id}\n${part.number}`])
        }
        return found
    }
    function homeChoice(): var {
        const [kind, id, number] = home.split("\n")
        if (kind === "inside")
            return { kind: "inside" }
        const sequence = flow.disks.find(entry => entry.id === id)?.sequence ?? 0
        return kind === "disk" ? { kind: "disk", disk: id, sequence: sequence } : { kind: "keep", disk: id, sequence: sequence, partition: Number(number) }
    }
    function swapChoice(): var {
        return swap === "auto" || swap === "none" ? { kind: swap } : { kind: "size", bytes: Number(swap) }
    }
    function request(from: string): void {
        const planned = manual ? { kind: "manual", delete: Array.from(deleted), at_bytes: hereAt } : kind
        const options = open ? { swap: swapChoice(), home: homeChoice() } : {}
        if (open && sized && rootBytes > 0 && rootBytes < room)
            options.root_bytes = rootBytes
        flow.request(from, "plan", Object.assign({ disk: disk.id, sequence: disk.sequence ?? 0, encrypt: flow.encrypt, options: options }, planned), "confirm")
    }
    function resize(bytes: real): void {
        const step = Tokens.installerDiskStepBytes
        const settled = Math.max(Tokens.installerRootLeastBytes, Math.round(bytes / step) * step)
        rootBytes = settled >= room - step / 2 ? 0 : settled
    }
    function startOver(): void {
        hereAt = -1
        deleted = []
        rootBytes = 0
    }

    onDiskChanged: if (hereAt >= 0 && !here) startOver()
    onHomesChanged: if (!homes.some(entry => entry[1] === choices.home)) home = "inside"
}

pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: choice

    required property Lens lens
    property bool boxed: false
    property rect box
    property rect boxFrom
    property bool resizing: false
    property rect resizedBox
    readonly property real reveal: unfolding.value
    property int anchorWord: -1
    property int focusWord: -1
    readonly property bool picked: anchorWord >= 0 && focusWord >= 0
    readonly property int first: picked ? Math.min(anchorWord, focusWord) : -1
    readonly property int last: picked ? Math.max(anchorWord, focusWord) : -1
    readonly property bool chosen: boxed || picked
    property int changes: 0
    property bool pickSent: false
    property bool pickOwed: false
    readonly property bool syncing: pickSent || pickOwed
    property point heldTap
    property bool tapHeld: false
    readonly property real growsFrom: 0.35
    readonly property int handle: 7
    readonly property int handleReach: 10
    readonly property int tapSlack: 4
    readonly property real lineWeight: 3
    readonly property int gripReach: 12
    readonly property real gripInnerShare: 4
    readonly property int smallestSide: 24
    readonly property rect boxShown: resizing ? resizedBox : boxUnfolding
    readonly property rect boxUnfolding: Qt.rect(
        boxFrom.x + (box.x - boxFrom.x) * reveal,
        boxFrom.y + (box.y - boxFrom.y) * reveal,
        Math.max(1, boxFrom.width + (box.width - boxFrom.width) * reveal),
        Math.max(1, boxFrom.height + (box.height - boxFrom.height) * reveal))

    property Spring unfolding: Spring {
        feel: Feels.reveal
        value: 1
        target: 1
    }

    function reset(): void {
        unfolding.jump(1)
        moved()
        boxed = false
        anchorWord = -1
        focusWord = -1
    }

    function moved(): void {
        ++changes
        tapHeld = false
        resizing = false
    }

    function sendPick(): void {
        if (pickSent) {
            pickOwed = true
            return
        }
        pickSent = true
        pickOwed = false
        Core.call("lens.pick", { first: first, last: last }, () => {
            choice.pickSent = false
            if (choice.pickOwed && choice.picked)
                choice.sendPick()
            else
                choice.pickOwed = false
        })
    }

    function pickedBox(): rect {
        if (!picked)
            return Qt.rect(0, 0, 0, 0)
        const words = lens.words.slice(first, last + 1)
        const left = Math.min(...words.map(w => w.x))
        const top = Math.min(...words.map(w => w.y))
        const right = Math.max(...words.map(w => w.x + w.w))
        const bottom = Math.max(...words.map(w => w.y + w.h))
        return Qt.rect(left, top, right - left, bottom - top)
    }

    function wordAt(x: real, y: real, slack: real): int {
        let best = -1
        let bestDistance = Infinity
        const words = lens.words
        for (let i = 0; i < words.length; ++i) {
            const w = words[i]
            const dx = Math.max(w.x - x, 0, x - (w.x + w.w))
            const dy = Math.max(w.y - y, 0, y - (w.y + w.h))
            const d = Math.hypot(dx, dy * lineWeight)
            if (d < bestDistance) {
                best = i
                bestDistance = d
            }
        }
        return slack < 0 || bestDistance <= slack ? best : -1
    }

    function handleAt(x: real, y: real): int {
        if (!picked)
            return -1
        const low = lens.words[first]
        const high = lens.words[last]
        if (Math.hypot(x - (low.x - handle), y - (low.y + low.h + handle)) <= handle + handleReach)
            return first
        if (Math.hypot(x - (high.x + high.w + handle), y - (high.y + high.h + handle)) <= handle + handleReach)
            return last
        return -1
    }

    function pick(from: int, to: int): void {
        moved()
        boxed = false
        anchorWord = from
        focusWord = to
        sendPick()
    }

    function selectRegion(x: real, y: real, w: real, h: real): void {
        const shownNow = boxShown
        moved()
        pickOwed = false
        boxFrom = boxed ? shownNow : Qt.rect(x + w * growsFrom, y + h * growsFrom, w * (1 - 2 * growsFrom), h * (1 - 2 * growsFrom))
        box = Qt.rect(x, y, w, h)
        boxed = true
        anchorWord = -1
        focusWord = -1
        unfolding.jump(0)
        unfolding.target = 1
        lens.regionChosen(box)
    }

    function gripAt(x: real, y: real, cornerArm: real): string {
        if (!boxed)
            return ""
        const left = x - box.left
        const right = box.right - x
        const top = y - box.top
        const bottom = box.bottom - y
        const inside = Math.min(left, right, top, bottom)
        const reachInside = Math.min(gripReach, Math.min(box.width, box.height) / gripInnerShare)
        if (inside < -gripReach || inside > reachInside)
            return ""
        const across = Math.min(left, right) > cornerArm ? "" : left <= right ? "left" : "right"
        const along = Math.min(top, bottom) > cornerArm ? "" : top <= bottom ? "top" : "bottom"
        return `${along} ${across}`.trim()
    }

    function resize(grip: string, dx: real, dy: real): void {
        if (!resizing)
            moved()
        const leastWide = Math.min(smallestSide, box.width)
        const leastTall = Math.min(smallestSide, box.height)
        const left = grip.includes("left") ? Math.max(0, Math.min(box.left + dx, box.right - leastWide)) : box.left
        const right = grip.includes("right") ? Math.min(lens.shotWidth, Math.max(box.right + dx, box.left + leastWide)) : box.right
        const top = grip.includes("top") ? Math.max(0, Math.min(box.top + dy, box.bottom - leastTall)) : box.top
        const bottom = grip.includes("bottom") ? Math.min(lens.shotHeight, Math.max(box.bottom + dy, box.top + leastTall)) : box.bottom
        resizedBox = Qt.rect(left, top, right - left, bottom - top)
        resizing = true
    }

    function settle(): void {
        if (resizedBox === box)
            dropResize()
        else
            selectRegion(resizedBox.x, resizedBox.y, resizedBox.width, resizedBox.height)
    }

    function dropResize(): void {
        resizing = false
    }

    function clear(): void {
        moved()
        pickOwed = false
        boxed = false
        anchorWord = -1
        focusWord = -1
        lens.cleared()
    }

    function wordsIn(r: rect): var {
        const inside = []
        lens.words.forEach((w, i) => {
            const cx = w.x + w.w / 2
            const cy = w.y + w.h / 2
            if (cx >= r.x && cx <= r.x + r.width && cy >= r.y && cy <= r.y + r.height)
                inside.push(i)
        })
        return inside
    }

    function selectTextInBox(): void {
        const inside = boxed ? wordsIn(box) : []
        if (inside.length)
            pick(inside[0], inside[inside.length - 1])
    }

    function selectAll(): void {
        if (lens.words.length)
            pick(0, lens.words.length - 1)
    }

    function releaseHeldTap(): void {
        if (!tapHeld)
            return
        tapHeld = false
        tap(heldTap.x, heldTap.y)
    }

    function tap(x: real, y: real): void {
        if (lens.screenReading) {
            heldTap = Qt.point(x, y)
            tapHeld = true
            return
        }
        const i = wordAt(x, y, tapSlack)
        if (i >= 0) {
            pick(i, i)
            return
        }
        const asked = changes
        Core.call("lens.section", { x: x, y: y }, (ok, r) => {
            if (asked !== choice.changes)
                return
            if (ok && r.box)
                choice.selectRegion(r.box[0], r.box[1], r.box[2], r.box[3])
            else if (choice.chosen)
                choice.clear()
        })
    }
}

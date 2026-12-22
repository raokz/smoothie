pragma ComponentBehavior: Bound
import QtQuick

Canvas {
    id: clawd

    property color color: "white"
    property int size: 12
    property bool lively: false
    property real headroom: 0
    property string mode: "quiet"

    function hop(): void {
        const steps = []
        for (let i = 0; i < shape.hopHeights.length; ++i)
            steps.push({ pose: clawd.posed(clawd.base(), { jump: shape.hopHeights[i] }), ms: shape.hopFrame })
        clawd.act(steps)
    }

    function wave(): void {
        const up = clawd.posed(clawd.base(), { claws: [1, 1] })
        const down = clawd.base()
        const steps = []
        for (let i = 0; i < shape.hopHeights.length; ++i)
            steps.push({ pose: clawd.posed(i % 4 < 2 ? up : down, { jump: shape.hopHeights[i] }), ms: shape.hopFrame })
        steps.push({ pose: up, ms: shape.waveClawHeld })
        steps.push({ pose: down, ms: shape.waveClawHeld })
        steps.push({ pose: up, ms: shape.waveClawHeld })
        clawd.act(steps)
    }

    readonly property bool showing: visible && Window.window !== null && Window.window.visible
    property var pose: ({ eye: 1, lookX: 0, lookY: 0, claws: [0, 0], legs: [0, 0, 0, 0], jump: 0, snoreRise: -1 })
    property var queue: []
    property int at: 0
    property var pending: []
    property bool laterArmed: false

    implicitWidth: Math.round(size * shape.boxWidth / shape.boxHeight)
    implicitHeight: Math.round(size * (1 + headroom))
    antialiasing: true

    onColorChanged: requestPaint()
    onSizeChanged: requestPaint()
    onHeadroomChanged: requestPaint()
    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()
    onModeChanged: {
        if (showing && at >= queue.length)
            idle()
    }
    onShowingChanged: {
        if (showing) {
            idle()
        } else {
            cancel()
            pose = base()
            requestPaint()
        }
    }
    Component.onCompleted: {
        if (showing)
            idle()
    }

    function posed(from: var, changes: var): var {
        return Object.assign({ eye: 1, lookX: 0, lookY: 0, claws: [0, 0], legs: [0, 0, 0, 0], jump: 0, snoreRise: -1 }, from, changes)
    }

    function same(a: var, b: var): bool {
        return a.eye === b.eye && a.lookX === b.lookX && a.lookY === b.lookY
            && a.claws[0] === b.claws[0] && a.claws[1] === b.claws[1]
            && a.legs[0] === b.legs[0] && a.legs[1] === b.legs[1]
            && a.legs[2] === b.legs[2] && a.legs[3] === b.legs[3]
            && a.jump === b.jump && a.snoreRise === b.snoreRise
    }

    function base(): var {
        return posed({}, mode === "sleeping" ? { eye: shape.eyeShut } : {})
    }

    function legsPose(a: real, b: real, c: real, d: real): var {
        return posed({}, { legs: [a, b, c, d] })
    }

    function blinkPose(): var {
        return posed({}, { eye: shape.eyeShut })
    }

    function randomDelay(shortest: int, longest: int): int {
        return Math.floor(shortest + (longest - shortest) * Math.random())
    }

    function roundAway(v: real): real {
        return v < 0 ? -Math.round(-v) : Math.round(v)
    }

    function act(steps: var): void {
        if (!showing)
            return
        play(steps)
    }

    function play(steps: var): void {
        cancel()
        queue = steps
        at = 0
        nextStep()
    }

    function nextStep(): void {
        if (at >= queue.length) {
            show(base())
            idle()
            return
        }
        const step = queue[at]
        at = at + 1
        show(step.pose)
        clock.interval = step.ms
        clock.restart()
    }

    function idle(): void {
        cancel()
        show(base())
        if (!showing)
            return
        if (lively)
            idleInPanel()
        else
            idleInBar()
    }

    function idleInBar(): void {
        const chance = Math.random()
        if (mode === "working" && chance < shape.barShuffleChance) {
            later(randomDelay(shape.barShuffleShortest, shape.barShuffleLongest), [
                { pose: legsPose(1, 0, 1, 0), ms: shape.barLegStepHeld },
                { pose: legsPose(0, 1, 0, 1), ms: shape.barLegStepHeld },
                { pose: legsPose(1, 0, 1, 0), ms: shape.barLegStepHeld }])
            return
        }
        later(randomDelay(shape.barBlinkShortest, shape.barBlinkLongest), [{ pose: blinkPose(), ms: shape.blinkHeld }])
    }

    function idleInPanel(): void {
        const chance = Math.random()
        if (mode === "working") {
            later(randomDelay(shape.panelWalkShortest, shape.panelWalkLongest), [
                { pose: legsPose(1, 0, 1, 0), ms: shape.panelLegStepHeld },
                { pose: legsPose(0, 1, 0, 1), ms: shape.panelLegStepHeld }])
        } else if (mode === "needs") {
            const step = chance < shape.nudgeChance ? { pose: posed({}, { claws: [0, 0.5] }), ms: shape.nudgeHeld }
                                                    : { pose: blinkPose(), ms: shape.blinkHeld }
            later(randomDelay(shape.panelNudgeShortest, shape.panelNudgeLongest), [step])
        } else if (mode === "sleeping") {
            later(shape.snoreStartsAfter, snore())
        } else if (chance < shape.glanceChance) {
            const glance = Math.floor(Math.random() * 3)
            const look = posed({}, { lookX: shape.glances[glance * 2], lookY: shape.glances[glance * 2 + 1] })
            later(randomDelay(shape.panelGlanceShortest, shape.panelGlanceLongest), [{ pose: look, ms: shape.glanceHeld }])
        } else {
            later(randomDelay(shape.panelGlanceShortest, shape.panelGlanceLongest), [{ pose: blinkPose(), ms: shape.blinkHeld }])
        }
    }

    function snore(): var {
        const steps = []
        for (let rise = 0; rise < shape.snoreZCount; ++rise)
            steps.push({ pose: posed(blinkPose(), { snoreRise: rise }), ms: shape.snoreZHeld })
        steps.push({ pose: blinkPose(), ms: shape.snoreRestHeld })
        return steps
    }

    function later(delay: int, steps: var): void {
        pending = steps
        laterArmed = true
        clock.interval = delay
        clock.restart()
    }

    function show(p: var): void {
        if (same(p, pose))
            return
        pose = p
        requestPaint()
    }

    function cancel(): void {
        clock.stop()
        laterArmed = false
        queue = []
        at = 0
        pending = []
    }

    function cells(ctx: var, x0: real, y0: real, x1: real, y1: real): void {
        ctx.rect(shape.gridLeft + x0 * shape.cellWidth, shape.gridTop + y0 * shape.cellHeight,
                 (x1 - x0) * shape.cellWidth, (y1 - y0) * shape.cellHeight)
    }

    function crab(ctx: var, p: var): void {
        cells(ctx, 1, 0, 10, 3)
        const eyeHole = 0.5 * p.eye
        for (let i = 0; i < shape.eyeColumns.length; ++i) {
            const column = shape.eyeColumns[i]
            cells(ctx, column + p.lookX, 1.5 + p.lookY - eyeHole, column + 1 + p.lookX, 1.5 + p.lookY)
        }
        cells(ctx, 0, 1 - 1.5 * p.claws[0], 1, 2)
        cells(ctx, 10, 1 - 1.5 * p.claws[1], 11, 2)
        for (let i = 0; i < 4; ++i)
            cells(ctx, shape.legColumns[i], 3, shape.legColumns[i] + 1, 4 - 0.5 * p.legs[i])
    }

    function snoreZ(ctx: var, rise: int): void {
        const x = 34.0 + 8.0 * rise
        const y = -15.0 - 12.0 * rise
        const pixel = shape.snoreZPixel
        for (let i = 0; i < shape.snoreZCells.length; i += 2)
            ctx.rect(x + shape.snoreZCells[i] * pixel, y + shape.snoreZCells[i + 1] * pixel, pixel, pixel)
    }

    onPaint: {
        const ctx = getContext("2d")
        ctx.reset()
        ctx.clearRect(0, 0, width, height)
        const bodyHeight = size
        const roomHeight = size * (1 + headroom)
        const scale = Math.min(roundAway(size * shape.boxWidth / shape.boxHeight) / shape.boxWidth,
                               bodyHeight / shape.boxHeight)
        ctx.translate(roundAway((width - shape.boxWidth * scale) / 2),
                      roundAway((height + roomHeight) / 2 - shape.boxHeight * scale) - pose.jump * bodyHeight)
        ctx.scale(scale, scale)
        ctx.fillRule = Qt.OddEvenFill
        ctx.fillStyle = color
        ctx.beginPath()
        crab(ctx, pose)
        ctx.fill()
        for (let rise = 0; rise <= pose.snoreRise; ++rise) {
            const fade = shape.snoreZAlphas[Math.min(rise, shape.snoreZCount - 1)]
            ctx.fillStyle = Qt.rgba(color.r, color.g, color.b, color.a * fade)
            ctx.beginPath()
            snoreZ(ctx, rise)
            ctx.fill()
        }
    }

    Timer {
        id: clock
        repeat: false
        onTriggered: {
            if (clawd.laterArmed) {
                clawd.laterArmed = false
                const steps = clawd.pending
                clawd.pending = []
                clawd.play(steps)
            } else {
                clawd.nextStep()
            }
        }
    }

    QtObject {
        id: shape
        readonly property real boxWidth: 47.0
        readonly property real boxHeight: 38.0
        readonly property real gridLeft: 0.930769
        readonly property real cellWidth: (46.7345 - gridLeft) / 11
        readonly property real gridTop: 0.938461
        readonly property real cellHeight: (37.0769 - gridTop) / 4
        readonly property list<int> legColumns: [1, 3, 7, 9]
        readonly property list<int> eyeColumns: [2, 8]
        readonly property real eyeShut: 0.2
        readonly property list<real> hopHeights: [0.10, 0.19, 0.25, 0.27, 0.25, 0.19, 0.10, 0.0]
        readonly property int hopFrame: 40
        readonly property int waveClawHeld: 160
        readonly property real snoreZPixel: 2.5
        readonly property list<int> snoreZCells: [0, 0, 1, 0, 2, 0, 3, 0, 2, 1, 1, 2, 0, 3, 1, 3, 2, 3, 3, 3]
        readonly property list<real> snoreZAlphas: [1.0, 0.6, 0.3]
        readonly property int snoreZCount: 3
        readonly property int blinkHeld: 110
        readonly property int barBlinkShortest: 10000
        readonly property int barBlinkLongest: 16000
        readonly property int barShuffleShortest: 6000
        readonly property int barShuffleLongest: 9000
        readonly property int barLegStepHeld: 140
        readonly property real barShuffleChance: 0.75
        readonly property int panelWalkShortest: 2000
        readonly property int panelWalkLongest: 4000
        readonly property int panelLegStepHeld: 200
        readonly property int panelNudgeShortest: 4000
        readonly property int panelNudgeLongest: 7000
        readonly property int nudgeHeld: 450
        readonly property real nudgeChance: 0.6
        readonly property int snoreStartsAfter: 600
        readonly property int snoreZHeld: 500
        readonly property int snoreRestHeld: 1300
        readonly property int panelGlanceShortest: 2500
        readonly property int panelGlanceLongest: 5000
        readonly property int glanceHeld: 1400
        readonly property real glanceChance: 0.3
        readonly property list<real> glances: [0, 0.25, 0.25, 0.1, -0.25, 0.1]
    }
}

pragma ComponentBehavior: Bound
import QtQuick

ShaderEffect {
    id: swirl

    property bool live: false
    property bool turning: true
    readonly property bool turns: live && turning && OnScreen.shown && !Tokens.reducedMotion
    readonly property real domeRadius: width * Tokens.swirlDomeShare
    readonly property real coastSeconds: Feels.coast.x / (2 * Math.PI)
    readonly property real fullTurn: 2 * Math.PI
    property bool held: false
    property real grabX: 0
    property real grabAngle: 0
    property var samples: []

    property size size: Qt.size(width, height)
    property vector3d dome: Qt.vector3d(width / 2, height / 2 + domeRadius, domeRadius)
    property vector3d sun: Tokens.swirlSun
    property real turn: 0
    property real spin: coast.value
    Concentric.minimum: Tokens.control
    property real radius: Concentric.largest

    function onDome(x: real, y: real): bool {
        return y < height && Math.hypot(x - dome.x, y - dome.y) < domeRadius
    }
    function follow(x: real): void {
        const now = Clock.monotonic()
        const angle = grabAngle - (x - grabX) / domeRadius
        samples = samples.filter(sample => now - sample[0] < Tokens.swirlSpeedMs / 1000).concat([[now, angle]])
        coast.jump(angle)
    }
    function speedNow(): real {
        const now = Clock.monotonic()
        if (samples.length < 2 || now - samples[samples.length - 1][0] >= Tokens.swirlSpeedMs / 1000)
            return 0
        const first = samples[0]
        const last = samples[samples.length - 1]
        return (last[1] - first[1]) / Math.max(last[0] - first[0], 1e-3)
    }
    function letGo(): void {
        if (!held)
            return
        held = false
        const fastest = Tokens.swirlFastestTurn
        const speed = Tokens.reducedMotion ? 0 : Math.max(-fastest, Math.min(fastest, speedNow()))
        samples = []
        coast.target = coast.value + speed * coastSeconds
        coast.speed = speed
    }

    fragmentShader: "qrc:/shaders/swirl.frag.qsb"
    opacity: shown.value
    visible: opacity > 0
    Component.onCompleted: coast.jump(Tokens.swirlFacing)

    Spring { id: shown; feel: Feels.fade; target: swirl.live ? 1 : 0 }
    Spring { id: coast; feel: Feels.coast }

    UniformAnimator {
        target: swirl
        uniform: "turn"
        from: swirl.turn
        to: swirl.turn - swirl.fullTurn
        duration: Tokens.swirlTurnMs
        loops: Animation.Infinite
        running: swirl.turns
    }

    MouseArea {
        anchors.fill: parent
        enabled: swirl.live
        hoverEnabled: true
        preventStealing: true
        cursorShape: swirl.held ? Qt.ClosedHandCursor : containsMouse && swirl.onDome(mouseX, mouseY) ? Qt.OpenHandCursor : Qt.ArrowCursor
        onPressed: mouse => {
            if (mouse.button !== Qt.LeftButton || !swirl.onDome(mouse.x, mouse.y)) {
                mouse.accepted = false
                return
            }
            swirl.held = true
            swirl.grabX = mouse.x
            swirl.grabAngle = coast.value
            swirl.samples = []
            swirl.follow(mouse.x)
        }
        onPositionChanged: mouse => {
            if (swirl.held)
                swirl.follow(mouse.x)
        }
        onReleased: swirl.letGo()
        onCanceled: swirl.letGo()
    }
}

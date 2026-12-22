pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: finish

    required property AppSurface app

    width: app.width
    height: app.height

    WindowRim {
        width: finish.width
        height: finish.height
        radius: Tokens.window
        thickness: Tokens.windowRimThickness
        from: Theme.role("fg")
        to: Theme.role("border_glow")
        idle: Qt.alpha(Theme.role("overlay"), Tokens.windowRimIdleAlpha)
        lit: finish.app.active ? 1 : 0
        Behavior on lit { NumberAnimation { duration: Tokens.windowRimMs; easing.type: Easing.OutQuint } }
    }

    Connections {
        target: finish.app
        function onPressedAt(at: point): void {
            dent.at = at
            press.restart()
        }
    }

    Item {
        id: dent
        property point at
        property real amount: 0
        readonly property bool pressing: press.running
        parent: finish.app.contentItem.parent
        x: finish.app.contentItem.x
        y: finish.app.contentItem.y
        z: finish.app.contentItem.z + 0.5
        width: finish.app.contentItem.width
        height: finish.app.contentItem.height
        visible: pressing && finish.app.contentItem.visible

        ShaderEffectSource {
            id: grab
            sourceItem: dent.pressing ? finish.app.contentItem : null
            hideSource: dent.pressing
            live: true
            visible: false
        }

        ShaderEffect {
            anchors.fill: parent
            property variant source: grab
            property size size: Qt.size(width, height)
            property point center: dent.at
            property real reach: Tokens.pressDentReach
            property real amount: dent.amount
            property real depth: Tokens.pressDentDepth
            fragmentShader: "qrc:/shaders/dent.frag.qsb"
        }

        SequentialAnimation {
            id: press
            NumberAnimation { target: dent; property: "amount"; from: 0; to: 1; duration: Tokens.pressDentInMs; easing.type: Easing.OutCubic }
            NumberAnimation { target: dent; property: "amount"; to: 0; duration: Tokens.pressDentOutMs; easing.type: Easing.InOutQuad }
        }
    }
}

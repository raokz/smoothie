import QtQuick
import QtQuick.Shapes

// Logo de Smoothie en vectores. Sirve en la barra, el lanzador o la pantalla de carga.
//   SmoothieLogo { size: 22 }                               a color
//   SmoothieLogo { size: 22; mono: true; color: "#cba6f7" }  teñido con el tema
//   SmoothieLogo { size: 128; loading: true }               cargando
Item {
    id: root

    property real size: 24
    property bool mono: false
    property bool loading: false
    property color color: "#FFF6EC"          // tapa y sorbete; con mono, todo el logo
    property color raspberry: "#FF4D8D"
    property color mango: "#FFB533"
    property color blueberry: "#8B5CFF"

    implicitWidth: size
    implicitHeight: size

    // El dibujo cambia con el tamaño: menos detalle cuando es chico.
    readonly property var art: size < 24 ? tiny : size < 48 ? small : full
    readonly property var tiny: [
        "M32,64l112,0v-32c0,-8.84 7.16,-16 16,-16h48c8.84,0 16,7.16 16,16c0,8.84-7.16,16-16,16l-32,0l0,16h48c8.84,0 16,7.16 16,16c0,8.84-7.16,16-16,16h-192c-8.84,0-16,-7.16-16,-16c0,-8.84 7.16,-16 16,-16z",
        "M33.81 123.14A9.6 9.6 0 0 1 43.29 112L104 112A8 8 0 0 1 112 120L112 232A8 8 0 0 1 104 240L80.02 240A32 32 0 0 1 48.43 213.13Z",
        "M128 120A8 8 0 0 1 136 112L214.86 112A8 8 0 0 1 222.79 121.06L218.53 153.06A8 8 0 0 1 210.6 160L136 160A8 8 0 0 1 128 152Z",
        "M128 184A8 8 0 0 1 136 176L204.88 176A8 8 0 0 1 212.76 185.38L207.83 213.52A32 32 0 0 1 176.31 240L136 240A8 8 0 0 1 128 232Z"
    ]
    readonly property var small: [
        "M38.17,72.97l108.11,-11.36l2.1,-40.16c0.06,-1.62 0.45,-3.17 1.1,-4.58c0.13,-0.28 0.27,-0.55 0.41,-0.81c1.84,-3.29 5.19,-5.66 9.22,-6.08l37.79,-3.97c6.59,-0.69 12.5,4.09 13.19,10.68c0.69,6.59-4.09,12.5-10.68,13.19l-27.6,2.9l-1.38,26.29l42.77,-4.5c9.89,-1.04 18.74,6.13 19.78,16.02c0.5,4.75-0.91,9.5-3.91,13.21c-3,3.71-7.36,6.08-12.11,6.58l-175.03,18.39c-4.75,0.5-9.5,-0.91-13.21,-3.91c-3.71,-3-6.08,-7.36-6.58,-12.11c-1.04,-9.89 6.13,-18.74 16.02,-19.78z",
        "M42.66 136.41A10 10 0 0 1 51.28 123.88L111.24 117.58A10 10 0 0 1 122.23 126.48L133.52 233.89A10 10 0 0 1 124.62 244.88L100.35 247.43A32 32 0 0 1 66.1 223.88Z",
        "M138.14 124.81A10 10 0 0 1 147.04 113.82L210.98 107.09A10 10 0 0 1 222.01 117.56L220.53 145.87A10 10 0 0 1 211.59 155.3L152.06 161.55A10 10 0 0 1 141.07 152.65Z",
        "M144.83 188.46A10 10 0 0 1 153.73 177.46L207.59 171.8A10 10 0 0 1 218.62 182.27L217.27 208A32 32 0 0 1 188.66 238.15L160.42 241.11A10 10 0 0 1 149.43 232.21Z"
    ]
    readonly property var full: [
        "M38.59,76.95l109.49,-11.51l2.31,-44.05c0.09,-1.36 0.45,-2.64 1.03,-3.79c1.44,-3.01 4.35,-5.23 7.91,-5.63l37.79,-3.97c5.47,-0.54 10.35,3.44 10.92,8.91c0.57,5.47-3.37,10.37-8.83,10.98l-29.3,3.08l-1.69,32.36l45.41,-4.77c9.89,-1.04 18.74,6.13 19.78,16.02c1.04,9.89-6.13,18.74-16.02,19.78l-175.03,18.4c-4.75,0.5-9.5,-0.91-13.21,-3.91c-3.71,-3-6.08,-7.36-6.58,-12.11c-1.04,-9.89 6.13,-18.74 16.02,-19.78zM46.7 87.16A7 7 0 0 0 40.47 94.85L40.47 94.85A7 7 0 0 0 48.17 101.08L70.05 98.78A7 7 0 0 0 76.28 91.09L76.28 91.09A7 7 0 0 0 68.58 84.86ZM85.23 90.15A7 7 0 1 0 99.15 88.68A7 7 0 1 0 85.23 90.15ZM108.1 87.74A7 7 0 1 0 122.02 86.28A7 7 0 1 0 108.1 87.74Z",
        "M42.66 136.41A10 10 0 0 1 51.28 123.88L113.23 117.37A10 10 0 0 1 124.22 126.27L135.51 233.68A10 10 0 0 1 126.61 244.67L100.35 247.43A32 32 0 0 1 66.1 223.88Z",
        "M136.15 125.01A10 10 0 0 1 145.05 114.02L210.98 107.09A10 10 0 0 1 222.01 117.56L220.42 147.9A10 10 0 0 1 211.48 157.32L150.28 163.75A10 10 0 0 1 139.29 154.85Z",
        "M142.63 186.68A10 10 0 0 1 151.53 175.68L207.69 169.78A10 10 0 0 1 218.73 180.25L217.27 208A32 32 0 0 1 188.66 238.15L158.43 241.32A10 10 0 0 1 147.44 232.42Z"
    ]

    component Piece: Shape {
        id: piece
        property string d
        property color tint
        width: 256
        height: 256
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: piece.tint
            strokeColor: "transparent"
            strokeWidth: -1
            fillRule: ShapePath.WindingFill
            PathSvg { path: piece.d }
        }
    }

    Item {
        width: 256
        height: 256
        scale: root.size / 256
        transformOrigin: Item.TopLeft

        Piece { d: root.art[0]; tint: root.color }

        Repeater {
            model: [
                { cx: 85, cy: 182 },
                { cx: 172, cy: 136 },
                { cx: 173, cy: 203 }
            ]
            Piece {
                id: tile
                required property int index
                required property var modelData
                d: root.art[index + 1]
                tint: root.mono ? root.color : [root.raspberry, root.mango, root.blueberry][index]

                property real pop: 1
                transform: Scale {
                    origin.x: tile.modelData.cx
                    origin.y: tile.modelData.cy
                    xScale: tile.pop
                    yScale: tile.pop
                }

                SequentialAnimation {
                    running: root.loading
                    loops: Animation.Infinite
                    onStopped: { tile.opacity = 1; tile.pop = 1 }
                    PropertyAction { target: tile; property: "opacity"; value: 0.18 }
                    PropertyAction { target: tile; property: "pop"; value: 0.86 }
                    PauseAnimation { duration: 150 + tile.index * 350 }
                    ParallelAnimation {
                        NumberAnimation { target: tile; property: "opacity"; to: 1; duration: 90 }
                        NumberAnimation { target: tile; property: "pop"; to: 1; duration: 320; easing.type: Easing.OutBack; easing.overshoot: 3 }
                    }
                    PauseAnimation { duration: 1250 - tile.index * 350 }
                    ParallelAnimation {
                        NumberAnimation { target: tile; property: "opacity"; to: 0.18; duration: 200 }
                        NumberAnimation { target: tile; property: "pop"; to: 0.86; duration: 200; easing.type: Easing.InQuad }
                    }
                }
            }
        }
    }
}

pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: cell

    property string label
    property int windows: 0
    property bool current: false
    property bool holdsChoice: false
    readonly property int mostDots: 6
    readonly property int dot: 4
    readonly property int dotGap: 2
    readonly property int padX: 9
    readonly property int padY: 5
    readonly property int least: 40
    readonly property real hoverAlpha: 0.06
    readonly property real currentAlpha: 0.18
    readonly property real dotAlpha: 0.45
    signal clicked()

    implicitWidth: Math.max(least, column.implicitWidth + 2 * padX)
    implicitHeight: column.implicitHeight + 2 * padY
    Accessible.role: Accessible.Button
    Accessible.name: `Workspace ${cell.label}`
    Accessible.onPressAction: cell.clicked()

    RoundedBox {
        anchors.fill: parent
        radius: Tokens.control
        color: cell.current ? Theme.alpha(Theme.accent, cell.currentAlpha)
             : hover.hovered ? Theme.alpha(Theme.fg, cell.hoverAlpha) : "transparent"
        border.width: cell.current ? 1.5 : 0
        border.color: Theme.accent
        Behavior on color { ColorAnimation { duration: Tokens.stateMs } }
    }
    Column {
        id: column
        anchors.centerIn: parent
        spacing: cell.dotGap
        Txt {
            anchors.horizontalCenter: parent.horizontalCenter
            text: cell.label
            font.weight: Font.DemiBold
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: cell.dotGap
            Repeater {
                model: Math.min(cell.windows, cell.mostDots)
                RoundedBox {
                    width: cell.dot
                    height: cell.dot
                    radius: cell.dot / 2
                    color: cell.holdsChoice ? Theme.accent : Theme.alpha(Theme.fg, cell.dotAlpha)
                }
            }
        }
    }
    HoverHandler { id: hover }
    TapHandler {
        gesturePolicy: TapHandler.ReleaseWithinBounds
        onTapped: cell.clicked()
    }
}

import QtQuick
import Smoothie.Kit

QtObject {
    readonly property int barClawd: Kit.tokens.barSized(13)
    readonly property int barClawdGap: 2
    readonly property color clawdColour: "#D97757"
    readonly property int clawdHero: 20
    readonly property int clawdCompact: 18
    readonly property int clawdVacant: 24
    readonly property real clawdHeadroom: 1.1
    readonly property int heroBelow: 12
    readonly property int heroCompactAbove: 2
    readonly property int heroClawdGap: 12
    readonly property int sessionsListMax: 430
    readonly property int windowMissedMs: 2500
    readonly property int waveAfterMs: 320
    readonly property int workingMark: 18
}

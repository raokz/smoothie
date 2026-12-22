pragma ComponentBehavior: Bound
import QtQuick
import Smoothie.Kit

Item {
    id: mark
    property int place: 0
    readonly property var frames: ["·", "✢", "*", "✶", "✻", "✽", "✽", "✻", "✶", "*", "✢", "·"]
    readonly property int spread: 7
    width: look.workingMark + Kit.tokens.subLeadGap
    height: look.workingMark
    Look { id: look }
    GlyphSpinner {
        size: look.workingMark
        frames: mark.frames
        spinning: true
        start: mark.place * mark.spread
        color: look.clawdColour
    }
}

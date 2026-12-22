pragma ComponentBehavior: Bound
import QtQuick
import Smoothie.Kit

Item {
    id: hero
    property string mode: "quiet"
    property string summary
    property bool compact: false
    property bool lively: false
    property Component trail: null
    readonly property real above: compact ? look.heroCompactAbove : Kit.tokens.heroAbove
    readonly property real below: compact ? Kit.tokens.heroCompactBelow : look.heroBelow
    function wave(): void { clawd.wave() }
    function hop(): void { clawd.hop() }

    width: parent ? parent.width : implicitWidth
    height: Math.max(clawd.height, words.implicitHeight, trailer.height) + above + below

    Look { id: look }

    Clawd {
        id: clawd
        x: Kit.tokens.heroInset
        y: hero.above + (hero.height - hero.above - hero.below - height) / 2
        size: hero.compact ? look.clawdCompact : look.clawdHero
        lively: hero.lively
        mode: hero.mode
        color: mode === "needs" ? look.clawdColour : mode === "quiet" ? Kit.theme.alpha(Kit.theme.fg, Kit.tokens.tertiaryAlpha) : Kit.theme.fg
        Behavior on color { ColorAnimation { duration: Kit.tokens.stateMs } }
    }
    Column {
        id: words
        x: clawd.x + clawd.width + look.heroClawdGap
        width: hero.width - x - (trailer.width > 0 ? trailer.width + Kit.tokens.heroEnd : Kit.tokens.heroEnd)
        y: hero.above + (hero.height - hero.above - hero.below - height) / 2
        Txt { role: "headline"; text: "Claude" }
        Txt { width: parent.width; role: "sub"; elide: Text.ElideRight; text: hero.summary }
    }
    Loader {
        id: trailer
        anchors.right: parent.right
        anchors.rightMargin: Kit.tokens.heroEnd
        y: hero.above + (hero.height - hero.above - hero.below - height) / 2
        sourceComponent: hero.trail
        active: hero.trail !== null
    }
}

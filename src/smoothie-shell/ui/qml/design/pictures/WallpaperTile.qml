pragma ComponentBehavior: Bound
import QtQuick

Nudge {
    id: tile

    property url source
    property list<string> colours: []
    property bool recolour: false
    property real strength: Tokens.recolourStrength
    property bool chosen: false
    property bool busy: false
    property string name
    property bool favourite: false
    property bool favourable: false
    property bool removable: false
    property bool tunable: false
    property bool savable: false
    property bool saving: false
    property bool saved: false
    signal picked()
    signal favourited(bool on)
    signal saveAsked()
    signal removed()
    signal tuneAsked()

    readonly property bool ready: picture.status === Image.Ready
    readonly property bool lost: picture.status === Image.Error
    readonly property real labelAbove: 14
    readonly property real labelPad: 8
    readonly property real labelBelow: 5
    readonly property real markInset: 6
    readonly property bool pointed: hover.hovered || heart.hovered || saveMark.hovered || closeMark.hovered || tuneMark.hovered

    component CornerMark: Item {
        id: mark
        property string glyph
        property color tint: "white"
        property bool pops: false
        property int place: 0
        property string tip
        readonly property bool hovered: tipHover.hovered
        signal tapped()
        x: tile.width - (width + tile.markInset) * (place + 1)
        y: tile.markInset
        width: Tokens.iconButton
        height: Tokens.iconButton
        RoundedBox {
            anchors.fill: parent
            radius: width / 2
            color: Qt.rgba(0, 0, 0, Tokens.pictureLabelAlpha)
        }
        InkGlyph {
            anchors.fill: parent
            size: Tokens.body
            color: mark.tint
            text: mark.glyph
            scale: beat.value
        }
        Spring { id: beat; feel: Feels.pop; target: 1 }
        TipHover { id: tipHover; text: mark.tip }
        TapHandler {
            gesturePolicy: TapHandler.ReleaseWithinBounds
            onTapped: {
                if (mark.pops) {
                    beat.jump(Tokens.heartPopFrom)
                    beat.target = 1
                }
                mark.tapped()
            }
        }
    }

    pressed: tap.pressed
    activeFocusOnTab: true
    Keys.onPressed: event => {
        if (ListKeys.activates(event)) {
            event.accepted = true
            tile.picked()
        } else if (event.key === Qt.Key_Delete && tile.removable) {
            event.accepted = true
            tile.removed()
        } else if (ListKeys.asksMenu(event) && tile.tunable) {
            event.accepted = true
            tile.tuneAsked()
        }
    }

    Shimmer {
        width: tile.width
        height: tile.height
        visible: !tile.ready
    }
    RecolouredPicture {
        id: picture
        width: tile.width
        height: tile.height
        source: tile.source
        load: tile.source.toString() !== ""
        colours: tile.colours
        recolour: tile.recolour
        strength: tile.strength
        bare: true
        opacity: arrival.value
    }
    Spring {
        id: arrival
        feel: Feels.fade
        target: tile.ready ? 1 : 0
    }
    Item {
        width: tile.width
        height: tile.height
        clip: true
        opacity: tile.pointed || tile.activeFocus ? 1 : 0
        visible: opacity > 0 && tile.name !== ""
        Behavior on opacity { NumberAnimation { duration: Tokens.stateMs } }
        RoundedBox {
            width: tile.width
            height: name.implicitHeight + tile.labelAbove + tile.labelBelow
            anchors.bottom: parent.bottom
            bottomLeftRadius: picture.radius
            bottomRightRadius: picture.radius
            gradient: Gradient {
                GradientStop { position: 0; color: Qt.rgba(0, 0, 0, 0) }
                GradientStop { position: 1; color: Qt.rgba(0, 0, 0, Tokens.pictureLabelAlpha) }
            }
            StageLabel {
                id: name
                x: tile.labelPad
                y: tile.labelAbove
                width: parent.width - 2 * tile.labelPad
                elide: Text.ElideRight
                size: Tokens.caption
                text: tile.name
            }
        }
    }
    RoundedBox {
        anchors.centerIn: parent
        visible: waiting.shown
        width: Tokens.iconButton
        height: width
        radius: width / 2
        color: Theme.alpha(Theme.bg, Tokens.stickyAlpha)
        Spinner {
            anchors.centerIn: parent
            spinning: waiting.shown
        }
    }
    ChosenRing {
        chosen: tile.chosen
    }

    CornerMark {
        id: heart
        visible: tile.favourable && !tile.removable && (tile.favourite || tile.pointed)
        tint: tile.favourite ? Theme.red : "white"
        glyph: tile.favourite ? Tokens.glyphHeart : Tokens.glyphHeartOutline
        pops: true
        onTapped: tile.favourited(!tile.favourite)
    }
    CornerMark {
        id: saveMark
        visible: tile.savable && (tile.pointed || tile.saving)
        place: tile.favourable && !tile.removable ? 1 : 0
        glyph: savingShown.shown ? "" : tile.saved ? Tokens.glyphCheck : Tokens.glyphDownloads
        tip: tile.saved ? "Saved to Downloads/wallpapers" : "Save to Downloads/wallpapers"
        pops: true
        onTapped: if (!tile.saving && !tile.saved) tile.saveAsked()
        Spinner {
            anchors.centerIn: parent
            visible: savingShown.shown
            spinning: visible
            color: "white"
        }
    }
    CornerMark {
        id: closeMark
        visible: tile.removable && (tile.pointed || tile.activeFocus)
        glyph: Tokens.glyphClose
        onTapped: tile.removed()
    }
    CornerMark {
        id: tuneMark
        visible: tile.tunable && (tile.pointed || tile.activeFocus)
        place: tile.removable ? 1 : 0
        glyph: Tokens.glyphTune
        tip: "Recolour strength"
        onTapped: tile.tuneAsked()
    }

    Pending { id: waiting; active: tile.busy }
    Pending { id: savingShown; active: tile.saving }
    HoverHandler { id: hover; parent: tile.hits; cursorShape: Qt.PointingHandCursor }
    TapHandler { id: tap; parent: tile.hits; gesturePolicy: TapHandler.ReleaseWithinBounds; onTapped: tile.picked() }
}

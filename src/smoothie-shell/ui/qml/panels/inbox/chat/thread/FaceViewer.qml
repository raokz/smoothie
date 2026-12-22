pragma ComponentBehavior: Bound
import QtQuick

FocusScope {
    id: viewer

    required property Item covered
    required property string name
    required property string picture
    required property string thumb
    property bool shown: false
    property Item returnTo: null
    readonly property ZoomablePicture shownPicture: (stage.current as FacePage)?.zoomable ?? null

    parent: covered.parent
    x: covered.x
    y: covered.y
    width: covered.width
    height: covered.height
    visible: shown || cover.moving

    function open(): void {
        shownPicture?.fit()
        returnTo = Window.activeFocusItem
        shown = true
        cover.enter()
        forceActiveFocus()
    }
    function close(): void {
        if (!shown)
            return
        cover.leave()
        shown = false
        returnTo?.forceActiveFocus()
    }

    Keys.onPressed: event => {
        if (event.key === Qt.Key_Escape)
            close()
        else
            shownPicture?.zoomedByKey(event)
        event.accepted = true
    }

    component FacePage: PagerPage {
        id: facePage

        property real gutter: 0
        readonly property alias zoomable: face

        ZoomablePicture {
            id: face
            anchors.fill: parent
            gutter: facePage.gutter
            file: ({ path: facePage.entry?.picture ?? "", thumb: facePage.entry?.thumb ?? "", image: true })
            shared: true
        }
    }

    BlurredCover {
        id: cover
        anchors.fill: parent
        behind: viewer.covered
        MediaStage {
            id: stage
            objectName: "inbox.face"
            anchors.fill: parent
            title: viewer.name
            entries: viewer.visible ? [{ picture: viewer.picture, thumb: viewer.thumb }] : []
            currentKey: "face"
            keyOf: () => "face"
            page: FacePage { gutter: stage.gutter }
            fingersTurn: false
            media: viewer.shownPicture?.shownRect ?? Qt.rect(0, 0, 0, 0)
            actions: [{ glyph: Tokens.glyphClose, tip: "Close (Escape)", then: () => viewer.close() }]
            onScrolled: (pixels, angle, phased, at) => viewer.shownPicture?.scrolled(pixels, angle, phased, at)
            onDismissed: viewer.close()
        }
    }
}

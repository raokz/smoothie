pragma ComponentBehavior: Bound
import QtQuick

RoundedLayer {
    id: sample

    required property var wallpaper
    property real darken: 0
    property real blur: 0
    readonly property Item picture: photo

    radius: Tokens.control
    color: "transparent"

    RecolouredPicture {
        id: photo
        anchors.fill: parent
        source: Tokens.wallpaperUrl(sample.wallpaper)
        radius: 0
        shared: true
        darken: sample.darken
        blur: sample.blur
    }
}

pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: room

    required property ChatView chatView
    required property real across
    required property real tall
    required property bool compact
    required property bool faces

    readonly property real zoom: chatView.TextZoom.factor
    readonly property real naturalWords: compact ? Tokens.messageWordsNarrow : Tokens.messageWords
    readonly property real naturalPicture: compact ? Tokens.messagePictureNarrow : Tokens.messagePicture
    readonly property real besideWords: 2 * zoomed(Tokens.messagePadSide) + (faces ? zoomed(Tokens.faceS) + zoomed(Tokens.messageFaceGap) : 0)
    readonly property real widest: Math.max(0, Math.min(across * Tokens.messageWidestShare, across - besideWords))
    readonly property real besideActs: across - besideWords - Tokens.messageActsRoom

    readonly property real wordsWidth: fitted(naturalWords, Math.max(Tokens.messageWordsLeast, naturalWords * Tokens.textScale * zoom))
    readonly property real pictureWidth: fitted(naturalPicture, Math.max(Tokens.messagePictureLeast, naturalPicture * zoom))
    readonly property PicturePlace places: PicturePlace { zoom: room.zoom }
    readonly property real pictureTallest: Math.max(naturalPicture * places.tallest, tall * Tokens.messageTallestShare)

    function zoomed(size: real): int { return Math.round(size * zoom) }
    function fitted(natural: real, scaled: real): int {
        const grown = Math.min(scaled, Math.max(natural, besideActs))
        return Math.floor(Math.min(widest, grown))
    }
    function pictureSize(message: var): size { return places.of(message, pictureWidth, pictureTallest) }
}

pragma Singleton
import QtQuick
import Smoothie as Internal

QtObject {
    readonly property QtObject theme: Internal.Theme
    readonly property QtObject tokens: Internal.Tokens
}

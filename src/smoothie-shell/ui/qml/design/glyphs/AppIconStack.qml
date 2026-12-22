pragma ComponentBehavior: Bound
import QtQuick

Row {
    id: stack

    required property var icons

    spacing: -Tokens.appIconStackOverlap

    Repeater {
        model: stack.icons.slice(0, Tokens.appIconStackMost)
        AppIcon {
            required property string modelData
            name: modelData
            size: Tokens.appIconStack
        }
    }
}

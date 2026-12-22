pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: again

    signal requested()

    spacing: Tokens.fieldGap

    Txt {
        width: parent.width
        role: "sub"
        wrapMode: Text.Wrap
        text: "Put it in pairing mode, then pair it again."
    }
    ActionPills {
        width: parent.width
        Button {
            objectName: "bluetooth.again.pair"
            kind: "primary"
            text: "Pair Again"
            onClicked: again.requested()
        }
    }
}

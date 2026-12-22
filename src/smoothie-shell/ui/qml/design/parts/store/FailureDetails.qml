pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: details

    required property var failure
    property color ink: Theme.fg
    property var shown: null
    readonly property list<string> shownLines: shown?.lines ?? []

    function open(): void {
        shown = failure
        sheet.open()
        box.toEnd(false)
    }

    implicitWidth: link.implicitWidth
    implicitHeight: link.implicitHeight
    visible: (failure?.lines ?? []).length > 0

    Button {
        id: link
        kind: "link"
        ink: details.ink
        text: "Details"
        onClicked: details.open()
    }

    WindowDialog {
        id: sheet
        title: "Details"
        cardWidth: Tokens.storeScriptWidth
        firstFocus: done

        Txt {
            width: sheet.cardWidth
            role: "sub"
            wrapMode: Text.Wrap
            text: details.shown?.msg ?? ""
        }
        InsetCard {
            width: sheet.cardWidth

            ScrollBox {
                id: box
                width: parent.width
                maxHeight: Tokens.storeSheetScroll

                ReadText {
                    width: box.width - box.indicatorRoom
                    mono: true
                    size: Tokens.secondary
                    shown: details.shownLines.join("\n")
                }
            }
        }

        leading: [
            CopyButton {
                anchors.verticalCenter: parent.verticalCenter
                text: details.shownLines.join("\n")
            }
        ]
        buttons: [
            Button {
                id: done
                kind: "primary"
                text: "Done"
                onClicked: sheet.close()
            }
        ]
    }
}

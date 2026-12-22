pragma ComponentBehavior: Bound
import QtQuick

AppPairList {
    id: extensionsPage

    rows: extensionsTopic.rows

    Topic { id: extensionsTopic; name: "store.extensions" }

    header: Column {
        width: extensionsPage.columnWidth
        topPadding: Tokens.storePageTop
        bottomPadding: Tokens.storeGap

        Txt {
            width: parent.width
            role: "display"
            wrapMode: Text.Wrap
            text: "Extensions"
        }
        Txt {
            width: parent.width
            role: "sub"
            wrapMode: Text.Wrap
            text: "Add-ons that bring more to the bar, its panels and notifications"
        }
        EmptyState {
            visible: extensionsTopic.ready && extensionsPage.shownCount === 0
            glyph: Tokens.glyphExtensions
            heading: "No extensions yet"
            text: "The extensions Smoothie offers show up here as they come out."
        }
    }
}

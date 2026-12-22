pragma ComponentBehavior: Bound
import QtQuick

Page {
    id: subpage

    readonly property SettingsPage settings: pages ? pages.parent as SettingsPage : null
    readonly property real bodyTop: navTop + Tokens.navHeight
    readonly property Column column: rowsColumn
    readonly property ScrollBox scroller: list
    default property alias rows: rowsColumn.data

    height: pages ? pages.height : 0
    navTop: Tokens.settingsPaneX
    navInset: settings ? settings.inset : 0

    content: [
        Txt {
            id: banner
            x: subpage.navInset + Tokens.pad
            width: Math.min(subpage.width - 2 * subpage.navInset - 2 * Tokens.pad, Tokens.readWidth)
            topPadding: Tokens.pad
            visible: text !== ""
            role: "danger"
            wrapMode: Text.Wrap
            text: subpage.settings ? subpage.settings.error : ""
        },
        FadeEdges {
            id: edges
            y: banner.visible ? banner.implicitHeight : 0
            width: subpage.width
            height: subpage.height - subpage.bodyTop - y
            fade: Tokens.groupGap
            ScrollBox {
                id: list
                anchors.fill: parent
                maxHeight: height
                Column {
                    id: rowsColumn
                    x: subpage.navInset
                    width: subpage.width - 2 * subpage.navInset
                    topPadding: edges.fade
                    bottomPadding: Tokens.settingsPaneBottom + (subpage.settings?.saveBarShown ? Tokens.saveBarRoom : 0)
                }
            }
        }
    ]
}

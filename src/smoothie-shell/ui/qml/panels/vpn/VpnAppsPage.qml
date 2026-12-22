pragma ComponentBehavior: Bound
import QtQuick

Page {
    id: page
    required property Vpn panel
    name: "apps"
    title: "VPN Apps"

    ScrollBox {
        width: parent.width
        height: Math.max(Tokens.subPageMinHeight, page.panel.mainHeight - Tokens.navHeight)
        maxHeight: height
        Group {
            width: parent.width
            Repeater {
                model: page.panel.apps
                SettingsRow {
                    id: app
                    required property var modelData
                    objectName: "vpn.app." + modelData.id
                    title: modelData.title
                    iconNames: modelData.icon ? [modelData.icon] : null
                    sub: modelData.connected ? "Connected" : ""
                    trail: modelData.desktop ? openButton : null
                    Component {
                        id: openButton
                        Button {
                            text: "Open"
                            Accessible.name: `Open ${app.modelData.title}`
                            onClicked: page.panel.openApp(app.modelData.desktop)
                        }
                    }
                }
            }
        }
        Footer { text: "Apps that make their own VPN. While one is connected, Smoothie's VPN and Kill Switch wait." }
    }
}

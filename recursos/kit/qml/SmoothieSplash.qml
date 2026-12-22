import QtQuick

// Pantalla de carga. Ponela a pantalla completa y pasá loading a false cuando la shell esté lista.
Rectangle {
    id: root

    property bool loading: true
    property real logoSize: Math.min(width, height) * 0.24
    signal finished()

    color: "#1C1420"
    opacity: loading ? 1 : 0
    visible: opacity > 0
    onVisibleChanged: if (!visible && !loading) finished()

    Behavior on opacity { NumberAnimation { duration: 350; easing.type: Easing.InOutQuad } }

    SmoothieLogo {
        anchors.centerIn: parent
        size: root.logoSize
        loading: root.loading
        scale: root.loading ? 1 : 1.15
        Behavior on scale { NumberAnimation { duration: 350; easing.type: Easing.OutBack } }
    }
}

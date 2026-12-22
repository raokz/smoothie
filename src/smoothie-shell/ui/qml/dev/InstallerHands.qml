pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: hands

    required property Window window
    required property InstallerFlow flow
    required property InstallerCard installerCard

    Drive {
        id: drive
        main: ({ panels: {
            installer: { contentItem: hands.window.contentItem, window: hands.window },
            flow: hands.flow,
            repairs: hands.flow.repairs,
            page: { target: () => hands.installerCard.shown }
        } })
    }

    Connections {
        target: HandsFeed
        function onWords(words: list<string>): void {
            drive.open(words)
        }
    }
}

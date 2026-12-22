pragma ComponentBehavior: Bound
import QtQuick
import QtCore

Settings {
    property real firmwareResultAt: 0

    location: `${StandardPaths.writableLocation(StandardPaths.GenericStateLocation)}/smoothie/store/seen.conf`
}

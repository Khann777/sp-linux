import Quickshell
import QtQuick
import qs.services

// Значок программы. Если у программы его нет, пустая рамка.
Item {
    id: root
    property var entry: null
    property int size: 26
    readonly property string name: entry?.icon ?? ""
    readonly property string path: name === "" ? "" : name.startsWith("/") ? name : Quickshell.iconPath(name, true)

    implicitWidth: size
    implicitHeight: size

    Image {
        anchors.fill: parent
        source: root.path || Icons.source("app", Theme.dim)
        sourceSize: Qt.size(root.size * 2, root.size * 2)
        asynchronous: true
        mipmap: true
    }
}

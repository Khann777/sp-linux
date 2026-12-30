import QtQuick

// Значок из папки icons/
Item {
    id: root
    property string name
    property int size: 18
    implicitWidth: size
    implicitHeight: size

    Image {
        anchors.fill: parent
        source: root.name ? Qt.resolvedUrl("../icons/" + root.name + ".svg") : ""
        // Рисуем с запасом, чтобы значок был чётким при масштабе 200%
        sourceSize: Qt.size(root.size * 2, root.size * 2)
        mipmap: true
    }
}

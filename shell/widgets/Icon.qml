import QtQuick
import qs.services

// Значок из services/Icons.qml в цвете темы. "logo" рисуется в два цвета.
Item {
    id: root
    property string name
    property int size: 18
    property color color: Theme.text

    implicitWidth: size
    implicitHeight: size

    Image {
        anchors.fill: parent
        // Рисуем с запасом, чтобы значок был чётким при масштабе 200%
        sourceSize: Qt.size(root.size * 2, root.size * 2)
        fillMode: Image.PreserveAspectFit
        mipmap: true
        source: root.name === "logo" ? Icons.logo(root.color, Theme.accent) : Icons.source(root.name, root.color)
    }
}

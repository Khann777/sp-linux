import QtQuick
import QtQuick.Layouts
import qs.services

// Страница с заголовком, которая прокручивается, если не помещается
Flickable {
    id: root
    property string title
    default property alias content: body.data

    anchors.fill: parent
    contentHeight: column.implicitHeight + 48
    clip: true
    boundsBehavior: Flickable.StopAtBounds

    ColumnLayout {
        id: column
        x: Math.max(24, (root.width - width) / 2)
        y: 24
        width: Math.min(root.width - 48, 760)
        spacing: 14

        Label {
            visible: root.title !== ""
            text: root.title
            font.pixelSize: Theme.fontSize + 10
            font.weight: Font.DemiBold
        }
        ColumnLayout {
            id: body
            Layout.fillWidth: true
            spacing: 14
        }
    }

    // Полоска прокрутки, только когда есть куда прокручивать
    Rectangle {
        parent: root
        visible: root.visibleArea.heightRatio < 1
        anchors.right: parent.right
        anchors.rightMargin: 4
        y: root.visibleArea.yPosition * root.height
        width: 4
        height: root.visibleArea.heightRatio * root.height
        radius: 2
        color: Theme.line
    }
}

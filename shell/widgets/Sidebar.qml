import QtQuick
import qs.services

// Список разделов слева. В узком окне остаются только значки
Rectangle {
    id: root
    property var pages: []
    property string current
    readonly property bool narrow: parent.width < 820

    width: narrow ? 60 : 210
    color: Theme.surface

    ListView {
        anchors.fill: parent
        anchors.margins: 8
        clip: true
        spacing: 2
        boundsBehavior: Flickable.StopAtBounds
        model: root.pages

        delegate: Clickable {
            id: row
            required property var modelData
            readonly property bool chosen: modelData.id === root.current
            width: ListView.view.width
            height: 42
            active: chosen
            onClicked: root.current = modelData.id

            Icon {
                id: picture
                x: 13
                anchors.verticalCenter: parent.verticalCenter
                name: row.modelData.icon
                color: row.chosen ? Theme.accent : Theme.text
            }
            Label {
                visible: !root.narrow
                anchors { left: picture.right; leftMargin: 12; right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                text: row.modelData.name
                font.weight: row.chosen ? Font.DemiBold : Font.Normal
            }
        }
    }
}

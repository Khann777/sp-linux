import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

ColumnLayout {
    spacing: 6

    Label {
        visible: !Audio.ready
        text: "Нет устройств для звука"
        color: Theme.dim
        Layout.margins: 10
    }

    RowLayout {
        visible: Audio.ready
        spacing: 8

        BarButton {
            icon: Audio.icon
            onClicked: Audio.toggleMute()
        }

        // Ползунок громкости
        Item {
            id: slider
            Layout.fillWidth: true
            implicitHeight: 32
            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width
                height: 6
                radius: 3
                color: Theme.hover
                Rectangle {
                    width: parent.width * Math.min(1, Audio.volume)
                    height: parent.height
                    radius: 3
                    color: Audio.muted ? Theme.dim : Theme.accent
                }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onPressed: event => Audio.setVolume(event.x / width)
                onPositionChanged: event => Audio.setVolume(event.x / width)
                onWheel: event => Audio.setVolume(Audio.volume + event.angleDelta.y / 120 * 0.05)
            }
        }

        Label {
            text: Math.round(Audio.volume * 100) + "%"
            horizontalAlignment: Text.AlignRight
            Layout.preferredWidth: 44
        }
    }

    // Выбор устройства, только если их несколько
    Repeater {
        model: Audio.outputs.length > 1 ? Audio.outputs : []
        ListRow {
            required property var modelData
            label: modelData.description || modelData.name
            labelColor: modelData === Audio.sink ? Theme.accent : Theme.text
            onClicked: Audio.select(modelData)
        }
    }
}

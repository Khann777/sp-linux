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

        Slider {
            value: Audio.volume
            off: Audio.muted
            onMoved: value => Audio.setVolume(value)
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

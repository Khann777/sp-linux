import Quickshell.Services.Pipewire
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

Page {
    title: "Звук"

    PwObjectTracker { objects: [Audio.source, ...Audio.players] }

    // Громкость и список устройств: одинаково для колонок и микрофона
    component Device: Card {
        id: device
        property var node
        property var all: []
        property string iconName
        property string empty
        signal selected(var node)

        Label {
            visible: device.all.length === 0
            text: device.empty
            color: Theme.dim
        }
        RowLayout {
            visible: device.node?.audio ? true : false
            spacing: 8
            BarButton {
                icon: device.iconName
                active: device.node?.audio?.muted ?? false
                onClicked: device.node.audio.muted = !device.node.audio.muted
            }
            Slider {
                value: device.node?.audio?.volume ?? 0
                off: device.node?.audio?.muted ?? false
                onMoved: value => { device.node.audio.muted = false; device.node.audio.volume = value; }
            }
            Label {
                text: Math.round((device.node?.audio?.volume ?? 0) * 100) + "%"
                horizontalAlignment: Text.AlignRight
                Layout.preferredWidth: 48
            }
        }
        Repeater {
            model: device.all
            ListRow {
                required property var modelData
                icon: modelData === device.node ? "check" : ""
                label: modelData.description || modelData.name
                labelColor: modelData === device.node ? Theme.accent : Theme.text
                onClicked: device.selected(modelData)
            }
        }
    }

    Device {
        title: "Куда выводить звук"
        node: Audio.sink
        all: Audio.outputs
        iconName: Audio.icon
        empty: "Нет устройств для звука"
        onSelected: node => Audio.select(node)
    }
    Device {
        title: "Микрофон"
        node: Audio.source
        all: Audio.inputs
        iconName: "mic"
        empty: "Микрофон не найден"
        onSelected: node => Audio.selectInput(node)
    }
    Card {
        title: "Программы"
        note: Audio.players.length === 0 ? "Здесь появятся программы, которые играют звук" : ""
        Repeater {
            model: Audio.players
            RowLayout {
                id: player
                required property var modelData
                readonly property string app: modelData.properties["application.name"] ?? modelData.description ?? modelData.name
                spacing: 12
                Label {
                    text: Apps.find(player.app)?.name ?? player.app
                    Layout.preferredWidth: 180
                }
                Slider {
                    value: player.modelData.audio?.volume ?? 0
                    onMoved: value => { if (player.modelData.audio) player.modelData.audio.volume = value; }
                }
            }
        }
    }
}

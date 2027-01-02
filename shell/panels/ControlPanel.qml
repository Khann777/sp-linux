import Quickshell
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Пункт управления: звук, сеть, вид, питание
ColumnLayout {
    id: root
    spacing: 12
    property bool showNetworks: false

    SoundPanel { Layout.fillWidth: true }

    ListRow {
        icon: Net.icon
        label: "Сеть"
        note: Net.wiredConnected ? "кабель" : Net.activeWifi?.name ?? "нет подключения"
        active: root.showNetworks
        onClicked: root.showNetworks = !root.showNetworks
    }
    // Список создаётся при раскрытии: только тогда Wi-Fi ищет сети
    Loader {
        Layout.fillWidth: true
        active: root.showNetworks
        visible: active
        source: "NetworkPanel.qml"
    }

    RowLayout {
        spacing: 8
        Tile {
            icon: "moon"
            label: "Тёмная тема"
            on: Settings.dark
            onClicked: Settings.dark = !Settings.dark
        }
        Tile {
            icon: "bell-off"
            label: "Тишина"
            on: Settings.quiet
            onClicked: Settings.quiet = !Settings.quiet
        }
    }

    RowLayout {
        spacing: 4
        Label {
            text: "Цвет"
            color: Theme.dim
            Layout.fillWidth: true
        }
        Repeater {
            model: Object.keys(Theme.accents)
            Swatch {
                required property string modelData
                tint: Theme.accentOf(modelData)
                chosen: Settings.accent === modelData
                onClicked: Settings.accent = modelData
            }
        }
    }
    RowLayout {
        spacing: 4
        Label {
            text: "Размер текста"
            color: Theme.dim
            Layout.fillWidth: true
        }
        Repeater {
            model: [13, 14, 16]
            Clickable {
                id: sizeButton
                required property int modelData
                implicitWidth: 36
                implicitHeight: 36
                active: Settings.textSize === modelData
                onClicked: Settings.textSize = modelData
                Label {
                    anchors.centerIn: parent
                    text: "А"
                    font.pixelSize: sizeButton.modelData + 2
                    color: sizeButton.active ? Theme.accent : Theme.text
                    font.weight: Font.DemiBold
                }
            }
        }
    }

    ListRow {
        icon: "app"
        label: "Все настройки"
        note: Hotkeys.show(Hotkeys.combo("settings"))
        onClicked: { Panels.close(); Updates.open(""); }
    }
    ListRow {
        icon: "speed"
        label: "Что грузит компьютер"
        note: Hotkeys.show(Hotkeys.combo("monitor"))
        onClicked: { Panels.close(); Apps.launch(Apps.find("sp-monitor")); }
    }
    Rectangle {
        Layout.fillWidth: true
        implicitHeight: 1
        color: Theme.line
    }
    PowerPanel { Layout.fillWidth: true }
}

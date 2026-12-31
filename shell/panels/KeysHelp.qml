import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Подсказка по клавишам. Список общий с Hyprland: packages/sp-shell/files/keys.conf
ColumnLayout {
    spacing: 14

    Label {
        text: "Горячие клавиши"
        font.weight: Font.DemiBold
        font.pixelSize: Theme.fontSize + 4
    }
    Label {
        text: "SUPER - клавиша с логотипом Windows"
        color: Theme.dim
    }
    GridLayout {
        columns: 2
        columnSpacing: 32
        rowSpacing: 18
        Repeater {
            model: Hotkeys.groups
            ColumnLayout {
                id: group
                required property var modelData
                Layout.alignment: Qt.AlignTop
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                spacing: 6
                Label {
                    text: group.modelData.name
                    color: Theme.accent
                    font.weight: Font.DemiBold
                }
                Repeater {
                    model: group.modelData.items
                    RowLayout {
                        id: line
                        required property var modelData
                        spacing: 12
                        Label {
                            Layout.preferredWidth: 220
                            text: Hotkeys.show(line.modelData.combo)
                            font.weight: Font.DemiBold
                        }
                        Label {
                            Layout.fillWidth: true
                            text: line.modelData.title
                            color: Theme.dim
                        }
                    }
                }
            }
        }
    }
}

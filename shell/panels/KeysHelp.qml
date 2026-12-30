import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Подсказка по клавишам. Меняешь hyprland.lua, поправь и здесь, и docs/keys.md
ColumnLayout {
    spacing: 14
    readonly property var groups: [
        ["Программы", [
            ["SUPER", "меню и поиск"], ["SUPER + Enter", "терминал"],
            ["SUPER + B", "браузер"], ["SUPER + E", "файлы"]
        ]],
        ["Окна", [
            ["SUPER + Q", "закрыть"], ["SUPER + F", "на весь экран"],
            ["SUPER + стрелки", "к соседнему окну"], ["SUPER + SHIFT + стрелки", "передвинуть"],
            ["SUPER + левая кнопка", "тянуть мышью"], ["SUPER + правая кнопка", "менять размер"],
            ["ALT + Tab", "следующее окно"], ["SUPER + V", "одно окно: обычное или плитка"]
        ]],
        ["Столы и мониторы", [
            ["SUPER + 1...7", "перейти на стол"], ["SUPER + SHIFT + 1...7", "перенести окно на стол"],
            ["SUPER + колесо", "соседний стол"], ["SUPER + Tab", "обзор столов"],
            ["SUPER + T", "весь стол: обычные окна или плитка"], ["SUPER + CTRL + ← →", "на другой монитор"],
            ["SUPER + CTRL + SHIFT + ← →", "перенести окно туда"]
        ]],
        ["Система", [
            ["SUPER + A", "пункт управления"], ["SUPER + N", "уведомления"],
            ["SUPER + L", "заблокировать"], ["ALT + SHIFT", "сменить раскладку"], ["SUPER + /", "эта подсказка"]
        ]]
    ]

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
            model: parent.parent.groups
            ColumnLayout {
                id: group
                required property var modelData
                Layout.alignment: Qt.AlignTop
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                spacing: 6
                Label {
                    text: group.modelData[0]
                    color: Theme.accent
                    font.weight: Font.DemiBold
                }
                Repeater {
                    model: group.modelData[1]
                    RowLayout {
                        id: line
                        required property var modelData
                        spacing: 12
                        Label {
                            Layout.preferredWidth: 220
                            text: line.modelData[0]
                            font.weight: Font.DemiBold
                        }
                        Label {
                            Layout.fillWidth: true
                            text: line.modelData[1]
                            color: Theme.dim
                        }
                    }
                }
            }
        }
    }
}

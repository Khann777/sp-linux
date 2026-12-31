import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland
import QtQuick
import qs.services
import qs.widgets

// Верхняя панель: столы слева, часы в центре, уведомления и пункт управления справа.
// Программы живут в доке (Dock.qml).
PanelWindow {
    id: bar
    anchors { top: true; left: true; right: true }
    implicitHeight: Theme.barHeight
    color: Theme.background
    WlrLayershell.namespace: "sp-bar"

    readonly property var monitor: Hyprland.monitorFor(screen)
    readonly property var workspace: monitor?.activeWorkspace ?? null

    // Маленький экран или крупный масштаб: оставляем часы без даты и кнопку без подписи
    readonly property bool narrow: width < 900

    function toggle(name: string): void {
        Panels.toggle(name, screen.name);
    }
    function isOpen(name: string): bool {
        return Panels.current === name && Panels.screenName === screen.name;
    }

    Row {
        anchors { left: parent.left; leftMargin: 6; verticalCenter: parent.verticalCenter }
        spacing: 4

        BarButton {
            icon: "logo"
            active: bar.isOpen("launcher")
            onClicked: bar.toggle("launcher")
        }

        // Занятые столы этого монитора и тот, что открыт сейчас. Все семь видны в обзоре.
        // Скрытые столы Hyprland имеют отрицательный номер.
        Repeater {
            model: Hyprland.workspaces.values.filter(ws => ws.id > 0 && ws.monitor === bar.monitor).sort((a, b) => a.id - b.id)

            Clickable {
                id: desk
                required property var modelData
                implicitHeight: Theme.barHeight - 8
                implicitWidth: implicitHeight
                color: modelData.active ? Theme.accent : hovered ? Theme.hover : "transparent"
                // Рамка: стол пришёл с отключённого монитора и вернётся на него
                border.width: Desks.isGuest(modelData, bar.monitor) ? 1 : 0
                border.color: Theme.dim
                onClicked: modelData.active ? bar.toggle("overview") : Desks.open(modelData.id)
                wheelUsed: true
                onWheel: steps => Desks.step(steps > 0 ? -1 : 1)

                Label {
                    anchors.centerIn: parent
                    text: Desks.number(desk.modelData)
                    color: desk.modelData.active ? Theme.accentText : desk.modelData.urgent ? Theme.danger : Theme.dim
                    font.weight: Font.DemiBold
                }
            }
        }

        BarButton {
            icon: "desks"
            active: bar.isOpen("overview")
            onClicked: bar.toggle("overview")
        }
        // Как стоят окна на этом столе: обычные или плитка
        BarButton {
            icon: Desks.isFree(bar.workspace) ? "free" : "tile"
            onClicked: Desks.toggleMode(bar.monitor)
        }
    }

    Label {
        anchors.centerIn: parent
        // Язык интерфейса, а не региональный формат: они могут отличаться
        text: Qt.locale(Quickshell.env("LANG") ?? "").toString(clock.date, bar.narrow ? "HH:mm" : "ddd, d MMMM   HH:mm")
        font.weight: Font.DemiBold

        SystemClock {
            id: clock
            precision: SystemClock.Minutes
        }
    }

    Row {
        anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
        spacing: 2

        BarButton {
            visible: Apps.installer !== null
            icon: "install"
            label: bar.narrow ? "" : "Установить"
            onClicked: Apps.launch(Apps.installer)
        }
        // Загружен снимок: решить, оставить ли его
        BarButton {
            visible: Updates.trying
            icon: "history"
            label: bar.narrow ? "" : "Это снимок"
            onClicked: Updates.open("restore")
        }
        BarButton {
            visible: Updates.count > 0
            icon: "update"
            label: String(Updates.count)
            onClicked: Updates.open("updates")
        }
        BarButton {
            visible: Keyboard.label !== ""
            label: Keyboard.label
            onClicked: Keyboard.next()
        }
        BarButton {
            icon: Settings.quiet ? "bell-off" : "bell"
            label: Notes.all.length > 0 ? String(Notes.all.length) : ""
            active: bar.isOpen("notifications")
            onClicked: bar.toggle("notifications")
        }
        // Пункт управления: звук, сеть, тема, питание
        Clickable {
            implicitHeight: Theme.barHeight - 8
            implicitWidth: states.implicitWidth + 20
            active: bar.isOpen("control")
            onClicked: bar.toggle("control")
            wheelUsed: true
            onWheel: steps => Audio.setVolume(Audio.volume + steps * 0.05)

            Row {
                id: states
                anchors.centerIn: parent
                spacing: 10
                Icon { name: Net.icon }
                Icon { name: Audio.icon }
                Icon { name: "power" }
            }
        }
    }
}

import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland
import QtQuick
import qs.services
import qs.widgets

// Обзор: все столы всех мониторов. Нажатие открывает стол или окно,
// окно можно перетащить на другой стол. Снимки окон делаются один раз при открытии.
Item {
    id: root
    readonly property var monitors: [...Hyprland.monitors.values].sort((a, b) => a.x - b.x)
    readonly property int columns: monitors.length > 1 ? 3 : 4
    property var dragged: null

    // Размер карточки стола: чтобы все столы всех мониторов поместились на экран
    readonly property int between: 48
    readonly property int gap: 14
    readonly property int rows: Math.ceil(Desks.count / columns)
    readonly property real sideWidth: (Math.min(width - 32, 1800) - between * (monitors.length - 1)) / Math.max(1, monitors.length)
    readonly property real cardWidth: Math.min((sideWidth - gap * (columns - 1)) / columns, (height - 100) / rows * 1.6 - gap)

    function title(index: int): string {
        if (monitors.length === 1)
            return "Столы";
        if (monitors.length === 2 && monitors[0].x !== monitors[1].x)
            return index === 0 ? "Левый монитор" : "Правый монитор";
        return `Монитор ${index + 1}`;
    }

    // Размеры и масштаб мониторов Hyprland сам не присылает, поэтому спрашиваем при открытии
    Component.onCompleted: { Hyprland.refreshMonitors(); Hyprland.refreshToplevels(); forceActiveFocus(); }
    Keys.onPressed: event => {
        const n = event.key - Qt.Key_0;
        if (n >= 1 && n <= Desks.count) {
            openDesk(Desks.idOf(Hyprland.focusedMonitor, n));
            event.accepted = true;
        }
    }

    function openDesk(id: int): void {
        Panels.close();
        Desks.open(id);
    }

    Row {
        anchors.centerIn: parent
        spacing: root.between

        Repeater {
            model: root.monitors

            Column {
                id: side
                required property var modelData
                required property int index
                spacing: 14

                Label {
                    text: root.title(side.index)
                    font.pixelSize: Theme.fontSize + 6
                    font.weight: Font.DemiBold
                }

                Grid {
                    columns: root.columns
                    spacing: root.gap

                    Repeater {
                        model: Desks.count

                        Rectangle {
                            id: desk
                            required property int index
                            readonly property int deskId: Desks.idOf(side.modelData, index + 1)
                            readonly property bool open: side.modelData.activeWorkspace?.id === deskId
                            // Размер монитора в тех же единицах, что и координаты окон
                            readonly property real monitorWidth: side.modelData.width / side.modelData.scale
                            readonly property real ratio: width / monitorWidth
                            readonly property var windows: Hyprland.toplevels.values.filter(window => window.workspace?.id === deskId)

                            width: root.cardWidth
                            height: width * side.modelData.height / side.modelData.width
                            radius: Theme.radius
                            color: drop.containsDrag ? Theme.hover : Theme.surface
                            border.width: open || drop.containsDrag ? 2 : 1
                            border.color: open || drop.containsDrag ? Theme.accent : Theme.line
                            // Перетаскиваемое окно должно быть поверх соседних столов
                            z: windows.includes(root.dragged) ? 1 : 0

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.openDesk(desk.deskId)
                            }
                            DropArea {
                                id: drop
                                anchors.fill: parent
                                onDropped: {
                                    if (root.dragged && !desk.windows.includes(root.dragged))
                                        Desks.moveWindow(root.dragged.address, desk.deskId);
                                }
                            }

                            Repeater {
                                model: ScriptModel { values: desk.windows }

                                Item {
                                    id: window
                                    required property var modelData
                                    readonly property var at: modelData.lastIpcObject.at ?? [0, 0]
                                    readonly property var size: modelData.lastIpcObject.size ?? [0, 0]
                                    readonly property real homeX: (at[0] - side.modelData.x) * desk.ratio
                                    readonly property real homeY: (at[1] - side.modelData.y) * desk.ratio
                                    x: homeX
                                    y: homeY
                                    z: grab.drag.active ? 1 : 0
                                    width: size[0] * desk.ratio
                                    height: size[1] * desk.ratio
                                    Drag.active: grab.drag.active
                                    Drag.hotSpot: Qt.point(width / 2, height / 2)

                                    Rectangle {
                                        anchors.fill: parent
                                        anchors.margins: 1
                                        radius: 5
                                        color: Theme.hover
                                        border.width: 1
                                        border.color: grab.containsMouse ? Theme.accent : Theme.line

                                        ScreencopyView {
                                            anchors.fill: parent
                                            anchors.margins: 1
                                            captureSource: window.modelData.wayland
                                        }
                                        AppIcon {
                                            anchors.centerIn: parent
                                            entry: Apps.find(window.modelData.wayland?.appId ?? "")
                                            size: Math.min(36, parent.height * 0.6)
                                        }
                                    }
                                    MouseArea {
                                        id: grab
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        drag.target: parent
                                        drag.onActiveChanged: if (drag.active) root.dragged = window.modelData
                                        onReleased: {
                                            if (!drag.active)
                                                return;
                                            window.Drag.drop();
                                            root.dragged = null;
                                            window.x = Qt.binding(() => window.homeX);
                                            window.y = Qt.binding(() => window.homeY);
                                            settled.restart();
                                        }
                                        onClicked: {
                                            Panels.close();
                                            window.modelData.wayland?.activate();
                                        }
                                    }
                                }
                            }

                            Label {
                                anchors { left: parent.left; bottom: parent.bottom; margins: 8 }
                                visible: desk.windows.length === 0
                                text: desk.index + 1
                                color: desk.open ? Theme.accent : Theme.dim
                                font.pixelSize: Theme.fontSize + 6
                                font.weight: Font.DemiBold
                            }
                        }
                    }
                }
            }
        }
    }

    // После переноса Hyprland расставляет окна заново, узнаём новые места
    Timer {
        id: settled
        interval: 150
        onTriggered: Hyprland.refreshToplevels()
    }
}

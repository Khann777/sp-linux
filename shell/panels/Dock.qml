import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland
import QtQuick
import qs.services
import qs.widgets

// Док: закреплённые и открытые программы. Ширина ровно по значкам.
// Спрятан, пока мышь не дойдёт до нижнего края под ним. На пустом столе виден сразу:
// там он ничему не мешает.
PanelWindow {
    id: dock
    anchors.bottom: true
    // Запас сверху нужен подписи и меню. Он прозрачный и нажатия не перехватывает.
    implicitWidth: Math.max(body.width, 260)
    implicitHeight: 280
    color: "transparent"
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Top
    WlrLayershell.namespace: "sp-dock"

    readonly property var workspace: Hyprland.monitorFor(screen)?.activeWorkspace ?? null
    readonly property bool emptyDesk: (workspace?.toplevels.values.length ?? 0) === 0
    property bool near: false
    property var menuFor: null
    readonly property bool shown: near || emptyDesk
    onShownChanged: if (!shown) menuFor = null

    mask: Region {
        item: dock.shown ? body : edge
        Region { item: menu.visible ? menu : null }
    }

    // Уводя мышь, легко на миг соскользнуть с дока, поэтому прячем не сразу
    Timer {
        id: leave
        interval: 350
        onTriggered: { dock.near = false; dock.menuFor = null; }
    }

    // Полоска у края, которая ловит мышь, пока док спрятан
    Item {
        id: edge
        anchors { bottom: parent.bottom; horizontalCenter: parent.horizontalCenter }
        width: body.width
        height: 3
    }

    HoverHandler {
        onHoveredChanged: {
            if (hovered) {
                leave.stop();
                dock.near = true;
            } else {
                leave.restart();
            }
        }
    }

    Rectangle {
        id: body
        anchors.horizontalCenter: parent.horizontalCenter
        y: dock.shown ? parent.height - height - Theme.gap : parent.height
        width: row.width + 16
        height: 60
        radius: 18
        color: Theme.surface
        border.width: 1
        border.color: Theme.line
        Behavior on y { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }

        Row {
            id: row
            anchors.centerIn: parent
            spacing: 4

            Repeater {
                model: ScriptModel {
                    values: Tasks.items
                    objectProp: "id"
                }

                Clickable {
                    id: button
                    required property var modelData
                    readonly property bool focused: modelData.windows.some(window => window.activated)
                    implicitWidth: 48
                    implicitHeight: 48
                    radius: 12
                    buttons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
                    active: dock.menuFor?.id === modelData.id
                    onHoveredChanged: if (hovered) dock.hint = this; else if (dock.hint === this) dock.hint = null
                    Component.onDestruction: if (dock.hint === this) dock.hint = null
                    onPressed: which => {
                        if (which === Qt.RightButton) {
                            dock.menuX = mapToItem(null, width / 2, 0).x;
                            dock.menuFor = dock.menuFor?.id === modelData.id ? null : modelData;
                            return;
                        }
                        dock.menuFor = null;
                        if (which === Qt.MiddleButton)
                            Tasks.start(modelData);
                        else
                            Tasks.activate(modelData);
                    }

                    AppIcon {
                        anchors.centerIn: parent
                        anchors.verticalCenterOffset: -2
                        entry: button.modelData.entry
                        size: 34
                    }
                    // Черта под открытой программой, длинная у той, с которой работают
                    Rectangle {
                        anchors { bottom: parent.bottom; bottomMargin: 1; horizontalCenter: parent.horizontalCenter }
                        visible: button.modelData.windows.length > 0
                        width: button.focused ? 18 : 6
                        height: 3
                        radius: 1.5
                        color: button.focused ? Theme.accent : Theme.dim
                    }
                }
            }
        }
    }

    property var hint: null
    property real menuX: 0

    // Название программы под мышью
    Rectangle {
        visible: dock.hint !== null && dock.menuFor === null && dock.shown
        x: visible ? Math.max(0, Math.min(dock.width - width, dock.hint.mapToItem(null, dock.hint.width / 2, 0).x - width / 2)) : 0
        y: body.y - height - 6
        width: Math.min(name.implicitWidth + 20, dock.width)
        height: 28
        radius: 8
        color: Theme.surface
        border.width: 1
        border.color: Theme.line
        Label {
            id: name
            anchors.centerIn: parent
            width: Math.min(implicitWidth, parent.width - 16)
            text: dock.hint?.modelData?.entry?.name ?? dock.hint?.modelData?.id ?? ""
        }
    }

    Rectangle {
        id: menu
        visible: dock.menuFor !== null && dock.shown
        x: Math.max(0, Math.min(dock.width - width, dock.menuX - width / 2))
        y: body.y - height - 6
        width: 230
        height: lines.implicitHeight + 12
        radius: Theme.radius + 2
        color: Theme.surface
        border.width: 1
        border.color: Theme.line

        Column {
            id: lines
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 6 }

            ListRow {
                width: parent.width
                visible: dock.menuFor?.entry ? true : false
                icon: "plus"
                label: "Новое окно"
                onClicked: { Tasks.start(dock.menuFor); dock.menuFor = null; }
            }
            ListRow {
                width: parent.width
                visible: dock.menuFor?.entry ? true : false
                icon: "pin"
                label: Settings.pinned.includes(dock.menuFor?.id) ? "Открепить" : "Закрепить"
                onClicked: { Settings.togglePinned(dock.menuFor.id); dock.menuFor = null; }
            }
            ListRow {
                width: parent.width
                visible: (dock.menuFor?.windows.length ?? 0) > 0
                icon: "close"
                label: (dock.menuFor?.windows.length ?? 0) > 1 ? "Закрыть все окна" : "Закрыть"
                onClicked: { Tasks.closeAll(dock.menuFor); dock.menuFor = null; }
            }
        }
    }
}

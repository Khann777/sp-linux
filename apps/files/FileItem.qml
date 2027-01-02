import Quickshell
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets
import "../Units.js" as Units

// Файл или папка: плитка с картинкой или строка списка
Item {
    id: root
    required property var modelData
    required property int index
    property var view
    readonly property bool row: view.list
    readonly property bool chosen: view.chosen[modelData.key] ?? false
    readonly property bool picture: modelData.kind.startsWith("image/") && !["image/x-xcf", "image/vnd.adobe.photoshop", "image/heif", "image/avif"].includes(modelData.kind) && modelData.size < 60 * 1024 * 1024

    opacity: modelData.hidden || view.isCut(modelData.path) ? 0.55 : 1

    Rectangle {
        anchors { fill: parent; margins: root.row ? 1 : 3 }
        radius: Theme.radius - 2
        color: root.chosen || zone.containsDrag ? Theme.hover : mouse.containsMouse ? Qt.alpha(Theme.hover, 0.5) : "transparent"
        border.width: root.view.cursor === root.index && root.view.activeFocus ? 1 : 0
        border.color: Theme.accent
    }

    component Picture: Item {
        property int size
        implicitWidth: size
        implicitHeight: size
        Image {
            id: thumb
            anchors.fill: parent
            visible: status === Image.Ready
            source: root.picture ? root.view.url(root.modelData.path) : ""
            sourceSize: Qt.size(parent.size * 2, parent.size * 2)
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            autoTransform: true
        }
        Image {
            anchors.fill: parent
            visible: !thumb.visible
            source: Quickshell.iconPath(root.modelData.folder ? root.view.folderIcon(root.modelData.path) : root.modelData.icon, "application-x-generic")
            sourceSize: Qt.size(parent.size * 2, parent.size * 2)
            fillMode: Image.PreserveAspectFit
        }
        Icon { visible: root.modelData.link ? true : false; anchors { right: parent.right; bottom: parent.bottom } name: "forward"; size: 14; color: Theme.accent }
    }

    Loader {
        anchors { fill: parent; margins: root.row ? 0 : 8 }
        sourceComponent: root.row ? line : tile
    }
    Component {
        id: tile
        ColumnLayout {
            spacing: 6
            Picture { size: 64; Layout.alignment: Qt.AlignHCenter; Layout.topMargin: 4 }
            Label {
                Layout.fillWidth: true
                Layout.fillHeight: true
                text: root.modelData.name
                textFormat: Text.PlainText
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignTop
                wrapMode: Text.Wrap
                maximumLineCount: 2
                font.pixelSize: Theme.fontSize - 1
            }
        }
    }
    Component {
        id: line
        RowLayout {
            spacing: 12
            Picture { size: 24; Layout.leftMargin: 10 }
            Label { Layout.fillWidth: true; text: root.modelData.name; textFormat: Text.PlainText }
            Label { visible: text !== "" && root.width > 560; Layout.maximumWidth: 260; text: root.modelData.place ?? ""; textFormat: Text.PlainText; color: Theme.dim; elide: Text.ElideMiddle }
            Label { visible: root.width > 420; Layout.preferredWidth: 130; text: root.view.when(root.modelData); color: Theme.dim }
            Label { Layout.preferredWidth: 80; Layout.rightMargin: 12; horizontalAlignment: Text.AlignRight; text: root.modelData.folder ? "" : Units.size(root.modelData.size); color: Theme.dim }
        }
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
        property point from
        property bool handled: false
        onPressed: event => {
            from = Qt.point(event.x, event.y);
            root.view.forceActiveFocus();
            // Нажали на уже выбранный: может быть, сейчас потянут все сразу
            handled = !root.chosen || event.modifiers !== Qt.NoModifier;
            if (handled)
                root.view.pick(root.index, event.modifiers);
        }
        onPositionChanged: event => {
            if (!(pressedButtons & Qt.LeftButton) || drag.active || Math.hypot(event.x - from.x, event.y - from.y) < 10)
                return;
            handled = true;
            root.view.startDrag();
        }
        onClicked: event => {
            if (event.button === Qt.RightButton) {
                const at = mapToItem(root.view.window, event.x, event.y);
                root.view.itemMenu(at.x, at.y);
            } else if (event.button === Qt.MiddleButton) {
                if (root.modelData.folder)
                    root.view.openTab(root.modelData.path);
            } else if (!handled) {
                root.view.pick(root.index, Qt.NoModifier);
            }
        }
        onDoubleClicked: event => { if (event.button === Qt.LeftButton && event.modifiers === Qt.NoModifier) root.view.open(root.modelData); }
    }
    DropArea {
        id: zone
        anchors.fill: parent
        enabled: root.modelData.folder && !root.view.trash && !(root.chosen && root.view.dragging)
        keys: ["text/uri-list"]
        onDropped: drop => root.view.dropped(drop, root.modelData.path, zone)
    }
}

import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Где мы сейчас: каждая папка пути - кнопка. Нажатие на пустое место открывает путь как текст
Rectangle {
    id: root
    property string path
    property string home
    property bool editing: false
    signal opened(string path)
    signal dropped(var drop, string path, var area)

    readonly property var parts: {
        if (path === "trash:")
            return [{ name: "Корзина", path: "trash:" }];
        const inside = home !== "" && (path === home || path.startsWith(home + "/"));
        const parts = [inside ? { name: "Домашняя папка", path: home } : { name: "Компьютер", path: "/" }];
        let place = inside ? home : "";
        for (const name of path.slice(inside ? home.length : 0).split("/").filter(name => name)) {
            place += "/" + name;
            parts.push({ name, path: place });
        }
        return parts;
    }
    function edit(): void {
        if (path === "trash:")
            return;
        input.text = path;
        editing = true;
        input.forceActiveFocus();
        input.selectAll();
    }

    Layout.fillWidth: true
    implicitHeight: 38
    radius: Theme.radius - 2
    color: Theme.surface
    border.width: editing ? 1 : 0
    border.color: Theme.accent
    clip: true

    MouseArea { anchors.fill: parent; cursorShape: Qt.IBeamCursor; onClicked: root.edit() }
    ListView {
        id: row
        visible: !root.editing
        anchors { fill: parent; margins: 3 }
        orientation: ListView.Horizontal
        interactive: contentWidth > width
        model: root.parts
        // Длинный путь: видно конец, начало можно прокрутить
        onCountChanged: Qt.callLater(positionViewAtEnd)
        delegate: Row {
            id: part
            required property var modelData
            required property int index
            height: 32
            Icon { visible: part.index > 0; anchors.verticalCenter: parent.verticalCenter; name: "forward"; size: 12; color: Theme.dim }
            Clickable {
                width: Math.min(220, words.implicitWidth + 18)
                height: 32
                active: zone.containsDrag
                onClicked: root.opened(part.modelData.path)
                Label {
                    id: words
                    anchors { fill: parent; leftMargin: 9; rightMargin: 9 }
                    text: part.modelData.name
                    textFormat: Text.PlainText
                    font.weight: part.index === row.count - 1 ? Font.DemiBold : Font.Normal
                }
                DropArea { id: zone; anchors.fill: parent; keys: ["text/uri-list"]; onDropped: drop => root.dropped(drop, part.modelData.path, zone) }
            }
        }
    }
    TextInput {
        id: input
        visible: root.editing
        anchors { fill: parent; leftMargin: 12; rightMargin: 12 }
        verticalAlignment: TextInput.AlignVCenter
        clip: true
        color: Theme.text
        selectionColor: Theme.accent
        selectedTextColor: Theme.accentText
        font.family: Theme.font
        font.pixelSize: Theme.fontSize
        Keys.onEscapePressed: root.editing = false
        onActiveFocusChanged: if (!activeFocus) root.editing = false
        onAccepted: {
            const typed = text.trim().replace(/^~(?=\/|$)/, root.home);
            root.editing = false;
            if (typed.startsWith("/"))
                root.opened(typed.length > 1 ? typed.replace(/\/+$/, "") : typed);
        }
    }
}

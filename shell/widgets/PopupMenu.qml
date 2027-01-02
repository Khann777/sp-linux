import QtQuick
import QtQuick.Layouts
import qs.services

// Меню у курсора. items: [{ label, icon, note, run, danger, on }], null - черта между группами
Item {
    id: root
    property var items: []
    signal closed

    function open(x: real, y: real, list: var): void {
        // Две черты подряд или черта с краю не нужны
        items = list.filter((item, index) => item !== undefined).filter((item, index, all) => item !== null || (index > 0 && index < all.length - 1 && all[index - 1] !== null));
        box.x = Math.max(6, Math.min(x, width - box.width - 6));
        box.y = Math.max(6, Math.min(y, height - box.height - 6));
        visible = true;
        forceActiveFocus();
    }
    function close(): void {
        if (!visible)
            return;
        visible = false;
        closed();
    }

    anchors.fill: parent
    visible: false
    z: 15
    Keys.onEscapePressed: close()

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onPressed: root.close()
        onWheel: event => event.accepted = true
    }
    Rectangle {
        id: box
        width: 270
        height: column.height + 12
        radius: Theme.radius + 2
        color: Theme.surface
        border.width: 1
        border.color: Theme.line

        Column {
            id: column
            x: 6
            y: 6
            width: parent.width - 12
            Repeater {
                model: root.items
                Item {
                    id: line
                    required property var modelData
                    width: column.width
                    height: modelData ? 34 : 9
                    Rectangle { visible: !line.modelData; anchors.centerIn: parent; width: parent.width - 12; height: 1; color: Theme.line }
                    Clickable {
                        visible: line.modelData ? true : false
                        anchors.fill: parent
                        onClicked: { const run = line.modelData.run; root.close(); run(); }
                        RowLayout {
                            anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
                            spacing: 10
                            Icon { name: line.modelData?.on ? "check" : line.modelData?.icon ?? ""; size: 16; color: line.modelData?.danger ? Theme.danger : Theme.dim; opacity: name ? 1 : 0 }
                            Label { Layout.fillWidth: true; text: line.modelData?.label ?? ""; textFormat: Text.PlainText; color: line.modelData?.danger ? Theme.danger : Theme.text }
                            Label { visible: text !== ""; text: line.modelData?.note ?? ""; color: Theme.dim; font.pixelSize: Theme.fontSize - 2 }
                        }
                    }
                }
            }
        }
    }
}

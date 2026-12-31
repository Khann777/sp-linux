import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Меню программ: печатаешь название, Enter запускает
ColumnLayout {
    id: root
    spacing: 10
    readonly property var results: Apps.search(field.text)

    function launch(entry: var): void {
        if (!entry)
            return;
        Panels.close();
        Apps.launch(entry);
    }

    Field {
        id: field
        icon: "search"
        placeholder: "Найти программу"
        focus: true
        onTextChanged: list.currentIndex = 0
        onAccepted: root.launch(root.results[list.currentIndex])
        Component.onCompleted: input.forceActiveFocus()
        Keys.onDownPressed: list.incrementCurrentIndex()
        Keys.onUpPressed: list.decrementCurrentIndex()
    }

    ListView {
        id: list
        Layout.fillWidth: true
        Layout.fillHeight: true
        implicitHeight: Math.min(count, 9) * 48
        clip: true
        model: root.results
        boundsBehavior: Flickable.StopAtBounds
        highlightMoveDuration: 0

        delegate: Clickable {
            id: row
            required property var modelData
            required property int index
            width: ListView.view.width
            height: 48
            active: ListView.isCurrentItem
            onClicked: root.launch(modelData)

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 10
                spacing: 12
                AppIcon {
                    entry: row.modelData
                    size: 28
                }
                Label {
                    Layout.fillWidth: true
                    text: row.modelData.name
                }
            }
        }
    }

    Label {
        visible: root.results.length === 0
        text: "Ничего не нашлось"
        color: Theme.dim
    }
}

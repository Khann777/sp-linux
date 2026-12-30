import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Список уведомлений, новые сверху
ColumnLayout {
    spacing: 10

    RowLayout {
        Label {
            Layout.fillWidth: true
            text: "Уведомления"
            font.weight: Font.DemiBold
            font.pixelSize: Theme.fontSize + 3
        }
        BarButton {
            visible: Notes.all.length > 0
            label: "Очистить"
            onClicked: Notes.clear()
        }
        BarButton {
            icon: Settings.quiet ? "bell-off" : "bell"
            onClicked: Settings.quiet = !Settings.quiet
        }
    }
    Label {
        visible: Settings.quiet
        Layout.fillWidth: true
        text: "Тишина включена: новые уведомления не всплывают, но попадают сюда. Срочные всплывут."
        wrapMode: Text.Wrap
        color: Theme.dim
    }
    Label {
        visible: Notes.all.length === 0
        text: "Новых нет"
        color: Theme.dim
        Layout.topMargin: 12
        Layout.bottomMargin: 12
        Layout.alignment: Qt.AlignHCenter
    }
    ListView {
        id: list
        Layout.fillWidth: true
        Layout.fillHeight: true
        implicitHeight: Math.min(contentHeight, 620)
        visible: count > 0
        clip: true
        spacing: 8
        boundsBehavior: Flickable.StopAtBounds
        model: Notes.all
        delegate: NoteCard {
            required property var modelData
            note: modelData
            width: ListView.view.width
            border.width: 1
            border.color: Theme.line
            onClosing: modelData.dismiss()
        }
    }
}

import QtQuick
import QtQuick.Layouts
import qs.services

// Полоса внизу окна: что делает система прямо сейчас и чем закончилось
Rectangle {
    id: root
    visible: System.busy || System.error !== ""
    implicitHeight: visible ? column.implicitHeight + 24 : 0
    color: Theme.surface

    ColumnLayout {
        id: column
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 20 }
        spacing: 8

        RowLayout {
            spacing: 12
            Icon {
                name: System.busy ? "update" : "warning"
                color: System.busy ? Theme.accent : Theme.danger
            }
            Label {
                Layout.fillWidth: true
                text: System.busy ? System.title + (System.text && !System.title.includes(System.text) ? ": " + System.text : "") : System.error
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                maximumLineCount: 6
            }
            Label {
                visible: System.busy && System.percent >= 0
                text: System.percent + "%"
                color: Theme.dim
            }
            Button { visible: System.busy && System.stoppable; label: "Остановить"; onClicked: System.stop() }
            Clickable {
                visible: !System.busy
                implicitWidth: 28
                implicitHeight: 28
                onClicked: System.error = ""
                Icon { anchors.centerIn: parent; name: "close"; size: 14 }
            }
        }
        Rectangle {
            visible: System.busy
            Layout.fillWidth: true
            implicitHeight: 4
            radius: 2
            color: Theme.hover
            Rectangle {
                width: parent.width * (System.percent < 0 ? 0.08 : System.percent / 100)
                height: parent.height
                radius: 2
                color: Theme.accent
            }
        }
    }
}

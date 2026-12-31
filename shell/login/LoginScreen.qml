import Quickshell
import QtQuick
import qs.services
import qs.widgets

// Общий вид экранов входа и блокировки: фон, часы, имя и поле пароля
Item {
    id: root
    property string user
    property string message
    property bool isError: false
    property bool busy: false
    property bool showForm: true
    default property alias extra: footer.data
    signal submit(string password)

    function clear(): void {
        password.text = "";
        password.input.forceActiveFocus();
    }

    Backdrop { anchors.fill: parent }

    SystemClock {
        id: clock
        precision: SystemClock.Minutes
    }
    Column {
        anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: parent.height * 0.1 }
        spacing: 4
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            text: Qt.formatTime(clock.date, "HH:mm")
            font.pixelSize: 88
            font.weight: Font.DemiBold
        }
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            text: Qt.locale(Quickshell.env("LANG") ?? "").toString(clock.date, "dddd, d MMMM")
            font.pixelSize: 20
        }
    }

    Rectangle {
        visible: root.showForm
        anchors.centerIn: parent
        anchors.verticalCenterOffset: parent.height * 0.1
        width: 340
        height: form.implicitHeight + 40
        radius: 20
        color: Theme.surface
        border.width: 1
        border.color: Theme.line

        Column {
            id: form
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 20 }
            spacing: 14
            Label {
                anchors.horizontalCenter: parent.horizontalCenter
                text: root.user
                font.pixelSize: 20
                font.weight: Font.DemiBold
            }
            Field {
                id: password
                width: parent.width
                icon: "lock"
                placeholder: "Пароль"
                echoMode: TextInput.Password
                enabled: !root.busy
                onAccepted: root.submit(text)
                Component.onCompleted: input.forceActiveFocus()
            }
            Label {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                text: root.busy ? "Проверяю" : root.message || "Enter, чтобы войти"
                color: root.isError && !root.busy ? Theme.danger : Theme.dim
            }
        }
    }

    Rectangle {
        anchors.centerIn: footer
        visible: footer.implicitWidth > 0
        width: footer.implicitWidth + 12
        height: footer.implicitHeight + 12
        radius: 14
        color: Theme.surface
        border.width: 1
        border.color: Theme.line
    }
    Row {
        id: footer
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 32 }
        spacing: 4
    }
}

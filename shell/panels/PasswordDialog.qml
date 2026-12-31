import Quickshell
import Quickshell.Services.Polkit
import Quickshell.Wayland
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Запрос пароля администратора. Кто и что просит, решает и проверяет polkit,
// здесь только окно. Пароль уходит сразу в polkit и нигде не хранится.
Scope {
    id: root
    required property var screen
    readonly property var flow: agent.flow

    PolkitAgent { id: agent }

    LazyLoader {
        active: agent.isActive
        PanelWindow {
            screen: root.screen
            anchors { top: true; bottom: true; left: true; right: true }
            color: "#80000000"
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "sp-password"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive

            Rectangle {
                anchors.centerIn: parent
                width: 420
                height: form.implicitHeight + 48
                radius: 20
                color: Theme.surface
                border.width: 1
                border.color: Theme.line

                ColumnLayout {
                    id: form
                    anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 24 }
                    spacing: 14
                    Keys.onEscapePressed: root.flow?.cancelAuthenticationRequest()

                    RowLayout {
                        spacing: 12
                        Icon { name: "shield"; size: 26; color: Theme.accent }
                        Label {
                            Layout.fillWidth: true
                            text: "Нужно ваше согласие"
                            font.pixelSize: Theme.fontSize + 4
                            font.weight: Font.DemiBold
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        text: root.flow?.message ?? ""
                        // Текст приходит от программ, поэтому без разметки
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        maximumLineCount: 6
                    }
                    Field {
                        id: password
                        icon: "lock"
                        placeholder: "Пароль" + (root.flow?.selectedIdentity ? ` (${root.flow.selectedIdentity.displayName || root.flow.selectedIdentity.string})` : "")
                        echoMode: root.flow?.responseVisible ? TextInput.Normal : TextInput.Password
                        enabled: root.flow?.isResponseRequired ?? false
                        onEnabledChanged: if (enabled) input.forceActiveFocus()
                        onAccepted: form.send()
                        Component.onCompleted: input.forceActiveFocus()
                    }
                    Label {
                        Layout.fillWidth: true
                        visible: text !== ""
                        wrapMode: Text.Wrap
                        text: root.flow?.failed ? "Пароль не подошёл, попробуйте ещё раз" : root.flow?.supplementaryMessage ?? ""
                        color: Theme.danger
                    }
                    RowLayout {
                        spacing: 8
                        Item { Layout.fillWidth: true }
                        Button {
                            label: "Отмена"
                            onClicked: root.flow?.cancelAuthenticationRequest()
                        }
                        Button {
                            label: "Разрешить"
                            main: true
                            onClicked: form.send()
                        }
                    }

                    function send(): void {
                        root.flow?.submit(password.text);
                        password.text = "";
                    }
                }
            }
        }
    }
}

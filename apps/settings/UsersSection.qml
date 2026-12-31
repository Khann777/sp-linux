import Quickshell
import Quickshell.Io
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

Item {
    id: root
    anchors.fill: parent
    readonly property string me: Quickshell.env("USER") ?? ""
    property var users: []
    property var admins: []
    // Для кого открыта смена пароля
    property string changing: ""
    property bool adding: false

    FileView {
        id: passwd
        path: "/etc/passwd"
        onLoaded: root.users = text().split("\n").map(line => line.split(":"))
            .filter(item => item.length > 6 && item[2] >= 1000 && item[2] < 60000)
            .map(item => ({ login: item[0], name: item[4].split(",")[0] || item[0] }))
    }
    FileView {
        id: groups
        path: "/etc/group"
        onLoaded: root.admins = (text().match(/^sudo:.*:(.*)$/m)?.[1] ?? "").split(",")
    }
    Connections {
        target: System
        function onFinishedChanged() { passwd.reload(); groups.reload(); }
    }

    Page {
        title: "Пользователи"

        Repeater {
            model: root.users
            Card {
                id: card
                required property var modelData
                readonly property bool self: modelData.login === root.me
                readonly property bool admin: root.admins.includes(modelData.login)
                title: modelData.name + (self ? " (это вы)" : "")
                note: `${modelData.login}, ${admin ? "администратор" : "обычный пользователь"}`

                Flow {
                    Layout.fillWidth: true
                    spacing: 8
                    enabled: !System.busy
                    Button {
                        label: "Сменить пароль"
                        onClicked: root.changing = root.changing === card.modelData.login ? "" : card.modelData.login
                    }
                    Button {
                        visible: !card.self
                        label: card.admin ? "Забрать права администратора" : "Сделать администратором"
                        onClicked: System.perform("Меняю права", { do: "user-admin", login: card.modelData.login, admin: !card.admin }, null)
                    }
                    Button {
                        visible: !card.self
                        label: "Удалить"
                        danger: true
                        onClicked: confirm.ask(`Удалить пользователя ${card.modelData.name}?`,
                            "Его файлы останутся в папке /home/" + card.modelData.login + ".", "Удалить",
                            () => System.perform("Удаляю пользователя", { do: "user-remove", login: card.modelData.login, files: false }, null))
                    }
                    Button {
                        visible: !card.self
                        label: "Удалить с файлами"
                        danger: true
                        onClicked: confirm.ask(`Удалить ${card.modelData.name} и все его файлы?`,
                            "Папка /home/" + card.modelData.login + " исчезнет навсегда. Вернуть её не поможет и возврат системы.", "Удалить навсегда",
                            () => System.perform("Удаляю пользователя", { do: "user-remove", login: card.modelData.login, files: true }, null))
                    }
                }
                Loader {
                    Layout.fillWidth: true
                    active: root.changing === card.modelData.login
                    visible: active
                    sourceComponent: ColumnLayout {
                        spacing: 8
                        PasswordPair {
                            id: pair
                            Component.onCompleted: start()
                            onAccepted: if (save.enabled) save.clicked()
                        }
                        Button {
                            id: save
                            label: "Сохранить пароль"
                            main: true
                            enabled: pair.good && !System.busy
                            onClicked: System.perform("Меняю пароль", { do: "user-password", login: card.modelData.login, password: pair.value }, ok => { if (ok) root.changing = ""; })
                        }
                    }
                }
            }
        }

        Button {
            visible: !root.adding
            icon: "plus"
            label: "Добавить пользователя"
            onClicked: root.adding = true
        }
        Loader {
            Layout.fillWidth: true
            active: root.adding
            visible: active
            sourceComponent: Card {
                id: form
                title: "Новый пользователь"
                property bool admin: false
                Field { id: name; icon: "user"; placeholder: "Имя, например Анна"; Component.onCompleted: input.forceActiveFocus() }
                Field { id: login; placeholder: "Логин латинскими буквами, например anna" }
                PasswordPair { id: pair; onAccepted: if (add.enabled) add.clicked() }
                SwitchRow {
                    label: "Администратор"
                    note: "Сможет ставить программы и менять систему"
                    on: form.admin
                    onClicked: form.admin = !form.admin
                }
                RowLayout {
                    spacing: 8
                    Button {
                        id: add
                        label: "Добавить"
                        main: true
                        enabled: pair.good && login.text !== "" && !System.busy
                        onClicked: System.perform("Добавляю пользователя", { do: "user-add", login: login.text, name: name.text, password: pair.value, admin: form.admin },
                            ok => { if (ok) root.adding = false; })
                    }
                    Button { label: "Отмена"; onClicked: root.adding = false }
                }
            }
        }
    }
    Confirm { id: confirm }

    component PasswordPair: ColumnLayout {
        readonly property string value: first.text
        readonly property bool good: first.text !== "" && first.text === second.text
        signal accepted
        function start() { first.input.forceActiveFocus(); }
        Layout.fillWidth: true
        spacing: 8
        Field { id: first; icon: "lock"; placeholder: "Новый пароль"; echoMode: TextInput.Password }
        Field { id: second; icon: "lock"; placeholder: "Ещё раз"; echoMode: TextInput.Password; onAccepted: if (parent.good) parent.accepted() }
        Label {
            visible: second.text !== "" && first.text !== second.text
            text: "Пароли не совпадают"
            color: Theme.danger
        }
    }
}

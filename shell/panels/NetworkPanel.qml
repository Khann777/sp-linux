import Quickshell.Networking
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

ColumnLayout {
    id: root
    spacing: 4
    // Сеть, для которой сейчас вводят пароль
    property var asking: null
    property string error: ""

    // Искать сети только пока окно открыто: постоянный поиск тратит ресурсы
    Binding {
        when: Network.wifi !== null
        target: Network.wifi
        property: "scannerEnabled"
        value: true
        restoreMode: Binding.RestoreBindingOrValue
    }

    function choose(network: var): void {
        error = "";
        asking = null;
        if (network.connected)
            network.disconnect();
        else if (network.known || network.security === WifiSecurityType.Open || network.security === WifiSecurityType.Owe)
            network.connect();
        else if (usesPassword(network))
            asking = network;
        else
            error = "Такой тип защиты Wi-Fi пока не поддерживается";
    }

    function usesPassword(network: var): bool {
        return [WifiSecurityType.Sae, WifiSecurityType.Wpa2Psk, WifiSecurityType.WpaPsk].includes(network.security);
    }

    Repeater {
        model: Network.wired
        ListRow {
            required property var modelData
            icon: "wired"
            label: "Кабель"
            note: modelData.connected ? "подключён" : modelData.hasLink ? "не подключён" : "не вставлен"
            onClicked: {
                if (modelData.connected)
                    modelData.disconnect();
                else if (modelData.network)
                    modelData.network.connect();
            }
        }
    }

    ListRow {
        visible: Network.wifi !== null
        icon: Networking.wifiEnabled ? "wifi-3" : "offline"
        label: "Wi-Fi"
        note: Networking.wifiEnabled ? "включён" : "выключен"
        onClicked: Networking.wifiEnabled = !Networking.wifiEnabled
    }

    Label {
        visible: Network.devices.length === 0
        text: "Сетевых устройств не найдено"
        color: Theme.dim
        Layout.margins: 10
    }

    Repeater {
        model: Networking.wifiEnabled ? Network.wifiNetworks.slice(0, 10) : []

        ColumnLayout {
            id: item
            required property var modelData
            Layout.fillWidth: true
            spacing: 4

            Connections {
                target: item.modelData
                function onConnectionFailed(reason) {
                    root.error = "Не удалось подключиться к " + item.modelData.name;
                    // Скорее всего пароль неверный: спросить ещё раз
                    if (root.usesPassword(item.modelData))
                        root.asking = item.modelData;
                }
            }

            ListRow {
                icon: Network.wifiIcon(item.modelData.signalStrength)
                label: item.modelData.name
                labelColor: item.modelData.connected ? Theme.accent : Theme.text
                note: item.modelData.stateChanging ? "..." : item.modelData.connected ? "подключено" : ""
                onClicked: root.choose(item.modelData)
            }

            Field {
                visible: root.asking === item.modelData
                icon: "lock"
                placeholder: "Пароль, затем Enter"
                echoMode: TextInput.Password
                onVisibleChanged: if (visible) input.forceActiveFocus()
                onAccepted: {
                    item.modelData.connectWithPsk(text);
                    root.asking = null;
                    root.error = "";
                    text = "";
                }
            }
        }
    }

    Label {
        visible: root.error !== ""
        text: root.error
        color: Theme.danger
        wrapMode: Text.Wrap
        Layout.fillWidth: true
        Layout.margins: 10
    }
}

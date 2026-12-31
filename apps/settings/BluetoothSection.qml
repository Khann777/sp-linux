import Quickshell.Bluetooth
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

Page {
    id: root
    title: "Bluetooth"
    readonly property var adapter: Bluetooth.defaultAdapter
    readonly property var devices: [...Bluetooth.devices.values].sort((a, b) => b.connected - a.connected || a.name.localeCompare(b.name))
    readonly property var known: devices.filter(device => device.paired)
    // Без имени обычно чужие датчики и маячки, их бывают десятки
    readonly property var fresh: devices.filter(device => !device.paired && device.deviceName)

    // Искать устройства, только пока открыт этот раздел
    Binding {
        when: root.adapter?.enabled ?? false
        target: root.adapter
        property: "discovering"
        value: true
        restoreMode: Binding.RestoreBindingOrValue
    }

    Card {
        visible: root.adapter === null
        note: "Bluetooth в этом компьютере не найден"
    }
    Card {
        visible: root.adapter !== null
        SwitchRow {
            icon: "bluetooth"
            label: "Bluetooth"
            on: root.adapter?.enabled ?? false
            onClicked: root.adapter.enabled = !root.adapter.enabled
        }
    }
    Card {
        visible: root.known.length > 0
        title: "Ваши устройства"
        Repeater {
            model: root.known
            RowLayout {
                id: row
                required property var modelData
                spacing: 8
                ListRow {
                    label: row.modelData.name
                    labelColor: row.modelData.connected ? Theme.accent : Theme.text
                    note: [BluetoothDeviceState.Connecting, BluetoothDeviceState.Disconnecting].includes(row.modelData.state) ? "..."
                        : (row.modelData.connected ? "подключено" : "") + (row.modelData.batteryAvailable ? `  ${Math.round(row.modelData.battery * 100)}%` : "")
                    onClicked: row.modelData.connected ? row.modelData.disconnect() : row.modelData.connect()
                }
                Button { label: "Забыть"; onClicked: row.modelData.forget() }
            }
        }
    }
    Card {
        visible: root.adapter?.enabled ?? false
        title: "Рядом"
        note: "Включите на устройстве режим подключения. Клавиатуры, которые просят ввести код, пока не поддерживаются"
        Repeater {
            model: root.fresh
            ListRow {
                id: found
                required property var modelData
                label: modelData.name
                note: modelData.pairing ? "подключаю" : ""
                onClicked: {
                    modelData.trusted = true;
                    modelData.pair();
                }
                // После знакомства сразу подключаемся
                Connections {
                    target: found.modelData
                    function onPairedChanged() { if (found.modelData.paired) found.modelData.connect(); }
                }
            }
        }
    }
}

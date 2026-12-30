pragma Singleton
import Quickshell
import Quickshell.Networking
import QtQuick

// Не «Network»: такое имя уже занято в Quickshell.Networking
Singleton {
    readonly property var devices: Networking.devices.values
    readonly property var wired: devices.filter(device => device.type === DeviceType.Wired)
    readonly property var wifi: devices.find(device => device.type === DeviceType.Wifi) ?? null
    readonly property bool wiredConnected: wired.some(device => device.connected)

    readonly property var wifiNetworks: wifi
        ? [...wifi.networks.values].sort((a, b) => b.connected - a.connected || b.signalStrength - a.signalStrength)
        : []
    readonly property var activeWifi: wifiNetworks.find(network => network.connected) ?? null

    readonly property string icon: wiredConnected ? "wired" : activeWifi ? wifiIcon(activeWifi.signalStrength) : "offline"

    function wifiIcon(strength: real): string {
        return strength > 0.66 ? "wifi-3" : strength > 0.33 ? "wifi-2" : "wifi-1";
    }
}

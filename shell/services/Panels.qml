pragma Singleton
import Quickshell
import QtQuick

// Какое всплывающее окно открыто и на каком мониторе. Открыто может быть только одно.
Singleton {
    property string current: ""
    property string screenName: ""

    function toggle(name: string, screen: string): void {
        if (current === name && screenName === screen) {
            close();
        } else {
            screenName = screen;
            current = name;
        }
    }

    function close(): void {
        current = "";
    }
}

import Quickshell
import Quickshell.Hyprland
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

ColumnLayout {
    spacing: 2

    ListRow {
        icon: "lock"
        label: "Заблокировать"
        note: "SUPER + L"
        onClicked: { Panels.close(); Lock.lock(); }
    }
    ListRow {
        icon: "logout"
        label: "Выйти"
        onClicked: Hyprland.dispatch("hl.dsp.exit()")
    }
    ListRow {
        icon: "restart"
        label: "Перезагрузить"
        onClicked: Quickshell.execDetached(["systemctl", "reboot"])
    }
    ListRow {
        icon: "power"
        label: "Выключить"
        onClicked: Quickshell.execDetached(["systemctl", "poweroff"])
    }
}

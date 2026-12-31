import Quickshell
import Quickshell.Wayland
import qs.widgets

// Фон рабочего стола. Отдельной программы для обоев нет, это лишний процесс.
PanelWindow {
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Background
    WlrLayershell.namespace: "sp-wallpaper"

    Backdrop { anchors.fill: parent }
}

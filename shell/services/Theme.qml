pragma Singleton
import Quickshell
import Quickshell.Hyprland
import QtQuick

// Цвета и размеры в одном месте. Основа: синяя джинса и цветная строчка.
Singleton {
    id: root
    readonly property bool dark: Settings.dark

    readonly property color background: dark ? "#141a28" : "#f4f6fa"
    readonly property color surface: dark ? "#1c2436" : "#ffffff"
    readonly property color hover: dark ? "#28324a" : "#e3e9f3"
    readonly property color line: dark ? "#34405c" : "#c5cfdf"
    readonly property color text: dark ? "#edf0f6" : "#18233a"
    readonly property color dim: dark ? "#a5afc4" : "#54617a"
    readonly property color danger: dark ? "#ef7d6b" : "#b8321f"

    // Ткань на обоях: основа, верх, карман
    readonly property color denim: dark ? "#24375c" : "#8fa9cf"
    readonly property color denimTop: dark ? "#1c2c4c" : "#7f9bc5"
    readonly property color denimPocket: dark ? "#2d4470" : "#a3bada"

    // Для каждой темы свой оттенок, чтобы текст на нём читался
    readonly property var accents: ({
        orange: ["#f2a65a", "#c05f0c"],
        blue: ["#7db8f5", "#1d66b3"],
        green: ["#86cf97", "#26753e"],
        pink: ["#f29bb8", "#b23766"]
    })
    function accentOf(name: string): color {
        return (accents[name] ?? accents.orange)[dark ? 0 : 1];
    }
    readonly property color accent: accentOf(Settings.accent)
    readonly property color accentText: dark ? "#1a1408" : "#ffffff"

    readonly property string font: "Inter"
    readonly property int fontSize: Settings.textSize
    readonly property int barHeight: 36
    readonly property int radius: 10
    readonly property int gap: 8

    // Рамки окон рисует Hyprland, остальные программы узнают тему из gsettings
    function hex(value: color): string {
        return value.toString().slice(-6);
    }
    function paintBorders(): void {
        Quickshell.execDetached(["hyprctl", "eval", `hl.config({ general = { col = { active_border = "rgba(${hex(accent)}ff)", inactive_border = "rgba(${hex(line)}ff)" } } })`]);
    }
    function tellPrograms(): void {
        const set = (key, value) => Quickshell.execDetached(["gsettings", "set", "org.gnome.desktop.interface", key, value]);
        set("color-scheme", dark ? "prefer-dark" : "prefer-light");
        set("gtk-theme", dark ? "SP-Dark" : "Adwaita");
        set("text-scaling-factor", String(fontSize / 14));
    }

    // На экране входа рамок и программ нет
    property bool active: false
    onActiveChanged: if (active) paintBorders()
    onDarkChanged: if (active) { paintBorders(); tellPrograms(); }
    onAccentChanged: if (active) paintBorders()
    onFontSizeChanged: if (active) tellPrograms()

    Connections {
        target: Hyprland
        enabled: root.active
        function onRawEvent(event) {
            if (event.name === "configreloaded")
                root.paintBorders();
        }
    }
}

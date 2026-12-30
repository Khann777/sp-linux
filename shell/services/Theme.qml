pragma Singleton
import Quickshell
import QtQuick

// Цвета и размеры в одном месте. Темы и выбор цвета будут на этапе 2.
Singleton {
    readonly property color background: "#14161b"
    readonly property color surface: "#1d2027"
    readonly property color hover: "#2a2e37"
    readonly property color text: "#e8e6e1"
    readonly property color dim: "#9a9ca3"
    readonly property color accent: "#f2a65a"
    readonly property color accentText: "#1d1508"
    readonly property color danger: "#ef7d6b"

    readonly property string font: "Inter"
    readonly property int fontSize: 14
    readonly property int barHeight: 36
    readonly property int radius: 10
    readonly property int gap: 8
}

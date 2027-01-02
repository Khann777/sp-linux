import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Одна величина: название, число и график за последние две минуты
Rectangle {
    id: root
    property string title
    property string value
    property string note
    // Числа от 0 до 100. Пусто: графика нет
    property var values: []

    Layout.fillWidth: true
    Layout.preferredWidth: 1
    implicitHeight: 124
    radius: Theme.radius + 4
    color: Theme.surface
    clip: true

    Canvas {
        id: graph
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 1 }
        height: 40
        readonly property var points: root.values
        readonly property color tint: Theme.accent
        onPointsChanged: requestPaint()
        onTintChanged: requestPaint()
        onPaint: {
            const draw = getContext("2d");
            draw.reset();
            if (points.length < 2)
                return;
            // Новое справа, график растёт влево
            const x = index => width - (points.length - 1 - index) * width / 59;
            const y = value => height - 2 - value / 100 * (height - 4);
            draw.beginPath();
            points.forEach((value, index) => draw.lineTo(x(index), y(value)));
            draw.strokeStyle = tint;
            draw.lineWidth = 2;
            draw.stroke();
            draw.lineTo(width, height);
            draw.lineTo(x(0), height);
            draw.closePath();
            draw.globalAlpha = 0.15;
            draw.fillStyle = tint;
            draw.fill();
        }
    }
    ColumnLayout {
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 14 }
        spacing: 2
        Label { Layout.fillWidth: true; text: root.title; color: Theme.dim }
        Label { Layout.fillWidth: true; text: root.value; font.pixelSize: Theme.fontSize + 8; font.weight: Font.DemiBold }
        Label { Layout.fillWidth: true; text: root.note; color: Theme.dim; font.pixelSize: Theme.fontSize - 1 }
    }
}

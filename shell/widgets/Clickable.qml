import QtQuick
import qs.services

// Область, на которую можно нажать: подсветка при наведении
Rectangle {
    id: root
    property bool active: false
    readonly property alias hovered: mouse.containsMouse
    property alias buttons: mouse.acceptedButtons
    signal clicked
    // То же нажатие, но с номером кнопки мыши
    signal pressed(int which)
    // Колесо над кнопкой прокручивает страницу. Кому оно нужно самому, ставит wheelUsed
    property bool wheelUsed: false
    signal wheel(real steps)

    radius: Theme.radius - 2
    color: active || mouse.containsMouse ? Theme.hover : "transparent"

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: event => { root.clicked(); root.pressed(event.button); }
        onWheel: event => { event.accepted = root.wheelUsed; root.wheel(event.angleDelta.y / 120); }
    }
}

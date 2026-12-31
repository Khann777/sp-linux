import QtQuick
import qs.services

// Джинса с карманом и строчкой. Общий фон рабочего стола, входа и блокировки.
Rectangle {
    id: root
    color: Theme.denim

    readonly property string stitch: `fill="none" stroke="${Theme.accent}" stroke-width="3" stroke-dasharray="16 9"`

    // Верхняя часть тянется на всю ширину, поэтому шире любого монитора
    Image {
        anchors { top: parent.top; horizontalCenter: parent.horizontalCenter }
        width: Math.max(parent.width, height * 6.4)
        height: parent.height * 0.36
        sourceSize: Qt.size(width, height)
        source: Icons.svg(`<path d="M0 0H2048V210C1500 320 548 320 0 210Z" fill="${Theme.denimTop}"/>`
            + `<path d="M0 222C548 332 1500 332 2048 222M0 236C548 346 1500 346 2048 236" ${root.stitch}/>`, "0 0 2048 320")
    }
    Image {
        anchors { bottom: parent.bottom; bottomMargin: parent.height * 0.03; horizontalCenter: parent.horizontalCenter }
        height: parent.height * 0.53
        width: height * 1.4
        sourceSize: Qt.size(width, height)
        source: Icons.svg(`<path d="M470 400H1130V690Q1130 745 1080 765L800 868L520 765Q470 745 470 690Z" fill="${Theme.denimPocket}"/>`
            + `<path d="M486 416H1114V686Q1114 734 1070 752L800 850L530 752Q486 734 486 686ZM486 440H1114M500 560C640 560 700 660 800 660C900 660 960 560 1100 560M500 574C640 574 700 674 800 674C900 674 960 574 1100 574" ${root.stitch}/>`, "467 397 666 476")
    }
}

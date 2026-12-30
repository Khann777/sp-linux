import QtQuick

// Экран во время копирования файлов
Rectangle {
    color: "#14161b"
    Column {
        anchors.centerIn: parent
        spacing: 24
        Image {
            anchors.horizontalCenter: parent.horizontalCenter
            source: "logo.svg"
            sourceSize: Qt.size(160, 160)
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: "Устанавливаем SP Linux"
            color: "#e8e6e1"
            font.pixelSize: 20
        }
    }
    function onActivate() {}
    function onLeave() {}
}

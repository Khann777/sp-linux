import QtQuick
import qs.services
import qs.widgets

// Обложка из запасов Steam. Если он её ещё не скачал, название на цветном поле
Rectangle {
    id: root
    required property var game
    radius: Theme.radius
    color: Theme.denim
    clip: true

    Image {
        id: picture
        anchors.fill: parent
        source: root.game.cover ? "file://" + root.game.cover : ""
        sourceSize.width: 400
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
    }
    Icon {
        visible: picture.status !== Image.Ready && root.width < 120
        anchors.centerIn: parent
        name: "game"
        color: Theme.dark ? Theme.text : "#ffffff"
    }
    Label {
        visible: picture.status !== Image.Ready && root.width >= 120
        anchors { fill: parent; margins: 12 }
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        text: root.game.name
        textFormat: Text.PlainText
        color: Theme.dark ? Theme.text : "#ffffff"
        font.pixelSize: Theme.fontSize + 4
        font.weight: Font.DemiBold
    }
}

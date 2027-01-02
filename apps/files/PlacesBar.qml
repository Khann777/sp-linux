import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets
import "../Units.js" as Units

// Слева: личные папки, диски и корзина. Сюда можно перетащить файлы
Rectangle {
    id: root
    property var places: ({ folders: [], disks: [], trash: false })
    property string path
    property string busy: ""
    readonly property bool narrow: parent.width < 760
    signal opened(string path)
    signal mounted(var disk)
    signal ejected(var disk)
    signal dropped(var drop, string path, var area)
    signal menu(var place, real x, real y)

    width: narrow ? 60 : 220
    color: Theme.surface

    component Place: Clickable {
        id: place
        property string icon
        property string label
        property string target
        property real full: -1
        property bool eject: false
        signal ejecting
        readonly property bool here: target !== "" && target === root.path
        width: list.width
        height: full >= 0 && !root.narrow ? 50 : 40
        active: here || zone.containsDrag
        buttons: Qt.LeftButton | Qt.RightButton
        onPressed: which => { if (which === Qt.RightButton && target !== "") { const at = mapToItem(root.parent, 30, 30); root.menu(place, at.x, at.y); } }

        Icon { id: picture; x: 13; y: 11; name: place.icon; color: place.here ? Theme.accent : Theme.text }
        Label {
            visible: !root.narrow
            anchors { left: picture.right; leftMargin: 12; right: out.visible ? out.left : parent.right; rightMargin: 8; verticalCenter: picture.verticalCenter }
            text: place.label
            textFormat: Text.PlainText
            font.weight: place.here ? Font.DemiBold : Font.Normal
        }
        Rectangle {
            visible: place.full >= 0 && !root.narrow
            anchors { left: picture.right; leftMargin: 12; right: parent.right; rightMargin: 12; bottom: parent.bottom; bottomMargin: 9 }
            height: 4
            radius: 2
            color: Theme.line
            Rectangle { width: parent.width * Math.min(1, place.full); height: 4; radius: 2; color: place.full > 0.9 ? Theme.danger : Theme.accent }
        }
        Clickable {
            id: out
            visible: place.eject && !root.narrow
            anchors { right: parent.right; rightMargin: 4; verticalCenter: picture.verticalCenter }
            width: 30
            height: 30
            onClicked: place.ejecting()
            Icon { anchors.centerIn: parent; name: "eject"; size: 15; color: Theme.dim }
        }
        DropArea {
            id: zone
            anchors.fill: parent
            enabled: place.target !== ""
            keys: ["text/uri-list"]
            onDropped: drop => root.dropped(drop, place.target, zone)
        }
    }

    Flickable {
        anchors { fill: parent; margins: 8 }
        contentHeight: list.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        Column {
            id: list
            width: parent.width
            spacing: 2
            Repeater {
                model: root.places.folders
                Place {
                    required property var modelData
                    icon: modelData.icon
                    label: modelData.name
                    target: modelData.path
                    onClicked: root.opened(target)
                }
            }
            Item { width: 1; height: 10 }
            Label { visible: !root.narrow && root.places.disks.length > 0; x: 13; height: 26; text: "Диски"; color: Theme.dim; font.pixelSize: Theme.fontSize - 1 }
            Repeater {
                model: root.places.disks
                Place {
                    required property var modelData
                    icon: modelData.usb ? "usb" : "disk"
                    label: root.busy === modelData.device ? "Подождите" : modelData.name
                    target: modelData.path ?? ""
                    full: modelData.path && modelData.free !== null ? 1 - modelData.free / modelData.size : -1
                    eject: modelData.path ? true : false
                    onClicked: target ? root.opened(target) : root.mounted(modelData)
                    onEjecting: root.ejected(modelData)
                }
            }
            Item { width: 1; height: 10 }
            Place { icon: "trash"; label: "Корзина"; target: "trash:"; onClicked: root.opened(target) }
        }
    }
}

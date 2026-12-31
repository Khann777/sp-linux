import Quickshell
import Quickshell.Services.Notifications
import Quickshell.Wayland
import QtQuick
import qs.services
import qs.widgets

// Всплывающие уведомления справа сверху
PanelWindow {
    id: root
    anchors { top: true; right: true }
    margins { top: Theme.gap; right: Theme.gap }
    implicitWidth: 380
    implicitHeight: Math.max(1, column.implicitHeight)
    color: "transparent"
    exclusionMode: ExclusionMode.Normal
    exclusiveZone: 0
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "sp-toasts"

    Column {
        id: column
        width: parent.width
        spacing: Theme.gap

        Repeater {
            model: ScriptModel { values: Notes.popups }

            NoteCard {
                id: card
                required property var modelData
                note: modelData
                width: column.width
                border.width: 1
                border.color: modelData?.urgency === NotificationUrgency.Critical ? Theme.danger : Theme.line
                onClosing: Notes.hide(modelData)

                // Пока мышь на карточке, время не идёт. Срочное ждёт человека.
                Timer {
                    interval: card.modelData?.expireTimeout > 0 ? Math.max(3000, card.modelData.expireTimeout) : 6000
                    running: !card.hovered && card.modelData?.urgency !== NotificationUrgency.Critical
                    onTriggered: Notes.hide(card.modelData)
                }
            }
        }
    }
}

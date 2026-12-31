pragma Singleton
import Quickshell
import Quickshell.Services.Notifications
import QtQuick

// Уведомления программ. Всплывают на несколько секунд, потом остаются в списке.
// Список живёт до выхода из системы и никуда не записывается.
Singleton {
    id: root
    readonly property var all: [...server.trackedNotifications.values].reverse()
    property var popups: []

    // Один монитор, и на нём игра: обычные уведомления ждут в списке
    readonly property bool busy: Games.monitor !== "" && Quickshell.screens.length === 1

    function hide(note: var): void {
        popups = popups.filter(item => item !== note);
    }
    function clear(): void {
        for (const note of all)
            note.dismiss();
    }

    NotificationServer {
        id: server
        actionsSupported: true
        imageSupported: true
        keepOnReload: true

        onNotification: note => {
            note.tracked = true;
            note.closed.connect(() => root.hide(note));
            const urgent = note.urgency === NotificationUrgency.Critical;
            if (!note.lastGeneration && (urgent || !Settings.quiet && !root.busy))
                root.popups = [note, ...root.popups.filter(item => item !== note)].slice(0, 4);
            // Чтобы болтливая программа не заняла всю память
            for (const old of root.all.slice(50))
                old.dismiss();
        }
    }
}

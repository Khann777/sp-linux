//@ pragma AppId sp-ai
//@ pragma IconTheme Adwaita
// ИИ: помощник, отчёты, агенты и права. Страницы лежат в apps/ai.
import Quickshell
import QtQuick
import qs.services
import qs.widgets
import qs.apps.ai

ShellRoot {
    AppWindow {
        id: window
        title: "ИИ"
        visible: !Assistant.hidden
        onOpened: what => {
            Assistant.refresh();
            if (sidebar.pages.some(page => page.id === what))
                sidebar.current = what;
        }

        Sidebar {
            id: sidebar
            anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
            current: "chat"
            pages: [
                { id: "chat", icon: "ai", name: "Помощник" },
                { id: "agents", icon: "app", name: "Агенты" },
                { id: "reports", icon: "history", name: "Что сделано" },
                { id: "access", icon: "shield", name: "Права" }
            ]
        }
        Item {
            anchors { left: sidebar.right; right: parent.right; top: parent.top; bottom: jobs.top }
            ChatPage { visible: sidebar.current === "chat"; onSetup: sidebar.current = "access" }
            Loader { anchors.fill: parent; active: sidebar.current === "agents"; sourceComponent: AgentsPage {} }
            Loader { anchors.fill: parent; active: sidebar.current === "reports"; sourceComponent: ReportsPage {} }
            Loader { anchors.fill: parent; active: sidebar.current === "access"; sourceComponent: AccessPage {} }
        }
        JobBar {
            id: jobs
            anchors { left: sidebar.right; right: parent.right; bottom: parent.bottom }
        }
    }
}

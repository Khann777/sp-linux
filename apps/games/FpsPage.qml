import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

Page {
    id: root
    title: "Показ FPS"
    readonly property var values: Games.values
    property bool steamRunning: false
    // Steam запустили, когда показ был выключен: игры о нём не узнают до перезапуска
    property bool late: false
    Component.onCompleted: System.ask(["games"], result => steamRunning = result.running ?? false)

    function choose(value: string): void {
        if (values.fps === "off" && steamRunning)
            late = true;
        Games.change("hidden", "off");
        Games.change("fps", value);
    }

    Card {
        note: "FPS: сколько кадров в секунду рисует игра. Чем больше, тем плавнее. Показ рисует MangoHud; пока он выключен, в игры ничего не добавляется"
        Choices {
            options: [{ value: "off", label: "Выключен" }, { value: "simple", label: "Только FPS" }, { value: "full", label: "Подробно" }]
            value: root.values.fps
            onChosen: value => root.choose(value)
        }
        Label {
            visible: root.values.fps === "full"
            Layout.fillWidth: true
            text: "Подробно: FPS, время кадра, загрузка и температура процессора и видеокарты, память"
            color: Theme.dim
            wrapMode: Text.Wrap
            elide: Text.ElideNone
        }
    }
    Card {
        visible: root.late && root.values.fps !== "off"
        title: "Нужно перезапустить Steam"
        note: "Он был открыт до того, как вы включили показ. Закройте его, при запуске игры он откроется сам"
        Button {
            label: "Закрыть Steam"
            enabled: !System.busy
            onClicked: System.perform("Закрываю Steam", { do: "steam-stop" }, ok => { if (ok) root.late = root.steamRunning = false; })
        }
    }
    Card {
        visible: root.values.fps !== "off"
        title: "Угол экрана"
        Choices {
            options: [{ value: "top-left", label: "Слева сверху" }, { value: "top-right", label: "Справа сверху" }, { value: "bottom-left", label: "Слева снизу" }, { value: "bottom-right", label: "Справа снизу" }]
            value: root.values.place
            onChosen: value => Games.change("place", value)
        }
        Label {
            Layout.fillWidth: true
            text: `Во время игры показать или скрыть: ${Hotkeys.show(Hotkeys.combo("fps"))}`
            color: Theme.dim
        }
    }
    Label {
        visible: root.values.fps !== "off"
        Layout.fillWidth: true
        text: "Работает в играх через Proton и в играх на Vulkan. Старые игры для Linux на OpenGL показа не увидят"
        color: Theme.dim
        wrapMode: Text.Wrap
        elide: Text.ElideNone
    }
}

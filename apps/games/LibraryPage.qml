import Quickshell
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

Item {
    id: root
    anchors.fill: parent
    property var state: null
    property string chosen: ""
    property string failure: ""
    readonly property var game: state?.games.find(item => item.id === chosen) ?? null

    function load(): void {
        System.ask(["games"], result => {
            failure = result.error ?? "";
            // Одинаковый ответ не трогаем: иначе плитки мигали бы при каждой проверке
            if (!result.error && JSON.stringify(result) !== JSON.stringify(state))
                state = result;
        });
    }
    Component.onCompleted: load()
    Connections {
        target: System
        function onFinishedChanged() { root.load(); }
    }
    // Новые игры и состояние Steam. Только пока страница открыта и на неё смотрят.
    // Первый запуск показываем всегда: в это время активно окно Steam
    Timer {
        running: root.visible && !System.busy && (Qt.application.active || (root.state?.running === true && root.state.steam === "new"))
        interval: 3000
        repeat: true
        onTriggered: root.load()
    }

    function open(args: var): void {
        Quickshell.execDetached(["systemd-run", "--user", "--scope", "--quiet", "--collect", "--slice=app.slice", "sp-steam", ...args]);
        soon.restart();
    }
    Timer { id: soon; interval: 1000; onTriggered: root.load() }
    function play(game: var): void {
        System.ask(["games", "play", game.id], result => { if (result.error) System.error = result.error; });
        soon.restart();
    }

    // Ответа ещё не было ни разу. Таймер выше спрашивает снова сам
    Page {
        visible: root.state === null && root.failure !== ""
        title: "Игры"
        Card { title: "Не удалось узнать состояние Steam"; note: root.failure + ". Пробую снова каждые несколько секунд" }
    }

    // Steam ещё не готов
    Page {
        visible: root.state !== null && root.state.steam !== "ready"
        title: "Игры"
        Card {
            title: root.state?.steam === "missing" ? "Steam не установлен" : root.state?.running ? "Steam запускается" : "Остался один шаг: войти в Steam"
            note: root.state?.steam === "missing" ? "Поставим Steam и 32-битные библиотеки, без которых он не работает. Скачается около 110 МБ, на диске займёт примерно 480 МБ"
                : root.state?.running ? "Первый запуск идёт несколько минут: Steam скачивает сам себя, около 1 ГБ в два приёма. Потом появится окно входа. Когда войдёте, игры покажутся здесь"
                : "Steam принадлежит Valve, это закрытая программа. При первом запуске появится окно на английском: нажмите Install. Steam скачает сам себя, около 1 ГБ, и попросит войти"
            Label {
                visible: text !== ""
                text: root.state?.stage ?? ""
                color: root.state?.running ? Theme.accent : Theme.danger
            }
            Button {
                visible: !(root.state?.running ?? false)
                enabled: !System.busy
                main: true
                icon: root.state?.steam === "missing" ? "install" : "play"
                label: root.state?.steam === "missing" ? "Установить Steam" : "Открыть Steam"
                onClicked: root.state.steam === "missing" ? System.perform("Устанавливаю Steam", { do: "games-install" }, null) : root.open([])
            }
        }
        Card {
            title: root.state?.steam === "missing" ? "Что вы получите" : "Что уже готово"
            Repeater {
                model: ["Proton: игры для Windows запускаются без настройки, нужную версию Steam скачает сам", "Свежий видеодрайвер Mesa, в том числе для 32-битных игр", "Геймпады и рули: права на них настраиваются сами"]
                Label { required property string modelData; Layout.fillWidth: true; text: "• " + modelData; wrapMode: Text.Wrap; elide: Text.ElideNone }
            }
        }
    }

    // Библиотека
    ColumnLayout {
        visible: root.state?.steam === "ready" && root.game === null
        anchors { fill: parent; margins: 24 }
        spacing: 14

        RowLayout {
            spacing: 8
            ColumnLayout {
                spacing: 2
                Label { text: "Библиотека"; font.pixelSize: Theme.fontSize + 10; font.weight: Font.DemiBold }
                Label { Layout.fillWidth: true; text: root.state?.running ? "Steam работает" : "Steam закрыт. Он откроется сам, когда запустите игру"; color: Theme.dim }
            }
            Button {
                visible: root.state?.running ?? false
                enabled: !System.busy
                label: "Закрыть Steam"
                onClicked: System.perform("Закрываю Steam", { do: "steam-stop" }, null)
            }
            Button { label: "Открыть Steam"; onClicked: root.open([]) }
        }

        GridView {
            id: grid
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            readonly property int columns: Math.max(1, Math.floor(width / 176))
            cellWidth: Math.floor(width / columns)
            cellHeight: Math.round((cellWidth - 14) * 1.5) + 68
            model: ScriptModel { values: root.state?.games ?? []; objectProp: "id" }

            delegate: Item {
                id: tile
                required property var modelData
                width: grid.cellWidth
                height: grid.cellHeight

                Clickable {
                    id: card
                    anchors { fill: parent; rightMargin: 14; bottomMargin: 14 }
                    radius: Theme.radius
                    onClicked: root.chosen = tile.modelData.id

                    GameCover {
                        id: picture
                        anchors { left: parent.left; right: parent.right; top: parent.top }
                        height: width * 1.5
                        game: tile.modelData
                    }
                    Label {
                        id: caption
                        anchors { left: parent.left; right: parent.right; top: picture.bottom; margins: 8 }
                        text: tile.modelData.name
                        textFormat: Text.PlainText
                        font.weight: Font.DemiBold
                    }
                    Label {
                        anchors { left: caption.left; right: caption.right; top: caption.bottom; topMargin: 2 }
                        text: root.state.playing === tile.modelData.id ? "Запущена" : !tile.modelData.ready ? "Ждёт загрузки" : when(tile.modelData.played)
                        color: root.state.playing === tile.modelData.id ? Theme.accent : Theme.dim
                        font.pixelSize: Theme.fontSize - 1
                        function when(time: real): string {
                            return time > 0 ? new Date(time * 1000).toLocaleDateString(Qt.locale(Quickshell.env("LANG") ?? ""), "d MMMM yyyy") : "Ещё не запускали";
                        }
                    }
                    // Играть можно сразу с плитки
                    Clickable {
                        visible: (card.hovered || hovered) && tile.modelData.ready && root.state.playing === "" && !System.busy
                        anchors { right: picture.right; bottom: picture.bottom; margins: 10 }
                        implicitWidth: 48
                        implicitHeight: 48
                        radius: 24
                        color: hovered ? Qt.lighter(Theme.accent, 1.1) : Theme.accent
                        onClicked: root.play(tile.modelData)
                        Icon { anchors.centerIn: parent; name: "play"; color: Theme.accentText }
                    }
                }
            }
        }
        Label {
            visible: root.state?.games.length === 0
            Layout.alignment: Qt.AlignHCenter
            Layout.bottomMargin: 200
            color: Theme.dim
            text: "Установленных игр пока нет. Выберите игру в Steam, и она появится здесь"
        }
    }

    Loader {
        anchors.fill: parent
        active: root.game !== null
        sourceComponent: GamePage {
            game: root.game
            tools: root.state.tools
            steamRunning: root.state.running
            playing: root.state.playing
            dialog: confirm
            onBack: root.chosen = ""
            onPlay: root.play(game)
        }
    }
    Confirm { id: confirm }
}

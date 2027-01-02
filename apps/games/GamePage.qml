import Quickshell
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Одна игра: запуск, версия Proton, параметры
Page {
    id: root
    required property var game
    required property var tools
    required property bool steamRunning
    required property string playing
    // Вопрос поверх окна: его держит LibraryPage, внутри прокрутки ему не место
    required property var dialog
    signal back
    signal play

    // Что выбрано на экране, пока не сохранено
    property string proton: game.proton
    readonly property bool changed: proton !== game.proton || options.text.trim() !== game.options
    // Сохранили или поменяли в самом Steam
    readonly property string saved: game.proton + "\n" + game.options
    onSavedChanged: reset()
    function reset(): void {
        proton = game.proton;
        options.text = game.options;
    }

    RowLayout {
        spacing: 16
        Clickable {
            implicitWidth: 40
            implicitHeight: 40
            onClicked: root.back()
            Icon { anchors.centerIn: parent; name: "back" }
        }
        GameCover { game: root.game; implicitWidth: 80; implicitHeight: 120 }
        ColumnLayout {
            spacing: 4
            Label { Layout.fillWidth: true; text: root.game.name; textFormat: Text.PlainText; font.pixelSize: Theme.fontSize + 8; font.weight: Font.DemiBold; wrapMode: Text.Wrap; maximumLineCount: 2 }
            Label {
                Layout.fillWidth: true
                color: Theme.dim
                text: [root.game.minutes > 0 ? `сыграно ${root.game.minutes < 60 ? root.game.minutes + " мин" : Math.round(root.game.minutes / 60) + " ч"}` : "",
                    root.game.bytes > 0 ? `занимает ${(root.game.bytes / 1e9).toFixed(1).replace(".", ",")} ГБ` : ""].filter(text => text).join(", ")
            }
        }
        Button {
            main: true
            icon: "play"
            enabled: root.game.ready && root.playing === "" && !root.changed && !System.busy
            label: root.playing === root.game.id ? "Запущена" : "Играть"
            onClicked: root.play()
        }
    }

    Card {
        title: "Версия Proton"
        note: "Proton запускает игры для Windows. Обычно лучше оставить «Как решит Steam». Другую версию пробуют, если игра не запускается или работает с ошибками. Игра для Linux с выбранным Proton запустится в версии для Windows"
        Choices {
            options: {
                const list = [{ value: "", label: "Как решит Steam" }].concat(root.tools.map(tool => ({ value: tool.id, label: tool.name })));
                // Выбрана в Steam, но мы её не знаем: показываем как есть
                return list.some(item => item.value === root.game.proton) ? list : list.concat([{ value: root.game.proton, label: root.game.proton }]);
            }
            value: root.proton
            onChosen: value => root.proton = value
        }
    }
    Card {
        title: "Параметры запуска"
        note: "Их советуют на форумах для отдельных игр. То же поле есть в свойствах игры в Steam. Обычно оставляют пустым"
        Field {
            id: options
            placeholder: "Например: -novid или PROTON_LOG=1 %command%"
            text: root.game.options
            onAccepted: if (root.changed) root.save()
        }
    }

    function save(): void {
        const action = { do: "game-change", id: game.id,
            new: { proton, options: options.text.trim() }, old: { proton: game.proton, options: game.options } };
        const run = () => System.perform("Сохраняю " + game.name, action, null);
        if (steamRunning)
            dialog.ask("Перезапустить Steam?", "Steam читает эти настройки только при запуске. Он закроется и откроется снова, загрузка игр ненадолго прервётся.", "Перезапустить", run);
        else
            run();
    }
    RowLayout {
        visible: root.changed
        spacing: 8
        Label { Layout.fillWidth: true; text: root.playing !== "" ? "Сохранить можно, когда игра закрыта" : "Изменения ещё не сохранены"; color: Theme.dim }
        Button { label: "Отмена"; onClicked: root.reset() }
        Button { label: "Сохранить"; main: true; enabled: !System.busy && root.playing === ""; onClicked: root.save() }
    }
    Card {
        ListRow {
            icon: "file"
            label: "Папка с игрой"
            onClicked: Quickshell.execDetached(["sp-open", "files", root.game.folder])
        }
    }

}

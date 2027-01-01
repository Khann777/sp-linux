import Quickshell
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

Page {
    id: root
    title: "Игровой режим"
    readonly property var values: Games.values
    readonly property bool on: values.mode === "on"
    property bool more: false
    function flip(key: string): void { Games.change(key, values[key] === "on" ? "off" : "on"); }

    Card {
        SwitchRow {
            icon: "game"
            label: "Включать, когда открыта игра"
            note: "Игра занимает свой стол, на втором мониторе остаются браузер и чат"
            on: root.on
            onClicked: root.flip("mode")
        }
        Repeater {
            model: root.on ? ["Игра не сворачивается, когда вы переходите на другой монитор", "Клавиатура остаётся у игры, пока вы не щёлкнете в другом окне", "Уведомления не закрывают игру: они всплывают на соседнем мониторе, а если он один, ждут в списке"] : []
            Label { required property string modelData; Layout.fillWidth: true; Layout.leftMargin: 10; text: "• " + modelData; color: Theme.dim; wrapMode: Text.Wrap; elide: Text.ElideNone }
        }
    }
    Card {
        enabled: root.on
        opacity: enabled ? 1 : 0.5
        title: "На каком мониторе играть"
        Choices {
            options: {
                const list = [{ value: "", label: "Там, где открылась" }].concat(Quickshell.screens.map(screen => ({ value: screen.name, label: [screen.name, screen.model].filter(text => text && !text.startsWith("0x")).join("  ") })));
                const own = root.values.monitor;
                return list.some(item => item.value === own) ? list : list.concat([{ value: own, label: own + " (отключён)" }]);
            }
            value: root.values.monitor
            onChosen: value => Games.change("monitor", value)
        }
    }
    Button {
        icon: root.more ? "close" : "plus"
        label: root.more ? "Скрыть дополнительное" : "Дополнительно"
        onClicked: root.more = !root.more
    }
    Card {
        visible: root.more
        enabled: root.on
        SwitchRow {
            label: "Не выпускать мышь из игры"
            note: "Если курсор случайно уходит на соседний монитор. Выйти можно клавишами SUPER + CTRL + ← →"
            on: root.values.confine === "on"
            onClicked: root.flip("confine")
        }
        SwitchRow {
            label: "Частота монитора под игру (FreeSync)"
            note: "Картинка плавнее, если монитор это умеет. Если она мерцает, выключите"
            on: root.values.vrr === "on"
            onClicked: root.flip("vrr")
        }
        SwitchRow {
            label: "Наименьшая задержка"
            note: "Кадр показывается сразу, не дожидаясь монитора. Возможны разрывы картинки"
            on: root.values.tearing === "on"
            onClicked: root.flip("tearing")
        }
    }
}

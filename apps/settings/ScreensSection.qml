import Quickshell
import Quickshell.Io
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Экраны: разрешение, частота, масштаб, поворот, расположение.
// Новые значения сначала действуют на пробу. Если картинка пропала и человек не ответил
// за 15 секунд, возвращаются прежние.
Page {
    id: root
    title: "Экраны"
    property var monitors: []
    property int chosen: 0
    readonly property var now: monitors[chosen] ?? null
    property int seconds: 0
    property bool changed: false

    function load(): void { reader.running = true; }
    Component.onCompleted: load()
    // Монитор подключили или отключили, пока окно открыто
    Connections {
        target: Quickshell
        function onScreensChanged() { if (!root.changed && root.seconds === 0) root.load(); }
    }

    Process {
        id: reader
        command: ["hyprctl", "monitors", "all", "-j"]
        stdout: StdioCollector {
            onStreamFinished: {
                if (!text.startsWith("["))
                    return;
                root.monitors = JSON.parse(text).map(item => ({
                    name: item.name,
                    model: [item.make, item.model].filter(part => part && !part.startsWith("0x")).join(" "),
                    on: !item.disabled,
                    mode: item.disabled ? "preferred" : `${item.width}x${item.height}@${item.refreshRate.toFixed(2)}`,
                    modes: [...new Set(item.availableModes.map(mode => mode.replace("Hz", "")))],
                    x: Math.max(0, item.x), y: Math.max(0, item.y),
                    scale: item.disabled ? 1 : Number(item.scale.toFixed(6)),
                    turn: item.transform
                }));
                root.changed = false;
                root.chosen = Math.min(root.chosen, root.monitors.length - 1);
            }
        }
    }

    // Размер на столе: с учётом масштаба и поворота
    function size(item: var): var {
        const [w, h] = item.mode.split("@")[0].split("x").map(Number);
        if (!h)
            return { w: 1920, h: 1080 };
        return item.turn % 2 ? { w: h / item.scale, h: w / item.scale } : { w: w / item.scale, h: h / item.scale };
    }

    function edit(values: var): void {
        const list = monitors.map((item, index) => index === chosen ? Object.assign({}, item, values) : item);
        monitors = arrange(list);
        changed = true;
    }

    // Экраны стоят в ряд слева направо, без щелей. Порядок меняют кнопками
    function arrange(list: var): var {
        const order = list.filter(item => item.on).sort((a, b) => a.x - b.x);
        let x = 0;
        const places = {};
        for (const item of order) {
            places[item.name] = x;
            x += Math.round(size(item).w);
        }
        return list.map(item => Object.assign({}, item, { x: places[item.name] ?? 0, y: 0 }));
    }
    function move(step: int): void {
        const order = monitors.filter(item => item.on).sort((a, b) => a.x - b.x);
        const place = order.findIndex(item => item.name === now.name);
        const other = order[place + step];
        if (!other)
            return;
        edit({ x: other.x + step * 0.5 });
    }

    // Hyprland принимает только масштаб, при котором размеры остаются целыми
    function scales(item: var): var {
        const [w, h] = item.mode.split("@")[0].split("x").map(Number);
        const exact = value => {
            const steps = Math.round(value * 120);
            for (let i = 0; i < 12; i++)
                for (const n of [steps + i, steps - i])
                    if (w * 120 % n === 0 && h * 120 % n === 0)
                        return n / 120;
            return 0;
        };
        const list = [1, 1.25, 1.5, 1.75, 2, 2.5, 3].map(exact).filter(value => value > 0 && w / value >= 960);
        return [...new Set([...list, item.scale])].sort((a, b) => a - b);
    }

    function rule(item: var): string {
        return item.on ? `hl.monitor({ output = "${item.name}", mode = "${item.mode}", position = "${item.x}x${item.y}", scale = ${item.scale}, transform = ${item.turn} })`
            : `hl.monitor({ output = "${item.name}", disabled = true })`;
    }
    // Второй раз нужен из-за ошибки Hyprland 0.55: после первого панель и обои остаются на старом месте
    function twice(args: var): void {
        Quickshell.execDetached(["sh", "-c", 'hyprctl "$@"; sleep 0.5; hyprctl "$@"', "sh", ...args]);
    }
    function tryIt(): void {
        twice(["eval", monitors.map(rule).join("; ")]);
        seconds = 15;
    }
    function keep(): void {
        seconds = 0;
        file.setText(monitors.map(item => item.on ? `${item.name}|${item.mode}|${item.x}x${item.y}|${item.scale}|${item.turn}\n` : `${item.name}|off\n`).join(""));
        changed = false;
    }
    function giveUp(): void {
        seconds = 0;
        twice(["reload"]);
        again.start();
    }
    // Ушли из раздела, не ответив: значит, нет
    Component.onDestruction: if (seconds > 0) twice(["reload"])
    Timer { id: again; interval: 1500; onTriggered: root.load() }
    Timer {
        running: root.seconds > 0
        interval: 1000
        repeat: true
        onTriggered: if (--root.seconds === 0) root.giveUp()
    }
    FileView {
        id: file
        path: `${Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config"}/sp-linux/monitors.conf`
        printErrors: false
        preload: false
    }

    // Схема: как экраны стоят на столе
    Rectangle {
        id: map
        Layout.fillWidth: true
        implicitHeight: 200
        radius: Theme.radius + 4
        color: Theme.surface
        readonly property real total: Math.max(1, ...root.monitors.filter(item => item.on).map(item => item.x + root.size(item).w))
        readonly property real tall: Math.max(1, ...root.monitors.filter(item => item.on).map(item => root.size(item).h))
        readonly property real ratio: Math.min((width - 48) / total, (height - 40) / tall, 0.12)

        Repeater {
            model: root.monitors
            Clickable {
                id: box
                required property var modelData
                required property int index
                visible: modelData.on
                x: (map.width - map.total * map.ratio) / 2 + modelData.x * map.ratio + 2
                y: (map.height - map.tall * map.ratio) / 2
                width: root.size(modelData).w * map.ratio - 4
                height: root.size(modelData).h * map.ratio
                color: root.chosen === index ? Theme.accent : Theme.hover
                onClicked: root.chosen = index
                Label {
                    anchors.centerIn: parent
                    width: parent.width - 12
                    horizontalAlignment: Text.AlignHCenter
                    text: box.modelData.name
                    color: root.chosen === box.index ? Theme.accentText : Theme.text
                    font.weight: Font.DemiBold
                }
            }
        }
    }

    // Выключенных экранов на схеме нет, поэтому выбор отдельной строкой
    Choices {
        visible: root.monitors.length > 1
        options: root.monitors.map((item, index) => ({ value: index, label: item.name + (item.on ? "" : " (выключен)") }))
        value: root.chosen
        onChosen: value => root.chosen = value
    }

    Card {
        visible: root.now !== null
        enabled: root.seconds === 0
        title: root.now?.model || root.now?.name || ""

        SwitchRow {
            visible: root.monitors.length > 1
            label: "Экран включён"
            on: root.now?.on ?? false
            // Последний включённый экран выключать нельзя
            enabled: !on || root.monitors.filter(item => item.on).length > 1
            onClicked: root.edit({ on: !on, mode: root.now.mode === "preferred" ? root.now.modes[0] : root.now.mode, x: on ? 0 : 1e6 })
        }
        ColumnLayout {
            visible: root.now?.on ?? false
            spacing: 8
            Label { text: "Разрешение"; color: Theme.dim }
            Choices {
                id: sizes
                property bool all: false
                readonly property var every: [...new Set((root.now?.modes ?? []).map(mode => mode.split("@")[0]))]
                options: (all ? every : every.slice(0, 5)).map(size => ({ value: size, label: size.replace("x", " × ") }))
                    .concat(!all && every.length > 5 ? [{ value: "", label: "Ещё" }] : [])
                value: root.now?.mode.split("@")[0]
                onChosen: value => {
                    if (value === "")
                        all = true;
                    else
                        root.edit({ mode: root.now.modes.find(mode => mode.startsWith(value + "@")), scale: 1 });
                }
            }
            Label { text: "Частота, раз в секунду"; color: Theme.dim }
            Choices {
                options: (root.now?.modes ?? []).filter(mode => mode.split("@")[0] === root.now.mode.split("@")[0])
                    .map(mode => ({ value: mode, label: Math.round(Number(mode.split("@")[1]) * 10) / 10 + " Гц" }))
                value: root.now?.mode
                onChosen: value => root.edit({ mode: value })
            }
            Label { text: "Масштаб"; color: Theme.dim }
            Choices {
                options: root.now?.on ? root.scales(root.now).map(value => ({ value, label: Math.round(value * 100) + "%" })) : []
                value: root.now?.scale
                onChosen: value => root.edit({ scale: value })
            }
            Label { text: "Поворот"; color: Theme.dim }
            Choices {
                options: [{ value: 0, label: "Нет" }, { value: 1, label: "90°" }, { value: 2, label: "180°" }, { value: 3, label: "270°" }]
                value: root.now?.turn
                onChosen: value => root.edit({ turn: value })
            }
            RowLayout {
                visible: root.monitors.filter(item => item.on).length > 1
                spacing: 8
                Label { text: "Место"; color: Theme.dim; Layout.rightMargin: 8 }
                Button { label: "Левее"; onClicked: root.move(-1) }
                Button { label: "Правее"; onClicked: root.move(1) }
            }
        }
    }

    // Полоса внизу окна: видна всегда, даже если страница прокручена
    Rectangle {
        Component.onCompleted: parent = root
        z: 1
        visible: root.changed || root.seconds > 0
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: 64
        color: Theme.surface
        MouseArea { anchors.fill: parent }
        RowLayout {
            anchors { fill: parent; leftMargin: 24; rightMargin: 24 }
            spacing: 8
            Label {
                Layout.fillWidth: true
                text: root.seconds > 0 ? `Всё хорошо видно? Если не ответить, через ${root.seconds} с вернётся как было` : "Изменения ещё не действуют"
                wrapMode: Text.Wrap
            }
            Button { visible: root.seconds === 0; label: "Отмена"; onClicked: root.load() }
            Button { visible: root.seconds === 0; label: "Попробовать"; main: true; onClicked: root.tryIt() }
            Button { visible: root.seconds > 0; label: "Вернуть"; onClicked: root.giveUp() }
            Button { visible: root.seconds > 0; label: "Оставить"; main: true; onClicked: root.keep() }
        }
    }
    Item { visible: root.changed; implicitHeight: 64 }
}

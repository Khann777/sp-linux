import Quickshell
import Quickshell.Io
import QtQuick
import qs.services
import qs.widgets
import "../Units.js" as Units

// Содержимое одной папки, корзины или результаты поиска: выбор, клавиши, перетаскивание.
// Сами действия выполняет окно (files.qml)
FocusScope {
    id: root
    property string path
    // Не пусто: вместо папки показываем найденное в ней
    property string query: ""
    property var window
    property var folderIcons: ({})
    property var cut: []
    readonly property bool trash: path === "trash:"
    readonly property bool list: Settings.filesView === "list" || query !== "" || trash

    property var items: []
    property bool loading: true
    property bool more: false
    property string error: ""
    property real free: 0
    property bool writable: false
    property var chosen: ({})
    property int cursor: -1
    property int anchor: -1
    // Что выделить, когда оно появится в списке
    property var awaited: []
    property bool dragging: false

    signal openFolder(string path)
    signal openTab(string path)
    signal openFile(var item)
    signal itemMenu(real x, real y)
    signal emptyMenu(real x, real y)
    signal dropped(var drop, string path, var area)
    signal key(string name)

    readonly property var shown: {
        const visible = trash || Settings.filesHidden ? items.slice() : items.filter(item => !item.hidden);
        if (query !== "")
            return visible;
        const names = (a, b) => a.sortName < b.sortName ? -1 : a.sortName > b.sortName ? 1 : 0;
        const by = { name: names, time: (a, b) => b.time - a.time || names(a, b), size: (a, b) => b.size - a.size || names(a, b), kind: (a, b) => a.kind.localeCompare(b.kind) || names(a, b) }[Settings.filesSort] ?? names;
        if (trash)
            return visible.sort((a, b) => a.deleted < b.deleted ? 1 : a.deleted > b.deleted ? -1 : 0);
        const turn = Settings.filesReverse ? -1 : 1;
        return visible.sort((a, b) => a.folder !== b.folder ? (a.folder ? -1 : 1) : turn * by(a, b));
    }
    readonly property var selection: shown.filter(item => chosen[item.key])
    onShownChanged: pickAwaited()

    // «Глава 2» раньше, чем «Глава 10»
    function prepare(item: var): var {
        item.sortName = item.name.toLowerCase().replace(/ё/g, "е").replace(/\d+/g, digits => digits.padStart(12, "0"));
        item.key = item.id ?? item.path;
        return item;
    }
    function url(path: string): string { return "file://" + path.split("/").map(encodeURIComponent).join("/"); }
    function folderIcon(path: string): string { return folderIcons[path] ?? "folder"; }
    function isCut(path: string): bool { return cut.includes(path); }
    function when(item: var): string {
        const date = item.deleted ? new Date(item.deleted) : new Date(item.time * 1000);
        const today = new Date();
        return Qt.locale("ru_RU").toString(date, date.toDateString() === today.toDateString() ? "сегодня, HH:mm" : date.getFullYear() === today.getFullYear() ? "d MMM, HH:mm" : "d MMM yyyy");
    }

    // Чтение
    property var reader: null
    function load(): void {
        reader?.destroy();
        [items, chosen, error, more, loading, free, writable] = [[], {}, "", false, true, 0, false];
        [cursor, anchor] = [-1, -1];
        if (path === "")
            return;
        reader = (query !== "" ? finding : trash ? emptying : watching).createObject(root);
    }
    onPathChanged: Qt.callLater(load)
    onQueryChanged: Qt.callLater(load)
    Component {
        id: watching
        Process {
            running: true
            command: ["spctl", "manage", "watch", root.path]
            stdout: SplitParser {
                onRead: line => {
                    const answer = JSON.parse(line);
                    [root.error, root.free, root.writable, root.loading] = [answer.error ?? "", answer.free ?? 0, answer.writable, false];
                    if (answer.select)
                        root.awaited = [answer.select];
                    root.items = answer.items.map(root.prepare);
                    // Открыли файл: дальше живём в его папке
                    if (answer.path !== root.path)
                        root.openFolder(answer.path);
                }
            }
        }
    }
    Component {
        id: finding
        Process {
            running: true
            command: ["spctl", "manage", "find", root.path, root.query, ...(Settings.filesHidden ? ["hidden"] : [])]
            property var waiting: []
            property Timer show: Timer { interval: 200; onTriggered: { root.items = root.items.concat(waiting); waiting = []; } }
            stdout: SplitParser {
                onRead: line => {
                    const answer = JSON.parse(line);
                    if (answer.end)
                        [root.loading, root.more] = [false, answer.more];
                    if (!answer.item)
                        return;
                    waiting.push(root.prepare(Object.assign({ place: answer.place || "здесь" }, answer.item)));
                    if (!show.running)
                        show.start();
                }
            }
            onExited: root.loading = false
        }
    }
    Component {
        id: emptying
        QtObject { Component.onCompleted: root.readTrash() }
    }
    function readTrash(): void {
        System.ask(["manage", "trash"], answer => {
            if (!trash)
                return;
            [error, loading] = [answer.error ?? "", false];
            items = answer.error ? [] : answer.map(item => prepare(Object.assign(item, { place: item.from.slice(0, item.from.lastIndexOf("/")) || "/" })));
        });
    }

    // Выбор
    function pick(index: int, modifiers: int): void {
        const item = shown[index];
        if (!item)
            return;
        if (modifiers & Qt.ShiftModifier && anchor >= 0) {
            const next = modifiers & Qt.ControlModifier ? Object.assign({}, chosen) : {};
            for (let i = Math.min(anchor, index); i <= Math.max(anchor, index); i++)
                next[shown[i].key] = true;
            chosen = next;
        } else if (modifiers & Qt.ControlModifier) {
            chosen = Object.assign({}, chosen, { [item.key]: !chosen[item.key] });
            anchor = index;
        } else {
            chosen = { [item.key]: true };
            anchor = index;
        }
        cursor = index;
        grid.positionViewAtIndex(index, GridView.Contain);
    }
    function pickAll(): void { chosen = Units.table(shown.map(item => [item.key, true])); }
    function pickAwaited(): void {
        if (awaited.length === 0)
            return;
        const found = shown.filter(item => awaited.includes(item.path));
        if (found.length === 0)
            return;
        awaited = [];
        chosen = Units.table(found.map(item => [item.key, true]));
        cursor = anchor = shown.indexOf(found[0]);
        Qt.callLater(() => grid.positionViewAtIndex(cursor, GridView.Contain));
    }
    function open(item: var): void {
        if (trash)
            return;
        if (item.folder)
            openFolder(item.path);
        else
            openFile(item);
    }

    // Перетаскивание: наружу и внутри окна
    function startDrag(): void {
        const paths = selection.filter(item => !item.broken).map(item => item.path);
        if (trash || paths.length === 0 || dragging)
            return;
        dragging = true;
        badge.words = paths.length === 1 ? selection[0].name : Units.count(paths.length, "файл", "файла", "файлов");
        badge.grabToImage(picture => {
            source.Drag.imageSource = picture.url;
            source.Drag.mimeData = { "text/uri-list": paths.map(url).join("\r\n") + "\r\n" };
            source.Drag.active = true;
        });
    }
    Item {
        id: source
        Drag.dragType: Drag.Automatic
        Drag.supportedActions: Qt.CopyAction
        Drag.onDragFinished: { Drag.active = false; root.dragging = false; }
    }
    Rectangle {
        id: badge
        property string words
        x: -1000
        width: Math.min(260, text.implicitWidth + 28)
        height: 34
        radius: Theme.radius
        color: Theme.accent
        Label { id: text; anchors { fill: parent; leftMargin: 14; rightMargin: 14 } text: badge.words; textFormat: Text.PlainText; color: Theme.accentText; font.weight: Font.DemiBold }
    }

    // Клавиши
    property string typed: ""
    Timer { id: typing; interval: 900; onTriggered: root.typed = "" }
    Keys.onPressed: event => {
        const ctrl = event.modifiers & Qt.ControlModifier, shift = event.modifiers & Qt.ShiftModifier, alt = event.modifiers & Qt.AltModifier;
        const move = { [Qt.Key_Left]: list ? 0 : -1, [Qt.Key_Right]: list ? 0 : 1, [Qt.Key_Up]: -grid.columns, [Qt.Key_Down]: grid.columns, [Qt.Key_PageUp]: -grid.columns * 6, [Qt.Key_PageDown]: grid.columns * 6, [Qt.Key_Home]: -1e6, [Qt.Key_End]: 1e6 }[event.key];
        event.accepted = true;
        if (alt && event.key === Qt.Key_Left) key("back");
        else if (alt && event.key === Qt.Key_Right) key("forward");
        else if (alt && event.key === Qt.Key_Up || event.key === Qt.Key_Backspace) key("up");
        else if (move !== undefined && shown.length > 0) pick(Math.max(0, Math.min(shown.length - 1, cursor < 0 ? 0 : cursor + move)), event.modifiers & Qt.ShiftModifier);
        else if (alt && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)) key("properties");
        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { if (selection.length > 0) open(selection[0]); }
        else if (event.key === Qt.Key_Delete) key(shift ? "erase" : "trash");
        else if (event.key === Qt.Key_F2) key("rename");
        else if (event.key === Qt.Key_F5) load();
        else if (event.key === Qt.Key_Escape) key("escape");
        else if (ctrl) {
            // Клавиши, а не буквы: в русской раскладке Ctrl+C - это Ctrl+С
            const name = { 38: "all", 54: "copy", 53: "cut", 55: "paste", 52: shift ? "redo" : "undo", 41: "find", 28: "tab", 25: "close", 43: "hidden", 46: "path", 57: shift ? "folder" : "" }[event.nativeScanCode];
            if (name === "all") pickAll();
            else if (name) key(name);
            else event.accepted = false;
        } else if (event.text.length === 1 && event.text > " ") {
            typed += event.text.toLowerCase().replace("ё", "е");
            typing.restart();
            const at = shown.findIndex(item => item.name.toLowerCase().replace(/ё/g, "е").startsWith(typed));
            if (at >= 0)
                pick(at, Qt.NoModifier);
        } else event.accepted = false;
    }

    GridView {
        id: grid
        readonly property int columns: root.list ? 1 : Math.max(1, Math.floor(width / 124))
        anchors { fill: parent; margins: 10 }
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        // Мышью здесь выбирают, а не тянут страницу
        interactive: false
        cellWidth: Math.floor(width / columns)
        cellHeight: root.list ? 38 : 126
        model: ScriptModel { values: root.shown; objectProp: "key" }
        delegate: FileItem { view: root; width: grid.cellWidth; height: grid.cellHeight }

        // Пустое место: снять выбор, меню папки, рамка выделения
        MouseArea {
            z: -1
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            property point from
            onPressed: event => {
                root.forceActiveFocus();
                from = Qt.point(event.x, event.y + grid.contentY);
                if (event.button === Qt.LeftButton && !(event.modifiers & Qt.ControlModifier))
                    root.chosen = {};
            }
            onPositionChanged: event => {
                if (!(pressedButtons & Qt.LeftButton))
                    return;
                const y = event.y + grid.contentY;
                [frame.x, frame.y, frame.width, frame.height] = [Math.min(from.x, event.x), Math.min(from.y, y) - grid.contentY, Math.abs(event.x - from.x), Math.abs(y - from.y)];
                frame.visible = true;
                const first = Math.floor((frame.y + grid.contentY) / grid.cellHeight), last = Math.floor((frame.y + frame.height + grid.contentY) / grid.cellHeight);
                const left = Math.floor(frame.x / grid.cellWidth), right = Math.min(grid.columns - 1, Math.floor((frame.x + frame.width) / grid.cellWidth));
                const next = {};
                for (let line = first; line <= last; line++)
                    for (let column = left; column <= right; column++)
                        if (root.shown[line * grid.columns + column])
                            next[root.shown[line * grid.columns + column].key] = true;
                root.chosen = next;
            }
            onReleased: event => {
                frame.visible = false;
                if (event.button === Qt.RightButton) {
                    root.chosen = {};
                    const at = mapToItem(root.window, event.x, event.y);
                    root.emptyMenu(at.x, at.y);
                }
            }
        }
        Rectangle { id: frame; parent: grid; visible: false; color: Qt.alpha(Theme.accent, 0.15); border.width: 1; border.color: Theme.accent; radius: 4 }
        WheelHandler {
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            onWheel: event => grid.contentY = Math.max(0, Math.min(Math.max(0, grid.contentHeight - grid.height), grid.contentY - (event.pixelDelta.y || event.angleDelta.y)))
        }
    }
    DropArea {
        z: -1
        anchors.fill: parent
        enabled: !root.trash && root.query === "" && !root.dragging
        keys: ["text/uri-list"]
        onDropped: drop => root.dropped(drop, root.path, root)
    }
    // Полоса прокрутки: её можно тянуть
    Rectangle {
        visible: grid.visibleArea.heightRatio < 1
        anchors { right: parent.right; rightMargin: 3 }
        y: 10 + grid.visibleArea.yPosition * grid.height
        width: 6
        height: Math.max(24, grid.visibleArea.heightRatio * grid.height)
        radius: 3
        color: Theme.line
        MouseArea {
            anchors { fill: parent; margins: -4 }
            property real from
            onPressed: event => from = event.y
            onPositionChanged: event => grid.contentY = Math.max(0, Math.min(grid.contentHeight - grid.height, grid.contentY + (event.y - from) / grid.height * grid.contentHeight))
        }
    }
    Label {
        anchors.centerIn: parent
        width: Math.min(parent.width - 60, 420)
        visible: text !== ""
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        color: Theme.dim
        text: root.error !== "" ? root.error
            : root.shown.length > 0 ? ""
            : root.loading ? (root.query ? "Ищу" : "")
            : root.query ? "Ничего не нашлось" : root.trash ? "Корзина пуста" : root.items.length > 0 ? "Здесь только скрытые файлы" : "Папка пуста"
    }
}

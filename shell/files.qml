//@ pragma AppId sp-files
//@ pragma IconTheme Adwaita
// Файлы: папки, диски, корзина. Части окна лежат в apps/files, работу с файлами
// выполняет spctl manage: он же следит, чтобы ничего не перезаписалось и не пропало.
import Quickshell
import Quickshell.Io
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets
import qs.apps.files
import "apps/Units.js" as Units

ShellRoot {
    AppWindow {
        id: window
        title: "Файлы"
        property string home: Quickshell.env("HOME")
        property var places: ({ folders: [], disks: [], trash: false })
        property var tabs: [{ path: "", back: [], next: [] }]
        property int current: 0
        readonly property var tab: tabs[current]
        property string query: ""
        property string mounting: ""
        // Вырезанное: при вставке переносится, а не копируется
        property var cut: []
        // Чем отменить последние действия и чем вернуть отменённое
        property var undone: []
        property var done: []

        function folder(text: string): string {
            if (text === "")
                return home;
            let path = text;
            if (text.startsWith("file://")) {
                try { path = decodeURIComponent(text.slice(7)); } catch (e) { path = text.slice(7); }
            }
            return path.length > 1 ? path.replace(/\/+$/, "") : path;
        }
        // Первый запуск открывает папку, следующие - вкладку в этом же окне
        onOpened: what => {
            if (tab.path === "")
                go(folder(what));
            else if (what !== "")
                addTab(folder(what));
        }

        // Вкладки и переходы
        function change(next: var): void { tabs = tabs.map((tab, index) => index === current ? Object.assign({}, tab, next) : tab); }
        function go(path: string): void {
            query = search.text = "";
            if (path !== tab.path)
                change({ path, back: tab.path ? [...tab.back, tab.path] : [], next: [] });
            view.forceActiveFocus();
        }
        function back(): void {
            if (query !== "")
                query = search.text = "";
            else if (tab.back.length > 0)
                change({ path: tab.back[tab.back.length - 1], back: tab.back.slice(0, -1), next: [tab.path, ...tab.next] });
        }
        function forward(): void {
            if (tab.next.length > 0)
                change({ path: tab.next[0], back: [...tab.back, tab.path], next: tab.next.slice(1) });
        }
        function up(): void {
            if (tab.path === "trash:" || tab.path === "/")
                return;
            view.awaited = [tab.path];
            go(tab.path.slice(0, tab.path.lastIndexOf("/")) || "/");
        }
        function addTab(path: string): void {
            tabs = [...tabs, { path, back: [], next: [] }];
            query = search.text = "";
            current = tabs.length - 1;
        }
        function closeTab(index: int): void {
            if (tabs.length === 1) {
                Qt.quit();
                return;
            }
            const next = index < current || current === tabs.length - 1 ? current - 1 : current;
            // Сначала номер, потом список: номер всегда внутри списка
            const left = tabs.filter((tab, number) => number !== index);
            current = Math.max(0, Math.min(next, left.length - 1));
            tabs = left;
            query = search.text = "";
        }
        function name(path: string): string { return path === "trash:" ? "Корзина" : path === home ? "Домашняя папка" : path.slice(path.lastIndexOf("/") + 1) || "Компьютер"; }

        // Действия с файлами
        function amount(items: var): string { return items.length === 1 ? `«${name(items[0])}»` : Units.count(items.length, "файл", "файла", "файлов"); }
        function after(title: string, result: var, undoing: bool): void {
            if (!result)
                return;
            if (result.undo?.length > 0) {
                done = [...done, { title, ops: result.undo }].slice(-30);
                if (!undoing)
                    undone = [];
            }
            if (result.made?.length > 0)
                view.awaited = result.made;
            if (view.trash)
                view.readTrash();
        }
        // Быстрое: можно делать, даже пока копируется что-то большое
        function quick(title: string, op: var, then: var): void {
            brief.createObject(window, { title, input: JSON.stringify([op]), then: then ?? null });
        }
        Component {
            id: brief
            Process {
                id: small
                property string title
                property string input
                property var then
                running: true
                stdinEnabled: true
                command: ["spctl", "manage", "do"]
                onStarted: { write(input + "\n"); stdinEnabled = false; }
                stdout: StdioCollector { id: answer }
                onExited: {
                    let result = null;
                    try { result = JSON.parse(answer.text.trim().split("\n").pop()); } catch (e) {}
                    if (!System.busy || result?.error)
                        System.error = result ? result.error : "Не получилось: нет ответа";
                    window.after(title, result, false);
                    if (then && result)
                        then(result);
                    small.destroy();
                }
            }
        }
        function perform(title: string, ops: var, undoing: bool, then: var): void {
            System.run(title, ["manage", "do"], JSON.stringify(ops), (ok, error, result) => {
                after(title, result, undoing);
                if (then && result)
                    then(result);
            }, true);
        }
        function transfer(moving: bool, items: var, to: string, clash: string): void {
            perform((moving ? "Переношу " : "Копирую ") + amount(items), [{ do: moving ? "move" : "copy", items, to, clash }], false, result => {
                if (result.clash?.length > 0)
                    busyNames.ask(result.clash, name(to), choice => transfer(moving, items, to, choice));
                else if (moving && result.ok)
                    cut = [];
            });
        }
        function undo(): void {
            if (done.length === 0 || System.busy)
                return;
            const last = done[done.length - 1];
            done = done.slice(0, -1);
            perform("Отменяю: " + last.title, last.ops, true, result => {
                // Обратное к отмене уходит в другой список
                if (result.undo?.length > 0) {
                    done = done.slice(0, -1);
                    undone = [...undone, { title: last.title, ops: result.undo }];
                }
            });
        }
        function redo(): void {
            if (undone.length === 0 || System.busy)
                return;
            const last = undone[undone.length - 1];
            undone = undone.slice(0, -1);
            perform("Повторяю: " + last.title, last.ops, true, null);
        }
        function toTrash(items: var): void {
            if (items.length === 0)
                return;
            quick("удаление " + amount(items), { do: "trash", items }, result => {
                if (result.no_trash?.length > 0)
                    erase(result.no_trash, "На этом диске нет корзины. ");
            });
        }
        function erase(items: var, why: string): void {
            confirm.ask(`Удалить ${amount(items)} навсегда?`, why + "Вернуть не получится.", "Удалить навсегда", () => perform("Удаляю " + amount(items), [{ do: "erase", items }], false, null));
        }
        function toClipboard(cutting: bool): void {
            const items = view.selection.filter(item => !item.broken).map(item => item.path);
            if (items.length === 0 || view.trash)
                return;
            cut = cutting ? items : [];
            clip.createObject(window, { input: JSON.stringify(items) });
        }
        Component {
            id: clip
            Process {
                id: clipping
                property string input
                running: true
                stdinEnabled: true
                command: ["spctl", "manage", "clip"]
                onStarted: { write(input + "\n"); stdinEnabled = false; }
                onExited: code => { if (code !== 0) System.error = "Не удалось скопировать: буфер обмена недоступен"; clipping.destroy(); }
            }
        }
        function paste(to: string): void {
            System.ask(["manage", "pasted"], paths => {
                if (paths.error || paths.length === 0) {
                    System.error = "В буфере обмена нет файлов";
                    return;
                }
                const moving = cut.length > 0 && paths.length === cut.length && paths.every(path => cut.includes(path));
                transfer(moving, paths, to, "ask");
            });
        }
        function dropped(drop: var, to: string, area: var): void {
            const items = (drop.urls ?? []).map(url => url.toString()).filter(url => url.startsWith("file://")).map(url => folder(url));
            drop.accept(Qt.CopyAction);
            if (items.length === 0)
                return;
            if (to === "trash:") {
                toTrash(items);
                return;
            }
            // Отпустили там же, где взяли
            if (items.every(item => item.slice(0, item.lastIndexOf("/")) === to) || items.includes(to))
                return;
            const at = area.mapToItem(menu, drop.x, drop.y);
            Qt.callLater(() => menu.open(at.x, at.y, [
                { label: `Перенести в «${name(to)}»`, icon: "forward", run: () => transfer(true, items, to, "ask") },
                { label: `Скопировать в «${name(to)}»`, icon: "copy", run: () => transfer(false, items, to, "ask") },
                null,
                { label: "Отмена", icon: "close", run: () => {} }
            ]));
        }
        function launch(command: var): void { Quickshell.execDetached(["systemd-run", "--user", "--scope", "--quiet", "--collect", "--slice=app.slice", ...command]); }
        function openFile(item: var): void { launch(["gio", "open", item.path]); }

        function itemMenu(x: real, y: real): void {
            const all = view.selection, one = all.length === 1 ? all[0] : null;
            if (all.length === 0)
                return;
            if (view.trash) {
                const ids = all.map(item => item.id);
                menu.open(x, y, [
                    { label: "Вернуть на место", icon: "history", run: () => quick("возврат", { do: "restore", ids }) },
                    { label: "Удалить навсегда", icon: "trash", danger: true, run: () => confirm.ask("Удалить навсегда?", all.length === 1 ? all[0].name : Units.count(all.length, "файл", "файла", "файлов"), "Удалить навсегда", () => perform("Удаляю", [{ do: "erase-trash", ids }], false, null)) }
                ]);
                return;
            }
            if (all.some(item => item.broken)) {
                menu.open(x, y, [{ label: "Имя записано в старой кодировке", icon: "warning", run: () => {} }]);
                return;
            }
            const items = all.map(item => item.path);
            const archive = one && !one.folder && /\.(zip|tar|tgz|tar\.(gz|xz|bz2|zst))$/i.test(one.name);
            menu.open(x, y, [
                one ? { label: "Открыть", icon: one.folder ? "folder" : "play", run: () => view.open(one) } : undefined,
                one?.folder ? { label: "Открыть в новой вкладке", icon: "plus", run: () => addTab(one.path) } : undefined,
                one && !one.folder ? { label: "Открыть с помощью", icon: "app", run: () => openWith.ask(one) } : undefined,
                query !== "" && one ? { label: "Показать в папке", icon: "folder", run: () => { const path = one.path; go(path.slice(0, path.lastIndexOf("/")) || "/"); view.awaited = [path]; } } : undefined,
                archive ? { label: "Распаковать сюда", icon: "install", run: () => perform("Распаковываю " + one.name, [{ do: "unpack", path: one.path }], false, null) } : undefined,
                null,
                { label: "Вырезать", note: "Ctrl+X", run: () => toClipboard(true) },
                { label: "Копировать", icon: "copy", note: "Ctrl+C", run: () => toClipboard(false) },
                one?.folder ? { label: "Вставить внутрь", run: () => paste(one.path) } : undefined,
                null,
                one ? { label: "Переименовать", icon: "brush", note: "F2", run: () => rename(one) } : undefined,
                { label: "В корзину", icon: "trash", note: "Delete", run: () => toTrash(items) },
                null,
                { label: "Свойства", icon: "list", note: "Alt+Enter", run: () => properties.ask(items) }
            ]);
        }
        function emptyMenu(x: real, y: real): void {
            if (view.trash) {
                menu.open(x, y, [{ label: "Очистить корзину", icon: "trash", danger: true, run: () => emptyTrash() }]);
                return;
            }
            if (query !== "")
                return;
            const last = done[done.length - 1];
            menu.open(x, y, [
                { label: "Новая папка", icon: "folder", note: "Ctrl+Shift+N", run: () => create(true) },
                { label: "Новый текстовый файл", icon: "file", run: () => create(false) },
                null,
                { label: "Вставить", note: "Ctrl+V", run: () => paste(tab.path) },
                last ? { label: "Отменить: " + last.title[0].toLowerCase() + last.title.slice(1), icon: "back", note: "Ctrl+Z", run: () => undo() } : undefined,
                null,
                { label: "Терминал в этой папке", icon: "app", run: () => launch(["foot", "--working-directory=" + tab.path]) },
                { label: "Свойства папки", icon: "list", run: () => properties.ask([tab.path]) }
            ]);
        }
        function viewMenu(x: real, y: real): void {
            const sort = (id, label) => ({ label, on: Settings.filesSort === id, run: () => Settings.filesSort = id });
            menu.open(x, y, [
                { label: "Плитка", on: Settings.filesView === "grid", run: () => Settings.filesView = "grid" },
                { label: "Список", on: Settings.filesView === "list", run: () => Settings.filesView = "list" },
                null,
                sort("name", "По имени"), sort("time", "По дате, новые сверху"), sort("size", "По размеру, большие сверху"), sort("kind", "По типу"),
                { label: "В обратном порядке", on: Settings.filesReverse, run: () => Settings.filesReverse = !Settings.filesReverse },
                null,
                { label: "Скрытые файлы", note: "Ctrl+H", on: Settings.filesHidden, run: () => Settings.filesHidden = !Settings.filesHidden }
            ]);
        }
        function emptyTrash(): void {
            if (view.items.length > 0)
                confirm.ask("Очистить корзину?", "Всё, что в ней лежит, удалится навсегда: " + Units.count(view.items.length, "файл", "файла", "файлов"), "Очистить", () => perform("Очищаю корзину", [{ do: "empty-trash" }], false, null));
        }
        function rename(item: var): void {
            naming.ask("Новое имя", item.name, item.folder ? item.name.length : item.name.replace(/(\.tar)?\.[^.]+$/, "").length, "Переименовать", text => quick("переименование", { do: "rename", path: item.path, name: text }));
        }
        function create(folder: bool): void {
            const base = folder ? "Новая папка" : "Новый файл.txt";
            naming.ask(folder ? "Новая папка" : "Новый файл", base, folder ? base.length : base.length - 4, "Создать", text => quick("создание «" + text + "»", { do: folder ? "folder" : "file", at: tab.path, name: text }));
        }
        function press(name: string): void {
            const items = view.selection.filter(item => !item.broken).map(item => item.path);
            const actions = {
                back, forward, up, undo, redo,
                trash: () => { if (!view.trash) toTrash(items); },
                erase: () => { if (!view.trash && items.length > 0) erase(items, ""); },
                rename: () => { if (!view.trash && items.length === 1) rename(view.selection[0]); },
                properties: () => { if (!view.trash) properties.ask(items.length > 0 ? items : [tab.path]); },
                copy: () => toClipboard(false), cut: () => toClipboard(true),
                paste: () => { if (!view.trash && query === "") paste(tab.path); },
                folder: () => { if (!view.trash && query === "") create(true); },
                find: () => search.input.forceActiveFocus(), path: () => pathBar.edit(),
                tab: () => addTab(tab.path), close: () => closeTab(current),
                hidden: () => Settings.filesHidden = !Settings.filesHidden,
                escape: () => { if (query !== "") query = search.text = ""; else { view.chosen = {}; cut = []; } }
            };
            // Одной строкой с ?.() компилятор QML в Qt 6.8 падает
            if (actions[name])
                actions[name]();
        }

        // Флешки появляются сами
        Process {
            running: true
            command: ["spctl", "manage", "places", "watch"]
            stdout: SplitParser {
                onRead: line => {
                    const next = JSON.parse(line);
                    if (!next)
                        return;
                    window.places = next;
                    // Диск вынули, а мы на нём стоим
                    const lost = window.tabs.some(tab => /^\/(run\/)?media\//.test(tab.path) && !next.disks.some(disk => disk.path && (tab.path === disk.path || tab.path.startsWith(disk.path + "/"))));
                    if (lost && view.error !== "")
                        window.go(window.home);
                }
            }
        }
        function mount(disk: var): void {
            mounting = disk.device;
            System.ask(["manage", "mount", disk.device], answer => {
                mounting = "";
                System.error = answer.error ?? "";
                if (answer.path)
                    go(answer.path);
            });
        }
        function eject(disk: var): void {
            // Пока папка открыта, диск считается занятым
            tabs = tabs.map(tab => tab.path === disk.path || tab.path.startsWith(disk.path + "/") ? { path: home, back: [], next: [] } : tab);
            mounting = disk.device;
            leaving.disk = disk;
            leaving.restart();
        }
        Timer {
            id: leaving
            property var disk
            interval: 400
            onTriggered: System.ask(["manage", "eject", disk.device], answer => { window.mounting = ""; System.error = answer.error ?? ""; })
        }

        PlacesBar {
            id: bar
            anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
            places: window.places
            path: window.tab.path
            busy: window.mounting
            onOpened: path => window.go(path)
            onMounted: disk => window.mount(disk)
            onEjected: disk => window.eject(disk)
            onDropped: (drop, path, area) => window.dropped(drop, path, area)
            onMenu: (place, x, y) => menu.open(x, y, [
                { label: "Открыть в новой вкладке", icon: "plus", run: () => window.addTab(place.target) },
                place.target === "trash:" ? { label: "Очистить корзину", icon: "trash", danger: true, run: () => { window.go("trash:"); window.emptySoon = true; } } : { label: "Свойства", icon: "list", run: () => properties.ask([place.target]) }
            ])
        }
        property bool emptySoon: false
        Connections {
            target: view
            function onItemsChanged() { if (window.emptySoon && view.trash) { window.emptySoon = false; window.emptyTrash(); } }
        }

        ColumnLayout {
            anchors { left: bar.right; right: parent.right; top: parent.top; bottom: parent.bottom }
            spacing: 0

            RowLayout {
                Layout.fillWidth: true
                Layout.margins: 10
                Layout.bottomMargin: 4
                spacing: 6
                component Tool: Clickable {
                    property string icon
                    implicitWidth: 36
                    implicitHeight: 38
                    opacity: enabled ? 1 : 0.35
                    Icon { anchors.centerIn: parent; name: parent.icon }
                }
                Tool { icon: "back"; enabled: window.tab.back.length > 0 || window.query !== ""; onClicked: window.back() }
                Tool { icon: "forward"; enabled: window.tab.next.length > 0; onClicked: window.forward() }
                Tool { icon: "up"; enabled: !view.trash && window.tab.path !== "/"; onClicked: window.up() }
                PathBar {
                    id: pathBar
                    path: window.tab.path
                    home: window.home
                    onOpened: path => window.go(path)
                    onDropped: (drop, path, area) => window.dropped(drop, path, area)
                }
                Field {
                    id: search
                    visible: !view.trash
                    Layout.fillWidth: false
                    Layout.preferredWidth: 190
                    implicitHeight: 38
                    icon: "search"
                    placeholder: "Найти здесь"
                    input.focus: false
                    onTextChanged: looking.restart()
                    onAccepted: { looking.stop(); window.query = text.trim(); view.forceActiveFocus(); }
                    input.Keys.onEscapePressed: { text = ""; window.query = ""; view.forceActiveFocus(); }
                    Timer { id: looking; interval: 400; onTriggered: if (search.text.trim().length !== 1) window.query = search.text.trim() }
                }
                Button { visible: view.trash && view.items.length > 0; label: "Очистить"; danger: true; onClicked: window.emptyTrash() }
                Tool { id: look; icon: "list"; onClicked: { const at = mapToItem(menu, width, height); window.viewMenu(at.x, at.y + 4); } }
            }
            // Вкладки видны, когда их больше одной
            ListView {
                id: strip
                visible: window.tabs.length > 1
                Layout.fillWidth: true
                Layout.leftMargin: 10
                Layout.rightMargin: 10
                implicitHeight: 36
                orientation: ListView.Horizontal
                spacing: 4
                clip: true
                model: window.tabs
                delegate: Clickable {
                    id: one
                    required property var modelData
                    required property int index
                    width: Math.min(200, (strip.width - 4 * window.tabs.length) / window.tabs.length)
                    height: 34
                    active: index === window.current
                    color: active ? Theme.surface : hovered || zone.containsDrag ? Theme.hover : "transparent"
                    buttons: Qt.LeftButton | Qt.MiddleButton
                    onPressed: which => { if (which === Qt.MiddleButton) window.closeTab(index); else { window.query = search.text = ""; window.current = index; } }
                    Label { anchors { left: parent.left; leftMargin: 12; right: shut.left; verticalCenter: parent.verticalCenter } text: window.name(one.modelData.path); textFormat: Text.PlainText; color: one.active ? Theme.text : Theme.dim }
                    Clickable { id: shut; anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter } width: 26; height: 26; onClicked: window.closeTab(one.index); Icon { anchors.centerIn: parent; name: "close"; size: 12; color: Theme.dim } }
                    DropArea { id: zone; anchors.fill: parent; keys: ["text/uri-list"]; onDropped: drop => window.dropped(drop, one.modelData.path, zone) }
                }
            }
            FolderView {
                id: view
                Layout.fillWidth: true
                Layout.fillHeight: true
                focus: true
                window: menu
                path: window.tab.path
                query: window.query
                cut: window.cut
                folderIcons: {
                    const icons = { install: "folder-download", file: "folder-documents", image: "folder-pictures", music: "folder-music", play: "folder-videos", screen: "user-desktop" };
                    return Units.table(window.places.folders.map(place => [place.path, icons[place.icon] ?? "folder"]));
                }
                onOpenFolder: path => window.go(path)
                onOpenTab: path => window.addTab(path)
                onOpenFile: item => window.openFile(item)
                onItemMenu: (x, y) => window.itemMenu(x, y)
                onEmptyMenu: (x, y) => window.emptyMenu(x, y)
                onDropped: (drop, path, area) => window.dropped(drop, path, area)
                onKey: name => window.press(name)
            }
            RowLayout {
                Layout.fillWidth: true
                Layout.leftMargin: 20
                Layout.rightMargin: 20
                Layout.bottomMargin: 8
                Label {
                    Layout.fillWidth: true
                    color: Theme.dim
                    font.pixelSize: Theme.fontSize - 1
                    text: {
                        const some = view.selection;
                        if (some.length > 0)
                            return `Выбрано ${some.length}` + (some.some(item => !item.folder) ? ", " + Units.size(some.reduce((sum, item) => sum + item.size, 0)) : "");
                        return view.loading || view.error ? "" : (window.query ? "Найдено " : "") + Units.count(view.shown.length, "объект", "объекта", "объектов") + (view.more ? ", показаны первые" : "");
                    }
                }
                Label { visible: view.free > 0 && !view.trash && window.query === ""; text: "Свободно " + Units.size(view.free); color: Theme.dim; font.pixelSize: Theme.fontSize - 1 }
            }
            JobBar { id: jobs; Layout.fillWidth: true }
        }

        PopupMenu { id: menu; onClosed: view.forceActiveFocus() }
        Confirm { id: confirm; z: 20; onVisibleChanged: if (!visible) view.forceActiveFocus() }
        NameDialog { id: naming; onClosed: view.forceActiveFocus() }
        InfoDialog { id: properties; onClosed: view.forceActiveFocus(); onRun: (path, on) => window.quick("право запуска", { do: "run", path, on }, () => properties.load()) }
        OpenWithDialog { id: openWith; onClosed: view.forceActiveFocus(); onLaunch: command => window.launch(command) }
        Dialog {
            id: busyNames
            property var names: []
            property string place
            property var action
            title: names.length === 1 ? `«${names[0]}» уже есть в «${place}»` : `В «${place}» уже есть ${Units.count(names.length, "такой файл", "таких файла", "таких файлов")}`
            wide: 560
            onClosed: view.forceActiveFocus()
            function ask(names: var, place: string, action: var): void { [this.names, this.place, this.action, this.visible] = [names, place, action, true]; forceActiveFocus(); }
            function choose(choice: string): void { visible = false; action(choice); view.forceActiveFocus(); }
            Label {
                visible: busyNames.names.length > 1
                Layout.fillWidth: true
                text: busyNames.names.slice(0, 6).join("\n") + (busyNames.names.length > 6 ? `\nи ещё ${busyNames.names.length - 6}` : "")
                textFormat: Text.PlainText
                color: Theme.dim
            }
            Label { Layout.fillWidth: true; text: "Если заменить, прежний файл уйдёт в корзину, и его можно будет вернуть"; color: Theme.dim; wrapMode: Text.Wrap }
            Flow {
                Layout.fillWidth: true
                spacing: 8
                Button { label: "Оставить оба"; main: true; onClicked: busyNames.choose("both") }
                Button { label: "Заменить"; onClicked: busyNames.choose("replace") }
                Button { label: "Пропустить"; onClicked: busyNames.choose("skip") }
                Button { label: "Отмена"; onClicked: busyNames.close() }
            }
        }
    }
}

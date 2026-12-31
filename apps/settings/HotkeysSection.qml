import Quickshell
import Quickshell.Io
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

Page {
    id: root
    title: "Клавиши"
    property string recording: ""
    property string problem: ""

    // Раскладки
    readonly property var languages: [["us", "Английский"], ["ru", "Русский"], ["kg", "Кыргызский"], ["kz", "Казахский"], ["ua", "Украинский"], ["de", "Немецкий"], ["fr", "Французский"], ["tr", "Турецкий"]]
    property var layouts: []
    property string options: ""
    property var newLayouts: []
    property string newOptions: ""
    readonly property bool changed: newLayouts.join() !== layouts.join() || newOptions !== options

    FileView {
        id: keyboard
        path: "/etc/default/keyboard"
        onLoaded: {
            const value = key => text().match(new RegExp(`^\\s*${key}="?([^"\\n]*)"?`, "m"))?.[1] ?? "";
            root.layouts = root.newLayouts = value("XKBLAYOUT").split(",").filter(item => item !== "");
            root.options = root.newOptions = value("XKBOPTIONS");
        }
    }

    Card {
        title: "Раскладки"
        note: "Первая включена после входа. Действует для всей системы и экрана входа"
        Flow {
            Layout.fillWidth: true
            spacing: 6
            Repeater {
                model: root.languages
                Clickable {
                    id: language
                    required property var modelData
                    readonly property int place: root.newLayouts.indexOf(modelData[0])
                    implicitWidth: words.implicitWidth + 24
                    implicitHeight: 34
                    color: place >= 0 ? Theme.accent : hovered ? Theme.line : Theme.hover
                    onClicked: {
                        if (place < 0 && root.newLayouts.length < 4)
                            root.newLayouts = [...root.newLayouts, modelData[0]];
                        else if (place >= 0 && root.newLayouts.length > 1)
                            root.newLayouts = root.newLayouts.filter(item => item !== modelData[0]);
                    }
                    Label {
                        id: words
                        anchors.centerIn: parent
                        text: (language.place >= 0 && root.newLayouts.length > 1 ? language.place + 1 + ". " : "") + language.modelData[1]
                        color: language.place >= 0 ? Theme.accentText : Theme.text
                    }
                }
            }
        }
        Label { text: "Переключать"; color: Theme.dim }
        Choices {
            options: [{ value: "grp:alt_shift_toggle", label: "ALT + SHIFT" }, { value: "grp:ctrl_shift_toggle", label: "CTRL + SHIFT" }, { value: "grp:caps_toggle", label: "Caps Lock" }]
            value: root.newOptions
            onChosen: value => root.newOptions = value
        }
        Button {
            visible: root.changed
            enabled: !System.busy
            label: "Применить"
            main: true
            onClicked: System.perform("Меняю раскладки", { do: "keyboard", layouts: root.newLayouts.join(","), options: root.newOptions }, ok => {
                keyboard.reload();
                if (ok)
                    Quickshell.execDetached(["hyprctl", "reload"]);
            })
        }
    }

    // Запись нового сочетания. На это время Hyprland переходит в пустой режим sp-record,
    // иначе вместо записи сработало бы старое действие.
    readonly property var codes: ({
        9: "Escape", 23: "Tab", 36: "Return", 65: "space", 22: "BackSpace", 119: "Delete", 118: "Insert", 110: "Home", 115: "End", 112: "Prior", 117: "Next",
        111: "up", 116: "down", 113: "left", 114: "right", 107: "Print", 20: "minus", 21: "equal", 34: "bracketleft", 35: "bracketright", 47: "semicolon",
        48: "apostrophe", 49: "grave", 51: "backslash", 59: "comma", 60: "period", 61: "slash", 95: "F11", 96: "F12"
    })
    function keyName(code: int): string {
        const row = (start, letters) => code >= start && code < start + letters.length ? letters[code - start] : "";
        return codes[code] ?? (row(10, "1234567890") || row(24, "QWERTYUIOP") || row(38, "ASDFGHJKL") || row(52, "ZXCVBNM") || (code >= 67 && code <= 76 ? "F" + (code - 66) : ""));
    }
    function submap(name: string): void {
        Quickshell.execDetached(["hyprctl", "dispatch", `hl.dsp.submap("${name}")`]);
    }
    function record(id: string): void {
        problem = "";
        recording = id;
        submap("sp-record");
        catcher.forceActiveFocus();
    }
    function stop(): void {
        if (recording === "")
            return;
        recording = "";
        submap("reset");
    }
    Component.onDestruction: stop()

    Item {
        id: catcher
        onActiveFocusChanged: if (!activeFocus) root.stop()
        Keys.onPressed: event => {
            event.accepted = true;
            const name = root.keyName(event.nativeScanCode);
            const mods = [[Qt.MetaModifier, "SUPER"], [Qt.ControlModifier, "CTRL"], [Qt.AltModifier, "ALT"], [Qt.ShiftModifier, "SHIFT"]]
                .filter(([flag]) => event.modifiers & flag).map(([, text]) => text);
            if (name === "")
                return; // Пока нажаты только SUPER, CTRL и подобные, ждём дальше
            if (name === "Escape" && mods.length === 0)
                return root.stop();
            const combo = [...mods, name].join(" + ");
            const reserved = mods.join() === "SUPER" && /^([1-7]|left|right|up|down)$/.test(name);
            const other = Hotkeys.groups.reduce((all, group) => all.concat(group.items), []).find(item => item.combo === combo && item.id !== root.recording);
            if (!mods.some(mod => mod !== "SHIFT") && !/^F\d|Print/.test(name))
                root.problem = "Добавьте SUPER, CTRL или ALT: иначе эту клавишу нельзя будет печатать";
            else if (reserved || other)
                root.problem = `${Hotkeys.show(combo)} уже занято: ${other?.title ?? "столы и окна"}`;
            else {
                Hotkeys.change(root.recording, combo);
                root.problem = "";
                root.stop();
            }
        }
    }

    Label {
        visible: root.problem !== ""
        Layout.fillWidth: true
        text: root.problem
        color: Theme.danger
        wrapMode: Text.Wrap
    }
    Repeater {
        model: Hotkeys.groups
        Card {
            id: group
            required property var modelData
            title: modelData.name
            Repeater {
                model: group.modelData.items
                RowLayout {
                    id: line
                    required property var modelData
                    spacing: 8
                    Label {
                        Layout.fillWidth: true
                        text: line.modelData.title
                    }
                    Button {
                        visible: line.modelData.combo !== line.modelData.standard
                        label: "Вернуть"
                        onClicked: Hotkeys.change(line.modelData.id, "")
                    }
                    Label {
                        visible: line.modelData.fixed
                        text: Hotkeys.show(line.modelData.combo)
                        color: Theme.dim
                        rightPadding: 14
                        Layout.preferredHeight: 38
                    }
                    Button {
                        visible: !line.modelData.fixed
                        main: root.recording === line.modelData.id
                        label: main ? "Нажмите клавиши" : Hotkeys.show(line.modelData.combo)
                        onClicked: main ? root.stop() : root.record(line.modelData.id)
                    }
                }
            }
        }
    }
}

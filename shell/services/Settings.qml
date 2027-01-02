pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Выбор пользователя. Лежит в обычном файле, его можно открыть и прочитать:
// ~/.config/sp-linux/shell.json
Singleton {
    id: root
    property alias dark: adapter.dark
    property alias accent: adapter.accent
    property alias textSize: adapter.textSize
    property alias quiet: adapter.quiet
    property alias pinned: adapter.pinned
    property alias autoCheck: adapter.autoCheck
    property alias filesView: adapter.filesView
    property alias filesSort: adapter.filesSort
    property alias filesReverse: adapter.filesReverse
    property alias filesHidden: adapter.filesHidden

    FileView {
        path: `${Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config"}/sp-linux/shell.json`
        // Первый кадр сразу в нужной теме, без вспышки
        blockLoading: true
        printErrors: false
        watchChanges: true
        onFileChanged: reload()
        onAdapterUpdated: writeAdapter()
        onLoaded: if (!adapter.ownFiles) {
            adapter.ownFiles = true;
            adapter.pinned = adapter.pinned.map(id => id === "thunar" ? "sp-files" : id);
        }

        JsonAdapter {
            id: adapter
            property bool dark: true
            property string accent: "orange"
            property int textSize: 14
            // Не беспокоить: уведомления копятся в списке, но не всплывают
            property bool quiet: false
            // Раз в день узнавать, есть ли обновления. Ставит их всегда человек
            property bool autoCheck: true
            property list<string> pinned: ["firefox-esr", "foot", "sp-files", "sp-games", "sp-ai"]
            // Окно «Файлы»: плитка или список, порядок, скрытые файлы
            property string filesView: "grid"
            property string filesSort: "name"
            property bool filesReverse: false
            property bool filesHidden: false
            // Место Thunar в доке один раз заняли свои «Файлы» (версия 0.6)
            property bool ownFiles: false
        }
    }

    function togglePinned(id: string): void {
        pinned = pinned.includes(id) ? pinned.filter(item => item !== id) : [...pinned, id];
    }
}

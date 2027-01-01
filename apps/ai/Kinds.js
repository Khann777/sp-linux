.pragma library
// Названия разрешений для человека
function name(kind) {
    if (kind.startsWith("folder:"))
        return "Смотреть папку " + kind.slice(7);
    return ({
        "install": "Устанавливать программы из Debian", "remove": "Удалять программы", "flathub-install": "Устанавливать программы из Flathub",
        "flathub-remove": "Удалять программы Flathub", "upgrade": "Обновлять систему", "snapshot": "Делать снимки системы",
        "keyboard": "Менять языки клавиатуры", "look": "Менять вид системы", "volume": "Менять громкость", "autostart": "Менять автозапуск",
        "files": "Переносить и переименовывать файлы", "agent": "Запускать агентов", "utility": "Устанавливать утилиты"
    })[kind] ?? kind;
}

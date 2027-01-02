pragma Singleton
import Quickshell
import QtQuick

// Значки одним файлом, чтобы красить их в цвет темы. Все нарисованы линиями на поле 24x24.
Singleton {
    readonly property var shapes: ({
        "app": '<rect x="4" y="4" width="16" height="16" rx="4"/>',
        "install": '<path d="M12 3v11M7.5 10l4.5 4.5L16.5 10M4 19.5h16"/>',
        "lock": '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
        "logout": '<path d="M14 4H6a1 1 0 0 0-1 1v14a1 1 0 0 0 1 1h8M10 12h10M17 8.5l3.5 3.5-3.5 3.5"/>',
        "offline": '<circle cx="12" cy="12" r="8.5"/><path d="M6 6l12 12"/>',
        "power": '<path d="M12 3v8M6.8 6.8a7.5 7.5 0 1 0 10.4 0"/>',
        "restart": '<path d="M19.5 12A7.5 7.5 0 1 1 17 6.4M19.5 3.5v4.3h-4.3"/>',
        "search": '<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/>',
        "volume-low": '<path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z"/><path d="M15.5 9a4 4 0 0 1 0 6"/>',
        "volume-off": '<path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z"/><path d="M16 9.5l5 5M21 9.5l-5 5"/>',
        "volume": '<path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z"/><path d="M15.5 9a4 4 0 0 1 0 6M18.3 6.5a8 8 0 0 1 0 11"/>',
        "wifi-1": '<path d="M12 19h.01"/><path d="M8.8 15.3a4.6 4.6 0 0 1 6.4 0"/><path opacity=".3" d="M5.6 12a9.2 9.2 0 0 1 12.8 0"/><path opacity=".3" d="M2.4 8.7a13.8 13.8 0 0 1 19.2 0"/>',
        "wifi-2": '<path d="M12 19h.01"/><path d="M8.8 15.3a4.6 4.6 0 0 1 6.4 0"/><path d="M5.6 12a9.2 9.2 0 0 1 12.8 0"/><path opacity=".3" d="M2.4 8.7a13.8 13.8 0 0 1 19.2 0"/>',
        "wifi-3": '<path d="M12 19h.01"/><path d="M8.8 15.3a4.6 4.6 0 0 1 6.4 0"/><path d="M5.6 12a9.2 9.2 0 0 1 12.8 0"/><path d="M2.4 8.7a13.8 13.8 0 0 1 19.2 0"/>',
        "wired": '<rect x="9" y="3" width="6" height="5" rx="1"/><rect x="3" y="16" width="6" height="5" rx="1"/><rect x="15" y="16" width="6" height="5" rx="1"/><path d="M12 8v4M6 16v-4h12v4"/>',
        "desks": '<rect x="4" y="5" width="7" height="6" rx="1.5"/><rect x="13" y="5" width="7" height="6" rx="1.5"/><rect x="4" y="13" width="7" height="6" rx="1.5"/><rect x="13" y="13" width="7" height="6" rx="1.5"/>',
        "tile": '<rect x="4" y="4" width="9" height="16" rx="1.5"/><rect x="16" y="4" width="4" height="7" rx="1"/><rect x="16" y="14" width="4" height="6" rx="1"/>',
        "free": '<rect x="3" y="4" width="12" height="9" rx="1.5"/><path d="M9 16v2.5a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1V10a1 1 0 0 0-1-1h-2"/>',
        "bell": '<path d="M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15zM10.2 20.5a2 2 0 0 0 3.6 0"/>',
        "bell-off": '<path d="M8.5 6.2A6 6 0 0 1 18 11v4M6 11v5.5L4.5 18H16M10.2 20.5a2 2 0 0 0 3.6 0M4 4l16 16"/>',
        "moon": '<path d="M19.5 14A8 8 0 0 1 10 4.5a7.8 7.8 0 1 0 9.5 9.5z"/>',
        "close": '<path d="M6 6l12 12M18 6L6 18"/>',
        "pin": '<path d="M9 4h6l-1 6 3 3.5H7L10 10zM12 13.5V20"/>',
        "plus": '<path d="M12 5v14M5 12h14"/>',
        "screen": '<rect x="3" y="4.5" width="18" height="12" rx="2"/><path d="M9 20h6M12 16.5V20"/>',
        "bluetooth": '<path d="M7 8l10 8-5 4.5v-17L17 8 7 16"/>',
        "brush": '<path d="M19.5 4.5L11 13M8.5 13.5a3 3 0 0 1 3 3c0 2.5-3 3.5-7 3.5 1.5-1 1.5-2 1.5-3.5a2.7 2.7 0 0 1 2.5-3z"/>',
        "keyboard": '<rect x="2.5" y="6" width="19" height="12" rx="2"/><path d="M6.5 10h.01M10 10h.01M14 10h.01M17.5 10h.01M8 14.2h8"/>',
        "play": '<path d="M8 5.5v13l10.5-6.5z"/>',
        "update": '<path d="M12 4v10M8 10.5l4 4 4-4M5 19.5h14"/>',
        "history": '<path d="M4.5 12A7.5 7.5 0 1 0 7 6.4M4.5 3.5v4.3h4.3M12 8v4.5l3 2"/>',
        "list": '<path d="M9 6h11M9 12h11M9 18h11M4.5 6h.01M4.5 12h.01M4.5 18h.01"/>',
        "trash": '<path d="M5 7h14M9.5 7V4.5h5V7M7 7l1 12.5h8L17 7"/>',
        "warning": '<path d="M12 4.5L21 19.5H3zM12 10.5v4M12 17h.01"/>',
        "check": '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
        "mic": '<rect x="9" y="3.5" width="6" height="11" rx="3"/><path d="M5.5 12a6.5 6.5 0 0 0 13 0M12 18.5V21"/>',
        "shield": '<path d="M12 3.5l7.5 3v5c0 4.5-3 7.5-7.5 9-4.5-1.5-7.5-4.5-7.5-9v-5z"/>',
        "back": '<path d="M14.5 5.5L8 12l6.5 6.5"/>',
        "file": '<path d="M6 3.5h8l4.5 4.5v12.5H6zM14 3.5V8h4.5"/>',
        "game": '<path d="M7.5 7.5h9a5 5 0 0 1 4.9 4l.6 3.4a2.6 2.6 0 0 1-4.6 2L15.5 15h-7l-1.9 1.9a2.6 2.6 0 0 1-4.6-2l.6-3.4a5 5 0 0 1 4.9-4zM8 10v3M6.5 11.5h3M15.5 12.7h.01M17.7 10.6h.01"/>',
        "speed": '<path d="M5.2 18a8.5 8.5 0 1 1 13.6 0M12 13.5l4-4.5M12 13.5h.01"/>',
        "ai": '<path d="M12 3.5l1.8 4.7 4.7 1.8-4.7 1.8-1.8 4.7-1.8-4.7-4.7-1.8 4.7-1.8zM18 15.5l.8 2.2 2.2.8-2.2.8-.8 2.2-.8-2.2-2.2-.8 2.2-.8z"/>',
        "home": '<path d="M4 11.5L12 4.500l8 7M6.500 9.500V19.500h11V9.500M10 19.500v-5h4v5"/>',
        "folder": '<path d="M3.500 7a1.500 1.500 0 0 1 1.500-1.500h4.500l2.500 2.500h7a1.500 1.500 0 0 1 1.500 1.500V17a1.500 1.500 0 0 1-1.500 1.500H5A1.500 1.500 0 0 1 3.500 17z"/>',
        "image": '<rect x="4" y="5" width="16" height="14" rx="2"/><path d="M4.500 16.500l5-5 4 4 2.500-2.500 4 4M15.500 9.200h.01"/>',
        "music": '<circle cx="7.500" cy="17" r="2.500"/><circle cx="17" cy="15" r="2.500"/><path d="M10 17V6.500l9.500-2V15"/>',
        "disk": '<rect x="3.500" y="6" width="17" height="12" rx="2"/><path d="M3.500 13.500h17M17 16h.01M13.800 16h.01"/>',
        "usb": '<rect x="7" y="9" width="10" height="11.500" rx="2"/><path d="M9 9V3.500h6V9M11 6.300h.01M13 6.300h.01"/>',
        "eject": '<path d="M12 5.500l7 8H5zM5 18.500h14"/>',
        "up": '<path d="M5.500 14.500L12 8l6.500 6.500"/>',
        "forward": '<path d="M9.500 5.500L16 12l-6.500 6.500"/>',
        "copy": '<rect x="8.500" y="8.500" width="11" height="11" rx="2"/><path d="M15.500 8.500v-2a2 2 0 0 0-2-2h-7a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h2"/>',
        "user": '<circle cx="12" cy="8.5" r="4"/><path d="M4.5 20a7.5 7.5 0 0 1 15 0"/>'
    })

    function svg(body: string, box: string): string {
        return "data:image/svg+xml;utf8," + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="${box}">${body}</svg>`);
    }
    function source(name: string, color: color): string {
        if (!shapes[name])
            return "";
        return svg(`<g fill="none" stroke="${color}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${shapes[name]}</g>`, "0 0 24 24");
    }

    // Семь карманов. Средний цветной.
    function logo(color: color, middle: color): string {
        const pocket = (x, y, fill) => `<path fill="${fill}" d="M${x + 2.5} ${y}h17a2.5 2.5 0 0 1 2.5 2.5v13.5a8 8 0 0 1-8 8h-6a8 8 0 0 1-8-8v-13.5a2.5 2.5 0 0 1 2.5-2.5z"/>`;
        const places = [[39, 22], [67, 22], [25, 52], [53, 52], [81, 52], [39, 82], [67, 82]];
        return svg(places.map(([x, y], index) => pocket(x, y, index === 3 ? middle : color)).join(""), "20 16 88 96");
    }
}

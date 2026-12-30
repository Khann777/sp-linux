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

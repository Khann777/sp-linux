import Quickshell
import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

Page {
    id: root
    title: "Обновления"
    property var plan: null
    property string error: ""
    property bool details: false
    readonly property int count: plan?.system ? plan.system.upgrade.length + plan.system.install.length + plan.flathub.length : 0
    readonly property int security: plan?.system ? plan.system.upgrade.filter(item => item.security).length : 0

    function load(): void {
        System.ask(["updates"], result => {
            error = result.error ?? "";
            plan = result.error ? null : result;
        });
    }
    function check(): void {
        System.run("Проверяю обновления", ["refresh"], "", () => load());
    }
    // Список старше суток бесполезен, поэтому сначала проверяем
    Component.onCompleted: if (System.busy) load(); else System.run("Проверяю обновления", ["refresh", "--old"], "", () => load())

    function plural(n: int, one: string, few: string, many: string): string {
        const [d, h] = [n % 10, n % 100];
        return `${n} ${d === 1 && h !== 11 ? one : d >= 2 && d <= 4 && (h < 12 || h > 14) ? few : many}`;
    }

    Card {
        visible: root.plan?.reboot ?? false
        title: "Нужна перезагрузка"
        note: "Обновление установлено, но часть новых программ заработает только после перезагрузки"
        Button { icon: "restart"; label: "Перезагрузить"; main: true; onClicked: Quickshell.execDetached(["systemctl", "reboot"]) }
    }
    Card {
        title: root.plan === null ? (root.error ? "Не удалось узнать" : "Проверяю") : root.count === 0 ? "Всё обновлено" : `Можно обновить: ${root.plural(root.count, "пакет", "пакета", "пакетов")}`
        note: root.error || (root.plan === null ? "" : root.count > 0
            ? [root.security > 0 ? `Из них безопасность: ${root.security}` : "", root.plan.system.download ? `Скачать: ${root.plan.system.download.replace("MB", "МБ").replace("kB", "КБ")}` : "",
                root.plan.system.reboot ? "После обновления нужна перезагрузка" : "", "Перед обновлением сделаем снимок, к нему можно вернуться"].filter(text => text !== "").join(". ")
            : root.plan.checked > 0 ? "Проверено " + Qt.formatDateTime(new Date(root.plan.checked * 1000), "d.MM.yyyy в HH:mm") : "Ещё не проверяли")
        RowLayout {
            spacing: 8
            enabled: !System.busy
            Button {
                visible: root.count > 0
                icon: "update"
                label: "Обновить"
                main: true
                onClicked: System.run("Обновляю систему", ["upgrade"], "", () => root.load())
            }
            Button { label: "Проверить сейчас"; onClicked: root.check() }
        }
    }
    Button {
        visible: root.count > 0
        label: root.details ? "Скрыть список" : "Что обновится"
        onClicked: root.details = !root.details
    }
    Loader {
        Layout.fillWidth: true
        active: root.details && root.count > 0
        visible: active
        sourceComponent: Card {
            Repeater {
                model: [...root.plan.flathub.map(item => ({ name: item.name, text: item.version, security: false })),
                    ...root.plan.system.upgrade.map(item => ({ name: item.name, text: `${item.old} → ${item.new}`, security: item.security })),
                    ...root.plan.system.install.map(item => ({ name: item.name, text: `новый, ${item.new}`, security: false })),
                    ...root.plan.system.remove.map(name => ({ name, text: "больше не нужен, удалится", security: false }))]
                RowLayout {
                    id: line
                    required property var modelData
                    spacing: 10
                    Icon { visible: line.modelData.security; name: "shield"; size: 14; color: Theme.accent }
                    Label { text: line.modelData.name; Layout.preferredWidth: 260 }
                    Label { Layout.fillWidth: true; text: line.modelData.text; color: Theme.dim }
                }
            }
        }
    }
    Card {
        SwitchRow {
            label: "Проверять раз в день"
            note: "Только узнаёт, есть ли новое, и показывает число на панели. Ставите обновления всегда вы"
            on: Settings.autoCheck
            onClicked: Settings.autoCheck = !Settings.autoCheck
        }
    }
}

import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Что изменится в системе: считает apt, до установки
Card {
    id: root
    property var plan: null
    visible: plan !== null
    title: plan?.error ? "Поставить не получится" : "Что изменится"
    note: plan?.error ? plan.error : lines.length === 0 ? "Другие программы не изменятся" : ""

    readonly property var lines: plan === null || plan.error ? [] : [
        plan.download ? "Скачать: " + plan.download.replace("MB", "МБ").replace("kB", "КБ") : "",
        plan.install.length > 0 ? `Добавится пакетов: ${plan.install.length} (${plan.install.slice(0, 6).map(item => item.name).join(", ")}${plan.install.length > 6 ? " и другие" : ""})` : "",
        plan.upgrade.length > 0 ? `Обновится: ${plan.upgrade.map(item => item.name).join(", ")}` : "",
        plan.remove.length > 0 ? `Удалится: ${plan.remove.join(", ")}` : ""
    ].filter(text => text !== "")

    Repeater {
        model: root.lines
        Label { required property string modelData; Layout.fillWidth: true; text: "• " + modelData; textFormat: Text.PlainText; wrapMode: Text.Wrap; elide: Text.ElideNone }
    }
}

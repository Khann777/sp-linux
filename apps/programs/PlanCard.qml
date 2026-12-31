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
    note: plan?.error ?? ""

    Repeater {
        model: root.plan === null || root.plan.error ? [] : [
            root.plan.download ? "Скачать: " + root.plan.download.replace("MB", "МБ").replace("kB", "КБ") : "",
            root.plan.install.length > 0 ? `Добавится пакетов: ${root.plan.install.length} (${root.plan.install.slice(0, 6).map(item => item.name).join(", ")}${root.plan.install.length > 6 ? " и другие" : ""})` : "",
            root.plan.upgrade.length > 0 ? `Обновится: ${root.plan.upgrade.map(item => item.name).join(", ")}` : "",
            root.plan.remove.length > 0 ? `Удалится: ${root.plan.remove.join(", ")}` : ""
        ].filter(text => text !== "")
        Label { required property string modelData; Layout.fillWidth: true; text: "• " + modelData; textFormat: Text.PlainText; wrapMode: Text.Wrap; elide: Text.ElideNone }
    }
}

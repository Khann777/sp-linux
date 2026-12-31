import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Одна программа: откуда поставить, что она сможет делать, что изменится
Page {
    id: root
    required property var app
    signal back
    property int place: Math.max(0, app.sources.findIndex(source => source.installed))
    readonly property var source: app.sources[place]
    readonly property bool debian: source.from === "debian"
    property var plan: null
    property var rights: null

    // Права Flathub и план Debian узнаём сразу: человек должен видеть их до установки
    onSourceChanged: look()
    Component.onCompleted: look()
    property string looked: ""
    function look(): void {
        const key = source.from + source.package + source.installed;
        if (looked === key)
            return;
        looked = key;
        plan = rights = null;
        if (debian && !source.installed)
            System.ask(["plan", source.package], result => { if (looked === key) plan = result; });
        else if (!debian)
            System.ask(["rights", source.package], result => { if (looked === key) rights = result; });
    }

    RowLayout {
        spacing: 16
        Clickable {
            implicitWidth: 40
            implicitHeight: 40
            onClicked: root.back()
            Icon { anchors.centerIn: parent; name: "back" }
        }
        AppIcon { entry: root.app; size: 64 }
        ColumnLayout {
            spacing: 2
            Label { Layout.fillWidth: true; text: root.app.name; textFormat: Text.PlainText; font.pixelSize: Theme.fontSize + 8; font.weight: Font.DemiBold }
            Label { Layout.fillWidth: true; text: root.app.summary; textFormat: Text.PlainText; color: Theme.dim; wrapMode: Text.Wrap; maximumLineCount: 2 }
        }
        Button {
            enabled: !System.busy
            label: root.source.installed ? "Удалить" : "Установить"
            icon: root.source.installed ? "trash" : "install"
            main: !root.source.installed
            danger: root.source.installed
            onClicked: {
                const [name, id] = [root.app.name, root.source.package];
                if (root.source.installed)
                    System.perform("Удаляю " + name, root.debian ? { do: "remove", package: id } : { do: "flathub-remove", package: id, name }, null);
                else
                    System.perform("Устанавливаю " + name, root.debian ? { do: "install", package: id } : { do: "flathub-install", package: id, name }, null);
            }
        }
    }

    Card {
        title: "Откуда"
        Choices {
            options: root.app.sources.map((source, index) => ({ value: index, label: (source.from === "debian" ? "Debian" : "Flathub") + (source.version ? "  " + source.version : "") + (source.installed ? "  ✓" : "") }))
            value: root.place
            onChosen: value => root.place = value
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            color: Theme.dim
            text: root.debian ? "Проверенный пакет Debian. Занимает мало места и обновляется вместе с системой. Версия может быть не самой новой"
                : "Магазин Flathub. Версия обычно новее, программа изолирована от системы. Занимает больше места: приносит свои библиотеки, первая программа скачает до 1,5 ГБ"
        }
    }
    Card {
        title: "Что она сможет"
        Repeater {
            model: root.debian ? ["Видит все ваши файлы и интернет, как любая обычная программа", "Установка с правами администратора, пакет подписан Debian"]
                : root.rights === null ? ["Узнаю права"] : root.rights.error ? [root.rights.error] : root.rights
            Label { required property string modelData; Layout.fillWidth: true; text: "• " + modelData; textFormat: Text.PlainText; wrapMode: Text.Wrap; elide: Text.ElideNone }
        }
    }
    PlanCard { plan: root.plan }
    Card {
        visible: root.app.description !== ""
        title: "Описание"
        Label { Layout.fillWidth: true; text: root.app.description; textFormat: Text.PlainText; wrapMode: Text.Wrap; elide: Text.ElideNone; lineHeight: 1.25 }
    }
}

import QtQuick
import QtQuick.Layouts
import qs.services
import qs.widgets

// Скачанный файл: сначала показываем, что внутри, ставим только после согласия
Page {
    id: root
    property string path
    property var file: null
    property string program: ""
    property string result: ""
    // Мнение Claude: null - не спрашивали, {} - ждём
    property var verdict: null

    onPathChanged: look()
    function look(): void {
        const asked = path;
        [file, program, result, verdict] = [null, "", "", null];
        if (path === "")
            return;
        System.ask(["inspect", path], answer => {
            if (asked !== root.path)
                return;
            root.file = answer;
            root.program = answer.programs?.[0] ?? "";
            if (!answer.error && answer.problem === "")
                root.check(asked);
        });
    }
    // Только если человек вошёл в Claude и не выключил проверку
    function check(asked: string): void {
        System.ask(["ai"], status => {
            if (asked !== root.path || !status.signed_in || !status.rules.check_downloads)
                return;
            root.verdict = {};
            System.ask(["ai", "check", asked], answer => {
                if (asked === root.path)
                    root.verdict = answer;
            });
        });
    }
    function bytes(size: real): string {
        return size > 1e9 ? (size / 1e9).toFixed(1) + " ГБ" : size > 1e6 ? Math.round(size / 1e6) + " МБ" : Math.ceil(size / 1e3) + " КБ";
    }
    readonly property var kinds: ({ deb: "Пакет .deb", appimage: "Программа AppImage", archive: "Архив", unknown: "Файл" })
    readonly property bool fits: file !== null && !file.error && file.problem === ""

    Label { visible: root.file === null; text: "Проверяю файл"; color: Theme.dim }
    Card {
        visible: root.file?.error ? true : false
        title: "Не получилось"
        note: root.file?.error ?? ""
    }
    RowLayout {
        visible: root.file !== null && !root.file.error
        spacing: 16
        Icon { name: "file"; size: 48; color: Theme.accent }
        ColumnLayout {
            spacing: 2
            Label { Layout.fillWidth: true; text: root.file?.name ?? ""; textFormat: Text.PlainText; font.pixelSize: Theme.fontSize + 8; font.weight: Font.DemiBold }
            Label {
                Layout.fillWidth: true
                color: Theme.dim
                textFormat: Text.PlainText
                text: root.file?.kind ? [root.kinds[root.file.kind], root.file.version, root.bytes(root.file.size)].filter(text => text).join(", ") : ""
            }
        }
        Button {
            visible: root.file?.kind === "archive"
            enabled: !System.busy
            label: "Просто распаковать"
            onClicked: System.perform("Распаковываю", { do: "unpack", path: root.path }, ok => { if (ok && root.file?.kind === "archive") root.result = "Распаковано в новую папку рядом с архивом"; })
        }
        Button {
            visible: root.fits && root.result === ""
            enabled: !System.busy
            icon: "install"
            label: root.verdict?.verdict === "no" ? "Всё равно поставить" : root.file?.installed ? "Обновить" : "Установить"
            // Пока Claude смотрит или он против, кнопка не зовёт нажать
            main: root.verdict === null || root.verdict.verdict === "ok" || root.verdict.verdict === "caution"
            onClicked: {
                const file = root.file;
                const action = file.kind === "deb" ? { do: "install-file", path: file.path, sha256: file.sha256 }
                    : { do: "file-install", path: file.path, sha256: file.sha256, name: file.name, program: root.program };
                System.perform("Устанавливаю " + file.name, action, ok => { if (ok && root.path === file.path) root.result = `Готово: ${file.name} теперь в меню программ`; });
            }
        }
    }
    Card { visible: root.result !== ""; title: root.result }

    Card {
        visible: root.verdict !== null && root.result === ""
        title: ({ ok: "Claude: можно ставить", caution: "Claude: поставить можно, но учтите", no: "Claude: ставить не стоит" })[root.verdict?.verdict]
            ?? (root.verdict?.error ? "Claude не проверил" : "Claude проверяет файл")
        note: root.verdict?.reason ?? root.verdict?.error ?? ""
        border.width: root.verdict?.verdict === "no" ? 1 : 0
        border.color: Theme.danger
    }

    // Главный совет: та же программа, но с обновлениями
    Card {
        visible: root.file?.alternative ? true : false
        title: "Есть версия с обновлениями"
        note: root.file?.alternative ? `${root.file.alternative.name} есть в ${root.file.alternative.sources.map(source => source.from === "debian" ? "Debian" : "Flathub").join(" и ")}. Она проверена и будет обновляться сама. Файл из интернета лучше ставить, только если нужна именно эта версия` : ""
        Flow {
            Layout.fillWidth: true
            spacing: 8
            Repeater {
                model: root.file?.alternative?.sources ?? []
                Button {
                    required property var modelData
                    enabled: !System.busy && !modelData.installed
                    label: modelData.installed ? "Уже установлена" : `Установить из ${modelData.from === "debian" ? "Debian" : "Flathub"} ${modelData.version}`
                    onClicked: {
                        const name = root.file.alternative.name;
                        System.perform("Устанавливаю " + name, modelData.from === "debian" ? { do: "install", package: modelData.package } : { do: "flathub-install", package: modelData.package, name },
                            ok => { if (ok) root.result = `${name} установлена, она уже есть в меню программ`; });
                    }
                }
            }
        }
    }
    Card {
        visible: root.file?.problem ? true : false
        title: "Поставить нельзя"
        note: root.file?.problem ?? ""
    }
    Card {
        visible: root.fits && root.file.programs.length > 1
        title: "Что запускать"
        note: "В архиве несколько программ. Обычно нужна первая"
        Choices {
            options: root.fits ? root.file.programs.map(item => ({ value: item, label: item })) : []
            value: root.program
            onChosen: value => root.program = value
        }
    }
    Card {
        visible: root.fits
        title: "Обратите внимание"
        Repeater {
            model: root.fits ? root.file.warnings : []
            RowLayout {
                id: warning
                required property string modelData
                spacing: 10
                Icon { name: "warning"; size: 16; color: Theme.accent; Layout.alignment: Qt.AlignTop }
                Label { Layout.fillWidth: true; text: warning.modelData; wrapMode: Text.Wrap; elide: Text.ElideNone }
            }
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            text: "Проверить, что внутри нет вредоносного кода, система не может. Ставьте, только если доверяете сайту, с которого скачали"
        }
    }
    Card {
        visible: root.fits
        title: "Что она сможет"
        Repeater {
            model: root.fits ? root.file.rights : []
            Label { required property string modelData; Layout.fillWidth: true; text: "• " + modelData; wrapMode: Text.Wrap; elide: Text.ElideNone }
        }
    }
    PlanCard { plan: root.file?.plan ?? null }
    Card {
        visible: root.fits
        title: "Откуда файл"
        Repeater {
            model: root.fits ? [["Скачан с", root.file.origin || "браузер этого не записал"], ["Автор", root.file.author || "не указан"], ["Подпись", root.file.signature],
                ["Файл", root.file.path], ["Контрольная сумма", root.file.sha256]] : []
            RowLayout {
                id: fact
                required property var modelData
                spacing: 12
                Label { text: fact.modelData[0]; color: Theme.dim; Layout.preferredWidth: 150; Layout.alignment: Qt.AlignTop }
                Label { Layout.fillWidth: true; text: fact.modelData[1]; textFormat: Text.PlainText; wrapMode: Text.WrapAnywhere; elide: Text.ElideNone }
            }
        }
    }
}

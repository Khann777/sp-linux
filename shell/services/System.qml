pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Связь с системой через команду spctl (папка daemon). Вопросы ничего не меняют,
// действия выполняются по одному, их ход виден в полосе JobBar.
Singleton {
    id: root
    property bool busy: false
    property string title: ""
    property int percent: -1
    property string text: ""
    property string error: ""
    // Меняется после каждого действия: страницы обновляют по нему свои списки
    property int finished: 0

    // done получает готовый ответ. При ошибке у него есть поле error
    function ask(args: var, done: var): void {
        question.createObject(root, { command: ["spctl", ...args], done });
    }

    // action - объект вида { do: "install", package: "gimp" }
    function perform(title: string, action: var, done: var): void {
        run(title, ["do"], JSON.stringify(action), done);
    }

    function run(title: string, args: var, input: string, done: var): void {
        if (busy) {
            error = "Сначала закончится: " + root.title;
            return;
        }
        root.title = title;
        [busy, percent, text, error] = [true, -1, "", ""];
        work.createObject(root, { command: ["spctl", ...args], input, done: done ?? null });
    }

    Component {
        id: question
        Process {
            id: asking
            property var done
            running: true
            stdout: StdioCollector { id: answer }
            onExited: {
                let value;
                try {
                    value = JSON.parse(answer.text);
                } catch (e) {
                    value = { error: "Система не ответила" };
                }
                asking.done(value);
                asking.destroy();
            }
        }
    }

    Component {
        id: work
        Process {
            id: working
            property string input
            property var done
            property var result: null
            running: true
            stdinEnabled: true
            // Через стандартный ввод: пароли не видны в списке процессов
            onStarted: { write(input + "\n"); input = ""; stdinEnabled = false; }
            stdout: SplitParser {
                onRead: line => {
                    const event = JSON.parse(line);
                    if (event.done) {
                        working.result = event;
                    } else {
                        root.percent = event.percent ?? -1;
                        root.text = event.text;
                    }
                }
            }
            onExited: {
                const ok = working.result?.ok ?? false;
                root.busy = false;
                root.error = ok ? "" : working.result?.error ?? "Работа прервалась";
                root.finished++;
                if (working.done)
                    working.done(ok, root.error);
                working.destroy();
            }
        }
    }
}

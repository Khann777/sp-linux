pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Разговор с помощником (spctl ai chat) и состояние ИИ. Живёт, пока открыто окно ИИ.
Singleton {
    id: root
    // Ответ spctl ai: какие ИИ готовы, права, место
    property var status: null
    // Кому поручить следующую просьбу, первый - ведущий
    readonly property var team: status?.team ?? []
    readonly property bool ready: team.length > 0
    property bool busy: false
    // Что сейчас делает помощник
    property string doing: ""
    // Разрешения на этот разговор
    property var session: []
    // Записи разговора: { type: "user"|"text"|"look"|"error"|"plan"|"report", ... }
    readonly property alias talk: entries
    property int reports: 0
    property string current: ""
    // Окно прячется на время снимка экрана
    property bool hidden: false

    ListModel { id: entries }
    // У всех записей один набор полей: ListModel берёт его с первой
    function add(entry: var): void {
        entries.append(Object.assign({ type: "", who: "", text: "", card: "", limit: "", steps: "[]", utility: "", state: "" }, entry));
    }

    function refresh(): void {
        System.ask(["ai"], answer => root.status = answer);
    }

    // Включить или выключить участника; lead - сделать ведущим. Хотя бы один остаётся
    function pick(id: string, lead: bool): void {
        let next = team.filter(one => one !== id);
        if (lead)
            next = [id].concat(next);
        else if (next.length === team.length)
            next = team.concat([id]);
        if (next.length === 0 || status === null)
            return;
        status = Object.assign({}, status, { team: next });
        System.ask(["ai", "team", next.join(",")], () => {});
    }

    function send(value: var): void {
        if (!chat.running)
            chat.running = true;
        chat.write(JSON.stringify(value) + "\n");
    }
    function ask(text: string): void {
        if (busy || text.trim() === "")
            return;
        add({ type: "user", text: text.trim() });
        busy = true;
        doing = "Думает";
        send({ do: "ask", text: text.trim(), team });
    }
    function answer(id: string, value: string): void {
        const at = find(id);
        if (at >= 0)
            entries.setProperty(at, "state", value === "no" ? "no" : "yes");
        send({ do: "answer", id, answer: value });
    }
    function stop(): void {
        send({ do: "stop" });
    }
    function fresh(): void {
        send({ do: "fresh" });
        entries.clear();
        busy = false;
        doing = "";
    }
    function revoke(kind: string): void {
        send({ do: "revoke", kind });
    }

    function find(id: string): int {
        for (let i = entries.count - 1; i >= 0; i--)
            if (entries.get(i).type === "plan" && entries.get(i).card === id)
                return i;
        return -1;
    }
    function lastPlan(): int {
        for (let i = entries.count - 1; i >= 0; i--)
            if (entries.get(i).type === "plan")
                return i;
        return -1;
    }

    function event(value: var): void {
        switch (value.ev) {
        case "look":
            doing = value.text;
            add({ type: "look", text: value.text });
            break;
        case "plan":
            // Списки внутри ListModel неудобны, поэтому шаги лежат строкой JSON
            add({
                type: "plan", card: value.id ?? "", text: value.summary, limit: value.limit,
                steps: JSON.stringify(value.steps), utility: value.utility ? JSON.stringify(value.utility) : "",
                state: value.allowed ? "yes" : "ask"
            });
            doing = value.allowed ? "Выполняет" : "Ждёт вашего ответа";
            break;
        case "step": {
            const at = lastPlan();
            if (at < 0)
                return;
            const steps = JSON.parse(entries.get(at).steps);
            const step = steps[value.index];
            step.state = value.state;
            step.progress = value.state === "work" ? (value.text ?? "") + (value.percent != null ? " " + value.percent + "%" : "") : "";
            step.error = value.state === "error" ? value.text : "";
            entries.setProperty(at, "steps", JSON.stringify(steps));
            doing = "Выполняет";
            break;
        }
        case "withdrawn": {
            const at = find(value.id);
            if (at >= 0)
                entries.setProperty(at, "state", "no");
            break;
        }
        case "report":
            current = value.id;
            if (value.undo)
                add({ type: "report", card: value.id });
            break;
        case "window":
            hidden = value.hidden;
            break;
        case "session":
            session = value.kinds;
            break;
        case "text":
            add({ type: "text", who: value.who ?? "", text: value.text });
            break;
        case "error":
            add({ type: "error", text: value.text });
            break;
        case "done":
            busy = false;
            doing = "";
            reports++;
            refresh();
            break;
        }
    }

    Process {
        id: chat
        command: ["spctl", "ai", "chat"]
        stdinEnabled: true
        stdout: SplitParser { onRead: line => root.event(JSON.parse(line)) }
        onExited: {
            root.hidden = false;
            if (root.busy)
                add({ type: "error", text: "Помощник остановился. Попробуйте ещё раз" });
            root.busy = false;
            root.doing = "";
        }
    }
}

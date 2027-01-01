//! Инструменты, которые получает модель (протокол MCP, по строке JSON на сообщение).
//! Claude Code живёт в изоляции, поэтому он запускает внутри `spctl ai-tools СОКЕТ`,
//! а та лишь передаёт строки сюда, в процесс помощника снаружи.
use super::steps;
use crate::Res;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Чьи это инструменты: ведущий может всё, помощник в команде только смотрит
#[derive(Debug, Clone, PartialEq)]
pub enum Role {
    Alone,
    /// Ведущий команды: может спросить остальных
    Lead(Vec<&'static str>),
    Helper,
}

pub fn names(role: &Role) -> Vec<String> {
    list(role).as_array().unwrap().iter().filter_map(|tool| tool["name"].as_str().map(String::from)).collect()
}

pub fn list(role: &Role) -> Value {
    let empty = json!({ "type": "object", "properties": {}, "additionalProperties": false });
    let text = |about: &str| json!({ "type": "string", "description": about });
    let tool = |name: &str, about: &str, schema: Value| json!({ "name": name, "description": about, "inputSchema": schema });
    let mut all = json!([
        tool("system", "Версия, память, диск, нагрузка, сколько ждёт обновлений, вид рабочего стола, громкость, раскладки", empty.clone()),
        tool("processes", "Какие программы сейчас больше всего занимают процессор и память", empty.clone()),
        tool("find_programs", "Поиск программ в Debian и Flathub: имена пакетов, описание, что уже установлено", json!({ "type": "object", "properties": { "query": text("название или назначение, лучше по-английски") }, "required": ["query"], "additionalProperties": false })),
        tool("installed_programs", "Установленные программы с ярлыками", empty.clone()),
        tool("updates", "Какие обновления ждут установки", empty.clone()),
        tool("autostart", "Что запускается вместе с рабочим столом", empty.clone()),
        tool("recent_changes", "Последние изменения системы из журнала", empty.clone()),
        tool("diagnose", "Неполадки: состояние и журнал. sound - нет звука, network - Wi-Fi и интернет, bluetooth, system - остальные ошибки", json!({ "type": "object", "properties": { "area": { "enum": super::inspect::AREAS } }, "required": ["area"], "additionalProperties": false })),
        tool("health", "Температуры, здоровье дисков, место, память, упавшие службы", empty.clone()),
        tool("games", "Игры Steam, версии Proton, параметры запуска, видеокарта. С номером игры - ещё её журнал Proton", json!({ "type": "object", "properties": { "id": text("номер игры, можно не указывать") }, "additionalProperties": false })),
        tool("disk_usage", "Что занимает место в папке, крупные файлы и свободное место на всех дисках", json!({ "type": "object", "properties": { "path": text("например ~/Загрузки или ~ для всей домашней") }, "required": ["path"], "additionalProperties": false })),
        tool("duplicates", "Полностью одинаковые файлы в папке", json!({ "type": "object", "properties": { "path": text("например ~/Загрузки") }, "required": ["path"], "additionalProperties": false })),
        tool("search_documents", "Найти документы (PDF, офисные, текстовые) по смыслу. Назови слова, которые могут быть внутри, с синонимами, на русском и английском, лучше без окончаний", json!({ "type": "object", "properties": { "words": { "type": "array", "items": { "type": "string" } }, "path": text("где искать; ~ - вся домашняя папка") }, "required": ["words", "path"], "additionalProperties": false })),
        tool("update_notes", "Какие пакеты ждут обновления и что в них изменилось", empty.clone()),
        tool("snapshots", "Снимки системы, к которым можно вернуться", empty.clone()),
        tool("screen", "Посмотреть, что сейчас на экране. Человек каждый раз даёт согласие. Вызывай, только когда он просит про экран или ошибку на нём", empty),
        tool("read_file", "Прочитать файл (текст, PDF, офисный документ): личный или системный, например /etc/fstab или журнал в /var/log. Пароли и ключи закрыты", json!({ "type": "object", "properties": { "path": text("полный путь или ~/...") }, "required": ["path"], "additionalProperties": false })),
        tool("list_folder", "Имена, размеры и даты файлов в папке", json!({ "type": "object", "properties": { "path": text("например ~/Загрузки") }, "required": ["path"], "additionalProperties": false })),
        tool("propose", "Единственный способ что-то изменить. Показывает человеку карточку с планом и ждёт согласия, потом выполняет шаги по порядку и возвращает результат каждого. Собери всё нужное в один план", json!({
            "type": "object", "properties": {
                "summary": text("одна короткая фраза для человека: что получится в итоге"),
                "steps": { "type": "array", "items": steps::schema() } },
            "required": ["summary", "steps"], "additionalProperties": false })),
        tool("create_utility", super::utility::GUIDE, json!({
            "type": "object", "properties": {
                "name": text("название для человека, до 40 знаков"), "summary": text("что делает, одна фраза"),
                "qml": text("содержимое Program.qml"), "network": { "type": "boolean", "description": "нужен ли интернет" } },
            "required": ["name", "summary", "qml", "network"], "additionalProperties": false })),
        tool("read_utility", "Код ранее созданной утилиты, чтобы её доработать", json!({ "type": "object", "properties": { "name": text("название") }, "required": ["name"], "additionalProperties": false }))
    ]);
    let all_tools = all.as_array_mut().unwrap();
    match role {
        Role::Alone => {}
        Role::Lead(team) => all_tools.push(tool("ask_team", "Спросить другой ИИ из команды: второе мнение, проверить план, поручить часть разбора. Он видит разговор и может только смотреть", json!({ "type": "object", "properties": { "to": { "enum": team }, "question": text("что от него нужно") }, "required": ["to", "question"], "additionalProperties": false }))),
        Role::Helper => all_tools.retain(|tool| !["propose", "create_utility", "screen"].iter().any(|name| tool["name"] == *name)),
    }
    all
}

/// Так начинается ответ инструмента, который вернул картинку, а не текст
pub const IMAGE: &str = "image/jpeg;base64,";

type Call = Arc<dyn Fn(&str, &Value) -> Res<String> + Send + Sync>;

/// Gemini CLI принимает только объект: список в ответе инструмента он считает ошибкой
fn object(text: String) -> String {
    match serde_json::from_str::<Value>(&text) {
        Ok(list @ Value::Array(_)) => json!({ "results": list }).to_string(),
        _ => text,
    }
}

/// Обслуживать одно подключение, пока Claude Code его не закроет
pub fn serve(stream: UnixStream, role: Role, call: Call) {
    let Ok(output) = stream.try_clone() else { return };
    let output = Arc::new(Mutex::new(output));
    let answer = |output: &Mutex<UnixStream>, id: &Value, body: Value| {
        let mut message = json!({ "jsonrpc": "2.0", "id": id });
        for (key, value) in body.as_object().unwrap() { message[key] = value.clone(); }
        let _ = writeln!(output.lock().unwrap(), "{message}");
    };
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
        let Some(id) = message.get("id").filter(|id| !id.is_null()).cloned() else { continue };
        let params = &message["params"];
        match message["method"].as_str().unwrap_or("") {
            "initialize" => answer(&output, &id, json!({ "result": {
                "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} }, "serverInfo": { "name": "sp", "version": env!("CARGO_PKG_VERSION") } } })),
            "ping" => answer(&output, &id, json!({ "result": {} })),
            "tools/list" => answer(&output, &id, json!({ "result": { "tools": list(&role) } })),
            "tools/call" => {
                let (output, call) = (output.clone(), call.clone());
                let (name, args) = (params["name"].as_str().unwrap_or("").to_string(), params["arguments"].clone());
                // Ожидание согласия не должно мешать остальным запросам
                std::thread::spawn(move || {
                    let result = call(&name, &args);
                    let failed = result.is_err();
                    let text = object(result.unwrap_or_else(|error| error));
                    let content = match text.strip_prefix(IMAGE).filter(|_| !failed) {
                        Some(data) => json!({ "type": "image", "mimeType": "image/jpeg", "data": data }),
                        None => json!({ "type": "text", "text": text }),
                    };
                    answer(&output, &id, json!({ "result": { "content": [content], "isError": failed } }));
                });
            }
            _ => answer(&output, &id, json!({ "error": { "code": -32601, "message": "нет такого метода" } })),
        }
    }
}

/// Работает внутри изоляции: соединяет Claude Code с сокетом
pub fn relay(socket: &str) -> Res<()> {
    let stream = UnixStream::connect(Path::new(socket)).map_err(|e| format!("Помощник не отвечает: {e}"))?;
    let mut from = stream.try_clone().map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut from, &mut std::io::stdout());
        std::process::exit(0);
    });
    let mut to = stream;
    std::io::copy(&mut std::io::stdin(), &mut to).map(drop).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        std::thread::spawn(move || serve(ours, Role::Alone, Arc::new(|name, _| if name == "system" { Ok("да".into()) } else { Err("нет".into()) })));
        let mut reader = BufReader::new(theirs.try_clone().unwrap());
        let mut ask = |text: &str| {
            writeln!(&theirs, "{text}").unwrap();
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        };
        assert_eq!(ask(r#"{"id":"a","method":"server/discover"}"#)["error"]["code"], -32601);
        assert_eq!(ask(r#"{"id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}"#)["result"]["protocolVersion"], "2025-11-25");
        assert_eq!(ask(r#"{"id":1,"method":"tools/list"}"#)["result"]["tools"].as_array().unwrap().len(), 21);
        assert_eq!(names(&Role::Lead(vec!["gemini"])).len(), 22);
        let helper = names(&Role::Helper);
        assert_eq!(helper.len(), 18);
        assert!(!helper.iter().any(|name| name == "propose"));
        assert_eq!(ask(r#"{"id":2,"method":"tools/call","params":{"name":"system"}}"#)["result"]["content"][0]["text"], "да");
        assert_eq!(ask(r#"{"id":3,"method":"tools/call","params":{"name":"x"}}"#)["result"]["isError"], true);
    }
}

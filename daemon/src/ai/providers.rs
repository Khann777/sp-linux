//! Три ИИ на выбор. Для каждого здесь: где лежит, как ставится и как запускается на один ответ.
//! Правило общее: собственные инструменты программы (терминал, файлы, интернет) выключены,
//! ей доступны только наши, через сокет помощника. Исключение - агенты: они в своей песочнице.
use super::sandbox::{self, Sandbox};
use super::{claude_home, data_dir, private_dir, rules, save};
use crate::{Progress, Res, apt, claude, cmd};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha512};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    #[default]
    Claude,
    Chatgpt,
    Gemini,
}
pub use Provider::{Chatgpt, Claude, Gemini};

pub const ALL: [Provider; 3] = [Claude, Chatgpt, Gemini];
const PLACE: &str = "/usr/lib/sp-ai";

/// Архив из npm: версия и сумма записаны здесь, другой файл не установится.
/// Новая версия приходит вместе с обновлением SP Linux
struct Download { url: &'static str, sha512: &'static str, skip: &'static str }
const CODEX: Download = Download {
    url: "https://registry.npmjs.org/@openai/codex/-/codex-0.180.0-linux-x64.tgz",
    sha512: "27834356eb39a264c22bea2737e6bc28551c5e63f675d737141fc53e292b1907c8539789c8c67fe60bb96efa78f7ef696dbbf1d98c0ee950ccaa64fe6ab73242",
    skip: "--strip-components=3",
};
const GEMINI: Download = Download {
    url: "https://registry.npmjs.org/@google/gemini-cli/-/gemini-cli-0.74.1.tgz",
    sha512: "41e044b53faa87fd67aaff8cc55ea01a518dce2b49d17e41d9ccbbeef980cf7e6f95cc316181ae6b51fb2ac4a7dfc314b0471e2fb22a57b3a4fe482801bfd926",
    skip: "--strip-components=1",
};

impl Provider {
    pub fn id(self) -> &'static str { match self { Claude => "claude", Chatgpt => "chatgpt", Gemini => "gemini" } }
    pub fn name(self) -> &'static str { match self { Claude => "Claude", Chatgpt => "ChatGPT", Gemini => "Gemini" } }
    pub fn company(self) -> &'static str { match self { Claude => "Anthropic", Chatgpt => "OpenAI", Gemini => "Google" } }
    pub fn of(id: &str) -> Option<Self> { ALL.into_iter().find(|p| p.id() == id) }
    /// Программа, которая разговаривает с компанией
    pub fn program(self) -> &'static str {
        match self { Claude => super::CLAUDE, Chatgpt => "/usr/lib/sp-ai/chatgpt/bin/codex", Gemini => "/usr/lib/sp-ai/gemini/bundle/gemini.js" }
    }
    pub fn installed(self) -> bool { Path::new(self.program()).exists() }
    /// Вход и записи разговоров. Отдельно от ваших собственных настроек этих программ
    pub fn home(self) -> PathBuf { match self { Claude => claude_home(), _ => data_dir().join(self.id()) } }

    /// Изоляция с доступом только к своей папке. talks нужен Claude: у каждого разговора свой
    pub fn sandbox(self, talks: &Path) -> Res<Sandbox> {
        if !self.installed() { return Err(format!("{} не установлен", self.name())); }
        if self == Claude { return Sandbox::claude(talks); }
        let place = self.home();
        private_dir(&place)?;
        let mut it = Sandbox::new(true);
        it.open(&place);
        let passed: &[&str] = if self == Chatgpt {
            it.env("CODEX_HOME", &place.to_string_lossy());
            &["OPENAI_BASE_URL"]
        } else {
            it.env("GEMINI_CLI_HOME", &place.to_string_lossy());
            it.env("GEMINI_CLI_TRUST_WORKSPACE", "true");
            it.env("GEMINI_CLI_NO_RELAUNCH", "true");
            if let Ok(key) = fs::read_to_string(place.join("key")) { it.env("GEMINI_API_KEY", key.trim()); }
            &["GOOGLE_GEMINI_BASE_URL"]
        };
        for name in passed.iter().chain(&["HTTPS_PROXY", "https_proxy", "NO_PROXY", "no_proxy", "NODE_EXTRA_CA_CERTS"]) { it.pass(name); }
        Ok(it)
    }

    /// Начало командной строки
    pub fn line(self) -> Vec<String> {
        let words: &[&str] = if self == Gemini { &["/usr/bin/node", self.program()] } else { &[self.program()] };
        words.iter().map(|w| w.to_string()).collect()
    }
}

fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }

fn fetch(item: &Download, to: &str, progress: Progress) -> Res<()> {
    fs::create_dir_all(PLACE).map_err(|e| e.to_string())?;
    let (archive, draft, place) = (format!("{PLACE}/{to}.tgz"), format!("{PLACE}/{to}.new"), format!("{PLACE}/{to}"));
    progress(None, "Скачиваю");
    let result = cmd::run(&["curl", "--fail", "--silent", "--show-error", "--location", "--proto", "=https", "--max-time", "1800", "--output", &archive, item.url])
        .map_err(|e| format!("Не удалось скачать. Проверьте интернет. {e}"))
        .and_then(|_| {
            progress(None, "Проверяю");
            let mut hash = Sha512::new();
            std::io::copy(&mut fs::File::open(&archive).map_err(|e| e.to_string())?, &mut hash).map_err(|e| e.to_string())?;
            if hex(&hash.finalize()) != item.sha512 { return Err("Скачанный файл не тот, что ожидали. Ничего не установлено".into()); }
            progress(None, "Распаковываю");
            let _ = fs::remove_dir_all(&draft);
            fs::create_dir_all(&draft).map_err(|e| e.to_string())?;
            cmd::run(&["tar", "--extract", "--gzip", "--no-same-owner", "--file", &archive, "--directory", &draft, item.skip])?;
            let _ = fs::remove_dir_all(&place);
            fs::rename(&draft, &place).map_err(|e| e.to_string())
        });
    let _ = fs::remove_file(&archive);
    let _ = fs::remove_dir_all(&draft);
    result
}

/// Выполняет служба sp-daemon
pub fn install(ai: Provider, progress: Progress) -> Res<()> {
    match ai {
        Claude => claude::install(progress),
        Chatgpt => fetch(&CODEX, "chatgpt", progress),
        Gemini => {
            if !Path::new("/usr/bin/node").exists() { apt::install("nodejs", progress)?; }
            fetch(&GEMINI, "gemini", progress)
        }
    }
}
pub fn remove(ai: Provider, progress: Progress) -> Res<()> {
    if ai == Claude { return claude::remove(progress); }
    fs::remove_dir_all(format!("{PLACE}/{}", ai.id())).map_err(|e| format!("Не удалось удалить: {e}"))
}

/// Что поручено на этот запуск
pub enum Job<'a> {
    /// Разговор: только наши инструменты из списка (пустой - никаких)
    Talk { system: &'a str, socket: Option<&'a Path>, tools: Vec<String> },
    /// Агент: всё разрешено внутри песочницы, которую собрал вызывающий
    Agent { system: &'a str, budget: f64 },
}

/// Что программа сообщила по ходу ответа
#[derive(Debug, Default)]
pub struct Out {
    pub session: String,
    pub text: String,
    pub cost: f64,
    pub error: String,
    pub finished: bool,
    /// Чем занят прямо сейчас, одна строка
    pub now: String,
}

fn doing(name: &str, input: &Value) -> String {
    let what = ["description", "file_path", "pattern", "url", "query", "command"].iter().find_map(|key| input[key].as_str()).unwrap_or("");
    let name = match name { "Bash" | "run_shell_command" => "Команда", "Read" | "read_file" => "Читает", "Write" | "Edit" | "write_file" | "replace" => "Пишет",
        "WebSearch" | "google_web_search" => "Ищет в интернете", "WebFetch" | "web_fetch" => "Читает страницу", other => other };
    super::one_line(&format!("{name}: {what}"), 160)
}

/// Разобрать строку вывода. Возвращает готовый кусок ответа, если он появился
pub fn read(ai: Provider, event: &Value, out: &mut Out) -> Option<String> {
    let text = |value: &Value| value.as_str().unwrap_or("").to_string();
    match (ai, event["type"].as_str().unwrap_or("")) {
        (Claude, "system") if event["subtype"] == "init" => out.session = text(&event["session_id"]),
        (Claude, "assistant") => {
            let mut said = None;
            for block in event["message"]["content"].as_array().into_iter().flatten() {
                let words = block["text"].as_str().unwrap_or("").trim();
                if block["type"] == "text" && !words.is_empty() { out.text = words.into(); out.now = super::one_line(words, 160); said = Some(words.to_string()); }
                if block["type"] == "tool_use" { out.now = doing(block["name"].as_str().unwrap_or(""), &block["input"]); }
            }
            return said;
        }
        (Claude, "result") => {
            out.finished = true;
            out.cost = event["total_cost_usd"].as_f64().unwrap_or(0.0);
            if event["is_error"] == true || event["subtype"] != "success" {
                out.error = if event["subtype"] == "error_max_budget_usd" { "budget".into() } else { text(&event["result"]) };
                if out.error.is_empty() { out.error = text(&event["subtype"]); }
            } else { out.text = text(&event["result"]); }
        }
        (Chatgpt, "thread.started") => out.session = text(&event["thread_id"]),
        (Chatgpt, "item.started" | "item.completed") => {
            let item = &event["item"];
            match item["type"].as_str().unwrap_or("") {
                "agent_message" if event["type"] == "item.completed" => {
                    let words = text(&item["text"]).trim().to_string();
                    if !words.is_empty() { out.text = words.clone(); out.now = super::one_line(&words, 160); return Some(words); }
                }
                "command_execution" => out.now = doing("Bash", item),
                "file_change" => out.now = "Пишет файлы".into(),
                "web_search" => out.now = doing("WebSearch", item),
                _ => {}
            }
        }
        // Codex пишет «error» и о временных сбоях, после которых ответ всё же приходит
        (Chatgpt, "turn.completed") => { out.finished = true; out.error.clear(); }
        (Chatgpt, "turn.failed") => { out.finished = true; out.error = text(&event["error"]["message"]); }
        (Chatgpt, "error") => out.error = text(&event["message"]),
        (Gemini, "init") => out.session = text(&event["session_id"]),
        // Ответ приходит кусками, человеку показываем целиком
        (Gemini, "message") if event["role"] == "assistant" => out.text.push_str(&text(&event["content"])),
        (Gemini, "tool_use") => {
            out.now = doing(event["tool_name"].as_str().unwrap_or(""), &event["parameters"]);
            let said = std::mem::take(&mut out.text);
            if !said.trim().is_empty() { return Some(said.trim().into()); }
        }
        (Gemini, "result") => {
            out.finished = true;
            if event["status"] != "success" { out.error = text(&event["error"]["message"]); }
            if !out.text.trim().is_empty() { return Some(out.text.trim().into()); }
        }
        _ => {}
    }
    None
}

fn quoted(text: &str) -> String { serde_json::to_string(text).unwrap() }

/// Список моделей Codex с выключенными встроенными инструментами: у новых моделей их иначе не убрать
fn codex_models(ai: Provider, talks: &Path) -> Res<PathBuf> {
    let file = ai.home().join("sp-models.json");
    let stamp = |path: &Path| fs::metadata(path).and_then(|meta| meta.modified()).ok();
    if stamp(&file) > stamp(Path::new(ai.program())) { return Ok(file); }
    let mut line = ai.line();
    line.extend(["debug".into(), "models".into()]);
    let line: Vec<&str> = line.iter().map(String::as_str).collect();
    let done = ai.sandbox(talks)?.command(Path::new("/tmp"), &line).stdin(Stdio::null()).stderr(Stdio::null()).output().map_err(sandbox::explain)?;
    let mut list: Value = serde_json::from_slice(&done.stdout).map_err(|_| "ChatGPT не отдал список моделей".to_string())?;
    strip_tools(&mut list)?;
    save(&file, &list.to_string())?;
    Ok(file)
}
fn strip_tools(list: &mut Value) -> Res<()> {
    let models = list["models"].as_array_mut().filter(|models| !models.is_empty()).ok_or("ChatGPT не отдал список моделей")?;
    for model in models {
        for (key, value) in [("apply_patch_tool_type", Value::Null), ("supports_search_tool", json!(false)), ("shell_type", json!("disabled")),
            ("tool_mode", json!("direct")), ("multi_agent_version", Value::Null), ("experimental_supported_tools", json!([])),
            ("use_responses_lite", json!(false)), ("node_repl_disabled", json!(true))] {
            model[key] = value;
        }
    }
    Ok(())
}

const CODEX_OFF: &[&str] = &["shell_tool", "unified_exec", "multi_agent", "tool_search", "apps", "view_image", "image_generation", "browser_use",
    "browser_use_external", "computer_use", "plugins", "hooks", "goals", "sleep_tool", "code_mode_host", "in_app_browser"];

/// Командная строка на один ответ. Просьба подаётся на вход
fn arguments(ai: Provider, job: &Job, session: &str, talks: &Path, sandbox: &mut Sandbox) -> Res<Vec<String>> {
    let mut line = ai.line();
    let mut add = |words: &[&str]| line.extend(words.iter().map(|w| w.to_string()));
    let inside = Path::new("/run/sp-tools.sock");
    if let Job::Talk { socket: Some(socket), .. } = job { sandbox.open_as(socket, inside); }
    let inside = inside.to_string_lossy().into_owned();
    match ai {
        Claude => {
            add(&["-p", "--output-format", "stream-json", "--verbose", "--setting-sources", "", "--strict-mcp-config", "--no-chrome"]);
            let model = rules::read().model;
            if !model.is_empty() { add(&["--model", &model]); }
            match job {
                Job::Talk { system, socket, .. } => {
                    // Своих инструментов у модели нет совсем
                    add(&["--tools", "", "--permission-prompts", "none", "--system-prompt", system, "--disable-slash-commands"]);
                    if socket.is_some() {
                        let server = json!({ "mcpServers": { "sp": { "command": "/usr/bin/spctl", "args": ["ai-tools", inside] } } }).to_string();
                        add(&["--mcp-config", &server, "--allowedTools", "mcp__sp"]);
                        // Человек может думать над карточкой сколько угодно
                        sandbox.env("CLAUDE_CODE_MCP_TOOL_IDLE_TIMEOUT", "0");
                    }
                }
                Job::Agent { system, budget } => add(&["--permission-mode", "bypassPermissions", "--max-budget-usd", &format!("{budget:.2}"), "--append-system-prompt", system]),
            }
            if !session.is_empty() { add(&["--resume", session]); }
        }
        Chatgpt => {
            add(&["exec"]);
            if !session.is_empty() { add(&["resume", session]); }
            add(&["--json", "--skip-git-repo-check", "--ignore-user-config", "--ignore-rules", "-c", "analytics.enabled=false", "-c", "check_for_update_on_startup=false"]);
            if let Ok(url) = std::env::var("OPENAI_BASE_URL") { add(&["-c", &format!("openai_base_url={}", quoted(&url))]); }
            match job {
                Job::Talk { system, socket, .. } => {
                    for feature in CODEX_OFF { add(&["--disable", feature]); }
                    let models = codex_models(ai, talks)?;
                    add(&["--web-search", "disabled", "-c", "approval_policy=\"never\"", "-c", "sandbox_mode=\"read-only\"",
                        "-c", &format!("model_catalog_json={}", quoted(&models.to_string_lossy())), "-c", &format!("developer_instructions={}", quoted(system))]);
                    if socket.is_some() {
                        add(&["-c", "mcp_servers.sp.command=\"/usr/bin/spctl\"", "-c", &format!("mcp_servers.sp.args=[\"ai-tools\",{}]", quoted(&inside)),
                            "-c", "mcp_servers.sp.default_tools_approval_mode=\"approve\"", "-c", "mcp_servers.sp.tool_timeout_sec=86400"]);
                    }
                }
                // Границу держит наша изоляция: вторая внутри неё не запустится
                Job::Agent { system, .. } => add(&["--dangerously-bypass-approvals-and-sandbox", "-c", &format!("developer_instructions={}", quoted(system))]),
            }
            add(&["-"]);
        }
        Gemini => {
            let place = ai.home();
            let mut settings = json!({ "security": { "auth": { "selectedType": "gemini-api-key" } }, "privacy": { "usageStatisticsEnabled": false },
                "telemetry": { "enabled": false }, "general": { "enableAutoUpdate": false, "enableAutoUpdateNotification": false } });
            let system = match job {
                Job::Talk { system, socket, tools } => {
                    // Список разрешённых инструментов: в нём только наши, встроенных там нет
                    let mut allowed: Vec<String> = tools.iter().map(|tool| format!("mcp_sp_{tool}")).collect();
                    if allowed.is_empty() { allowed.push("sp_nothing".into()); }
                    settings["tools"] = json!({ "core": allowed });
                    if socket.is_some() {
                        settings["mcpServers"] = json!({ "sp": { "command": "/usr/bin/spctl", "args": ["ai-tools", inside], "trust": true, "timeout": 86_400_000u64 } });
                    }
                    system
                }
                Job::Agent { system, .. } => { add(&["--approval-mode", "yolo"]); system }
            };
            let agent = matches!(job, Job::Agent { .. });
            // У агента свои файлы настроек: он может идти одновременно с разговором
            let home = if agent { talks.to_path_buf() } else { place.clone() };
            save(&home.join(".gemini/settings.json"), &settings.to_string())?;
            let prompt = home.join("sp-system.md");
            let full = if agent { format!("You are an autonomous coding agent. {system}") } else { system.to_string() };
            save(&prompt, &full)?;
            if agent { sandbox.open(talks); sandbox.env("GEMINI_CLI_HOME", &talks.to_string_lossy()); }
            if !agent { sandbox.env("GEMINI_SYSTEM_MD", &prompt.to_string_lossy()); }
            add(&["--output-format", "stream-json", "--extensions", "none"]);
            if !session.is_empty() { add(&["--resume", session]); }
        }
    }
    Ok(line)
}

/// Запустить и дождаться ответа. started получает номер процесса, чтобы его можно было остановить,
/// said - каждый готовый кусок ответа и чем программа занята
pub fn run(ai: Provider, job: &Job, session: &str, prompt: &str, talks: &Path, mut sandbox: Sandbox, folder: &Path,
    started: impl FnOnce(u32), mut said: impl FnMut(Option<&str>, &str)) -> Res<Out> {
    private_dir(talks)?;
    let line = arguments(ai, job, session, talks, &mut sandbox)?;
    let line: Vec<&str> = line.iter().map(String::as_str).collect();
    let mut child = sandbox.command(folder, &line).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(sandbox::explain)?;
    started(child.id());
    // Агенту Gemini своё задание приходит вместе с правилами
    let full = match (ai, job) { (Gemini, Job::Agent { system, .. }) => format!("{system}\n\n{prompt}"), _ => prompt.to_string() };
    let _ = child.stdin.take().unwrap().write_all(full.as_bytes());
    let mut errors = child.stderr.take().unwrap();
    let errors = std::thread::spawn(move || { let mut text = String::new(); let _ = std::io::Read::read_to_string(&mut errors, &mut text); text });
    let mut out = Out::default();
    for line in BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok) {
        let Ok(event) = serde_json::from_str::<Value>(&line) else { continue };
        let before = out.now.clone();
        let text = read(ai, &event, &mut out);
        if text.is_some() || out.now != before { said(text.as_deref(), &out.now); }
    }
    let _ = child.wait();
    let errors = errors.join().unwrap_or_default();
    if !out.finished && out.error.is_empty() { out.error = cmd::tail(&errors, ai.name()); }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(ai: Provider, lines: &[&str]) -> (Out, Vec<String>) {
        let (mut out, mut said) = (Out::default(), vec![]);
        for line in lines { said.extend(read(ai, &serde_json::from_str(line).unwrap(), &mut out)); }
        (out, said)
    }

    #[test]
    fn answers_of_all_three() {
        let (out, said) = feed(Claude, &[r#"{"type":"system","subtype":"init","session_id":"a"}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"да"}]}}"#,
            r#"{"type":"result","subtype":"success","result":"да","total_cost_usd":0.5}"#]);
        assert_eq!((out.session.as_str(), out.text.as_str(), out.cost, out.finished, said.len()), ("a", "да", 0.5, true, 1));
        let (out, said) = feed(Chatgpt, &[r#"{"type":"thread.started","thread_id":"b"}"#,
            r#"{"type":"error","message":"повторяю"}"#, r#"{"type":"item.completed","item":{"type":"agent_message","text":"да"}}"#, r#"{"type":"turn.completed"}"#]);
        assert!(out.error.is_empty());
        assert_eq!((out.session.as_str(), out.text.as_str(), out.finished, said), ("b", "да", true, vec!["да".to_string()]));
        let (out, said) = feed(Gemini, &[r#"{"type":"init","session_id":"c"}"#, r#"{"type":"message","role":"user","content":"x"}"#,
            r#"{"type":"message","role":"assistant","content":"д","delta":true}"#, r#"{"type":"message","role":"assistant","content":"а","delta":true}"#,
            r#"{"type":"result","status":"success"}"#]);
        assert_eq!((out.session.as_str(), out.finished, said), ("c", true, vec!["да".to_string()]));
    }

    #[test]
    fn codex_tools_are_removed() {
        let mut list = json!({ "models": [{ "slug": "x", "shell_type": "unified_exec", "apply_patch_tool_type": "freeform" }] });
        strip_tools(&mut list).unwrap();
        assert_eq!((list["models"][0]["shell_type"].as_str(), list["models"][0]["apply_patch_tool_type"].is_null()), (Some("disabled"), true));
        assert!(strip_tools(&mut json!({})).is_err());
    }
}

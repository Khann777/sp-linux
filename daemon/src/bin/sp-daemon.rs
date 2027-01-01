//! Служба системных действий SP Linux. Запускается сама, когда нужна (через D-Bus),
//! и завершается через минуту без дела: постоянно в памяти её нет.
use sp::action::Action;
use sp::{BUS_NAME, BUS_PATH, Res, journal, snapshots};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::Value;

struct State {
    /// Что выполняется сейчас. Одновременно только одно действие
    task: Option<String>,
    percent: Option<u8>,
    text: String,
    waiting: usize,
    used: Instant,
}

#[derive(Clone)]
struct Daemon(Arc<Mutex<State>>);

/// Пока запрос жив, служба не завершится
struct Busy(Daemon);
impl Busy {
    fn new(daemon: &Daemon) -> Self {
        daemon.0.lock().unwrap().waiting += 1;
        Self(daemon.clone())
    }
}
impl Drop for Busy {
    fn drop(&mut self) {
        let mut state = self.0.0.lock().unwrap();
        state.waiting -= 1;
        state.used = Instant::now();
    }
}

fn failed(text: String) -> zbus::fdo::Error {
    zbus::fdo::Error::Failed(text)
}

async fn caller_name(connection: &zbus::Connection, sender: &str) -> zbus::Result<String> {
    let bus = zbus::fdo::DBusProxy::new(connection).await?;
    let id = bus.get_connection_unix_user(sender.try_into()?).await?;
    let passwd = std::fs::read_to_string("/etc/passwd")?;
    Ok(passwd.lines().map(|line| line.split(':').collect::<Vec<_>>())
        .find(|item| item.get(2) == Some(&id.to_string().as_str())).map_or(id.to_string(), |item| item[0].into()))
}

/// Спросить polkit. Если нужен пароль, окно с запросом покажет оболочка.
async fn allowed(connection: &zbus::Connection, sender: &str, action: &Action) -> zbus::Result<bool> {
    let title = action.title();
    let subject = ("system-bus-name", HashMap::from([("name", Value::from(sender))]));
    let details = HashMap::from([("polkit.message", title.as_str())]);
    const ASK_USER: u32 = 1;
    let reply = connection.call_method(
        Some("org.freedesktop.PolicyKit1"), "/org/freedesktop/PolicyKit1/Authority",
        Some("org.freedesktop.PolicyKit1.Authority"), "CheckAuthorization",
        &(subject, action.permission(), details, ASK_USER, ""),
    ).await?;
    let (yes, _challenge, _details): (bool, bool, HashMap<String, String>) = reply.body().deserialize()?;
    Ok(yes)
}

#[zbus::interface(name = "org.splinux.Daemon")]
impl Daemon {
    /// Выполнить одно действие из списка. Ответ приходит, когда оно закончено.
    async fn run(&self, request: &str, #[zbus(header)] header: Header<'_>, #[zbus(connection)] connection: &zbus::Connection,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) -> zbus::fdo::Result<()> {
        let _busy = Busy::new(self);
        let action: Action = serde_json::from_str(request).map_err(|_| failed("Служба не знает такого действия".into()))?;
        let sender = header.sender().ok_or_else(|| failed("Неизвестный отправитель".into()))?.to_string();
        let user = caller_name(connection, &sender).await?;
        action.check(&user).map_err(failed)?;
        if !allowed(connection, &sender, &action).await? {
            return Err(failed("Отменено: согласия не было, ничего не изменилось".into()));
        }
        {
            let mut state = self.0.lock().unwrap();
            if let Some(task) = &state.task { return Err(failed(format!("Сначала закончится другое действие: {task}"))); }
            state.task = Some(action.title());
        }
        let (daemon, emitter) = (self.clone(), emitter.to_owned());
        let result = blocking::unblock(move || {
            let progress = |percent: Option<u8>, text: &str| {
                {
                    let mut state = daemon.0.lock().unwrap();
                    (state.percent, state.text) = (percent, text.into());
                }
                let percent = percent.map_or(-1, i32::from);
                let _ = zbus::block_on(Daemon::progress(&emitter, percent, text));
            };
            let result = action.execute(&progress);
            // Проверка обновлений ничего не меняет, а случается каждый день
            if action != Action::Refresh || result.is_err() {
                let undo = action.undo().map(|undo| serde_json::to_value(undo).unwrap());
                let entry = journal::Entry::new(&user, action.title(), undo, &result);
                journal::write(journal::SYSTEM.as_ref(), &entry)?;
            }
            result
        }).await;
        let mut state = self.0.lock().unwrap();
        (state.task, state.percent, state.text) = (None, None, String::new());
        result.map_err(failed)
    }

    /// Состояние для настроек и панели
    async fn status(&self) -> zbus::fdo::Result<String> {
        let _busy = Busy::new(self);
        let (task, percent, text) = {
            let state = self.0.lock().unwrap();
            (state.task.clone(), state.percent, state.text.clone())
        };
        // Во время работы диск занят этой работой, список снимков подождёт
        let snapshots = if task.is_some() { vec![] } else { blocking::unblock(snapshots::list).await.map_err(failed)? };
        Ok(serde_json::json!({ "task": task, "percent": percent, "text": text, "snapshots": snapshots }).to_string())
    }

    #[zbus(signal)]
    async fn progress(emitter: &SignalEmitter<'_>, percent: i32, text: &str) -> zbus::Result<()>;
}

fn main() -> Res<()> {
    // Установщик готовит место для ИИ: sp-daemon ai-space ГИГАБАЙТЫ ПОЛЬЗОВАТЕЛЬ
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Установщик записывает, какой ИИ выбрали: sp-daemon ai-choice claude|chatgpt|gemini|none
    if let [command, choice] = args.as_slice() {
        if command == "ai-choice" {
            if choice != "none" && sp::ai::providers::Provider::of(choice).is_none() { return Err("Нет такого ИИ".into()); }
            std::fs::create_dir_all("/etc/sp-linux").map_err(|e| e.to_string())?;
            return std::fs::write("/etc/sp-linux/ai-choice", format!("{choice}\n")).map_err(|e| e.to_string());
        }
    }
    if args.first().is_some_and(|command| command == "ai-space") {
        let [_, gb, user] = args.as_slice() else { return Err("Нужны размер и пользователь".into()) };
        let gb: u32 = gb.parse().map_err(|_| "Размер - число гигабайт".to_string())?;
        std::fs::create_dir_all(sp::ai::space::SHARED).map_err(|e| e.to_string())?;
        sp::ai::space::prepare(user)?;
        // Не вышло задать предел (диск не Btrfs) - установку это не останавливает
        if gb > 0 {
            if let Err(error) = sp::ai::space::set_limit(gb) { eprintln!("{error}"); }
        }
        return Ok(());
    }
    for folder in ["/run/sp-daemon", "/var/log/sp-linux", sp::CACHE_DIR] {
        std::fs::create_dir_all(folder).map_err(|e| format!("{folder}: {e}"))?;
    }
    let daemon = Daemon(Arc::new(Mutex::new(State { task: None, percent: None, text: String::new(), waiting: 0, used: Instant::now() })));
    let connection = zbus::blocking::connection::Builder::system()
        .and_then(|builder| builder.serve_at(BUS_PATH, daemon.clone()))
        .and_then(|builder| builder.name(BUS_NAME))
        .and_then(|builder| builder.build())
        .map_err(|e| format!("Нет связи с D-Bus: {e}"))?;
    if let Err(error) = snapshots::clean() { eprintln!("Не удалось убрать старую систему: {error}"); }
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let state = daemon.0.lock().unwrap();
        if state.waiting == 0 && state.used.elapsed() > Duration::from_secs(60) { break; }
    }
    // Отдаём имя: если запрос придёт сейчас, D-Bus запустит службу заново
    let _ = connection.release_name(BUS_NAME);
    Ok(())
}

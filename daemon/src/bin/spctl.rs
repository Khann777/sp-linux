//! Команда для интерфейса SP Linux: читает состояние системы и передаёт действия службе.
//! Ответ всегда JSON, по одному на строку.
use serde_json::{Value, json};
use sp::action::Action;
use sp::ai::{self, agents, reports, rules};
use sp::local::{self, Local};
use sp::{Res, apt, autostart, backup, bus, catalog, files, folder, games, journal, manager, monitor, snapshots};
use std::io::Write;
use std::sync::atomic::AtomicBool;

const HELP: &str = "spctl: состояние и действия SP Linux
  spctl do            действие в формате JSON со стандартного ввода
  spctl refresh       проверить обновления (если давно не проверяли: --old)
  spctl upgrade       обновить систему и программы
  spctl updates       что можно обновить
  spctl status        снимки, состояние службы, нужна ли перезагрузка
  spctl search ТЕКСТ  найти программу
  spctl plan ПАКЕТ    что изменит установка пакета
  spctl rights ИМЯ    права программы Flathub
  spctl inspect ФАЙЛ  что внутри скачанного файла
  spctl games         игры Steam; play НОМЕР запускает игру
  spctl installed     установленные программы
  spctl journal       журнал действий
  spctl autostart     что запускается само; on, off, add, remove ИМЯ меняют список
  spctl monitor       что грузит компьютер, строка каждые две секунды; startup - что работает само, stop, kill ИМЯ
  spctl manage        файлы: list ПАПКА, places, trash, info ФАЙЛ; do - действие в формате JSON со стандартного ввода
  spctl backup        копии личных файлов; list НОМЕР ПАПКА - что внутри, auto - ежедневная копия, do - действие в формате JSON
  spctl ai            состояние ИИ; check ФАЙЛ - проверить скачанное, team claude,gemini - кто отвечает
  spctl agents        агенты; stop, remove НОМЕР, pause, resume";

fn say(value: Value) {
    let mut out = std::io::stdout().lock();
    // Окно могли закрыть: это не причина бросать работу на полпути
    let _ = writeln!(out, "{value}").and_then(|()| out.flush());
}
fn show(percent: Option<u8>, text: &str) {
    say(json!({ "percent": percent, "text": text }));
}

fn ask_daemon(action: &Action) -> Res<()> {
    bus::ask_daemon(action, &show)
}

fn read_line() -> Res<String> {
    let mut text = String::new();
    std::io::stdin().read_line(&mut text).map_err(|e| e.to_string())?;
    Ok(text.trim().to_string())
}

fn perform(text: &str) -> Res<()> {
    if let Ok(action) = serde_json::from_str::<Local>(text) { return local::perform(&action, &show); }
    let action: Action = serde_json::from_str(text).map_err(|_| "Такого действия нет".to_string())?;
    ask_daemon(&action)?;
    if matches!(&action, Action::Remove { package } if package == "sp-games") { games::forget_shortcut(); }
    Ok(())
}

fn refresh(only_old: bool) -> Res<()> {
    let now = chrono::Utc::now().timestamp() as u64;
    if only_old && now.saturating_sub(apt::refreshed()) < 20 * 3600 { return Ok(()); }
    ask_daemon(&Action::Refresh)?;
    local::refresh(&show)
}

fn updates() -> Res<Value> {
    let flathub: Vec<Value> = local::updates().into_iter().map(|(id, name, version)| json!({ "id": id, "name": name, "version": version })).collect();
    Ok(json!({ "system": apt::updates()?, "flathub": flathub, "checked": apt::refreshed(), "reboot": apt::reboot_needed() }))
}

fn status() -> Res<Value> {
    let connection = bus::connect()?;
    let text: String = bus::proxy(&connection)?.call("Status", &()).map_err(bus::explain)?;
    let mut value: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let part = snapshots::root_part();
    value["supported"] = json!(part.is_some());
    value["trying"] = json!(part.as_deref() == Some("@try"));
    value["reboot"] = json!(apt::reboot_needed() || part.is_some_and(|part| part.starts_with("@old")));
    Ok(value)
}

fn provider(id: &str) -> Res<ai::providers::Provider> { ai::providers::Provider::of(id).ok_or_else(|| "Нет такого ИИ".into()) }

/// Копирование, перенос, корзина. Строка «stop» на входе останавливает работу
/// Долгая работа, которую можно остановить. Окно может закрыться раньше, чем она кончится
fn lasting(args: &[&str], name: &str, finished: &str, work: impl FnOnce(&str, &'static AtomicBool) -> Res<(Value, String)>) {
    manager::ops::detach(args);
    static STOP: AtomicBool = AtomicBool::new(false);
    let result = read_line().and_then(|text| {
        std::thread::spawn(|| if read_line().is_ok_and(|line| line == "stop") { STOP.store(true, std::sync::atomic::Ordering::Relaxed); });
        work(&text, &STOP)
    });
    let (mut answer, error) = result.unwrap_or_else(|error| (json!({}), error));
    answer["done"] = json!(true);
    answer["ok"] = json!(error.is_empty());
    answer["error"] = json!(error);
    // Окно закрыли раньше, чем работа кончилась: скажем уведомлением
    let mut out = std::io::stdout().lock();
    if writeln!(out, "{answer}").and_then(|()| out.flush()).is_err() {
        let text = if error.is_empty() { finished } else { &error };
        let _ = sp::cmd::run(&["notify-send", &format!("--app-name={name}"), name, text]);
    }
}
fn manage() {
    lasting(&["manage", "do"], "Файлы", "Готово: работа с файлами закончена", |text, stop| {
        let ops: Vec<manager::ops::Op> = serde_json::from_str(text).map_err(|e| format!("Непонятное действие: {e}"))?;
        let done = manager::ops::perform(&ops, stop, &show)?;
        let rest = done.errors.len().saturating_sub(3);
        let error = done.errors[..done.errors.len() - rest].join("\n") + &if rest > 0 { format!("\nи ещё: {rest}") } else { String::new() };
        Ok((json!(done), error))
    });
}
fn keep_copy() {
    lasting(&["backup", "do"], "Копии", "Готово", |text, stop| {
        let op: backup::Op = serde_json::from_str(text).map_err(|e| format!("Непонятное действие: {e}"))?;
        backup::perform(&op, stop, &show).map(|answer| (answer, String::new()))
    });
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let work = match args[..] {
        ["do"] => {
            Some(read_line().and_then(|text| perform(&text)))
        }
        ["refresh"] => Some(refresh(false)),
        ["refresh", "--old"] => Some(refresh(true)),
        ["upgrade"] => Some(ask_daemon(&Action::Upgrade).and_then(|()| local::upgrade(&show))),
        ["ai", "login", id] => Some(provider(id).and_then(|ai| ai::login::run(ai, false, &say))),
        ["ai", "login", id, "paid"] => Some(provider(id).and_then(|ai| ai::login::run(ai, true, &say))),
        ["ai", "undo", id] => Some(reports::undo(id, &show)),
        ["agents", "start"] => Some(read_line().and_then(|text| serde_json::from_str(&text).map_err(|e| e.to_string())).and_then(|task| agents::start(&task).map(drop))),
        _ => None,
    };
    // Эти команды сами ведут разговор через стандартный ввод и вывод
    let talk = match args[..] {
        ["ai", "chat"] => Some(ai::assistant::run(say)),
        ["manage", "do"] => { manage(); return; }
        ["backup", "do"] => { keep_copy(); return; }
        ["manage", "watch", path] => Some(manager::watch(path.as_ref())),
        ["manage", "places", "watch"] => Some(manager::places::watch()),
        ["manage", "find", path, text] => Some(manager::find(path.as_ref(), text, false)),
        ["manage", "find", path, text, "hidden"] => Some(manager::find(path.as_ref(), text, true)),
        ["manage", "open", id, path] => Some(manager::open(id, path)),
        ["monitor"] => Some(monitor::watch()),
        ["ai-tools", socket] => Some(ai::tools::relay(socket)),
        ["agents", "run", id] => Some(agents::run(id)),
        ["utility", "run", id] => Some(ai::utility::run(id, false)),
        ["utility", "try", draft] => Some(ai::utility::run(draft, true)),
        _ => None,
    };
    if let Some(result) = talk {
        if let Err(error) = &result { eprintln!("{error}"); }
        std::process::exit(result.is_err() as i32);
    }
    if let Some(result) = work {
        say(json!({ "done": true, "ok": result.is_ok(), "error": result.as_ref().err() }));
        std::process::exit(result.is_err() as i32);
    }
    let answer: Res<Value> = match args[..] {
        ["updates"] => updates(),
        ["status"] => status(),
        ["search", text] => Ok(json!(catalog::search(text, 60))),
        ["plan", package] => apt::check_name(package).and_then(|()| apt::plan(&["install", package])).map(|plan| json!(plan)),
        ["rights", package] => local::flathub_rights(package).map(|rights| json!(rights)),
        ["inspect", path] => files::inspect(path).map(|report| json!(report)),
        ["games"] => Ok(json!(games::library())),
        ["games", "play", id] => games::play(id).map(|()| json!({})),
        ["installed"] => Ok(json!(local::installed())),
        ["journal"] => Ok(json!(journal::read(200))),
        ["autostart"] => Ok(json!(autostart::list())),
        ["autostart", "on", id] => autostart::switch(id, true).map(|()| json!(autostart::list())),
        ["autostart", "off", id] => autostart::switch(id, false).map(|()| json!(autostart::list())),
        ["autostart", "add", id] => autostart::add(id).map(|()| json!(autostart::list())),
        ["autostart", "remove", id] => autostart::remove(id).map(|()| json!(autostart::list())),
        ["manage", "list", path] => Ok(manager::list(path.as_ref())),
        ["manage", "places"] => Ok(manager::places::list()),
        ["manage", "trash"] => Ok(json!(manager::trash::list())),
        ["manage", "info", ref paths @ ..] if !paths.is_empty() => manager::info(paths),
        ["manage", "mount", device] => manager::places::mount(device, true),
        ["manage", "eject", device] => manager::places::eject(device).map(|()| json!({})),
        ["manage", "programs", path] => Ok(manager::programs(path)),
        ["manage", "default", kind, id] => sp::cmd::run(&["gio", "mime", kind, &format!("{id}.desktop")]).map(|_| json!({})),
        ["manage", "clip"] => read_line().and_then(|text| serde_json::from_str::<Vec<std::path::PathBuf>>(&text).map_err(|e| e.to_string())).and_then(|paths| manager::copy_names(&paths)).map(|()| json!({})),
        ["manage", "pasted"] => Ok(json!(manager::pasted())),
        ["backup"] => Ok(backup::status()),
        ["backup", "list", id, path] => backup::browse(id, path),
        ["backup", "auto"] => { manager::ops::detach(&["backup", "auto"]); backup::auto() }
        ["monitor", "startup"] => monitor::startup(),
        ["monitor", "stop", key] => monitor::stop(key, false).map(|()| json!({})),
        ["monitor", "kill", key] => monitor::stop(key, true).map(|()| json!({})),
        ["ai"] => Ok(json!(ai::status())),
        ["ai", "reports"] => Ok(json!(reports::all().into_iter().take(100).collect::<Vec<_>>())),
        ["ai", "check", path] => ai::check::file(path).map(|verdict| json!(verdict)),
        ["ai", "logout", id] => provider(id).and_then(ai::login::out).map(|()| json!(ai::status())),
        ["ai", "team", names] => rules::set_team(names).map(|()| json!(ai::status())),
        ["ai", "revoke", kind] => rules::revoke(kind).map(|()| json!(ai::status())),
        ["ai", "check-downloads", value] => rules::set_check_downloads(value).map(|()| json!(ai::status())),
        ["ai", "access", level] => rules::set_access(level).map(|()| json!(ai::status())),
        ["ai", "model", name] => rules::set_model(name).map(|()| json!(ai::status())),
        ["ai", "budget", sum] => rules::set_budget(sum).map(|()| json!(ai::status())),
        ["ai", "clear"] => reports::clear().map(|()| json!([])),
        ["folders", path] => folder::folders(path),
        ["agents"] => Ok(json!(agents::list())),
        ["agents", "stop", id] => agents::stop(id).map(|()| json!(agents::list())),
        ["agents", "remove", id] => agents::remove(id).map(|()| json!(agents::list())),
        ["agents", "pause"] => agents::pause(true).map(|()| json!({})),
        ["agents", "resume"] => agents::pause(false).map(|()| json!({})),
        _ => { println!("{HELP}"); return; }
    };
    match answer {
        Ok(value) => say(value),
        Err(error) => { say(json!({ "error": error })); std::process::exit(1); }
    }
}

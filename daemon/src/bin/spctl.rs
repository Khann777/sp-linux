//! Команда для интерфейса SP Linux: читает состояние системы и передаёт действия службе.
//! Ответ всегда JSON, по одному на строку.
use serde_json::{Value, json};
use sp::action::Action;
use sp::local::{self, Local};
use sp::{BUS_NAME, BUS_PATH, Res, apt, autostart, catalog, files, games, journal, snapshots};
use std::io::Write;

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
  spctl autostart     что запускается само; on, off, add, remove ИМЯ меняют список";

fn say(value: Value) {
    let mut out = std::io::stdout().lock();
    // Окно могли закрыть: это не причина бросать работу на полпути
    let _ = writeln!(out, "{value}").and_then(|()| out.flush());
}
fn show(percent: Option<u8>, text: &str) {
    say(json!({ "percent": percent, "text": text }));
}

fn proxy(connection: &zbus::blocking::Connection) -> Res<zbus::blocking::Proxy<'static>> {
    zbus::blocking::Proxy::new(connection, BUS_NAME, BUS_PATH, BUS_NAME).map_err(explain)
}
fn explain(error: zbus::Error) -> String {
    match error {
        zbus::Error::MethodError(_, Some(text), _) => text,
        other => format!("Служба sp-daemon не отвечает: {other}"),
    }
}
fn bus() -> Res<zbus::blocking::Connection> {
    zbus::blocking::Connection::system().map_err(explain)
}

/// Передать действие службе и показывать ход работы
fn ask_daemon(action: &Action) -> Res<()> {
    let connection = bus()?;
    let daemon = proxy(&connection)?;
    let signals = daemon.receive_signal("Progress").map_err(explain)?;
    std::thread::spawn(move || {
        for signal in signals {
            if let Ok((percent, text)) = signal.body().deserialize::<(i32, String)>() {
                show(u8::try_from(percent).ok(), &text);
            }
        }
    });
    daemon.call_method("Run", &(serde_json::to_string(action).unwrap(),)).map(drop).map_err(explain)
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
    let connection = bus()?;
    let text: String = proxy(&connection)?.call("Status", &()).map_err(explain)?;
    let mut value: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let part = snapshots::root_part();
    value["supported"] = json!(part.is_some());
    value["trying"] = json!(part.as_deref() == Some("@try"));
    value["reboot"] = json!(apt::reboot_needed() || part.is_some_and(|part| part.starts_with("@old")));
    Ok(value)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let work = match args[..] {
        ["do"] => {
            let mut text = String::new();
            let read = std::io::stdin().read_line(&mut text).map_err(|e| e.to_string());
            Some(read.and_then(|_| perform(text.trim())))
        }
        ["refresh"] => Some(refresh(false)),
        ["refresh", "--old"] => Some(refresh(true)),
        ["upgrade"] => Some(ask_daemon(&Action::Upgrade).and_then(|()| local::upgrade(&show))),
        _ => None,
    };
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
        _ => { println!("{HELP}"); return; }
    };
    match answer {
        Ok(value) => say(value),
        Err(error) => { say(json!({ "error": error })); std::process::exit(1); }
    }
}

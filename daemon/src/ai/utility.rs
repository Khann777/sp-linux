//! Утилиты, которые написал ИИ: один файл QML на Quickshell. Всегда запускаются в песочнице:
//! не видят личные файлы, другие программы и экран, пишут только в свою папку.
use super::sandbox::{self, Sandbox};
use super::{private_dir, runtime_dir, save, space, wayland};
use crate::local::{self, Meta};
use crate::{Res, cmd};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

const FILE: &str = "shell.qml";

pub const GUIDE: &str = "Создать маленькую программу с окном по описанию человека. Напиши один файл на QML для Quickshell 0.2 (Qt 6): \
import QtQuick, QtQuick.Layouts, QtQuick.Controls, Quickshell, Quickshell.Io; корень ShellRoot { FloatingWindow { title; implicitWidth; implicitHeight; color; ... } }. \
Окно при закрытии должно вызывать Qt.quit() (onClosed). Программа работает в песочнице: личных файлов и других программ не видит, \
сохранять данные может только в папку Quickshell.env(\"SP_DATA\") через FileView. Цвета: фон #141a28, поверхность #1c2436, текст #edf0f6, акцент #f2a65a. \
Подписи на языке человека. Сначала программа проверяется на запуск; при ошибке исправь и вызови снова, потом человек увидит карточку установки.";

pub struct Draft {
    pub id: String,
    /// Утилита с таким именем уже есть
    pub replaces: bool,
}

fn drafts() -> Res<PathBuf> { Ok(space::folder()?.join("drafts")) }
fn data(id: &str) -> Res<PathBuf> { Ok(space::folder()?.join("data").join(id)) }

/// Можно ли занять это имя. Чужие программы не заменяем
fn check_name(name: &str) -> Res<bool> {
    let id = local::slug(name);
    if name.trim().is_empty() || name.chars().count() > 40 { return Err("Название: от 1 до 40 знаков".into()); }
    match local::read_meta(&id) {
        Some(meta) if !meta.utility => Err(format!("Программа «{name}» уже есть, нужно другое название")),
        found => Ok(found.is_some()),
    }
}

/// Доступ к видеокарте и настройки оформления, общие для проверки и настоящего запуска
fn graphics(sandbox: &mut Sandbox) {
    sandbox.show(Path::new("/sys"));
    sandbox.device(Path::new("/dev/dri"));
    sandbox.env("XDG_RUNTIME_DIR", "/run");
}

pub fn draft(name: &str, summary: &str, qml: &str, network: bool) -> Res<Draft> {
    let replaces = check_name(name)?;
    if qml.len() > 200_000 { return Err("Код слишком длинный".into()); }
    let id = super::new_id();
    let folder = drafts()?.join(&id);
    save(&folder.join(FILE), qml)?;
    let meta = Meta { name: name.into(), version: summary.into(), source: "ИИ".into(), utility: true, network };
    save(&folder.join("info.json"), &serde_json::to_string(&meta).unwrap())?;
    if let Err(error) = test(&folder) { forget(&id); return Err(error); }
    Ok(Draft { id, replaces })
}

/// Пробный запуск без экрана и без сети: ошибки в коде видны сразу
fn test(folder: &Path) -> Res<()> {
    let mut sandbox = Sandbox::new(false);
    sandbox.show(folder);
    sandbox.env("QT_QPA_PLATFORM", "offscreen");
    sandbox.env("XDG_RUNTIME_DIR", "/run");
    sandbox.env("SP_DATA", "/tmp");
    let path = folder.join(FILE).to_string_lossy().into_owned();
    let mut child = sandbox.command(Path::new("/tmp"), &["timeout", "6", "quickshell", "--no-color", "--path", &path])
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(sandbox::explain)?;
    let mut output = child.stdout.take().unwrap();
    let text = std::thread::spawn(move || { let mut text = String::new(); let _ = (&mut output).take(20_000).read_to_string(&mut text); text });
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? { break Some(status); }
        if started.elapsed() > Duration::from_secs(8) { let _ = child.kill(); let _ = child.wait(); break None; }
        std::thread::sleep(Duration::from_millis(100));
    };
    problems(&text.join().unwrap_or_default(), status.and_then(|s| s.code()))
}

/// 124 - программа дожила до конца проверки, это и есть успех
fn problems(log: &str, code: Option<i32>) -> Res<()> {
    let bad: Vec<&str> = log.lines().filter(|line| ["ERROR", "ReferenceError", "TypeError", "SyntaxError", "is not a type", "Cannot assign"].iter().any(|mark| line.contains(mark))).take(12).collect();
    if bad.is_empty() && matches!(code, Some(0 | 124) | None) { return Ok(()); }
    let text = if bad.is_empty() { cmd::tail(log, "quickshell") } else { bad.join("\n") };
    Err(format!("Программа не прошла проверку запуска:\n{text}"))
}

/// Черновик по номеру становится программой с ярлыком
pub fn install(draft: &str, name: &str) -> Res<()> {
    super::check_id(draft)?;
    check_name(name)?;
    let from = drafts()?.join(draft);
    let meta: Meta = serde_json::from_str(&fs::read_to_string(from.join("info.json")).map_err(|_| "Черновик уже удалён")?).map_err(|e| e.to_string())?;
    if meta.name != name { return Err("Черновик от другой программы".into()); }
    let id = local::slug(name);
    let place = local::apps_folder().join(&id);
    let fail = |e: std::io::Error| format!("Не удалось установить утилиту: {e}");
    fs::create_dir_all(&place).map_err(fail)?;
    fs::copy(from.join(FILE), place.join(FILE)).map_err(fail)?;
    fs::copy(from.join("info.json"), place.join("info.json")).map_err(fail)?;
    let shortcut = local::shortcut(&id);
    fs::create_dir_all(shortcut.parent().unwrap()).and_then(|()| fs::write(&shortcut, format!(
        "[Desktop Entry]\nType=Application\nName={name}\nComment={}\nExec=spctl utility run {id}\nIcon=application-x-executable\nCategories=Utility;\n",
        super::one_line(&meta.version, 120)))).map_err(fail)
}

pub fn forget(draft: &str) {
    if super::check_id(draft).is_ok() { if let Ok(folder) = drafts() { let _ = fs::remove_dir_all(folder.join(draft)); } }
}

pub fn code(name: &str) -> Res<String> {
    let id = local::slug(name);
    local::read_meta(&id).filter(|meta| meta.utility).ok_or("Нет такой утилиты")?;
    fs::read_to_string(local::apps_folder().join(id).join(FILE)).map_err(|e| e.to_string())
}

/// Запуск установленной утилиты или черновика («Попробовать»)
pub fn run(id: &str, is_draft: bool) -> Res<()> {
    let folder = if is_draft { super::check_id(id)?; drafts()?.join(id) } else {
        if id != local::slug(id) { return Err("Нет такой утилиты".into()); }
        local::apps_folder().join(id)
    };
    let meta: Meta = serde_json::from_str(&fs::read_to_string(folder.join("info.json")).map_err(|_| "Нет такой утилиты")?).map_err(|e| e.to_string())?;
    let data = data(if is_draft { "draft" } else { id })?;
    private_dir(&data)?;
    let runtime = runtime_dir()?.join("sp-ai");
    private_dir(&runtime)?;
    let socket = runtime.join(format!("wayland-{}", std::process::id()));
    let _door = wayland::door(&socket, id)?;
    let mut sandbox = Sandbox::new(meta.network);
    sandbox.show(&folder);
    sandbox.open(&data);
    sandbox.show_as(&socket, Path::new("/run/wayland-0"));
    graphics(&mut sandbox);
    sandbox.env("WAYLAND_DISPLAY", "wayland-0");
    sandbox.env("QT_QPA_PLATFORM", "wayland");
    sandbox.env("SP_DATA", &data.to_string_lossy());
    let path = folder.join(FILE).to_string_lossy().into_owned();
    let status = sandbox.command(&data, &["quickshell", "--no-color", "--path", &path]).stdin(Stdio::null()).status();
    let _ = fs::remove_file(&socket);
    if status.map_err(sandbox::explain)?.success() { Ok(()) } else { Err("Утилита завершилась с ошибкой".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_result() {
        assert!(problems("  INFO: Configuration Loaded\n", Some(124)).is_ok());
        assert!(problems("  ERROR: Failed to load configuration\n", Some(255)).is_err());
        assert!(problems("  WARN scene: shell.qml[3]: ReferenceError: x is not defined\n", Some(124)).is_err());
        assert!(problems("boom", Some(1)).is_err());
    }
}

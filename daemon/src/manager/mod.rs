//! Файловый менеджер: чтение папок, дисков и корзины. Меняет файлы только `ops`.
//! Работает с правами самого пользователя, служба sp-daemon здесь не участвует.
pub mod kind;
pub mod ops;
pub mod places;
pub mod trash;

use crate::{Res, files, relocate};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::inotify::{self, CreateFlags, WatchFlags};
use serde::Serialize;
use serde_json::{Value, json};
use std::fs::{self, Metadata};
use std::io::Write;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// Путь может быть не в UTF-8, а ответ - всегда
pub fn lossy<S: serde::Serializer>(path: &Path, out: S) -> Result<S::Ok, S::Error> { out.serialize_str(&path.to_string_lossy()) }

#[derive(Serialize, Debug)]
pub struct Item {
    pub name: String,
    #[serde(serialize_with = "lossy")]
    pub path: PathBuf,
    pub folder: bool,
    pub size: u64,
    pub time: i64,
    /// Тип содержимого, например image/png
    pub kind: String,
    pub icon: String,
    pub hidden: bool,
    /// Куда указывает ссылка
    #[serde(skip_serializing_if = "String::is_empty")]
    pub link: String,
    /// Имя записано не в UTF-8: показать можно, менять через окно нельзя
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub broken: bool,
}

pub fn item(path: &Path, kinds: &kind::Kinds) -> Option<Item> {
    let own = path.symlink_metadata().ok()?;
    let link = if own.is_symlink() { fs::read_link(path).map(|to| to.to_string_lossy().into_owned()).unwrap_or_default() } else { String::new() };
    // Ссылка в никуда остаётся видна: её можно хотя бы удалить
    let meta = if own.is_symlink() { path.metadata().unwrap_or(own) } else { own };
    let raw = path.file_name()?;
    let name = raw.to_string_lossy().into_owned();
    let (kind, icon) = if meta.is_dir() { ("inode/directory".into(), "folder".into()) } else { kinds.of(&name, meta.permissions().mode() & 0o100 != 0) };
    Some(Item { hidden: name.starts_with('.'), broken: raw.to_str().is_none(), path: path.into(), folder: meta.is_dir(), size: if meta.is_dir() { 0 } else { meta.len() }, time: meta.mtime(), kind, icon, link, name })
}

fn explain(path: &Path, error: &std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::NotFound => "Такой папки больше нет".into(),
        std::io::ErrorKind::PermissionDenied => "Нет права смотреть эту папку: она принадлежит системе или другому пользователю".into(),
        _ => format!("Не удалось открыть {}: {error}", path.display()),
    }
}

pub fn list(path: &Path) -> Value {
    let kinds = kind::Kinds::load();
    let items: Result<Vec<Item>, String> = fs::read_dir(path).map_err(|e| explain(path, &e)).map(|all| all.flatten().filter_map(|entry| item(&entry.path(), &kinds)).collect());
    let free = rustix::fs::statvfs(path).map_or(0, |disk| disk.f_bavail * disk.f_frsize);
    let writable = rustix::fs::access(path, rustix::fs::Access::WRITE_OK).is_ok();
    match items {
        Ok(items) => json!({ "path": path, "items": items, "free": free, "writable": writable }),
        Err(error) => json!({ "path": path, "items": [], "error": error, "writable": false }),
    }
}

/// Сказать окну. false: окна уже нет
fn tell(value: &Value) -> bool {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{value}").and_then(|()| out.flush()).is_ok()
}

/// Показать папку и присылать её заново, когда в ней что-то меняется
pub fn watch(path: &Path) -> Res<()> {
    // Просили показать файл: открываем его папку, а его выделяем
    let (path, select) = match path.parent() { Some(parent) if path.is_file() => (parent, Some(path.to_string_lossy())), _ => (path, None) };
    let notify = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK).map_err(|e| e.to_string())?;
    let interest = WatchFlags::CREATE | WatchFlags::DELETE | WatchFlags::MOVE | WatchFlags::CLOSE_WRITE | WatchFlags::ATTRIB | WatchFlags::DELETE_SELF | WatchFlags::MOVE_SELF | WatchFlags::ONLYDIR;
    // Не вышло следить (например, сетевая папка) - просто показываем один раз
    let watching = inotify::add_watch(&notify, path, interest).is_ok();
    let out = std::io::stdout();
    loop {
        let mut now = list(path);
        now["select"] = json!(select);
        if !tell(&now) || !watching { return Ok(()); }
        let mut waiting = [PollFd::new(&notify, PollFlags::IN), PollFd::new(&out, PollFlags::empty())];
        while poll(&mut waiting, None).is_err() {}
        // Окно закрылось
        if waiting[1].revents().intersects(PollFlags::ERR | PollFlags::HUP) { return Ok(()); }
        // Событий бывает сразу много: ждём, пока утихнут, но не дольше секунды
        let mut buffer = [0u8; 8192];
        for _ in 0..5 {
            while rustix::io::read(&notify, &mut buffer).is_ok_and(|got| got > 0) {}
            let pause = Timespec { tv_sec: 0, tv_nsec: 200_000_000 };
            if poll(&mut [PollFd::new(&notify, PollFlags::IN)], Some(&pause)).unwrap_or(0) == 0 { break; }
        }
    }
}

/// «Ёлка» и «елка» - одно и то же
fn plain(text: &str) -> String { text.to_lowercase().replace('ё', "е") }

/// Найти по имени внутри папки. Найденное приходит сразу, по одному
pub fn find(root: &Path, text: &str, hidden: bool) -> Res<()> {
    let words: Vec<String> = plain(text).split_whitespace().map(String::from).collect();
    if words.is_empty() { return Err("Что искать?".into()); }
    let kinds = kind::Kinds::load();
    let (mut queue, mut found) = (std::collections::VecDeque::from([root.to_path_buf()]), 0);
    // Сначала ближние папки, потом глубокие
    while let Some(folder) = queue.pop_front() {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !hidden && name.starts_with('.') { continue; }
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) && !["/proc", "/sys"].iter().any(|skip| path == Path::new(skip)) { queue.push_back(path.clone()); }
            let name = plain(&name);
            if !words.iter().all(|word| name.contains(word)) { continue; }
            let Some(item) = item(&path, &kinds) else { continue };
            if !tell(&json!({ "item": item, "place": folder.strip_prefix(root).unwrap_or(&folder).to_string_lossy() })) { return Ok(()); }
            found += 1;
            if found == 1000 { tell(&json!({ "end": true, "more": true })); return Ok(()); }
        }
    }
    tell(&json!({ "end": true, "more": false }));
    Ok(())
}

fn rights(meta: &Metadata) -> String {
    let can = |bits: u32| match (bits & 4 != 0, bits & 2 != 0) { (true, true) => "смотреть и менять", (true, false) => "только смотреть", (false, true) => "только записывать", _ => "ничего" };
    let mode = meta.permissions().mode();
    format!("Владелец может {}, остальные: {}", can(mode >> 6), can(mode))
}

/// Свойства: сколько занимает вместе с содержимым, что это и чьё
pub fn info(paths: &[&str]) -> Res<Value> {
    let (mut size, mut count) = (0, 0);
    for path in paths {
        size += relocate::size(Path::new(path));
        count += amount(Path::new(path));
    }
    let [path] = paths else { return Ok(json!({ "size": size, "count": count })) };
    let path = Path::new(path);
    let meta = path.symlink_metadata().map_err(|e| explain(path, &e))?;
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let run = meta.permissions().mode() & 0o100 != 0;
    let kind = if meta.is_dir() { "inode/directory".into() } else { kind::Kinds::load().of(&name, run).0 };
    let owner = crate::users::name_of(meta.uid()).unwrap_or_else(|| meta.uid().to_string());
    let origin = if meta.is_file() { files::origin(&path.to_string_lossy()) } else { String::new() };
    Ok(json!({ "size": size, "count": count, "name": name, "kind": kind::describe(&kind), "changed": meta.mtime(), "owner": owner,
        "mine": meta.uid() == rustix::process::getuid().as_raw(), "rights": rights(&meta), "run": run, "file": meta.is_file(), "origin": origin,
        "link": fs::read_link(path).ok().map(|to| to.to_string_lossy().into_owned()), "folder": path.parent().map(|folder| folder.to_string_lossy()) }))
}

fn amount(path: &Path) -> u64 {
    if !path.symlink_metadata().is_ok_and(|meta| meta.is_dir()) { return 1; }
    fs::read_dir(path).into_iter().flatten().flatten().map(|entry| amount(&entry.path())).sum::<u64>() + 1
}

/// Буфер обмена: файлы понимают и другие программы
pub fn copy_names(paths: &[PathBuf]) -> Res<()> {
    let text: String = paths.iter().map(|path| format!("file://{}\r\n", trash::encode(path))).collect();
    crate::cmd::run_with_input(&["wl-copy", "--type", "text/uri-list"], &text)
}
pub fn pasted() -> Vec<PathBuf> {
    crate::cmd::run(&["wl-paste", "--no-newline", "--type", "text/uri-list"]).unwrap_or_default().lines()
        .filter_map(|line| line.trim().strip_prefix("file://")).filter(|path| path.starts_with('/')).map(trash::decode).collect()
}

/// Чем можно открыть файл: имена ярлыков, первый - тот, что открывает сейчас
pub fn programs(path: &str) -> Value {
    let kind = crate::cmd::run(&["gio", "info", "--attributes=standard::content-type", "--", path]).unwrap_or_default().lines()
        .find_map(|line| Some(line.trim().strip_prefix("standard::content-type:")?.trim().to_string())).unwrap_or_default();
    json!({ "kind": kind, "programs": if kind.is_empty() { vec![] } else { parse_programs(&crate::cmd::run(&["gio", "mime", &kind]).unwrap_or_default()) } })
}
/// Открыть файл выбранной программой. Как передать ей имя файла, написано в её ярлыке
pub fn open(id: &str, path: &str) -> Res<()> {
    use std::os::unix::process::CommandExt;
    let shortcut = crate::autostart::shortcut(id).filter(|_| !id.contains('/')).ok_or("Нет ярлыка этой программы")?;
    Err(std::process::Command::new("gio").arg("launch").arg(shortcut).arg(path).exec().to_string())
}

fn parse_programs(text: &str) -> Vec<String> {
    let mut all: Vec<String> = vec![];
    for line in text.lines() {
        // «Default application for “image/png”: имя.desktop», дальше имена по одному с отступом
        let Some(id) = line.trim().strip_suffix(".desktop").and_then(|line| line.rsplit([' ', '\t']).next()) else { continue };
        if !all.iter().any(|other| other == id) { all.push(id.into()); }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Temp;

    #[test]
    fn folder_with_odd_things() {
        use std::os::unix::ffi::OsStrExt;
        let temp = Temp::new(&std::env::temp_dir()).unwrap();
        fs::create_dir(temp.0.join("Папка")).unwrap();
        fs::write(temp.0.join(".тайное"), "x").unwrap();
        std::os::unix::fs::symlink("/нет/такого", temp.0.join("ссылка")).unwrap();
        fs::write(temp.0.join(std::ffi::OsStr::from_bytes(b"bad\xff.txt")), "x").unwrap();
        let answer = list(&temp.0);
        let all = answer["items"].as_array().unwrap();
        let get = |name: &str| all.iter().find(|item| item["name"].as_str().unwrap().starts_with(name)).unwrap();
        assert_eq!(get("Папка")["folder"], true);
        assert_eq!(get(".тайное")["hidden"], true);
        assert_eq!(get("ссылка")["link"], "/нет/такого");
        assert_eq!(get("bad")["broken"], true);
        assert!(list(Path::new("/нет"))["error"].is_string());
    }

    #[test]
    fn programs_are_listed_once() {
        let text = "Default application for “image/png”: org.gimp.GIMP.desktop\nRegistered applications:\n\torg.gimp.GIMP.desktop\n\tfirefox-esr.desktop\nRecommended applications:\n\tfirefox-esr.desktop\n";
        assert_eq!(parse_programs(text), ["org.gimp.GIMP", "firefox-esr"]);
        assert!(parse_programs("No default applications for “a/b”\n").is_empty());
        assert_eq!(plain("Ёлка"), "елка");
    }
}

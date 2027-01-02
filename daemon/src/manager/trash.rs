//! Корзина по общему стандарту freedesktop: её понимают и другие программы. На каждом диске своя,
//! поэтому удаление большого файла с флешки не копирует его на системный диск.
use super::places::mounts;
use crate::{Res, ai};
use serde::Serialize;
use std::fs;
use std::io::Write;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// Путь для файла корзины и буфера обмена: особые знаки как %20
pub fn encode(path: &Path) -> String {
    path.as_os_str().as_bytes().iter().map(|byte| if byte.is_ascii_alphanumeric() || b"/-_.~".contains(byte) { (*byte as char).to_string() } else { format!("%{byte:02X}") }).collect()
}
pub fn decode(text: &str) -> PathBuf {
    let bytes = text.as_bytes();
    let (mut out, mut at) = (vec![], 0);
    while at < bytes.len() {
        let code = (bytes[at] == b'%').then(|| bytes.get(at + 1..at + 3)).flatten().and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());
        match code { Some(byte) => { out.push(byte); at += 3; } None => { out.push(bytes[at]); at += 1; } }
    }
    std::ffi::OsString::from_vec(out).into()
}

/// Корзина: её папка и корень диска, от которого считаются пути. У домашней корня нет
#[derive(Debug, Clone)]
pub struct Trash { folder: PathBuf, top: Option<PathBuf> }

fn own() -> Trash {
    let data = std::env::var_os("XDG_DATA_HOME").filter(|value| !value.is_empty()).map(PathBuf::from).unwrap_or_else(|| ai::home().join(".local/share"));
    Trash { folder: data.join("Trash"), top: None }
}

/// Все корзины, которые уже есть
pub fn all() -> Vec<Trash> {
    let uid = rustix::process::getuid().as_raw();
    let mut all = vec![own()];
    for top in mounts() {
        for folder in [top.join(format!(".Trash-{uid}")), top.join(format!(".Trash/{uid}"))] {
            let mine = folder.symlink_metadata().is_ok_and(|meta| meta.is_dir() && meta.uid() == uid);
            if mine && folder != all[0].folder { all.push(Trash { folder, top: Some(top.clone()) }); }
        }
    }
    all
}

/// Корзины, куда можно положить этот файл, в порядке предпочтения
fn places(path: &Path) -> Vec<Trash> {
    let uid = rustix::process::getuid().as_raw();
    let top = mounts().into_iter().filter(|top| path.starts_with(top) && path != top).max_by_key(|top| top.components().count());
    let mut all = vec![own()];
    if let Some(top) = top { all.push(Trash { folder: top.join(format!(".Trash-{uid}")), top: Some(top) }); }
    all
}

impl Trash {
    /// Ok(None): этот файл лежит на другом диске, сюда его не переложить
    fn put(&self, path: &Path) -> Res<Option<PathBuf>> {
        let fail = |e: std::io::Error| e.to_string();
        let (files, infos) = (self.folder.join("files"), self.folder.join("info"));
        for folder in [&files, &infos] { fs::DirBuilder::new().recursive(true).mode(0o700).create(folder).map_err(fail)?; }
        let (stem, ending) = super::ops::split_name(path.file_name().ok_or("Это нельзя удалить")?);
        let written = match &self.top { Some(top) => path.strip_prefix(top).unwrap_or(path), None => path };
        let text = format!("[Trash Info]\nPath={}\nDeletionDate={}\n", encode(written), chrono::Local::now().format("%Y-%m-%dT%H:%M:%S"));
        for number in 1..10_000 {
            let mut name = stem.clone();
            if number > 1 { name.push(format!(" ({number})")); }
            name.push(&ending);
            let target = files.join(&name);
            name.push(".trashinfo");
            let info = infos.join(&name);
            // Имя занимает тот, кто первым создал описание
            let mut file = match fs::OpenOptions::new().write(true).create_new(true).open(&info) {
                Ok(file) => file,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(fail(e)),
            };
            let moved = file.write_all(text.as_bytes()).and_then(|()| super::ops::rename(path, &target));
            return match moved {
                Ok(()) => Ok(Some(info)),
                Err(e) => {
                    let _ = fs::remove_file(&info);
                    match e.kind() { std::io::ErrorKind::CrossesDevices => Ok(None), std::io::ErrorKind::AlreadyExists => continue, _ => Err(super::ops::reason(&e)) }
                }
            };
        }
        Err("В корзине слишком много одинаковых имён".into())
    }
}

/// Нет корзины: удалить можно только навсегда
pub const NO_TRASH: &str = "Здесь нет корзины";

/// Убрать в корзину. Возвращает описание, по которому файл можно вернуть
pub fn put(path: &Path) -> Res<PathBuf> {
    path.symlink_metadata().map_err(|e| super::ops::reason(&e))?;
    if all().iter().any(|trash| path.starts_with(&trash.folder) || trash.folder.starts_with(path)) { return Err("Это сама корзина".into()); }
    // Нет права убрать файл из его папки: другая корзина не поможет
    let parent = path.parent().ok_or("Это нельзя удалить")?;
    if rustix::fs::access(parent, rustix::fs::Access::WRITE_OK).is_err() { return Err("нет права менять эту папку".into()); }
    for trash in places(path) {
        match trash.put(path) { Ok(Some(info)) => return Ok(info), Ok(None) => continue, Err(error) if trash.top.is_none() => return Err(error), Err(_) => break }
    }
    Err(NO_TRASH.into())
}

#[derive(Serialize, Debug)]
pub struct Entry {
    #[serde(flatten)]
    pub item: super::Item,
    /// Описание в корзине: по нему возвращают и удаляют
    #[serde(serialize_with = "super::lossy")]
    pub id: PathBuf,
    /// Где файл лежал
    #[serde(serialize_with = "super::lossy")]
    pub from: PathBuf,
    pub deleted: String,
}

fn read(trash: &Trash, info: &Path) -> Option<(PathBuf, String)> {
    let text = fs::read_to_string(info).ok()?;
    let value = |key: &str| text.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix('=')).map(str::trim);
    let path = decode(value("Path")?);
    Some((match &trash.top { Some(top) => top.join(path), None => path }, value("DeletionDate").unwrap_or_default().into()))
}
fn content(info: &Path) -> Option<PathBuf> {
    Some(info.parent()?.parent()?.join("files").join(info.file_stem()?))
}

pub fn list() -> Vec<Entry> {
    let kinds = super::kind::Kinds::load();
    let mut found = vec![];
    for trash in all() {
        for info in fs::read_dir(trash.folder.join("info")).into_iter().flatten().flatten().map(|item| item.path()).filter(|path| path.extension().is_some_and(|e| e == "trashinfo")) {
            let (Some((from, deleted)), Some(mut item)) = (read(&trash, &info), content(&info).and_then(|path| super::item(&path, &kinds))) else { continue };
            // В корзине имя могло измениться, человек помнит прежнее
            item.name = from.file_name().map_or(item.name, |name| name.to_string_lossy().into_owned());
            item.hidden = false;
            found.push(Entry { item, id: info, from, deleted });
        }
    }
    found.sort_by(|a, b| b.deleted.cmp(&a.deleted));
    found
}

/// Описание должно лежать в одной из наших корзин, а не где угодно
fn known(info: &Path) -> Res<Trash> {
    all().into_iter().find(|trash| info.parent() == Some(&trash.folder.join("info")) && info.extension().is_some_and(|e| e == "trashinfo")).ok_or_else(|| "Этого в корзине уже нет".into())
}

/// Вернуть на прежнее место. Если оно занято, рядом с новым именем
pub fn restore(info: &Path) -> Res<PathBuf> {
    let trash = known(info)?;
    let (from, file) = read(&trash, info).zip(content(info)).ok_or("Этого в корзине уже нет")?;
    let parent = from.0.parent().ok_or("Непонятно, где это лежало")?;
    fs::create_dir_all(parent).map_err(|e| format!("не удалось создать папку {}: {}", parent.display(), super::ops::reason(&e)))?;
    let target = super::ops::place(&file, parent, from.0.file_name().ok_or("Непонятно, как это называлось")?)?;
    let _ = fs::remove_file(info);
    Ok(target)
}

/// Удалить из корзины навсегда
pub fn erase(info: &Path) -> Res<()> {
    known(info)?;
    if let Some(file) = content(info) { wipe(&file)?; }
    fs::remove_file(info).map_err(|e| super::ops::reason(&e))
}

/// Удалить совсем. Папки без права записи встречаются в скачанных исходниках: своим право возвращаем
pub fn wipe(path: &Path) -> Res<()> {
    let Ok(meta) = path.symlink_metadata() else { return Ok(()) };
    if !meta.is_dir() { return fs::remove_file(path).map_err(|e| super::ops::reason(&e)); }
    fn open(path: &Path) {
        let Ok(meta) = path.symlink_metadata() else { return };
        if !meta.is_dir() { return; }
        if meta.permissions().mode() & 0o700 != 0o700 { let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700)); }
        for item in fs::read_dir(path).into_iter().flatten().flatten() { if item.file_type().is_ok_and(|kind| kind.is_dir()) { open(&item.path()); } }
    }
    open(path);
    fs::remove_dir_all(path).map_err(|e| super::ops::reason(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_survive() {
        let path = Path::new("/home/me/Мои файлы/100% #1?.txt");
        assert!(encode(path).is_ascii());
        assert_eq!(decode(&encode(path)), path);
        assert_eq!(decode("/a%2"), Path::new("/a%2"));
    }

    #[test]
    fn other_disk_keeps_short_paths() {
        let temp = crate::files::Temp::new(&std::env::temp_dir()).unwrap();
        let trash = Trash { folder: temp.0.join(".Trash-1"), top: Some(temp.0.clone()) };
        fs::create_dir(temp.0.join("a b")).unwrap();
        for _ in 0..2 {
            fs::write(temp.0.join("a b/x.tar.gz"), "1").unwrap();
            trash.put(&temp.0.join("a b/x.tar.gz")).unwrap().unwrap();
        }
        let second = temp.0.join(".Trash-1/info/x (2).tar.gz.trashinfo");
        assert!(fs::read_to_string(&second).unwrap().contains("Path=a%20b/x.tar.gz\n"));
        assert_eq!(read(&trash, &second).unwrap().0, temp.0.join("a b/x.tar.gz"));
        assert!(content(&second).unwrap().exists());
    }

    #[test]
    fn strangers_are_refused() {
        assert!(restore(Path::new("/etc/passwd")).is_err());
        assert!(erase(Path::new("/tmp/info/x.trashinfo")).is_err());
    }

    #[test]
    fn locked_folders_can_be_wiped() {
        let temp = crate::files::Temp::new(&std::env::temp_dir()).unwrap();
        let folder = temp.0.join("a");
        fs::create_dir_all(folder.join("b")).unwrap();
        fs::write(folder.join("b/c"), "1").unwrap();
        fs::set_permissions(folder.join("b"), fs::Permissions::from_mode(0o500)).unwrap();
        wipe(&folder).unwrap();
        assert!(!folder.exists());
    }
}

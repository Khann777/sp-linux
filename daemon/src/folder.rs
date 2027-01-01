//! Работа с файлами в папке, которую открыл человек: список и перенос. Удаления здесь нет.
use crate::{Res, ai};
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};

/// Можно ли отдать эту папку помощнику или агенту. Возвращает её настоящий путь, без ссылок
pub fn check(path: &str) -> Res<PathBuf> {
    let path = match path.strip_prefix("~/") { Some(rest) => ai::home().join(rest), None => path.into() };
    if !path.is_absolute() { return Err("Нужен полный путь к папке".into()); }
    let real = path.canonicalize().map_err(|_| format!("Нет такой папки: {}", path.display()))?;
    let home = ai::home().canonicalize().map_err(|e| e.to_string())?;
    let meta = fs::metadata(&real).map_err(|e| e.to_string())?;
    if !meta.is_dir() { return Err("Это не папка".into()); }
    if home.starts_with(&real) { return Err("Домашнюю папку целиком открыть нельзя: в ней пароли и настройки. Выберите папку внутри неё".into()); }
    if let Ok(inside) = real.strip_prefix(&home) {
        if inside.components().any(|part| part.as_os_str().to_string_lossy().starts_with('.')) { return Err("В скрытых папках лежат настройки и пароли программ, их открыть нельзя".into()); }
    } else if meta.uid() != rustix::process::getuid().as_raw() || ["/etc", "/usr", "/var", "/boot", "/proc", "/sys", "/dev", "/run/user", "/root"].iter().any(|system| real.starts_with(system)) {
        return Err("Это не ваша папка".into());
    }
    Ok(real)
}

/// Имя для человека: ~/Загрузки
pub fn show(path: &Path) -> String {
    match path.strip_prefix(ai::home()) { Ok(rest) => format!("~/{}", rest.display()), Err(_) => path.display().to_string() }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Move {
    pub from: String,
    pub to: String,
}

/// Путь внутри папки: без «..» и без ссылок по дороге, иначе он мог бы увести наружу
pub fn inside(folder: &Path, name: &str) -> Res<PathBuf> {
    let bad = || format!("Неверное имя файла: {}", ai::one_line(name, 80));
    let parts = Path::new(name);
    if name.is_empty() || name.chars().any(char::is_control) || !parts.components().all(|part| matches!(part, Component::Normal(_))) { return Err(bad()); }
    let mut place = folder.to_path_buf();
    for part in parts.parent().into_iter().flat_map(Path::components) {
        place.push(part);
        if let Ok(meta) = place.symlink_metadata() { if !meta.is_dir() { return Err(bad()); } }
    }
    Ok(folder.join(parts))
}

pub fn check_moves(folder: &Path, moves: &[Move]) -> Res<()> {
    if moves.is_empty() || moves.len() > 500 { return Err("За один раз можно перенести от 1 до 500 файлов".into()); }
    let mut targets = std::collections::HashSet::new();
    for item in moves {
        let (from, to) = (inside(folder, &item.from)?, inside(folder, &item.to)?);
        if from.symlink_metadata().is_err() { return Err(format!("Нет файла {}", item.from)); }
        if to.symlink_metadata().is_ok() || !targets.insert(to.clone()) { return Err(format!("Файл {} уже есть", item.to)); }
        if to.starts_with(&from) { return Err(format!("Нельзя перенести {} в саму себя", item.from)); }
    }
    Ok(())
}

/// Перенести всё или ничего. Существующие файлы не заменяются
pub fn move_files(folder: &Path, moves: &[Move]) -> Res<()> {
    check_moves(folder, moves)?;
    for (index, item) in moves.iter().enumerate() {
        if let Err(error) = move_one(folder, &item.from, &item.to) {
            for done in moves[..index].iter().rev() { let _ = move_one(folder, &done.to, &done.from); }
            return Err(format!("Не удалось перенести {}: {error}. Всё вернули на место", item.from));
        }
    }
    Ok(())
}
fn move_one(folder: &Path, from: &str, to: &str) -> Res<()> {
    let (old, new) = (inside(folder, from)?, inside(folder, to)?);
    fs::create_dir_all(new.parent().unwrap()).map_err(|e| e.to_string())?;
    // NOREPLACE: файл с таким именем мог появиться только что
    rustix::fs::renameat_with(rustix::fs::CWD, &old, rustix::fs::CWD, &new, rustix::fs::RenameFlags::NOREPLACE).map_err(|e| e.to_string())?;
    // Опустевшие после возврата папки не оставляем. Непустую remove_dir не тронет
    let mut place = old.parent();
    while let Some(path) = place.filter(|path| *path != folder && path.starts_with(folder)) {
        if fs::remove_dir(path).is_err() { break; }
        place = path.parent();
    }
    Ok(())
}

#[derive(Serialize)]
pub struct File {
    pub name: String,
    pub folder: bool,
    pub bytes: u64,
    pub changed: String,
}
pub fn list(folder: &Path) -> Res<Vec<File>> {
    let mut all: Vec<File> = fs::read_dir(folder).map_err(|e| format!("Не удалось открыть папку: {e}"))?.flatten().filter_map(|item| {
        let meta = item.metadata().ok()?;
        let name = item.file_name().to_str()?.to_string();
        if name.starts_with('.') { return None; }
        Some(File { name, folder: meta.is_dir(), bytes: if meta.is_dir() { 0 } else { meta.len() },
            changed: chrono::DateTime::from_timestamp(meta.mtime(), 0).map_or(String::new(), |t| t.format("%Y-%m-%d").to_string()) })
    }).collect();
    all.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(all)
}

/// Папки внутри папки, для окна выбора. Здесь выбирает человек, помощник этого списка не видит
pub fn folders(path: &str) -> Res<serde_json::Value> {
    let place = if path.is_empty() { ai::home() } else { PathBuf::from(path) };
    let names: Vec<String> = list(&place)?.into_iter().filter(|item| item.folder).map(|item| item.name).collect();
    Ok(serde_json::json!({
        "path": place, "show": show(&place), "up": if place == ai::home() { None } else { place.parent() }, "folders": names,
        "problem": check(&place.to_string_lossy()).err().unwrap_or_default(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Temp;

    fn item(from: &str, to: &str) -> Move { Move { from: from.into(), to: to.into() } }

    #[test]
    fn moves_and_returns() {
        let temp = Temp::new(&std::env::temp_dir()).unwrap();
        let folder = temp.0.as_path();
        for name in ["a.pdf", "b.jpg", "c.txt"] { fs::write(folder.join(name), name).unwrap(); }
        let moves = [item("a.pdf", "Документы/a.pdf"), item("b.jpg", "Фото/2026/b.jpg")];
        move_files(folder, &moves).unwrap();
        assert!(folder.join("Фото/2026/b.jpg").exists());
        let back: Vec<Move> = moves.iter().rev().map(|m| item(&m.to, &m.from)).collect();
        move_files(folder, &back).unwrap();
        assert_eq!(list(folder).unwrap().iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["a.pdf", "b.jpg", "c.txt"]);
    }

    #[test]
    fn cannot_leave_or_overwrite() {
        let temp = Temp::new(&std::env::temp_dir()).unwrap();
        let folder = temp.0.as_path();
        fs::write(folder.join("a"), "a").unwrap();
        fs::write(folder.join("b"), "b").unwrap();
        std::os::unix::fs::symlink("/tmp", folder.join("link")).unwrap();
        for (from, to) in [("a", "../a"), ("/etc/passwd", "c"), ("a", "b"), ("a", "link/a"), ("link/x", "c"), ("нет", "c"), ("a", ""), ("a", "a/b")] {
            assert!(move_files(folder, &[item(from, to)]).is_err(), "{from} -> {to}");
        }
        assert!(move_files(folder, &[item("a", "c"), item("b", "c")]).is_err());
        assert_eq!(fs::read_to_string(folder.join("a")).unwrap(), "a");
    }

    #[test]
    fn secret_folders_are_closed() {
        let home = ai::home();
        assert!(check(&home.to_string_lossy()).is_err());
        for path in ["/", "/etc", "~/.ssh", "~/.config", "Загрузки", "~/.."] { assert!(check(path).is_err(), "{path}"); }
    }
}

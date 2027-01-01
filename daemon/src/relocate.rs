//! Перенос на другой диск (например, с SSD на HDD). Копия сверяется с оригиналом,
//! только после этого старое место освобождается, а на нём остаётся ссылка.
use crate::{Res, ai, cmd, folder};
use std::fs;
use std::path::{Path, PathBuf};

fn full(path: &str) -> PathBuf {
    match path.strip_prefix("~/") { Some(rest) => ai::home().join(rest), None => path.into() }
}

/// Что переносим и как это будет называться на новом месте
pub fn check(path: &str, to: &str) -> Res<(PathBuf, PathBuf)> {
    let path = full(path.trim_end_matches('/'));
    let meta = path.symlink_metadata().map_err(|_| format!("Нет такого файла или папки: {}", path.display()))?;
    if meta.is_symlink() { return Err("Это уже ссылка, а не сами данные".into()); }
    let name = path.file_name().and_then(|name| name.to_str()).filter(|name| !name.starts_with('.')).ok_or("Это переносить нельзя")?.to_string();
    let parent = path.parent().ok_or("Нужен полный путь")?;
    // Папку внутри домашней можно переносить целиком, а файл - из любой своей папки
    let parent = if parent == ai::home() && meta.is_dir() { folder::check(&path.to_string_lossy())?; parent.canonicalize().map_err(|e| e.to_string())? } else { folder::check(&parent.to_string_lossy())? };
    let from = parent.join(&name);
    let to = folder::check(to)?;
    if to.starts_with(&from) { return Err("Нельзя перенести папку в саму себя".into()); }
    let target = to.join(&name);
    if target.symlink_metadata().is_ok() { return Err(format!("{} уже есть", folder::show(&target))); }
    Ok((from, target))
}

pub fn size(path: &Path) -> u64 {
    match path.symlink_metadata() {
        Ok(meta) if meta.is_dir() => fs::read_dir(path).into_iter().flatten().flatten().map(|item| size(&item.path())).sum(),
        Ok(meta) => meta.len(),
        Err(_) => 0,
    }
}

fn remove(path: &Path) -> Res<()> {
    let done = if path.symlink_metadata().is_ok_and(|meta| meta.is_dir()) { fs::remove_dir_all(path) } else { fs::remove_file(path) };
    done.map_err(|e| format!("Не удалось убрать {}: {e}", path.display()))
}

/// Копия, в которой всё совпадает с оригиналом. Иначе копии не остаётся
fn copy(from: &Path, to: &Path) -> Res<()> {
    let (a, b) = (from.to_string_lossy().into_owned(), to.to_string_lossy().into_owned());
    let made = cmd::run(&["cp", "-a", "--", &a, &b]).and_then(|_| cmd::run(&["diff", "-r", "-q", "--no-dereference", "--", &a, &b]));
    if let Err(error) = made {
        if to.symlink_metadata().is_ok() { let _ = remove(to); }
        return Err(format!("Копия не получилась, всё осталось на месте. {error}"));
    }
    Ok(())
}

pub fn out(from: &Path, to: &Path) -> Res<()> {
    if to.symlink_metadata().is_ok() || from.symlink_metadata().is_ok_and(|meta| meta.is_symlink()) { return Err("С прошлого раза всё изменилось, переносить не буду".into()); }
    copy(from, to)?;
    remove(from)?;
    std::os::unix::fs::symlink(to, from).map_err(|e| format!("Перенесено в {}, но ссылку поставить не удалось: {e}", to.display()))
}

pub fn back(from: &Path, to: &Path) -> Res<()> {
    if fs::read_link(from).ok().as_deref() != Some(to) { return Err("На старом месте уже не та ссылка, возвращать не буду".into()); }
    // Сначала рядом, чтобы ссылка пропала только когда копия готова
    let draft = from.with_file_name(format!(".sp-back-{}", std::process::id()));
    copy(to, &draft)?;
    fs::remove_file(from).and_then(|()| fs::rename(&draft, from)).map_err(|e| format!("Не удалось вернуть: {e}"))?;
    remove(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Temp;

    #[test]
    fn there_and_back() {
        let temp = Temp::new(&std::env::temp_dir()).unwrap();
        let (from, disk) = (temp.0.join("Фильмы"), temp.0.join("disk"));
        fs::create_dir_all(from.join("x")).unwrap();
        fs::create_dir(&disk).unwrap();
        fs::write(from.join("x/a"), "a").unwrap();
        let to = disk.join("Фильмы");
        out(&from, &to).unwrap();
        assert!(from.symlink_metadata().unwrap().is_symlink());
        assert_eq!(fs::read_to_string(from.join("x/a")).unwrap(), "a");
        assert!(out(&from, &to).is_err());
        back(&from, &to).unwrap();
        assert!(!from.symlink_metadata().unwrap().is_symlink() && !to.exists());
        assert_eq!(fs::read_to_string(from.join("x/a")).unwrap(), "a");
    }
}

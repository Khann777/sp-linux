//! Снимки системы. Система лежит в части диска Btrfs с именем `@`, снимки рядом,
//! в папке `@snapshots`. Личные файлы, журналы и кэш в других частях, откат их не трогает.
//!
//! Вернуться можно двумя путями:
//! 1. Из настроек: снимок становится новой `@`, старая удаляется после перезагрузки.
//! 2. Из меню загрузки: initramfs делает из снимка копию `@try` и загружает её.
//!    Понравилось - кнопка «Оставить», и копия становится `@`. Нет - обычная перезагрузка.
use crate::{Res, cmd};
use chrono::{Local, TimeZone};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const TOP: &str = "/run/sp-daemon/top";
/// Сколько хранить снимков, сделанных автоматически. Свои человек удаляет сам
const KEEP_AUTO: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    /// Время создания, секунды. Оно же имя папки
    pub id: String,
    pub note: String,
    pub auto: bool,
    pub version: String,
}

pub fn check_id(id: &str) -> Res<()> {
    if !id.is_empty() && id.len() < 16 && id.bytes().all(|b| b.is_ascii_digit()) { Ok(()) } else { Err("Нет такого снимка".into()) }
}

pub fn date(id: &str) -> String {
    id.parse().ok().and_then(|time| Local.timestamp_opt(time, 0).single())
        .map_or_else(|| id.into(), |time| time.format("%d.%m.%Y %H:%M").to_string())
}

/// Из какой части диска загружена система: `@`, `@try` или старая после отката.
pub fn root_part() -> Option<String> {
    let text = cmd::run(&["findmnt", "--noheadings", "--output", "FSTYPE,FSROOT", "/"]).ok()?;
    let (kind, part) = text.trim().split_once(char::is_whitespace)?;
    (kind == "btrfs").then(|| part.trim().trim_start_matches('/').to_string())
}

fn need_root(expected: &str) -> Res<()> {
    match root_part().as_deref() {
        Some(part) if part == expected => Ok(()),
        Some("@try") => Err("Сейчас загружен снимок на пробу. Сначала оставьте его или перезагрузитесь".into()),
        Some(part) if part.starts_with("@old") => Err("Система уже возвращена к снимку. Перезагрузите компьютер".into()),
        _ => Err("Снимки работают только в установленной системе SP Linux".into()),
    }
}

/// Диск целиком, со всеми частями. Подключён, только пока идёт работа со снимками.
struct Top;

impl Top {
    fn open() -> Res<Self> {
        fs::create_dir_all(TOP).map_err(|e| e.to_string())?;
        if cmd::run(&["mountpoint", "--quiet", TOP]).is_err() {
            let device = cmd::run(&["findmnt", "--noheadings", "--nofsroot", "--output", "SOURCE", "/"])?;
            cmd::run(&["mount", "-t", "btrfs", "-o", "subvolid=5,noatime", device.trim(), TOP])?;
        }
        let top = Self;
        fs::create_dir_all(top.path("@snapshots")).map_err(|e| e.to_string())?;
        Ok(top)
    }
    fn path(&self, name: &str) -> PathBuf {
        Path::new(TOP).join(name)
    }
    fn info(&self, id: &str) -> PathBuf {
        self.path(&format!("@snapshots/{id}.json"))
    }
    fn data(&self, id: &str) -> PathBuf {
        self.path(&format!("@snapshots/{id}"))
    }

    fn list(&self) -> Vec<Snapshot> {
        let mut all: Vec<Snapshot> = fs::read_dir(self.path("@snapshots")).into_iter().flatten().flatten()
            .filter(|item| item.path().extension().is_some_and(|e| e == "json"))
            .filter_map(|item| serde_json::from_str(&fs::read_to_string(item.path()).ok()?).ok())
            .filter(|snapshot: &Snapshot| check_id(&snapshot.id).is_ok() && self.data(&snapshot.id).is_dir())
            .collect();
        all.sort_by(|a, b| b.id.cmp(&a.id));
        all
    }

    fn create(&self, from: &str, note: &str, auto: bool) -> Res<String> {
        let mut time = chrono::Utc::now().timestamp();
        while self.data(&time.to_string()).exists() { time += 1; }
        let id = time.to_string();
        let source = self.path(from);
        btrfs(&["snapshot", "-r", text(&source), text(&self.data(&id))])?;
        let version = fs::read_to_string(source.join("usr/lib/os-release")).unwrap_or_default().lines()
            .find_map(|line| line.strip_prefix("VERSION_ID=")).unwrap_or("").trim_matches('"').to_string();
        let snapshot = Snapshot { id: id.clone(), note: note.into(), auto, version };
        fs::write(self.info(&id), serde_json::to_string(&snapshot).unwrap()).map_err(|e| e.to_string())?;
        for old in self.list().iter().filter(|s| s.auto && s.id != id).skip(KEEP_AUTO - 1) {
            self.delete(&old.id)?;
        }
        Ok(id)
    }

    fn delete(&self, id: &str) -> Res<()> {
        self.drop_part(&self.data(id))?;
        fs::remove_file(self.info(id)).map_err(|e| e.to_string())
    }

    /// Внутри могут быть вложенные части: systemd создаёт такие для своих контейнеров
    fn drop_part(&self, path: &Path) -> Res<()> {
        btrfs(&["delete", "--recursive", text(path)])
    }

    /// Поставить готовую часть на место системы. Работающая система продолжает жить в @old-…
    fn swap(&self, new: &Path) -> Res<()> {
        let old = self.path(&format!("@old-{}", chrono::Utc::now().timestamp()));
        fs::rename(self.path("@"), &old).map_err(|e| format!("Не удалось отложить текущую систему: {e}"))?;
        if let Err(error) = fs::rename(new, self.path("@")) {
            // Вернуть как было, иначе компьютер не загрузится
            fs::rename(&old, self.path("@")).map_err(|e| format!("Система в папке {}, верните её на место: {e}", old.display()))?;
            return Err(format!("Не удалось поставить снимок на место системы: {error}"));
        }
        self.write_menu()
    }

    /// Пункты меню загрузки. Свой файл, чтобы не запускать долгий update-grub на каждый снимок.
    fn write_menu(&self) -> Res<()> {
        let folder = self.path("@/boot/grub");
        if !folder.is_dir() { return Ok(()); }
        let uuid = cmd::run(&["findmnt", "--noheadings", "--output", "UUID", TOP])?.trim().to_string();
        let mut menu = String::from("# Файл создаёт sp-daemon при каждом изменении списка снимков\n");
        for snapshot in self.list() {
            if let Some(kernel) = newest_kernel(&self.data(&snapshot.id).join("boot")) {
                menu += &menu_entry(&snapshot, &kernel, &uuid);
            }
        }
        let file = folder.join("sp-snapshots.cfg");
        let draft = folder.join("sp-snapshots.new");
        fs::write(&draft, menu).and_then(|()| fs::rename(&draft, &file)).map_err(|e| format!("Не удалось обновить меню загрузки: {e}"))
    }
}

impl Drop for Top {
    fn drop(&mut self) {
        let _ = cmd::run(&["umount", TOP]);
    }
}

fn text(path: &Path) -> &str {
    path.to_str().unwrap_or_default()
}

fn btrfs(args: &[&str]) -> Res<()> {
    cmd::run(&[&["btrfs", "subvolume"], args].concat()).map(drop)
}

fn newest_kernel(boot: &Path) -> Option<String> {
    let mut found: Vec<String> = fs::read_dir(boot).ok()?.flatten()
        .filter_map(|item| Some(item.file_name().to_str()?.strip_prefix("vmlinuz-")?.to_string()))
        .filter(|version| boot.join(format!("initrd.img-{version}")).exists())
        .collect();
    // 6.12.9 старше 6.12.10: сравниваем числа, а не буквы
    found.sort_by_key(|version| version.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse::<u64>().ok()).collect::<Vec<_>>());
    found.pop()
}

fn menu_entry(snapshot: &Snapshot, kernel: &str, uuid: &str) -> String {
    let id = &snapshot.id;
    // Кавычки и знак доллара в GRUB имеют особый смысл
    let note: String = snapshot.note.chars().filter(|c| !"'\"$\\{}".contains(*c)).collect();
    format!("menuentry '{}  {note}' {{\n\
        \x20 insmod btrfs\n\
        \x20 search --no-floppy --fs-uuid --set=root {uuid}\n\
        \x20 linux /@snapshots/{id}/boot/vmlinuz-{kernel} root=UUID={uuid} ro rootflags=subvol=@try sp.try={id} quiet\n\
        \x20 initrd /@snapshots/{id}/boot/initrd.img-{kernel}\n}}\n", date(id))
}

pub fn list() -> Res<Vec<Snapshot>> {
    if root_part().is_none() { return Ok(vec![]); }
    Ok(Top::open()?.list())
}

pub fn create(note: &str, auto: bool) -> Res<String> {
    need_root("@")?;
    let top = Top::open()?;
    let id = top.create("@", note, auto)?;
    top.write_menu()?;
    Ok(id)
}

/// Живая система с флешки: снимков нет, но программы ставить можно.
/// В установленной системе ошибка снимка останавливает обновление.
pub fn create_if_supported(note: &str) -> Res<()> {
    if root_part().is_none() { return Ok(()); }
    create(note, true).map(drop)
}

pub fn delete(id: &str) -> Res<()> {
    check_id(id)?;
    let top = Top::open()?;
    if !top.data(id).is_dir() { return Err("Нет такого снимка".into()); }
    top.delete(id)?;
    if top.path("@").is_dir() { top.write_menu()?; }
    Ok(())
}

pub fn rollback(id: &str) -> Res<()> {
    check_id(id)?;
    need_root("@")?;
    let top = Top::open()?;
    if !top.data(id).is_dir() { return Err("Нет такого снимка".into()); }
    let new = top.path("@new");
    if new.exists() { top.drop_part(&new)?; }
    // Сначала копия снимка, потом снимок текущей системы: он может вытеснить самый старый
    btrfs(&["snapshot", text(&top.data(id)), text(&new)])?;
    top.create("@", "Перед возвратом", true)?;
    top.swap(&new)
}

pub fn keep_try() -> Res<()> {
    if root_part().as_deref() != Some("@try") { return Err("Сейчас загружена обычная система".into()); }
    let top = Top::open()?;
    top.create("@", "Перед возвратом", true)?;
    top.swap(&top.path("@try"))
}

/// Убрать то, что осталось после возврата. Работающую сейчас систему не трогаем.
pub fn clean() -> Res<()> {
    if root_part().as_deref() != Some("@") { return Ok(()); }
    let top = Top::open()?;
    for item in fs::read_dir(TOP).map_err(|e| e.to_string())?.flatten() {
        let name = item.file_name();
        if name.to_str().is_some_and(|name| name.starts_with("@old-") || name == "@new" || name == "@try") {
            top.drop_part(&item.path())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_is_safe() {
        let snapshot = Snapshot { id: "1798687679".into(), note: "до 'x' }$(reboot)".into(), auto: false, version: "0.3".into() };
        let entry = menu_entry(&snapshot, "6.12.9-amd64", "abcd");
        assert!(entry.lines().next().unwrap().ends_with("до x (reboot)' {"));
        assert!(entry.contains("rootflags=subvol=@try sp.try=1798687679"));
        assert_eq!(entry.matches('\'').count(), 2);
    }

    #[test]
    fn newest_kernel_by_number() {
        let boot = std::env::temp_dir().join(format!("sp-boot-{}", std::process::id()));
        fs::create_dir_all(&boot).unwrap();
        for version in ["6.12.9-amd64", "6.12.10-amd64", "7.0.0-amd64"] {
            fs::write(boot.join(format!("vmlinuz-{version}")), "").unwrap();
        }
        for version in ["6.12.9-amd64", "6.12.10-amd64"] {
            fs::write(boot.join(format!("initrd.img-{version}")), "").unwrap();
        }
        // Для 7.0.0 нет initrd: с таким ядром система не загрузится
        assert_eq!(newest_kernel(&boot).as_deref(), Some("6.12.10-amd64"));
        fs::remove_dir_all(&boot).unwrap();
    }
}

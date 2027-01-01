//! Место для ИИ на диске: черновики и данные утилит, папки агентов. Размер человек выбирает
//! при установке. Тогда это отдельная часть диска Btrfs с пределом, и переполнить остальное она не может.
use super::{home, private_dir};
use crate::{Res, cmd};
use serde_json::{Value, json};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

/// Здесь служба создаёт по папке на пользователя
pub const SHARED: &str = "/var/lib/sp-ai";

pub fn folder() -> Res<PathBuf> {
    let mine = PathBuf::from(SHARED).join(std::env::var("USER").unwrap_or_default());
    if mine.metadata().is_ok_and(|meta| meta.is_dir() && meta.uid() == rustix::process::getuid().as_raw()) { return Ok(mine); }
    let own = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share")).join("sp-linux/space");
    private_dir(&own)?;
    Ok(own)
}

fn limit() -> u64 {
    std::fs::read_to_string(format!("{SHARED}/limit")).ok().and_then(|text| text.trim().parse().ok()).unwrap_or(0)
}

/// Предел места в гигабайтах, 0 - без предела. Работает от root: из установщика и службы.
/// Это не отрезанный кусок диска, а потолок: место занимается по мере работы
pub fn set_limit(gb: u32) -> Res<()> {
    if gb > 100_000 { return Err("Слишком большой размер".into()); }
    // Отдельную часть диска @ai создаёт установщик. Без неё предел задать не на что
    if cmd::run(&["findmnt", "-n", "-o", "FSTYPE", SHARED]).unwrap_or_default().trim() != "btrfs" {
        return Err("Отдельной части диска для ИИ нет: она создаётся только при установке".into());
    }
    if gb > 0 {
        // Простые квоты: считают только новые данные и не тормозят снимки
        if !cmd::run(&["btrfs", "qgroup", "show", SHARED]).is_ok() { cmd::run(&["btrfs", "quota", "enable", "--simple", SHARED])?; }
        cmd::run(&["btrfs", "qgroup", "limit", &format!("{gb}G"), SHARED])?;
    } else if cmd::run(&["btrfs", "qgroup", "show", SHARED]).is_ok() {
        cmd::run(&["btrfs", "qgroup", "limit", "none", SHARED])?;
    }
    std::fs::write(format!("{SHARED}/limit"), format!("{gb}\n")).map_err(|e| format!("Не удалось записать размер: {e}"))
}

pub fn current_limit() -> u64 { limit() }

/// Личная папка пользователя внутри места для ИИ
pub fn prepare(user: &str) -> Res<()> {
    crate::users::check_exists(user)?;
    let path = format!("{SHARED}/{user}");
    std::fs::create_dir_all(&path).map_err(|e| format!("{path}: {e}"))?;
    cmd::run(&["chown", &format!("{user}:{user}"), &path])?;
    cmd::run(&["chmod", "700", &path]).map(drop)
}

fn size(path: &std::path::Path) -> u64 {
    let Ok(meta) = path.symlink_metadata() else { return 0 };
    if !meta.is_dir() { return meta.blocks() * 512; }
    std::fs::read_dir(path).into_iter().flatten().flatten().map(|item| size(&item.path())).sum()
}

pub fn usage() -> Value {
    let Ok(folder) = folder() else { return Value::Null };
    let separate = folder.starts_with(SHARED);
    json!({ "folder": folder, "used": size(&folder), "limit_gb": if separate { limit() } else { 0 }, "separate": separate })
}

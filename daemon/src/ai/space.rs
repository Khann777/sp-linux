//! Место для ИИ на диске: черновики и данные утилит, папки агентов. Размер человек выбирает
//! при установке. Тогда это отдельная часть диска Btrfs с пределом, и переполнить остальное она не может.
use super::{home, private_dir};
use crate::Res;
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

fn size(path: &std::path::Path) -> u64 {
    let Ok(meta) = path.symlink_metadata() else { return 0 };
    if !meta.is_dir() { return meta.blocks() * 512; }
    std::fs::read_dir(path).into_iter().flatten().flatten().map(|item| size(&item.path())).sum()
}

pub fn usage() -> Value {
    let Ok(folder) = folder() else { return Value::Null };
    let limit = std::fs::read_to_string(format!("{SHARED}/limit")).ok().and_then(|text| text.trim().parse::<u64>().ok()).unwrap_or(0);
    json!({ "folder": folder, "used": size(&folder), "limit_gb": limit })
}

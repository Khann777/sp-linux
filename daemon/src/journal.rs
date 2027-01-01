//! Журнал действий: обычный текстовый файл, одна строка на действие.
//! Системный пишет служба, личный (программы без прав администратора) пишет spctl.
use crate::Res;
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// Лежит в @log: откат системы журнал не стирает.
pub const SYSTEM: &str = "/var/log/sp-linux/actions.jsonl";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub time: i64,
    pub user: String,
    pub title: String,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub error: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo: Option<serde_json::Value>,
}

impl Entry {
    pub fn new(user: &str, title: String, undo: Option<serde_json::Value>, result: &Res<()>) -> Self {
        Self {
            time: chrono::Utc::now().timestamp(),
            user: user.into(),
            title,
            ok: result.is_ok(),
            error: result.as_ref().err().cloned().unwrap_or_default(),
            undo: undo.filter(|_| result.is_ok()),
        }
    }
}

pub fn personal() -> PathBuf {
    let base = std::env::var("XDG_STATE_HOME").unwrap_or_else(|_| std::env::var("HOME").unwrap_or_default() + "/.local/state");
    Path::new(&base).join("sp-linux/actions.jsonl")
}

pub fn write(path: &Path, entry: &Entry) -> Res<()> {
    let result = (|| {
        std::fs::create_dir_all(path.parent().unwrap())?;
        // В личном могут быть параметры запуска игр: другим его читать незачем
        let mode = if path == Path::new(SYSTEM) { 0o644 } else { 0o600 };
        let mut file = OpenOptions::new().create(true).append(true).mode(mode).open(path)?;
        writeln!(file, "{}", serde_json::to_string(entry)?)
    })();
    result.map_err(|e| format!("Не удалось записать в журнал: {e}"))
}

/// Оба журнала вместе, новые записи первыми.
pub fn read(limit: usize) -> Vec<Entry> {
    let mut all: Vec<Entry> = [PathBuf::from(SYSTEM), personal()].iter()
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .flat_map(|text| text.lines().filter_map(|line| serde_json::from_str(line).ok()).collect::<Vec<_>>())
        .collect();
    all.sort_by_key(|entry| -entry.time);
    all.truncate(limit);
    all
}

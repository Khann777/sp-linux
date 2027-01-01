//! Отчёты: о чём просили, что помощник смотрел, что изменил и на что это разрешили.
//! По файлу на просьбу в ~/.local/state/sp-linux/ai/reports, читать их может только владелец.
use super::{check_id, save, state_dir, steps};
use crate::{Progress, Res};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Done {
    pub title: String,
    pub details: Vec<String>,
    pub ok: bool,
    pub error: String,
    /// once, session, always или no
    pub allowed: String,
    pub undo: Option<Value>,
    pub undone: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Report {
    pub id: String,
    pub time: i64,
    pub request: String,
    pub answer: String,
    pub looked: Vec<String>,
    pub steps: Vec<Done>,
    pub cost: f64,
}

fn folder() -> PathBuf { state_dir().join("reports") }
fn file(id: &str) -> Res<PathBuf> { check_id(id).map(|()| folder().join(format!("{id}.json"))) }

pub fn write(report: &Report) -> Res<()> { save(&file(&report.id)?, &serde_json::to_string(report).unwrap()) }

/// Новые первыми
pub fn all() -> Vec<Report> {
    let mut all: Vec<Report> = std::fs::read_dir(folder()).into_iter().flatten().flatten()
        .filter_map(|item| serde_json::from_str(&std::fs::read_to_string(item.path()).ok()?).ok()).collect();
    all.sort_by(|a, b| b.id.cmp(&a.id));
    all
}

/// Вернуть всё, что можно, начиная с последнего
pub fn undo(id: &str, progress: Progress) -> Res<()> {
    let text = std::fs::read_to_string(file(id)?).map_err(|_| "Нет такого отчёта")?;
    let mut report: Report = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let mut any = false;
    for index in (0..report.steps.len()).rev() {
        let step = &report.steps[index];
        let Some(action) = step.undo.clone().filter(|_| step.ok && !step.undone) else { continue };
        progress(None, &format!("Возвращаю: {}", step.title));
        steps::undo(&action, progress)?;
        report.steps[index].undone = true;
        any = true;
        // Сразу: если следующий шаг не удастся, этот второй раз отменять не надо
        write(&report)?;
    }
    if any { Ok(()) } else { Err("Здесь нечего отменять".into()) }
}

pub fn clear() -> Res<()> {
    match std::fs::remove_dir_all(folder()) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()), _ => Ok(()) }
}

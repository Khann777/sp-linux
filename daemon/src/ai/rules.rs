//! Разрешения, которые человек дал заранее. Обычный файл ~/.config/sp-linux/ai.json,
//! его видно в разделе «Права», там же всё отзывается одной кнопкой.
use super::providers::Provider;
use super::{config_dir, save};
use crate::Res;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Rules {
    /// Виды действий, которые можно выполнять без вопроса: look, volume, folder:/home/…
    pub always: BTreeSet<String>,
    /// Показывать скачанные файлы Claude перед установкой
    pub check_downloads: bool,
    /// Что помощник читает без вопроса
    pub access: Access,
    /// Модель Claude. Пусто - решает Claude Code
    pub model: String,
    /// На какую сумму может поработать один агент, доллары
    pub budget: f64,
    /// Кто отвечает на просьбы. Первый - ведущий
    pub team: Vec<Provider>,
}
impl Default for Rules {
    fn default() -> Self { Self { always: BTreeSet::new(), access: Access::Home, check_downloads: true, model: String::new(), budget: 5.0, team: vec![] } }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    /// Только папки, которые открыл человек
    Folders,
    /// Личные файлы и систему, кроме паролей, ключей и данных программ
    Home,
    /// Всё, что может прочитать сам человек
    All,
}

/// Сколько можно разрешить наперёд
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Limit {
    /// Программы и файлы: вопрос каждый раз
    Once,
    Session,
    Always,
}

/// Что человек ответил на карточку
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Answer { No, Once, Session, Always }

pub fn read() -> Rules {
    let text = std::fs::read_to_string(config_dir().join("ai.json")).unwrap_or_default();
    let mut rules: Rules = serde_json::from_str(&text).unwrap_or_default();
    // Строку могли вписать руками или другой программой: опасное наперёд не разрешается никогда
    rules.always.retain(|kind| limit(kind) == Limit::Always);
    if !(rules.budget > 0.0 && rules.budget <= 1000.0) { rules.budget = Rules::default().budget; }
    if !MODELS.contains(&rules.model.as_str()) { rules.model.clear(); }
    rules
}
fn write(rules: &Rules) -> Res<()> {
    save(&config_dir().join("ai.json"), &(serde_json::to_string_pretty(rules).unwrap() + "\n"))
}

pub fn set_team(names: &str) -> Res<()> {
    let team = names.split(',').map(|id| Provider::of(id).ok_or_else(|| "Нет такого ИИ".to_string())).collect::<Res<Vec<_>>>()?;
    write(&Rules { team, ..read() })
}

pub const MODELS: &[&str] = &["", "opus", "sonnet", "haiku"];

pub fn limit(kind: &str) -> Limit {
    match kind {
        "look" | "volume" | "snapshot" | "upgrade" | "keyboard" => Limit::Always,
        _ if kind.starts_with("folder:/") => Limit::Always,
        // Автозапуск решает, что запустится без человека; перенос файлов трогает личное
        "autostart" | "files" | "restart" | "wireless" | "screen" => Limit::Session,
        _ => Limit::Once,
    }
}

pub fn allow(kind: &str) -> Res<()> {
    if limit(kind) != Limit::Always { return Err("Такое действие нельзя разрешить навсегда".into()); }
    let mut rules = read();
    rules.always.insert(kind.into());
    write(&rules)
}
pub fn revoke(kind: &str) -> Res<()> {
    let mut rules = read();
    if kind == "all" { rules.always.clear(); } else { rules.always.remove(kind); }
    write(&rules)
}
pub fn set_model(model: &str) -> Res<()> {
    if !MODELS.contains(&model) { return Err("Нет такой модели".into()); }
    write(&Rules { model: model.into(), ..read() })
}
pub fn set_check_downloads(value: &str) -> Res<()> {
    write(&Rules { check_downloads: value == "on", ..read() })
}
pub fn set_access(access: &str) -> Res<()> {
    let access: Access = serde_json::from_value(access.into()).map_err(|_| "Нет такого уровня доступа")?;
    write(&Rules { access, ..read() })
}
pub fn set_budget(text: &str) -> Res<()> {
    let budget: f64 = text.parse().map_err(|_| "Нужно число")?;
    if !(budget > 0.0 && budget <= 1000.0) { return Err("Нужна сумма от 0 до 1000".into()); }
    write(&Rules { budget, ..read() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dangerous_is_never_allowed_forever() {
        for kind in ["install", "remove", "flathub-install", "flathub-remove", "utility", "files", "autostart", "", "что-то новое"] {
            assert!(allow(kind).is_err(), "{kind}");
        }
    }
}

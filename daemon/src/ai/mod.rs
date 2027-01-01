//! ИИ в SP Linux. Думает программа выбранной компании (Claude Code, Codex или Gemini CLI), а решает человек:
//! - модель ничего не выполняет сама, она может только предложить действие из списка `steps::Step`;
//! - она всегда запущена в изоляции (`sandbox`) и не видит домашнюю папку;
//! - постоянно в памяти ничего не работает: помощник живёт, пока открыто его окно, агент - пока занят делом.
pub mod access;
pub mod agents;
pub mod assistant;
pub mod check;
pub mod inspect;
pub mod login;
pub mod providers;
pub mod reports;
pub mod rules;
pub mod sandbox;
pub mod space;
pub mod steps;
pub mod tools;
pub mod utility;
pub mod wayland;

use crate::Res;
use serde::Serialize;
use serde_json::Value;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub const CLAUDE: &str = "/usr/bin/claude";

fn base(variable: &str, place: &str) -> PathBuf {
    std::env::var_os(variable).filter(|value| !value.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(place))
}
pub fn home() -> PathBuf { std::env::var_os("HOME").unwrap_or_default().into() }
pub fn config_dir() -> PathBuf { base("XDG_CONFIG_HOME", ".config").join("sp-linux") }
pub fn state_dir() -> PathBuf { base("XDG_STATE_HOME", ".local/state").join("sp-linux/ai") }
/// Вход в учётную запись Claude. Отдельно от ~/.claude, где живут ваши собственные сеансы Claude Code
/// Здесь входы и записи разговоров ИИ
pub fn data_dir() -> PathBuf { base("XDG_DATA_HOME", ".local/share").join("sp-linux") }
pub fn claude_home() -> PathBuf { base("XDG_DATA_HOME", ".local/share").join("sp-linux/claude") }
pub fn runtime_dir() -> Res<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).ok_or_else(|| "Нет папки сеанса".to_string())
}

/// Папка, в которую может заглянуть только её владелец
pub fn private_dir(path: &Path) -> Res<()> {
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(path).map_err(|e| format!("Не удалось создать {}: {e}", path.display()))
}

/// Записать файл целиком: читающий увидит либо старое, либо новое
pub fn save(path: &Path, text: &str) -> Res<()> {
    let fail = |e: std::io::Error| format!("Не удалось сохранить {}: {e}", path.display());
    private_dir(path.parent().unwrap())?;
    let draft = path.with_extension(format!("new{}", std::process::id()));
    let _ = std::fs::remove_file(&draft);
    let mut file = std::fs::OpenOptions::new().create_new(true).write(true).mode(0o600).open(&draft).map_err(fail)?;
    file.write_all(text.as_bytes()).map_err(fail)?;
    std::fs::rename(&draft, path).map_err(fail)
}

pub fn now() -> i64 { chrono::Utc::now().timestamp() }

/// Номер записи: время, поэтому записи сами встают по порядку. В именах файлов ничего другого не бывает
pub fn new_id() -> String { chrono::Utc::now().timestamp_millis().to_string() }
pub fn check_id(id: &str) -> Res<()> {
    if id.len() == 13 && id.bytes().all(|b| b.is_ascii_digit()) { Ok(()) } else { Err("Нет такой записи".into()) }
}

/// Одна строка для человека из чужого текста: без переносов и управляющих знаков
pub fn one_line(text: &str, limit: usize) -> String {
    let line = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>();
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= limit { line } else { line.chars().take(limit).collect::<String>() + "…" }
}

#[derive(Serialize)]
pub struct Ai {
    pub id: &'static str,
    pub name: &'static str,
    pub company: &'static str,
    pub installed: bool,
    pub signed_in: bool,
    /// Платит подписка, а не каждый запрос
    pub subscription: bool,
    pub account: String,
}

#[derive(Serialize)]
pub struct Status {
    pub providers: Vec<Ai>,
    /// Кто работает, если человек не выбрал иначе. Первый - ведущий
    pub team: Vec<&'static str>,
    /// Что выбрали при установке системы: с него начинается настройка
    pub choice: String,
    pub rules: rules::Rules,
    pub space: Value,
    /// Идёт игра: ИИ молчит и не мешает
    pub game: bool,
    /// Расход с начала месяца, оценка Claude Code в долларах
    pub month: f64,
}

/// Кто работает: выбранные человеком, из них только готовые
pub fn team(chosen: &[providers::Provider], ready: &[providers::Provider]) -> Vec<providers::Provider> {
    let mut team: Vec<providers::Provider> = vec![];
    for one in chosen { if ready.contains(one) && !team.contains(one) { team.push(*one); } }
    if team.is_empty() { team.extend(ready.first()); }
    team
}

pub fn status() -> Status {
    let choice = std::fs::read_to_string("/etc/sp-linux/ai-choice").unwrap_or_default().trim().to_string();
    let providers: Vec<Ai> = providers::ALL.into_iter().map(|ai| {
        let login = if ai.installed() { login::state(ai) } else { Value::Null };
        Ai { id: ai.id(), name: ai.name(), company: ai.company(), installed: ai.installed(), signed_in: login["loggedIn"] == true,
            subscription: matches!(login["authMethod"].as_str(), Some("claude.ai" | "oauth_token" | "chatgpt")),
            account: login["email"].as_str().unwrap_or("").into() }
    }).collect();
    let ready: Vec<providers::Provider> = providers.iter().filter(|ai| ai.installed && ai.signed_in).filter_map(|ai| providers::Provider::of(ai.id)).collect();
    let rules = rules::read();
    let month = chrono::Local::now().format("%Y-%m").to_string();
    let this_month = |time: i64| chrono::DateTime::from_timestamp(time, 0).is_some_and(|t| t.with_timezone(&chrono::Local).format("%Y-%m").to_string() == month);
    Status {
        team: team(&rules.team, &ready).into_iter().map(providers::Provider::id).collect(),
        providers,
        choice,
        rules,
        space: space::usage(),
        game: !crate::games::playing().is_empty(),
        month: reports::all().iter().filter(|r| this_month(r.time)).map(|r| r.cost).sum::<f64>()
            + agents::spent(this_month) + 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_cannot_leave_folder() {
        assert!(check_id(&new_id()).is_ok());
        for bad in ["", "..", "../../../etc12", "12345", "123456789012a"] { assert!(check_id(bad).is_err(), "{bad}"); }
    }

    #[test]
    fn team_is_only_ready_ones() {
        use providers::{Chatgpt, Claude, Gemini};
        assert_eq!(team(&[Gemini, Claude, Gemini], &[Claude, Chatgpt, Gemini]), [Gemini, Claude]);
        assert_eq!(team(&[Gemini], &[Chatgpt]), [Chatgpt]);
        assert!(team(&[Claude], &[]).is_empty());
    }

    #[test]
    fn foreign_text_is_one_line() {
        assert_eq!(one_line("a\n\n b\u{1b}[31m\tc", 50), "a b [31m c");
        assert_eq!(one_line("абвгд", 3), "абв…");
    }
}

//! Установка Claude Code из подписанного источника Anthropic. Источник появляется только вместе
//! с программой, а правило рядом с ним не даёт ему заменить что-нибудь ещё в системе.
use crate::{Progress, Res, apt};
use std::fs;

const KEY: &str = "/usr/share/sp-linux/claude-code.asc";
const SOURCE: &str = "/etc/apt/sources.list.d/claude-code.sources";
const PIN: &str = "/etc/apt/preferences.d/claude-code.pref";
const PACKAGE: &str = "claude-code";

fn source() -> String {
    format!("Types: deb\nURIs: https://downloads.claude.ai/claude-code/apt/stable\nSuites: stable\nComponents: main\nArchitectures: amd64\nSigned-By: {KEY}\n")
}
const RULE: &str = "Explanation: Из источника Anthropic берём только Claude Code.
Package: *
Pin: origin downloads.claude.ai
Pin-Priority: -1

Package: claude-code
Pin: origin downloads.claude.ai
Pin-Priority: 500
";

fn forget() {
    for file in [SOURCE, PIN] { let _ = fs::remove_file(file); }
}

pub fn install(progress: Progress) -> Res<()> {
    let write = |file: &str, text: &str| fs::write(file, text).map_err(|e| format!("Не удалось подключить источник Anthropic: {e}"));
    let result = write(PIN, RULE).and_then(|()| write(SOURCE, &source())).and_then(|()| apt::refresh(progress)).and_then(|()| apt::install(PACKAGE, progress));
    // Без программы источник ни к чему: он мешал бы обычным обновлениям
    if result.is_err() && !apt::installed().contains_key(PACKAGE) { forget(); }
    result
}

pub fn remove(progress: Progress) -> Res<()> {
    apt::remove(PACKAGE, progress)?;
    forget();
    Ok(())
}

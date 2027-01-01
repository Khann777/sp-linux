//! Вход в Claude. Его проводит сам Claude Code: мы только открываем страницу, которую он просит,
//! и передаём ему код. Пароль и ключ через нас не проходят.
use super::{claude_home, private_dir, runtime_dir, sandbox, sandbox::Sandbox};
use crate::{Res, cmd};
use serde_json::{Value, json};
use std::io::{BufRead, Read, Write};
use std::process::Stdio;

fn talks() -> Res<std::path::PathBuf> { Ok(runtime_dir()?.join("sp-ai/login")) }

pub fn state() -> Value {
    let read = || -> Res<Value> {
        let out = Sandbox::claude(&talks()?)?.command(&claude_home(), &[super::CLAUDE, "auth", "status"]).stdin(Stdio::null()).stderr(Stdio::null()).output().map_err(sandbox::explain)?;
        serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
    };
    read().unwrap_or(Value::Null)
}

/// Адрес из вывода Claude Code. Открываем только страницы самого Anthropic
pub fn address(text: &str) -> Option<&str> {
    let url = text.split_whitespace().find(|part| part.starts_with("https://"))?;
    let host = url[8..].split(['/', '?', '#']).next()?;
    (["claude.ai", "claude.com", "anthropic.com"].iter().any(|site| host == *site || host.strip_suffix(site).is_some_and(|rest| rest.ends_with('.')))
        && url.chars().all(|c| c.is_ascii_graphic())).then_some(url)
}

/// console: платить за каждый запрос ключом Anthropic Console, а не подпиской
pub fn run(console: bool, say: &(dyn Fn(Value) + Sync)) -> Res<()> {
    private_dir(&claude_home())?;
    let mut sandbox = Sandbox::claude(&talks()?)?;
    // Браузер снаружи изоляции, поэтому страницу откроем мы
    sandbox.env("BROWSER", "/usr/bin/true");
    let line = [super::CLAUDE, "auth", "login", if console { "--console" } else { "--claudeai" }];
    let mut child = sandbox.command(&claude_home(), &line).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(sandbox::explain)?;
    let (mut input, mut output, mut errors) = (child.stdin.take().unwrap(), child.stdout.take().unwrap(), child.stderr.take().unwrap());
    std::thread::spawn(move || {
        // Код со страницы входа, если браузер не смог передать его сам
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if writeln!(input, "{}", line.trim()).is_err() { break; }
        }
        // Окно закрыли: вход больше не нужен
        let _ = input.flush();
        std::process::exit(1);
    });
    let problems = std::thread::spawn(move || { let mut text = String::new(); let _ = errors.read_to_string(&mut text); text });
    let (mut text, mut buffer, mut opened) = (String::new(), [0; 4096], false);
    while let Ok(size) = output.read(&mut buffer) {
        if size == 0 { break; }
        text.push_str(&String::from_utf8_lossy(&buffer[..size]));
        // Адрес целиком, только когда строка закончилась
        let Some(end) = text.rfind('\n') else { continue };
        if let Some(url) = address(&text[..end]).filter(|_| !opened) {
            opened = true;
            say(json!({ "url": url }));
            let _ = std::process::Command::new("xdg-open").arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let problems = problems.join().unwrap_or_default();
    if status.success() && state()["loggedIn"] == true { Ok(()) } else { Err(format!("Войти не удалось. {}", cmd::tail(&format!("{text}\n{problems}"), "claude"))) }
}

pub fn out() -> Res<()> {
    let done = Sandbox::claude(&talks()?)?.command(&claude_home(), &[super::CLAUDE, "auth", "logout"]).stdin(Stdio::null()).output().map_err(sandbox::explain)?;
    if done.status.success() { Ok(()) } else { Err("Не удалось выйти".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_anthropic_pages() {
        assert_eq!(address("visit:\nhttps://claude.ai/oauth/authorize?a=1\n"), Some("https://claude.ai/oauth/authorize?a=1"));
        assert!(address("https://platform.claude.com/x").is_some());
        for bad in ["https://evilclaude.ai/", "https://claude.ai.evil.com/", "http://claude.ai/", "https://x@evil.com/claude.ai", "file:///etc/passwd"] { assert!(address(bad).is_none(), "{bad}"); }
    }
}

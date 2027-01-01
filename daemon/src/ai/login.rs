//! Вход в ИИ. Его проводит сама программа компании: мы только открываем страницу, которую он просит,
//! и передаём ему код. Пароль и ключ через нас не проходят.
use super::providers::{Chatgpt, Claude, Gemini, Provider};
use super::{private_dir, runtime_dir, sandbox, save};
use crate::{Res, cmd};
use serde_json::{Value, json};
use std::io::{BufRead, Read, Write};
use std::process::Stdio;

fn talks() -> Res<std::path::PathBuf> { Ok(runtime_dir()?.join("sp-ai/login")) }

fn command(ai: Provider, words: &[&str]) -> Res<std::process::Command> {
    let mut line = ai.line();
    line.extend(words.iter().map(|w| w.to_string()));
    let line: Vec<&str> = line.iter().map(String::as_str).collect();
    let mut sandbox = ai.sandbox(&talks()?)?;
    // Браузер снаружи изоляции, поэтому страницу откроем мы
    sandbox.env("BROWSER", "/usr/bin/true");
    Ok(sandbox.command(&ai.home(), &line))
}

/// { loggedIn, authMethod, email }
pub fn state(ai: Provider) -> Value {
    let read = || -> Res<Value> {
        Ok(match ai {
            // Ключ лежит в своей папке, программу для этого запускать незачем
            Gemini => json!({ "loggedIn": ai.installed() && ai.home().join("key").exists(), "authMethod": "api_key" }),
            Chatgpt => {
                let out = command(ai, &["login", "status"])?.stdin(Stdio::null()).output().map_err(sandbox::explain)?;
                let text = String::from_utf8_lossy(&out.stderr).to_string() + &String::from_utf8_lossy(&out.stdout);
                json!({ "loggedIn": out.status.success(), "authMethod": if text.contains("ChatGPT") { "chatgpt" } else { "api_key" } })
            }
            Claude => {
                let out = command(ai, &["auth", "status"])?.stdin(Stdio::null()).stderr(Stdio::null()).output().map_err(sandbox::explain)?;
                serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?
            }
        })
    };
    read().unwrap_or(Value::Null)
}

/// Кто из ИИ установлен и вошёл
pub fn ready() -> Vec<Provider> {
    super::providers::ALL.into_iter().filter(|ai| ai.installed() && state(*ai)["loggedIn"] == true).collect()
}

/// Адрес из вывода программы ИИ. Открываем только страницы самих компаний
pub fn address(text: &str) -> Option<&str> {
    let url = text.split_whitespace().find(|part| part.starts_with("https://"))?;
    let host = url[8..].split(['/', '?', '#']).next()?;
    (["claude.ai", "claude.com", "anthropic.com", "openai.com", "chatgpt.com"].iter().any(|site| host == *site || host.strip_suffix(site).is_some_and(|rest| rest.ends_with('.')))
        && url.chars().all(|c| c.is_ascii_graphic())).then_some(url)
}

/// Ключ API из стандартного ввода. Он остаётся в папке этого ИИ, читать её может только владелец
fn save_key(ai: Provider) -> Res<()> {
    let mut key = String::new();
    std::io::stdin().lock().read_line(&mut key).map_err(|e| e.to_string())?;
    let key = key.trim();
    if key.len() < 10 || !key.chars().all(|c| c.is_ascii_graphic()) { return Err("Это не похоже на ключ API".into()); }
    private_dir(&ai.home())?;
    if ai == Gemini { return save(&ai.home().join("key"), key); }
    let mut child = command(ai, &["login", "--with-api-key"])?.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(sandbox::explain)?;
    child.stdin.take().unwrap().write_all(key.as_bytes()).map_err(|e| e.to_string())?;
    if child.wait().map_err(|e| e.to_string())?.success() { Ok(()) } else { Err("Ключ не принят".into()) }
}

/// paid: платить за каждый запрос, а не подпиской. Для Claude это вход в Console, для ChatGPT и Gemini - ключ API
pub fn run(ai: Provider, paid: bool, say: &(dyn Fn(Value) + Sync)) -> Res<()> {
    private_dir(&ai.home())?;
    if ai == Gemini || (ai == Chatgpt && paid) { return save_key(ai); }
    let words: &[&str] = match ai { Claude => &["auth", "login", if paid { "--console" } else { "--claudeai" }], _ => &["login"] };
    let mut child = command(ai, words)?.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(sandbox::explain)?;
    let (mut input, output, errors) = (child.stdin.take().unwrap(), child.stdout.take().unwrap(), child.stderr.take().unwrap());
    std::thread::spawn(move || {
        // Код со страницы входа, если браузер не смог передать его сам
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if writeln!(input, "{}", line.trim()).is_err() { break; }
        }
        // Окно закрыли: вход больше не нужен
        let _ = input.flush();
        std::process::exit(1);
    });
    // Claude пишет адрес в обычный вывод, Codex - в вывод ошибок: читаем оба
    let opened = std::sync::atomic::AtomicBool::new(false);
    let watch = |mut from: Box<dyn Read + Send>| {
        let (mut text, mut buffer) = (String::new(), [0; 4096]);
        while let Ok(size) = from.read(&mut buffer) {
            if size == 0 { break; }
            text.push_str(&String::from_utf8_lossy(&buffer[..size]));
            // Адрес целиком, только когда строка закончилась
            let Some(end) = text.rfind('\n') else { continue };
            if let Some(url) = address(&text[..end]) {
                if !opened.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    say(json!({ "url": url }));
                    let _ = std::process::Command::new("xdg-open").arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
                }
            }
        }
        text
    };
    let text = std::thread::scope(|scope| {
        let problems = scope.spawn(|| watch(Box::new(errors)));
        watch(Box::new(output)) + "\n" + &problems.join().unwrap_or_default()
    });
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() && state(ai)["loggedIn"] == true { Ok(()) } else { Err(format!("Войти не удалось. {}", cmd::tail(&text, ai.name()))) }
}

pub fn out(ai: Provider) -> Res<()> {
    if ai == Gemini { return std::fs::remove_file(ai.home().join("key")).map_err(|e| e.to_string()); }
    let words: &[&str] = if ai == Claude { &["auth", "logout"] } else { &["logout"] };
    let done = command(ai, words)?.stdin(Stdio::null()).output().map_err(sandbox::explain)?;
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

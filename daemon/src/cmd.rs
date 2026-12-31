//! Запуск программ.
use crate::Res;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn command(args: &[&str]) -> Command {
    let mut command = Command::new(args[0]);
    // Ответы программ разбираем сами, поэтому язык всегда один
    command.args(&args[1..]).env("LC_ALL", "C.UTF-8").stdin(Stdio::null());
    command
}

fn missing(name: &str, error: std::io::Error) -> String {
    format!("Не запустилась программа {name}: {error}")
}

/// Выполнить и вернуть вывод. Ошибка содержит последние строки, которые написала программа.
pub fn run(args: &[&str]) -> Res<String> {
    let output = command(args).output().map_err(|e| missing(args[0], e))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    Err(tail(&text, args[0]))
}

/// То же, но текст подаётся программе на вход. Так передаются пароли: в списке процессов их не видно.
pub fn run_with_input(args: &[&str], input: &str) -> Res<()> {
    let mut child = command(args)
        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped())
        .spawn().map_err(|e| missing(args[0], e))?;
    child.stdin.take().unwrap().write_all(input.as_bytes()).map_err(|e| e.to_string())?;
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if output.status.success() { Ok(()) } else { Err(tail(&String::from_utf8_lossy(&output.stderr), args[0])) }
}

/// Выполнить и получать вывод построчно, пока программа работает.
pub fn run_lines(args: &[&str], envs: &[(&str, &str)], mut line: impl FnMut(&str)) -> Res<()> {
    let mut child = command(args).envs(envs.iter().copied())
        .stdout(Stdio::piped()).spawn().map_err(|e| missing(args[0], e))?;
    for text in BufReader::new(child.stdout.take().unwrap()).lines() {
        line(&text.map_err(|e| e.to_string())?);
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err(format!("Программа {} завершилась с ошибкой", args[0])) }
}

/// Последние содержательные строки: в них причина ошибки.
pub fn tail(text: &str, fallback: &str) -> String {
    let lines: Vec<_> = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let errors: Vec<_> = lines.iter().copied().filter(|line| line.starts_with("E:")).collect();
    let chosen = if errors.is_empty() { &lines[lines.len().saturating_sub(3)..] } else { &errors[..] };
    if chosen.is_empty() { format!("Программа {fallback} завершилась с ошибкой") } else { chosen.join("\n") }
}

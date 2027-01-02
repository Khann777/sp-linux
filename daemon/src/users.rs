//! Пользователи и раскладка клавиатуры.
use crate::{Res, cmd};

/// Те же группы, что даёт установщик
const GROUPS: &str = "users,audio,video,plugdev,netdev";

pub fn check_password(password: &str) -> Res<()> {
    if password.is_empty() || password.chars().any(char::is_control) {
        return Err("Пароль не может быть пустым".into());
    }
    Ok(())
}

pub fn check_new(login: &str, name: &str, password: &str) -> Res<()> {
    let good = login.len() <= 32
        && login.starts_with(|c: char| c.is_ascii_lowercase())
        && login.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_".contains(c));
    if !good {
        return Err("Логин: латинские строчные буквы, цифры, дефис. Начинается с буквы".into());
    }
    if passwd().iter().any(|user| user.0 == login) {
        return Err(format!("Имя {login} уже занято"));
    }
    if name.chars().any(|c| c.is_control() || ":,=".contains(c)) {
        return Err("В имени нельзя использовать знаки : , =".into());
    }
    check_password(password)
}

fn passwd() -> Vec<(String, u32)> {
    let text = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    text.lines().filter_map(|line| {
        let mut parts = line.split(':');
        Some((parts.next()?.to_string(), parts.nth(1)?.parse().ok()?))
    }).collect()
}

pub fn name_of(id: u32) -> Option<String> {
    passwd().into_iter().find(|user| user.1 == id).map(|user| user.0)
}

/// Только обычные пользователи: root и служебные записи менять нельзя.
pub fn check_exists(login: &str) -> Res<()> {
    let known = passwd().iter().any(|(name, id)| name == login && (1000..60000).contains(id));
    if known { Ok(()) } else { Err(format!("Нет пользователя {login}")) }
}

pub fn add(login: &str, name: &str, password: &str, admin: bool) -> Res<()> {
    cmd::run(&["useradd", "--create-home", "--shell", "/bin/bash", "--comment", name, "--groups", GROUPS, login])?;
    let result = set_password(login, password).and_then(|()| if admin { set_admin(login, true) } else { Ok(()) });
    if result.is_err() {
        let _ = cmd::run(&["userdel", "--remove", login]);
    }
    result
}

pub fn remove(login: &str, files: bool) -> Res<()> {
    let mut args = vec!["userdel"];
    if files { args.push("--remove"); }
    args.push(login);
    cmd::run(&args).map(drop)
}

pub fn set_password(login: &str, password: &str) -> Res<()> {
    cmd::run_with_input(&["chpasswd"], &format!("{login}:{password}\n"))
}

pub fn set_admin(login: &str, admin: bool) -> Res<()> {
    cmd::run(&["gpasswd", if admin { "--add" } else { "--delete" }, login, "sudo"]).map(drop)
}

pub fn check_keyboard(layouts: &str, options: &str) -> Res<()> {
    let plain = |text: &str, extra: &str| text.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c));
    if layouts.is_empty() || !plain(layouts, ",_") || !plain(options, ",_:") {
        return Err("Неизвестная раскладка".into());
    }
    Ok(())
}

pub fn set_keyboard(layouts: &str, options: &str) -> Res<()> {
    const FILE: &str = "/etc/default/keyboard";
    let old = std::fs::read_to_string(FILE).unwrap_or_default();
    let mut lines: Vec<String> = old.lines()
        .filter(|line| !["XKBLAYOUT", "XKBVARIANT", "XKBOPTIONS"].iter().any(|key| line.trim_start().starts_with(key)))
        .map(String::from).collect();
    lines.extend([format!("XKBLAYOUT=\"{layouts}\""), "XKBVARIANT=\"\"".into(), format!("XKBOPTIONS=\"{options}\"")]);
    std::fs::write(FILE, lines.join("\n") + "\n").map_err(|e| format!("Не удалось сохранить раскладку: {e}"))
}

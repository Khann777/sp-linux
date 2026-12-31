//! Пакеты Debian и SP Linux. Работу делает обычный apt-get, здесь только вызов и разбор вывода.
use crate::{CACHE_DIR, Progress, Res, cmd};
use serde::Serialize;
use std::collections::HashMap;

const LOG: &str = "/var/log/sp-linux/apt.log";
/// Без них не будет рабочего стола или загрузки
const NEEDED: &[&str] = &["sp-base", "sp-shell", "sp-daemon", "sp-desktop", "systemd", "apt", "network-manager", "grub-efi-amd64", "sudo", "init"];
/// После обновления этих пакетов новое заработает только с перезагрузкой
const REBOOT: &[&str] = &["linux-image", "systemd", "libc6", "dbus", "hyprland", "quickshell", "sp-shell", "sp-base", "libgl1-mesa-dri", "mesa-", "firmware-", "amd64-microcode"];

pub fn check_name(name: &str) -> Res<()> {
    let good = name.len() > 1 && name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-.".contains(c))
        // apt понимает «имя-» как «удалить», а «имя+» как «поставить»
        && !name.ends_with('-') && (!name.ends_with('+') || name.ends_with("++"));
    if good { Ok(()) } else { Err(format!("Неверное имя пакета: {name}")) }
}

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Change {
    pub name: String,
    pub old: String,
    pub new: String,
    /// Исправление безопасности
    pub security: bool,
}

/// Что изменится: apt считает это сам, ничего не меняя.
#[derive(Debug, Default, Serialize)]
pub struct Plan {
    pub install: Vec<Change>,
    pub upgrade: Vec<Change>,
    pub remove: Vec<String>,
    pub download: String,
    pub reboot: bool,
}

pub fn plan(args: &[&str]) -> Res<Plan> {
    let base = ["apt-get", "-o", "Debug::NoLocking=1"];
    let text = cmd::run(&[&base[..], &["--simulate"], args].concat())?;
    let mut plan = parse(&text);
    // Размер скачивания в режиме --simulate не показывается
    plan.download = match cmd::run(&[&base[..], &["--assume-no"], args].concat()) {
        Ok(text) | Err(text) => text.lines().find_map(|line| line.strip_prefix("Need to get "))
            .and_then(|line| line.split(" of archives").next()).unwrap_or("").rsplit('/').next().unwrap_or("").into(),
    };
    Ok(plan)
}

fn parse(text: &str) -> Plan {
    let mut plan = Plan::default();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("Remv ") {
            plan.remove.push(rest.split(' ').next().unwrap_or("").into());
        } else if let Some(rest) = line.strip_prefix("Inst ") {
            // Inst имя [старая] (новая источник [amd64])
            let name = rest.split(' ').next().unwrap_or("").to_string();
            let details = rest.split_once('(').map_or("", |(_, right)| right);
            let old = rest.split_once('(').and_then(|(left, _)| left.split_once('[')).map_or("", |(_, right)| right.split(']').next().unwrap_or(""));
            let change = Change { old: old.into(), new: details.split(' ').next().unwrap_or("").into(), security: details.contains("Debian-Security"), name };
            plan.reboot |= !old.is_empty() && REBOOT.iter().any(|start| change.name.starts_with(start)) || change.name.starts_with("linux-image");
            if old.is_empty() { plan.install.push(change) } else { plan.upgrade.push(change) }
        }
    }
    plan
}

const UPGRADE: &[&str] = &["--autoremove", "full-upgrade"];

pub fn updates() -> Res<Plan> {
    plan(UPGRADE)
}

fn refuse_dangerous(plan: &Plan) -> Res<()> {
    match plan.remove.iter().find(|name| NEEDED.contains(&name.as_str())) {
        Some(name) => Err(format!("Вместе с этим пришлось бы удалить {name}, без него система не работает. Ничего не изменено")),
        None => Ok(()),
    }
}

/// Настоящий запуск. Ход работы apt пишет в отдельный поток, остальной вывод в журнал.
fn apt(args: &[&str], progress: Progress) -> Res<()> {
    let script = format!("exec 3>&1 >{LOG} 2>&1; exec \"$@\"");
    let mut full = vec!["sh", "-c", &script, "sh", "apt-get", "--yes",
        "-o", "APT::Status-Fd=3", "-o", "DPkg::Lock::Timeout=60", "-o", "Dpkg::Use-Pty=0",
        // Файл настроек, который человек менял сам, оставляем как есть
        "-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold"];
    full.extend(args);
    let mut last = (255, String::new());
    cmd::run_lines(&full, &[("DEBIAN_FRONTEND", "noninteractive")], |line| {
        let mut parts = line.splitn(4, ':');
        let (Some(kind), Some(name), Some(percent)) = (parts.next(), parts.next(), parts.next()) else { return };
        let percent = percent.parse::<f32>().unwrap_or(0.0) as u8;
        // Скачивание и установка: две половины одной полосы
        let now = match kind {
            "dlstatus" => (percent / 2, "Скачиваю".to_string()),
            "pmstatus" => (50 + percent / 2, if name.starts_with("dpkg") { "Завершаю".into() } else { format!("Настраиваю {name}") }),
            _ => return,
        };
        if now != last {
            progress(Some(now.0), &now.1);
            last = now;
        }
    }).map_err(|error| cmd::tail(&std::fs::read_to_string(LOG).unwrap_or(error), "apt-get"))
}

pub fn refresh(progress: Progress) -> Res<()> {
    progress(None, "Узнаю о новых версиях");
    apt(&["-o", "APT::Update::Error-Mode=any", "update"], &|_, _| ())
        .map_err(|error| format!("Не удалось обновить список программ. Проверьте интернет.\n{error}"))
}

pub fn upgrade(progress: Progress) -> Res<()> {
    let plan = updates()?;
    refuse_dangerous(&plan)?;
    progress(Some(0), "Скачиваю");
    apt(UPGRADE, progress)?;
    if plan.reboot { need_reboot(); }
    Ok(())
}

/// Пакет по имени или путь к файлу .deb
pub fn install(what: &str, progress: Progress) -> Res<()> {
    let args = ["install", what];
    refuse_dangerous(&plan(&args)?)?;
    progress(Some(0), "Скачиваю");
    apt(&args, progress)
}

pub fn remove(package: &str, progress: Progress) -> Res<()> {
    let args = ["--autoremove", "remove", package];
    refuse_dangerous(&plan(&args)?)?;
    apt(&args, progress)
}

const REBOOT_MARK: &str = "/run/sp-daemon/reboot";
pub fn need_reboot() {
    let _ = std::fs::write(REBOOT_MARK, "");
}
pub fn reboot_needed() -> bool {
    std::path::Path::new(REBOOT_MARK).exists()
}

/// Когда последний раз проверяли обновления, секунды. 0 - ещё ни разу.
pub fn refreshed() -> u64 {
    std::fs::metadata(format!("{CACHE_DIR}/debian.json")).and_then(|m| m.modified()).ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

/// Установленные пакеты и их версии
pub fn installed() -> HashMap<String, String> {
    cmd::run(&["dpkg-query", "--show", "--showformat", "${db:Status-Status} ${Package} ${Version}\n"]).unwrap_or_default().lines()
        .filter_map(|line| line.strip_prefix("installed ")?.split_once(' '))
        .map(|(name, version)| (name.into(), version.into())).collect()
}

/// Из какого источника можно обновить пакет: Debian (true) или чужой (false).
/// Пакета нет в ответе - его ставили из файла, обновлений не будет.
pub fn origins(packages: &[&str]) -> HashMap<String, bool> {
    if packages.is_empty() { return HashMap::new(); }
    read_origins(&cmd::run(&[&["apt-cache", "madison"], packages].concat()).unwrap_or_default())
}
fn read_origins(text: &str) -> HashMap<String, bool> {
    let mut found = HashMap::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split(" | ").map(str::trim).collect();
        let [name, _version, source] = parts[..] else { continue };
        let host = source.split("://").nth(1).and_then(|rest| rest.split(['/', ' ', ':']).next()).unwrap_or("");
        *found.entry(name.to_string()).or_insert(false) |= host == "debian.org" || host.ends_with(".debian.org");
    }
    found
}

/// Поле из описания пакета
pub fn field(text: &str, name: &str) -> String {
    text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(": ")).unwrap_or("").trim().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_is_parsed() {
        let plan = parse("NOTE: x\nRemv libold [1.0]\n\
            Inst libc6 [2.41-1] (2.41-2 Debian-Security:13/stable-security [amd64])\n\
            Inst gimp (3.0.4-3 Debian:13.8/stable [amd64])\nConf gimp (3.0.4-3 Debian:13.8/stable [amd64])\n");
        assert_eq!(plan.remove, ["libold"]);
        assert_eq!(plan.upgrade, [Change { name: "libc6".into(), old: "2.41-1".into(), new: "2.41-2".into(), security: true }]);
        assert_eq!(plan.install, [Change { name: "gimp".into(), new: "3.0.4-3".into(), ..Default::default() }]);
        assert!(plan.reboot);
        assert!(refuse_dangerous(&plan).is_ok());
        assert!(refuse_dangerous(&parse("Remv sp-shell [0.3]")).is_err());
    }

    #[test]
    fn origin_of_package() {
        let found = read_origins("firefox-esr | 153.9 | http://security.debian.org trixie-security/main amd64 Packages\n\
            chrome |  1.0 | https://dl.example.com/linux stable/main amd64 Packages\n\
            fake | 1 | http://debian.org.example.com/x stable/main amd64 Packages\n");
        assert_eq!((found["firefox-esr"], found["chrome"], found["fake"]), (true, false, false));
        assert!(!found.contains_key("evil"));
    }

    #[test]
    fn names() {
        for good in ["gimp", "g++", "libstdc++6", "0ad", "python3.13"] { assert!(check_name(good).is_ok(), "{good}"); }
        for bad in ["", "gimp-", "sudo+", "a/b", "-y", "Gimp", "a=1"] { assert!(check_name(bad).is_err(), "{bad}"); }
    }
}

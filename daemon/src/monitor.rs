//! Монитор: что сейчас грузит компьютер, зачем это нужно и что запускается само.
//! Всё читается из /proc и /sys, только пока открыто окно. Отдельной службы нет.
use crate::{Res, cmd, games, known};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Один процесс, как его показывает ядро
#[derive(Debug, Clone, Default)]
struct Process {
    pid: i32,
    parent: i32,
    /// Отличает процесс от другого, которому позже достался тот же номер
    started: u64,
    ticks: u64,
    name: String,
    args: Vec<String>,
    cgroup: String,
    own: bool,
    /// Своя память и то, что вытеснено на диск
    memory: u64,
    /// Общая с другими процессами: у одной программы считается один раз
    shared: u64,
    game: String,
}

fn text(path: impl AsRef<Path>) -> String { fs::read_to_string(path).unwrap_or_default() }
fn number(path: impl AsRef<Path>) -> Option<u64> { fs::read_to_string(path).ok()?.trim().parse().ok() }

/// Имя процесса стоит в скобках и само может содержать скобки и пробелы
fn parse_stat(text: &str) -> Option<(String, i32, u64, u64)> {
    let (open, close) = (text.find('(')?, text.rfind(')')?);
    let rest: Vec<&str> = text.get(close + 2..)?.split(' ').collect();
    let at = |index: usize| rest.get(index)?.parse::<u64>().ok();
    Some((text[open + 1..close].into(), rest.get(1)?.parse().ok()?, at(11)? + at(12)?, at(19)?))
}

/// Значение вида «RssAnon:   1234 kB» в байтах
fn kilobytes(text: &str, key: &str) -> u64 {
    text.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix(':')?.trim().split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) * 1024
}

fn processes(root: &Path, games: &mut HashMap<(i32, u64), String>) -> Vec<Process> {
    let me = rustix::process::getuid().as_raw();
    let all: Vec<Process> = fs::read_dir(root).into_iter().flatten().flatten().filter_map(|item| {
        let pid: i32 = item.file_name().to_str()?.parse().ok()?;
        let folder = item.path();
        let (name, parent, ticks, started) = parse_stat(&text(folder.join("stat")))?;
        let status = text(folder.join("status"));
        let own = status.lines().find_map(|line| line.strip_prefix("Uid:")).and_then(|line| line.split_whitespace().next()?.parse().ok()) == Some(me);
        let cgroup = text(folder.join("cgroup")).lines().find_map(|line| line.strip_prefix("0::")).unwrap_or("").trim_end_matches(" (deleted)").to_string();
        // Игры запускает Steam, и для системы они его часть. Отличаем их по номеру, который Steam передаёт игре
        let game = if !own || !cgroup.ends_with(".scope") { String::new() } else {
            games.entry((pid, started)).or_insert_with(|| game_number(&fs::read(folder.join("environ")).unwrap_or_default())).clone()
        };
        let args = String::from_utf8_lossy(&fs::read(folder.join("cmdline")).unwrap_or_default()).split('\0').filter(|arg| !arg.is_empty()).map(String::from).collect();
        Some(Process {
            pid, parent, started, ticks, name, own, cgroup, game, args,
            memory: kilobytes(&status, "RssAnon") + kilobytes(&status, "VmSwap"), shared: kilobytes(&status, "RssShmem"),
        })
    }).collect();
    games.retain(|key, _| all.iter().any(|process| (process.pid, process.started) == *key));
    all
}

fn game_number(environ: &[u8]) -> String {
    environ.split(|byte| *byte == 0).find_map(|line| line.strip_prefix(b"SteamAppId="))
        .and_then(|id| std::str::from_utf8(id).ok()).filter(|id| !["", "0", "769"].contains(id)).unwrap_or("").into()
}

/// systemd заменяет особые знаки в именах: «-» внутри имени записан как \x2d
fn unescape(name: &str) -> String {
    let mut out = vec![];
    let mut rest = name.as_bytes();
    while let Some((first, tail)) = rest.split_first() {
        let code = rest.strip_prefix(b"\\x").and_then(|hex| hex.get(..2)).and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());
        match code { Some(byte) => { out.push(byte); rest = &rest[4..]; } None => { out.push(*first); rest = tail; } }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Чей это процесс: (вид, имя). По имени программы окно находит её ярлык
fn owner(cgroup: &str, leader: &Process) -> (&'static str, String) {
    let Some(unit) = cgroup.rsplit('/').find(|part| part.ends_with(".service") || part.ends_with(".scope")) else {
        return if leader.pid == 2 || leader.parent == 2 { ("kernel", "kernel".into()) } else { ("service", "systemd".into()) };
    };
    let (name, scope) = match unit.strip_suffix(".scope") { Some(name) => (name, true), None => (unit.trim_end_matches(".service"), false) };
    if name == "init" || name.starts_with("user@") || name.starts_with("user-runtime-dir@") { return ("service", "systemd".into()); }
    if name.starts_with("session-") { return ("desktop", "session".into()); }
    // Автозапуск: app-имя@autostart.service, Flathub: app-flatpak-имя-123.scope
    if let Some(rest) = name.strip_prefix("app-") {
        if let Some(id) = rest.strip_suffix("@autostart") { return ("program", unescape(id)); }
        if let Some(id) = rest.strip_prefix("flatpak-").and_then(|rest| rest.rsplit_once('-')) { return ("program", unescape(id.0)); }
    }
    if !scope {
        // Из «systemd-fsck@sda1» нужно только имя службы
        let base = unescape(name.split('@').next().unwrap_or(name));
        return (if known::desktop(&base) { "desktop" } else { "service" }, base);
    }
    ("program", program(leader))
}

/// Имя программы по команде, которой её запустили
fn program(process: &Process) -> String {
    let base = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    let first = process.args.first().map(|arg| arg.split(' ').next().unwrap_or(arg)).unwrap_or(&process.name);
    for arg in &process.args {
        if let Some(name) = arg.strip_prefix("/usr/share/sp-shell/").and_then(|file| file.strip_suffix(".qml")) { return format!("sp-{name}"); }
        // Программы из AppImage и архивов лежат каждая в своей папке
        if let Some((_, rest)) = arg.split_once("/.local/share/sp-apps/") { return format!("sp-app-{}", rest.split('/').next().unwrap_or(rest)); }
    }
    let name = base(first);
    // Сценарий: важна не программа, которая его читает, а он сам
    if ["python3", "python", "bash", "sh", "perl", "node", "env"].contains(&name.as_str()) {
        if let Some(script) = process.args.iter().skip(1).find(|arg| !arg.starts_with('-')) { return base(script); }
    }
    name.trim_start_matches('-').into()
}

#[derive(Serialize, Debug, Default, Clone)]
pub struct Part { pid: i32, name: String, cpu: f64, memory: u64 }

#[derive(Serialize, Debug, Default, Clone)]
pub struct Group {
    pub key: String,
    /// program, game, agent, desktop, service или kernel
    pub kind: &'static str,
    pub title: String,
    pub about: String,
    /// Имя ярлыка: по нему окно находит значок и название
    pub entry: String,
    /// Доля всего процессора, в процентах
    pub cpu: f64,
    pub memory: u64,
    pub count: usize,
    /// Можно ли закрыть из монитора
    pub stop: bool,
    pub parts: Vec<Part>,
    #[serde(skip)]
    pids: Vec<i32>,
}

/// Собрать процессы в понятные человеку строки
fn group(all: &[Process], cpu: &HashMap<i32, f64>, game_name: impl Fn(&str) -> Option<String>) -> Vec<Group> {
    let mut leaders: HashMap<&str, &Process> = HashMap::new();
    for process in all {
        let first = leaders.entry(&process.cgroup).or_insert(process);
        if (process.started, process.pid) < (first.started, first.pid) { *first = process; }
    }
    let mut groups: HashMap<String, (Group, u64)> = HashMap::new();
    for process in all {
        let (mut kind, mut name) = if process.cgroup.is_empty() || process.cgroup == "/" { owner("", process) } else { owner(&process.cgroup, leaders[process.cgroup.as_str()]) };
        if !process.game.is_empty() { (kind, name) = ("game", process.game.clone()); }
        if name.starts_with("sp-agent-") { kind = "agent"; }
        let key = format!("{kind}:{name}");
        let (group, shared) = groups.entry(key.clone()).or_insert_with(|| {
            let (title, about) = known::explain(&name).unwrap_or_default();
            let title = if kind == "game" { game_name(&name).unwrap_or_else(|| "Игра из Steam".into()) } else if title.is_empty() { name.clone() } else { title.into() };
            (Group { key, kind, title, about: about.into(), entry: if kind == "program" { name } else { String::new() }, stop: ["program", "game"].contains(&kind), ..Default::default() }, 0)
        });
        let load = cpu.get(&process.pid).copied().unwrap_or(0.0);
        group.cpu += load;
        group.memory += process.memory;
        *shared = (*shared).max(process.shared);
        group.count += 1;
        group.stop &= process.own;
        group.pids.push(process.pid);
        group.parts.push(Part { pid: process.pid, name: if process.args.is_empty() { process.name.clone() } else { program(process) }, cpu: load, memory: process.memory + process.shared });
    }
    let mut groups: Vec<Group> = groups.into_values().map(|(mut group, shared)| {
        group.memory += shared;
        group.parts.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.memory.cmp(&a.memory)).then(a.pid.cmp(&b.pid)));
        group.parts.truncate(8);
        group
    }).collect();
    groups.sort_by(|a, b| a.key.cmp(&b.key));
    groups
}

/// Счётчики, из которых скорость получается как разница двух замеров
#[derive(Default, Clone)]
struct Counters { total: u64, idle: u64, received: u64, sent: u64, read: u64, written: u64 }

fn counters(root: &Path) -> Counters {
    let stat = text(root.join("stat"));
    let cpu: Vec<u64> = stat.lines().next().unwrap_or("").split_whitespace().skip(1).take(8).filter_map(|n| n.parse().ok()).collect();
    let mut now = Counters { total: cpu.iter().sum(), idle: cpu.get(3).unwrap_or(&0) + cpu.get(4).unwrap_or(&0), ..Default::default() };
    for line in text(root.join("net/dev")).lines().skip(2) {
        let Some((name, rest)) = line.split_once(':') else { continue };
        // Только настоящие сетевые карты: мосты и туннели посчитали бы то же самое второй раз
        if !Path::new("/sys/class/net").join(name.trim()).join("device").exists() { continue; }
        let values: Vec<u64> = rest.split_whitespace().filter_map(|n| n.parse().ok()).collect();
        now.received += values.first().unwrap_or(&0);
        now.sent += values.get(8).unwrap_or(&0);
    }
    for line in text(root.join("diskstats")).lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let Some(name) = fields.get(2) else { continue };
        // Целые диски, не их разделы
        if !Path::new("/sys/block").join(name).join("device").exists() { continue; }
        let sectors = |index: usize| fields.get(index).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) * 512;
        now.read += sectors(5);
        now.written += sectors(9);
    }
    now
}

fn list(folder: &str) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|item| item.path()).collect();
    all.sort();
    all
}

/// Температура процессора: у AMD датчик k10temp, у Intel coretemp
fn temperature(chips: &[&str]) -> Option<u64> {
    list("/sys/class/hwmon").iter().find(|chip| chips.contains(&text(chip.join("name")).trim()))
        .and_then(|chip| number(chip.join("temp1_input"))).map(|value| value / 1000)
}

fn graphics() -> Value {
    for card in list("/sys/class/drm") {
        let device = card.join("device");
        let Some(load) = number(device.join("gpu_busy_percent")) else { continue };
        return json!({ "load": load, "used": number(device.join("mem_info_vram_used")), "total": number(device.join("mem_info_vram_total")), "temperature": temperature(&["amdgpu"]) });
    }
    Value::Null
}

/// Место на дисках. Части одного диска Btrfs показываем один раз
fn disks() -> Value {
    let table = cmd::run(&["df", "--block-size=1", "--output=source,target,size,used", "-x", "tmpfs", "-x", "devtmpfs", "-x", "efivarfs", "-x", "overlay", "-x", "squashfs"]).unwrap_or_default();
    json!(parse_disks(&table).into_iter().map(|(target, size, used)| json!({ "place": target, "total": size, "used": used })).collect::<Vec<_>>())
}

fn parse_disks(table: &str) -> Vec<(String, u64, u64)> {
    let mut seen = vec![];
    table.lines().skip(1).filter_map(|line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [source, .., size, used] = fields[..] else { return None };
        let target = fields[1..fields.len() - 2].join(" ");
        if target.starts_with("/boot") || seen.contains(&source.to_string()) { return None; }
        seen.push(source.into());
        Some((target, size.parse().ok()?, used.parse().ok()?))
    }).collect()
}

/// Замеры по очереди. Первый даёт только память: для нагрузки нужны два
pub struct Sampler { root: PathBuf, games: HashMap<(i32, u64), String>, names: HashMap<String, Option<String>>, ticks: HashMap<(i32, u64), u64>, before: Counters, at: Instant }

impl Sampler {
    pub fn new() -> Self { Self { root: "/proc".into(), games: HashMap::new(), names: HashMap::new(), ticks: HashMap::new(), before: Counters::default(), at: Instant::now() } }

    pub fn groups(&mut self) -> (Vec<Group>, Value) {
        let (all, now) = (processes(&self.root, &mut self.games), counters(&self.root));
        let first = self.before.total == 0;
        let total = now.total.saturating_sub(self.before.total).max(1) as f64;
        let share = |ticks: u64| if first { 0.0 } else { (ticks as f64 / total * 1000.0).round() / 10.0 };
        let cpu = all.iter().map(|process| {
            // Процесс появился между замерами: всё, что он потратил, потрачено сейчас
            let before = self.ticks.get(&(process.pid, process.started)).copied().unwrap_or(0);
            (process.pid, share(process.ticks.saturating_sub(before)))
        }).collect();
        for process in all.iter().filter(|process| !process.game.is_empty()) {
            self.names.entry(process.game.clone()).or_insert_with(|| games::name(&process.game));
        }
        let groups = group(&all, &cpu, |id| self.names.get(id).cloned().flatten());
        let seconds = self.at.elapsed().as_secs_f64().max(0.1);
        let speed = |new: u64, old: u64| if first { 0 } else { (new.saturating_sub(old) as f64 / seconds) as u64 };
        let memory = text(self.root.join("meminfo"));
        let size = |key: &str| kilobytes(&memory, key);
        let sums = json!({
            "cpu": if first { 0.0 } else { (100.0 - share(now.idle.saturating_sub(self.before.idle))).clamp(0.0, 100.0) },
            "temperature": temperature(&["k10temp", "coretemp"]),
            "memory": { "total": size("MemTotal"), "used": size("MemTotal").saturating_sub(size("MemAvailable")), "swap": size("SwapTotal").saturating_sub(size("SwapFree")) },
            "gpu": graphics(),
            "net": { "down": speed(now.received, self.before.received), "up": speed(now.sent, self.before.sent) },
            "disk": { "read": speed(now.read, self.before.read), "write": speed(now.written, self.before.written) },
        });
        self.ticks = all.iter().map(|process| ((process.pid, process.started), process.ticks)).collect();
        (self.before, self.at) = (now, Instant::now());
        (groups, sums)
    }
}

/// Строка каждые две секунды, пока окно открыто и читает ответ
pub fn watch() -> Res<()> {
    let mut sampler = Sampler::new();
    sampler.groups();
    std::thread::sleep(Duration::from_millis(500));
    for turn in 0u64.. {
        let (groups, mut sums) = sampler.groups();
        sums["groups"] = json!(groups);
        // Место на дисках меняется медленно
        if turn % 15 == 0 { sums["disks"] = disks(); }
        let mut out = std::io::stdout().lock();
        if writeln!(out, "{sums}").and_then(|()| out.flush()).is_err() { break; }
        drop(out);
        std::thread::sleep(Duration::from_secs(2));
    }
    Ok(())
}

/// Закрыть программу: сначала вежливо, force - сразу. Чужое и части системы закрыть нельзя
pub fn stop(key: &str, force: bool) -> Res<()> {
    let (groups, _) = Sampler::new().groups();
    let group = groups.into_iter().find(|group| group.key == key).ok_or("Программа уже закрыта")?;
    if !group.stop { return Err("Это часть системы, закрывать её нельзя".into()); }
    let signal = if force { rustix::process::Signal::KILL } else { rustix::process::Signal::TERM };
    for pid in group.pids {
        if let Some(pid) = rustix::process::Pid::from_raw(pid) { let _ = rustix::process::kill_process(pid, signal); }
    }
    Ok(())
}

/// Что работает само, без участия человека: службы и задачи по расписанию
pub fn startup() -> Res<Value> {
    let ask = |user: bool, rest: &[&str]| -> Vec<Value> {
        let mut line = vec!["systemctl"];
        if user { line.push("--user"); }
        line.extend(rest);
        line.extend(["--output=json", "--no-pager"]);
        cmd::run(&line).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
    };
    let mut services = vec![];
    for user in [false, true] {
        for unit in ask(user, &["list-units", "--type=service", "--state=running"]) {
            let id = unit["unit"].as_str().unwrap_or_default();
            // Запущенные человеком программы видны на первой странице
            if id.starts_with("app-") || id.starts_with("run-") || id.starts_with("sp-agent-") || id.starts_with("user@") || id.contains("getty@") { continue; }
            services.push(describe(id, unit["description"].as_str().unwrap_or_default()));
        }
    }
    let mut timers = vec![];
    for user in [false, true] {
        for timer in ask(user, &["list-timers", "--all"]) {
            // У отключённых расписаний запускать нечего
            let Some(id) = timer["activates"].as_str().filter(|id| !id.is_empty()) else { continue };
            let mut item = describe(id, "");
            // Микросекунды. 0 значит «неизвестно»
            item["last"] = json!(timer["last"].as_u64().unwrap_or(0) / 1_000_000);
            item["next"] = json!(timer["next"].as_u64().unwrap_or(0) / 1_000_000);
            timers.push(item);
        }
    }
    for items in [&mut services, &mut timers] {
        items.sort_by_key(|item| item["title"].as_str().unwrap_or_default().to_lowercase());
        items.dedup_by_key(|item| item["unit"].clone());
    }
    Ok(json!({ "services": services, "timers": timers }))
}

fn describe(unit: &str, description: &str) -> Value {
    let base = unescape(unit.trim_end_matches(".service").split('@').next().unwrap_or(unit));
    if let Some((title, about)) = known::explain(&base) { return json!({ "unit": unit, "title": title, "about": about }); }
    // Не наша: честно говорим, какая программа её принесла
    let package = ["system", "user"].iter().find_map(|kind| cmd::run(&["dpkg-query", "--search", &format!("/usr/lib/systemd/{kind}/{unit}")]).ok())
        .and_then(|line| Some(line.split_once(':')?.0.to_string()));
    let about: Vec<String> = [Some(description.to_string()), package.map(|name| format!("из пакета {name}"))].into_iter().flatten().filter(|part| !part.is_empty()).collect();
    json!({ "unit": unit, "title": base, "about": about.join(", ") })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(pid: i32, cgroup: &str, args: &[&str]) -> Process {
        Process { pid, parent: 1, started: pid as u64, cgroup: cgroup.into(), args: args.iter().map(|arg| arg.to_string()).collect(), own: true, memory: 100, shared: 10, ..Default::default() }
    }
    const APP: &str = "/user.slice/user-1000.slice/user@1000.service/app.slice/";

    #[test]
    fn odd_process_names() {
        let line = "42 (a) b (c)) S 7 1 1 0 -1 0 0 0 0 0 30 12 0 0 20 0 1 0 999 0 0";
        assert_eq!(parse_stat(line), Some(("a) b (c)".into(), 7, 42, 999)));
        assert_eq!(parse_stat("42 (broken"), None);
        assert_eq!(unescape(r"org.kde\x2dtest"), "org.kde-test");
        assert_eq!(unescape(r"end\x2"), r"end\x2");
    }

    #[test]
    fn processes_become_programs() {
        let fox = format!("{APP}run-r1.scope");
        let all = [
            process(10, &fox, &["/usr/lib/firefox-esr/firefox-esr"]), process(11, &fox, &["/usr/lib/firefox-esr/firefox-esr", "-contentproc"]),
            process(20, &format!("{APP}run-r2.scope"), &["/usr/lib/firefox-esr/firefox-esr"]),
            process(30, &format!("{APP}run-r3.scope"), &["quickshell", "--path", "/usr/share/sp-shell/monitor.qml"]),
            process(40, &format!(r"{APP}app-flatpak-org.gimp.GIMP-40.scope"), &["bwrap"]),
            process(50, &format!(r"{APP}app-blueman\x2dapplet@autostart.service"), &["/usr/bin/python3", "/usr/bin/blueman-applet"]),
            Process { own: false, ..process(60, "/system.slice/NetworkManager.service", &["/usr/sbin/NetworkManager"]) },
            Process { parent: 2, own: false, ..process(70, "/", &[]) },
            Process { game: "570".into(), ..process(80, &fox, &["dota2"]) },
        ];
        let groups = group(&all, &HashMap::from([(10, 5.0), (11, 2.5), (20, 1.0)]), |_| Some("Dota 2".into()));
        let find = |key: &str| groups.iter().find(|group| group.key == key).unwrap_or_else(|| panic!("{key}: {groups:?}"));
        let firefox = find("program:firefox-esr");
        assert_eq!((firefox.cpu, firefox.memory, firefox.count, firefox.stop), (8.5, 310, 3, true));
        assert_eq!(find("program:sp-monitor").entry, "sp-monitor");
        find("program:org.gimp.GIMP");
        find("program:blueman-applet");
        assert!(!find("service:NetworkManager").stop && !find("kernel:kernel").stop);
        assert_eq!(find("game:570").title, "Dota 2");
    }

    #[test]
    fn scripts_are_named_by_themselves() {
        assert_eq!(program(&process(1, "", &["/usr/bin/python3", "-u", "/home/me/bot.py"])), "bot.py");
        assert_eq!(program(&process(1, "", &["python3"])), "python3");
        assert_eq!(program(&process(1, "", &["-bash"])), "bash");
        assert_eq!(program(&process(1, "", &["/home/me/.local/share/sp-apps/krita/files/AppRun"])), "sp-app-krita");
        assert_eq!(game_number(b"A=1\0SteamAppId=570\0"), "570");
        assert_eq!(game_number(b"SteamAppId=0\0"), "");
    }

    #[test]
    fn one_disk_once() {
        let table = "Filesystem Mounted on 1B-blocks Used\n/dev/vda2 / 100 40\n/dev/vda2 /home 100 40\n/dev/vda1 /boot/efi 10 1\n/dev/sdb1 /media/me/Мой диск 500 100\n";
        assert_eq!(parse_disks(table), [("/".to_string(), 100, 40), ("/media/me/Мой диск".to_string(), 500, 100)]);
    }

    #[test]
    fn real_system() {
        let mut sampler = Sampler::new();
        let (groups, sums) = sampler.groups();
        assert!(!groups.is_empty() && sums["memory"]["used"].as_u64().unwrap() > 0);
        assert!(stop("program:нет такой", false).is_err());
    }
}

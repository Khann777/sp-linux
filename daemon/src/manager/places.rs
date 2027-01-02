//! Папки и диски для левой части окна.
use crate::{Res, ai, cmd};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Где подключены диски. Пробелы в путях ядро пишет как \040
pub fn mounts() -> Vec<PathBuf> {
    parse_mounts(&std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default())
}
fn parse_mounts(text: &str) -> Vec<PathBuf> {
    text.lines().filter_map(|line| {
        let (head, tail) = line.split_once(" - ")?;
        // Виртуальные файловые системы ядра корзины и места не имеют
        if ["proc", "sysfs", "tmpfs", "devtmpfs", "devpts", "cgroup2", "overlay", "squashfs", "mqueue", "securityfs", "bpf", "efivarfs", "autofs", "ramfs", "hugetlbfs"].contains(&tail.split(' ').next()?) { return None; }
        Some(PathBuf::from(["\\040", "\\011", "\\012", "\\134"].iter().zip([" ", "\t", "\n", "\\"]).fold(head.split(' ').nth(4)?.to_string(), |path, (code, sign)| path.replace(code, sign))))
    }).collect()
}

const FOLDERS: &[(&str, &str, &str)] = &[
    ("DESKTOP", "Рабочий стол", "screen"), ("DOWNLOAD", "Загрузки", "install"), ("DOCUMENTS", "Документы", "file"),
    ("PICTURES", "Изображения", "image"), ("MUSIC", "Музыка", "music"), ("VIDEOS", "Видео", "play"),
];

/// Личные папки: где они лежат, записано в user-dirs.dirs
pub fn folders() -> Vec<Value> {
    let config = ai::config_dir().parent().map(|folder| folder.join("user-dirs.dirs")).unwrap_or_default();
    let text = std::fs::read_to_string(config).unwrap_or_default();
    let home = ai::home();
    let mut all = vec![json!({ "path": home, "name": "Домашняя папка", "icon": "home" })];
    for (key, name, icon) in FOLDERS {
        let Some(value) = text.lines().find_map(|line| line.trim().strip_prefix(&format!("XDG_{key}_DIR="))) else { continue };
        let path = value.trim_matches('"').replace("$HOME", &home.to_string_lossy());
        let path = Path::new(path.trim_end_matches('/'));
        if path != home && path.is_dir() { all.push(json!({ "path": path, "name": name, "icon": icon })); }
    }
    all
}

/// Диски, которые человеку есть смысл открывать: без служебных разделов и самой системы
pub fn disks() -> Vec<Value> {
    let text = cmd::run(&["lsblk", "--json", "--bytes", "--output", "PATH,UUID,LABEL,SIZE,FSTYPE,MOUNTPOINTS,RM,HOTPLUG,TYPE,PARTTYPENAME,MODEL,RO"]).unwrap_or_default();
    parse_disks(&text, |place| rustix::fs::statvfs(place).ok().map(|disk| disk.f_bavail * disk.f_frsize))
}

fn parse_disks(text: &str, free: impl Fn(&str) -> Option<u64>) -> Vec<Value> {
    fn walk(node: &Value, drive: &str, usb: bool, system: bool, out: &mut Vec<(Value, String, bool, bool)>) {
        let usb = usb || node["hotplug"] == true || node["rm"] == true;
        for child in node["children"].as_array().into_iter().flatten() { walk(child, drive, usb, system, out); }
        out.push((node.clone(), drive.into(), usb, system));
    }
    fn holds_system(node: &Value) -> bool {
        node["mountpoints"].as_array().into_iter().flatten().any(|place| place == "/") || node["children"].as_array().into_iter().flatten().any(holds_system)
    }
    let data: Value = serde_json::from_str(text).unwrap_or_default();
    let mut nodes = vec![];
    for disk in data["blockdevices"].as_array().into_iter().flatten() { walk(disk, disk["model"].as_str().unwrap_or_default().trim(), false, holds_system(disk), &mut nodes); }
    nodes.into_iter().filter_map(|(node, drive, usb, system)| {
        let kind = node["fstype"].as_str().filter(|kind| !["swap", "crypto_LUKS", "LVM2_member", "linux_raid_member", "squashfs", "zfs_member"].contains(kind))?;
        let part = node["parttypename"].as_str().unwrap_or_default();
        if ["EFI System", "BIOS boot", "Microsoft reserved", "Windows recovery environment"].contains(&part) { return None; }
        let places: Vec<&str> = node["mountpoints"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        // Часть диска, на которой стоит система, видна и так: это домашняя папка
        if places.iter().any(|place| *place == "/" || place.starts_with("/boot") || place.starts_with("/run/live") || *place == "[SWAP]" || *place == "/home") { return None; }
        let label = node["label"].as_str().filter(|label| !label.is_empty()).map(String::from);
        let size = node["size"].as_u64().unwrap_or(0);
        Some(json!({
            "device": node["path"], "uuid": node["uuid"], "system": system, "name": label.unwrap_or_else(|| if drive.is_empty() { "Диск".into() } else { drive }), "size": size, "format": kind,
            "path": places.first(), "free": places.first().and_then(|place| free(place)), "usb": usb, "readonly": node["ro"] == true,
        }))
    }).collect()
}

pub fn list() -> Value {
    json!({ "folders": folders(), "disks": disks(), "trash": super::trash::all().len() > 0 && !super::trash::list().is_empty() })
}

/// Прислать список и присылать заново, когда подключили или вынули диск
pub fn watch() -> Res<()> {
    let state = || {
        let mut devices: Vec<_> = std::fs::read_dir("/sys/class/block").into_iter().flatten().flatten().map(|item| item.file_name()).collect();
        devices.sort();
        (devices, std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default())
    };
    let mut before = state();
    let mut last = Value::Null;
    loop {
        let now = list();
        // Пустая строка ничего не значит: по ней узнаём, что окно закрылось
        if now != last { if !super::tell(&now) { return Ok(()); } last = now; }
        for turn in 1.. {
            std::thread::sleep(Duration::from_secs(1));
            if !super::tell(&Value::Null) { return Ok(()); }
            let next = state();
            // Метку диска система узнаёт не сразу после подключения
            if next != before { before = next; std::thread::sleep(Duration::from_millis(700)); break; }
            if turn == 10 { break; }
        }
    }
}

fn check(device: &str) -> Res<()> {
    if device.starts_with("/dev/") && !device.contains("..") { Ok(()) } else { Err("Нет такого диска".into()) }
}

/// Подключить диск. ask: можно ли спрашивать пароль, если без него не выйдет
pub fn mount(device: &str, ask: bool) -> Res<Value> {
    check(device)?;
    let mut args = vec!["udisksctl", "mount", "--block-device", device];
    if !ask { args.push("--no-user-interaction"); }
    cmd::run(&args).map_err(|e| explain(&e))?;
    let place = disks().into_iter().find(|disk| disk["device"] == device).map(|disk| disk["path"].clone()).filter(|path| path.is_string());
    Ok(json!({ "path": place.ok_or("Диск подключён, но где он, узнать не удалось")? }))
}

/// Отключить. Флешку ещё и обесточить, чтобы её можно было вынуть
pub fn eject(device: &str) -> Res<()> {
    check(device)?;
    let disk = disks().into_iter().find(|disk| disk["device"] == device).ok_or("Этого диска уже нет")?;
    if disk["path"].is_string() { cmd::run(&["udisksctl", "unmount", "--block-device", device]).map_err(|e| explain(&e))?; }
    if disk["usb"] == true {
        // Соседний раздел той же флешки может быть ещё занят, тогда питание не отключить
        let _ = cmd::run(&["udisksctl", "power-off", "--block-device", device]);
    }
    Ok(())
}

fn explain(error: &str) -> String {
    let has = |part: &str| error.contains(part);
    if has("target is busy") || has("DeviceBusy") { return "Диск занят: закройте программы, которые читают с него файлы".into(); }
    if has("NotAuthorized") { return "Пароль не введён, диск не подключён".into(); }
    if has("wrong fs type") || has("unclean") || has("hibernat") { return "Диск не подключился: он повреждён или Windows не выключена до конца".into(); }
    format!("Не получилось: {}", error.lines().last().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_useful_disks() {
        let text = r#"{"blockdevices":[
          {"path":"/dev/sda","model":"Samsung SSD","fstype":null,"mountpoints":[],"rm":false,"hotplug":false,"children":[
            {"path":"/dev/sda1","fstype":"vfat","parttypename":"EFI System","mountpoints":["/boot/efi"]},
            {"path":"/dev/sda2","fstype":"btrfs","mountpoints":["/home","/"]},
            {"path":"/dev/sda3","fstype":"swap","mountpoints":["[SWAP]"]}]},
          {"path":"/dev/sdb","model":"WDC WD10 ","fstype":null,"mountpoints":[],"rm":false,"hotplug":false,"children":[
            {"path":"/dev/sdb1","fstype":"ext4","label":null,"size":1000,"mountpoints":[null]}]},
          {"path":"/dev/sdc","model":"Flash","fstype":null,"mountpoints":[],"rm":true,"hotplug":true,"children":[
            {"path":"/dev/sdc1","fstype":"exfat","label":"ФОТО","size":2000,"mountpoints":["/media/me/ФОТО"]}]}]}"#;
        let disks = parse_disks(text, |_| Some(500));
        assert_eq!(disks.len(), 2, "{disks:?}");
        assert_eq!((&disks[0]["name"], &disks[0]["usb"], &disks[0]["path"]), (&json!("WDC WD10"), &json!(false), &Value::Null));
        assert_eq!((&disks[1]["name"], &disks[1]["usb"], &disks[1]["free"]), (&json!("ФОТО"), &json!(true), &json!(500)));
    }

    #[test]
    fn places_with_spaces() {
        let text = "36 25 8:17 / /media/me/Мой\\040диск rw - ext4 /dev/sdb1 rw\n22 1 0:20 / /proc rw - proc proc rw\n";
        assert_eq!(parse_mounts(text), [PathBuf::from("/media/me/Мой диск")]);
        assert!(check("/etc/passwd").is_err() && check("/dev/../etc").is_err());
    }
}

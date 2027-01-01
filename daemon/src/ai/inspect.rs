//! Только чтение: то, что помощник смотрит, чтобы разобраться. Звук и сеть, игры, место на диске,
//! поиск по документам, здоровье компьютера, обновления, снимок экрана. Здесь ничего не меняется.
use super::{access, sandbox::Sandbox};
use crate::{Res, apt, bus, cmd, games};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Вывод команды, даже если она закончилась ошибкой: для разбора неполадок это тоже ответ
fn output(line: &[&str], keep: usize) -> String {
    let Ok(done) = Command::new(line[0]).args(&line[1..]).env("LC_ALL", "C.UTF-8").output() else { return "нет такой программы".into() };
    let text = format!("{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
    let lines: Vec<&str> = text.trim().lines().collect();
    lines[lines.len().saturating_sub(keep)..].join("\n")
}

pub const AREAS: &[&str] = &["sound", "network", "bluetooth", "system"];

/// Состояние и журнал одной части системы
pub fn diagnose(area: &str) -> Res<Value> {
    let log = |unit: &str| output(&["journalctl", "-b", "--no-pager", "-o", "short", "-n", "60", "-u", unit], 60);
    let kernel = || output(&["journalctl", "-b", "-k", "-p", "warning", "--no-pager", "-n", "60"], 60);
    let devices = || output(&["lspci", "-nnk"], 120);
    Ok(match area {
        "sound" => json!({
            "устройства (wpctl status)": output(&["wpctl", "status"], 80),
            "службы": output(&["systemctl", "--user", "--no-pager", "is-active", "pipewire", "pipewire-pulse", "wireplumber"], 5),
            "журнал звука": output(&["journalctl", "--user", "-b", "--no-pager", "-n", "60", "-u", "pipewire", "-u", "pipewire-pulse", "-u", "wireplumber"], 60),
            "ядро": kernel(), "железо": devices() }),
        "network" => json!({
            "устройства": output(&["nmcli", "-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device"], 20),
            "радио": output(&["nmcli", "radio"], 5), "блокировки": output(&["/usr/sbin/rfkill", "list"], 20),
            "связь": output(&["nmcli", "networking", "connectivity", "check"], 3),
            "журнал NetworkManager": log("NetworkManager"), "ядро": kernel(), "железо": devices() }),
        "bluetooth" => json!({
            "состояние": output(&["bluetoothctl", "show"], 30), "блокировки": output(&["/usr/sbin/rfkill", "list"], 20),
            "журнал": log("bluetooth"), "ядро": kernel() }),
        "system" => json!({
            "ошибки с запуска": output(&["journalctl", "-b", "-p", "err", "--no-pager", "-n", "80"], 80),
            "не запустившиеся службы": output(&["systemctl", "--failed", "--no-pager", "--plain", "--no-legend"], 20),
            "ядро": kernel() }),
        _ => return Err("Можно проверить: sound, network, bluetooth, system".into()),
    })
}

/// Обойти папку, не выходя на другие диски и не ходя по ссылкам
fn walk(root: &Path, mut file: impl FnMut(&Path, &fs::Metadata)) {
    let Ok(start) = fs::metadata(root) else { return };
    let mut stack = vec![root.to_path_buf()];
    let mut seen = 0usize;
    while let Some(folder) = stack.pop() {
        for item in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = item.path();
            let Ok(meta) = path.symlink_metadata() else { continue };
            seen += 1;
            if seen > 500_000 { return; }
            if meta.is_dir() { if meta.dev() == start.dev() { stack.push(path); } } else if meta.is_file() { file(&path, &meta); }
        }
    }
}

const MB: u64 = 1024 * 1024;

/// Что занимает место в папке: крупные папки и файлы
pub fn disk_usage(root: &Path) -> Value {
    let (mut parts, mut big): (HashMap<String, u64>, Vec<(u64, PathBuf)>) = Default::default();
    walk(root, |path, meta| {
        let size = meta.blocks() * 512;
        if let Some(first) = path.strip_prefix(root).ok().and_then(|rest| rest.components().next()) {
            *parts.entry(first.as_os_str().to_string_lossy().into_owned()).or_default() += size;
        }
        if size >= 100 * MB { big.push((size, path.into())); }
    });
    let mut parts: Vec<(String, u64)> = parts.into_iter().collect();
    parts.sort_by(|a, b| b.1.cmp(&a.1));
    big.sort_by(|a, b| b.0.cmp(&a.0));
    json!({
        "папка": root, "по частям, МБ": parts.iter().take(25).map(|(name, size)| json!([name, size / MB])).collect::<Vec<_>>(),
        "крупные файлы, МБ": big.iter().take(25).map(|(size, path)| json!([path, size / MB])).collect::<Vec<_>>(),
        "диски": output(&["df", "-h", "--output=target,size,used,avail", "-x", "tmpfs", "-x", "devtmpfs", "-x", "efivarfs"], 20),
    })
}

fn digest(path: &Path) -> Option<[u8; 32]> {
    let mut file = fs::File::open(path).ok()?;
    let (mut hash, mut buffer) = (Sha256::new(), vec![0; 1 << 16]);
    loop {
        match file.read(&mut buffer).ok()? { 0 => return Some(hash.finalize().into()), got => hash.update(&buffer[..got]) }
    }
}

/// Одинаковые файлы крупнее мегабайта. Сначала по размеру, читаются только совпавшие
pub fn duplicates(root: &Path) -> Value {
    let mut sizes: HashMap<u64, Vec<(u64, PathBuf)>> = HashMap::new();
    walk(root, |path, meta| if meta.len() >= MB { sizes.entry(meta.len()).or_default().push((meta.ino(), path.into())); });
    let mut sizes: Vec<_> = sizes.into_iter().filter(|(_, files)| files.len() > 1).collect();
    sizes.sort_by(|a, b| b.0.cmp(&a.0));
    let (mut groups, mut read) = (vec![], 0u64);
    for (size, files) in sizes {
        read += size * files.len() as u64;
        // Дольше пары минут человек ждать не будет
        if read > 20_000 * MB || groups.len() >= 40 { break; }
        let mut same: HashMap<[u8; 32], Vec<PathBuf>> = HashMap::new();
        let mut inodes = vec![];
        for (inode, path) in files {
            // Жёсткие ссылки - это один файл, места они не занимают
            if !inodes.contains(&inode) { inodes.push(inode); if let Some(key) = digest(&path) { same.entry(key).or_default().push(path); } }
        }
        groups.extend(same.into_values().filter(|group| group.len() > 1).map(|group| json!({ "МБ": size / MB, "файлы": group })));
    }
    json!({ "совпадают полностью": groups, "подсказка": "Удалять файлы нельзя; лишние копии можно переложить в отдельную папку, удалит их человек" })
}

const PACKED: &[(&str, &str)] = &[("docx", "word/document.xml"), ("odt", "content.xml"), ("ods", "content.xml"), ("odp", "content.xml"), ("xlsx", "xl/sharedStrings.xml"), ("pptx", "ppt/slides/*.xml")];
const PLAIN: &[&str] = &["txt", "md", "csv", "log", "html", "htm", "xml", "json", "tex", "rtf", "ini", "conf", "yaml", "yml", "toml"];

fn kind(path: &Path) -> String { path.extension().map(|kind| kind.to_string_lossy().to_lowercase()).unwrap_or_default() }

/// Документ ли это, из которого текст надо сначала достать
pub fn packed(path: &Path) -> bool { let kind = kind(path); kind == "pdf" || PACKED.iter().any(|(name, _)| *name == kind) }

fn untag(text: &str) -> String {
    let (mut out, mut tag) = (String::new(), false);
    for c in text.chars() {
        match c { '<' => { tag = true; if !out.ends_with(' ') { out.push(' '); } } '>' => tag = false, _ if !tag => out.push(c), _ => {} }
    }
    out
}

/// Текст из PDF и офисных файлов. Разбор чужого файла идёт в изоляции, без сети и без ваших файлов
pub fn document(path: &Path) -> Res<String> {
    let kind = kind(path);
    let inside = format!("/tmp/document.{kind}");
    let line: Vec<&str> = if kind == "pdf" { vec!["pdftotext", "-q", "-l", "40", &inside, "-"] }
        else if let Some((_, part)) = PACKED.iter().find(|(name, _)| *name == kind) { vec!["unzip", "-p", &inside, part] }
        else { return access::read(path) };
    let mut sandbox = Sandbox::new(false);
    sandbox.show_as(path, Path::new(&inside));
    let done = sandbox.command(Path::new("/tmp"), &line).output().map_err(super::sandbox::explain)?;
    if !done.status.success() && done.stdout.is_empty() { return Err("Не удалось прочитать документ".into()); }
    let text = String::from_utf8_lossy(&done.stdout);
    let text = if kind == "pdf" { text.into_owned() } else { untag(&text) };
    if text.trim().is_empty() { return Err("В документе нет текста: возможно, это отсканированные страницы".into()); }
    Ok(text.chars().take(60_000).collect())
}

fn around(text: &str, word: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let lower: String = chars.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let Some(at) = lower.find(word).map(|at| lower[..at].chars().count()) else { return String::new() };
    super::one_line(&chars[at.saturating_sub(80)..(at + 160).min(chars.len())].iter().collect::<String>(), 240)
}

/// Найти документы по словам. Смысл подбирает модель: она называет слова и их замены,
/// постоянной программы-индексатора нет, файлы читаются только в момент поиска
pub fn search(root: &Path, words: &[String], skip: impl Fn(&Path) -> bool) -> Value {
    let words: Vec<String> = words.iter().map(|word| word.to_lowercase()).filter(|word| word.chars().count() >= 2).take(12).collect();
    let mut files: Vec<(i64, PathBuf)> = vec![];
    walk(root, |path, meta| {
        let hidden = path.strip_prefix(root).is_ok_and(|rest| rest.components().any(|part| part.as_os_str().to_string_lossy().starts_with('.')));
        let kind = kind(path);
        if !hidden && meta.len() <= 20 * MB && (PLAIN.contains(&kind.as_str()) || packed(path)) && !skip(path) { files.push((meta.mtime(), path.into())); }
    });
    files.sort_by(|a, b| b.0.cmp(&a.0));
    let total = files.len();
    let started = std::time::Instant::now();
    let mut found: Vec<(usize, PathBuf, String)> = vec![];
    let mut looked = 0;
    for (_, path) in files {
        if started.elapsed().as_secs() > 60 { break; }
        looked += 1;
        let text = document(&path).unwrap_or_default();
        let all = format!("{} {}", path.display(), text).to_lowercase();
        let hits: Vec<&String> = words.iter().filter(|word| all.contains(word.as_str())).collect();
        if !hits.is_empty() { found.push((hits.len(), path, around(&text, hits[0]))); }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    json!({ "документов": total, "просмотрено": looked,
        "найдено": found.iter().take(15).map(|(hits, path, text)| json!({ "файл": path, "совпало слов": hits, "отрывок": text })).collect::<Vec<_>>() })
}

/// Температуры, диски, службы
pub fn health() -> Value {
    let read = |path: PathBuf| fs::read_to_string(path).unwrap_or_default().trim().to_string();
    let mut temperatures = vec![];
    for chip in fs::read_dir("/sys/class/hwmon").into_iter().flatten().flatten().map(|item| item.path()) {
        for sensor in fs::read_dir(&chip).into_iter().flatten().flatten().map(|item| item.file_name().to_string_lossy().into_owned()) {
            let Some(number) = sensor.strip_suffix("_input").filter(|name| name.starts_with("temp")) else { continue };
            if let Ok(value) = read(chip.join(&sensor)).parse::<i64>() {
                temperatures.push(json!([read(chip.join("name")), read(chip.join(format!("{number}_label"))), value / 1000]));
            }
        }
    }
    let disks: Vec<String> = output(&["udisksctl", "dump"], 5000).lines()
        .filter(|line| line.starts_with("/org/freedesktop/UDisks2/drives/") || ["Model:", "SmartFailing:", "SmartTemperature:", "SmartNumBadSectors:", "SmartCriticalWarning:", "SmartPercentUsed:", "SmartPowerOnSeconds:"].iter().any(|key| line.contains(key)))
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")).take(80).collect();
    json!({
        "температуры, °C (датчик, подпись, значение)": temperatures,
        "здоровье дисков (udisks, температура в кельвинах)": disks,
        "место": output(&["df", "-h", "--output=target,size,used,pcent", "-x", "tmpfs", "-x", "devtmpfs", "-x", "efivarfs"], 20),
        "память": output(&["free", "-h"], 5), "работает": output(&["uptime", "-p"], 1),
        "не запустившиеся службы": output(&["systemctl", "--failed", "--no-pager", "--plain", "--no-legend"], 20),
    })
}

/// Игры Steam, их настройки и журнал Proton, если он есть
pub fn games(id: &str) -> Value {
    let library = games::library();
    let log = (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        .then(|| super::home().join(format!("steam-{id}.log"))).filter(|path| path.exists())
        .map(|path| output(&["tail", "-n", "150", &path.to_string_lossy()], 150));
    json!({
        "библиотека": library, "журнал Proton": log,
        "как получить журнал": "добавить в параметры запуска PROTON_LOG=1 %command% и запустить игру",
        "видеокарта": output(&["sh", "-c", "lspci -nnk | grep -A3 -E 'VGA|3D'"], 12),
    })
}

/// Что меняют ждущие обновления и к каким снимкам можно вернуться
pub fn updates() -> Res<Value> {
    let mut names: Vec<String> = apt::updates()?.upgrade.into_iter().map(|change| change.name).collect();
    // Сначала то, от чего чаще всего что-то ломается
    names.sort_by_key(|name| !["linux-image", "mesa", "libgl1-mesa", "systemd", "hyprland", "quickshell", "sp-", "pipewire", "network-manager", "firmware"].iter().any(|first| name.starts_with(first)));
    let notes: Vec<Value> = names.iter().take(6).map(|name| {
        let log = output(&["timeout", "15", "apt-get", "changelog", name], 10_000);
        let mut first = vec![];
        for line in log.lines().skip_while(|line| !line.contains("; urgency=")) {
            first.push(line);
            if line.starts_with(" -- ") || first.len() > 25 { break; }
        }
        json!({ "пакет": name, "что изменилось": if first.is_empty() { "список изменений сейчас недоступен".to_string() } else { first.join("\n") } })
    }).collect();
    Ok(json!({ "ждут обновления": names, "изменения": notes }))
}

pub fn snapshots() -> Res<Value> {
    let connection = bus::connect()?;
    let text: String = bus::proxy(&connection)?.call_method("Status", &()).map_err(bus::explain)?.body().deserialize().map_err(bus::explain)?;
    Ok(serde_json::from_str::<Value>(&text).map_err(|e| e.to_string())?["snapshots"].clone())
}

/// Снимок всех экранов. Возвращается картинкой, на диске не остаётся
pub fn screen(folder: &Path) -> Res<String> {
    // PNG: grim в Debian собран без JPEG
    let file = folder.join("screen.png");
    let path = file.to_string_lossy().into_owned();
    let taken = cmd::run(&["grim", "-s", "0.6", &path]);
    let data = taken.and_then(|_| cmd::run(&["base64", "-w0", &path]));
    let _ = fs::remove_file(&file);
    Ok(format!("{}{}", super::tools::IMAGE, data?.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Temp;

    #[test]
    fn duplicates_and_usage() {
        let temp = Temp::new(&std::env::temp_dir()).unwrap();
        let root = temp.0.as_path();
        fs::create_dir(root.join("a")).unwrap();
        let data = vec![7u8; 2 * MB as usize];
        fs::write(root.join("a/one"), &data).unwrap();
        fs::write(root.join("two"), &data).unwrap();
        fs::write(root.join("other"), vec![1u8; 2 * MB as usize]).unwrap();
        fs::hard_link(root.join("other"), root.join("same-inode")).unwrap();
        let found = duplicates(root);
        assert_eq!(found["совпадают полностью"].as_array().unwrap().len(), 1, "{found}");
        assert!(disk_usage(root)["по частям, МБ"].to_string().contains("[\"a\",2]"));
    }

    #[test]
    fn words_are_found() {
        let temp = Temp::new(&std::env::temp_dir()).unwrap();
        fs::write(temp.0.join("чек.txt"), "Покупка: МОНИТОР Dell, 12000").unwrap();
        fs::write(temp.0.join("другое.txt"), "погода").unwrap();
        let found = search(&temp.0, &["монитор".into(), "чек".into()], |_| false);
        assert_eq!(found["найдено"].as_array().unwrap().len(), 1);
        assert_eq!(found["найдено"][0]["совпало слов"], 2);
        assert!(found["найдено"][0]["отрывок"].as_str().unwrap().contains("МОНИТОР"));
    }

    #[test]
    fn tags_are_removed() {
        assert_eq!(untag("<a><b>Чек</b></a>").trim(), "Чек");
        assert!(diagnose("disk").is_err());
    }
}

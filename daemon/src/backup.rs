//! Резервная копия личных файлов. Копии делает restic: одинаковые данные он хранит один раз,
//! поэтому новая копия занимает столько, сколько изменилось. Своей службы нет: раз в день
//! оболочка запускает `spctl backup auto`.
use crate::manager::{kind, places};
use crate::{Progress, Res, ai, games};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

/// Папка с копиями в корне выбранного диска
pub const FOLDER: &str = "SP-backup";
const DAY: i64 = 24 * 3600;

/// Что в копию не попадает никогда: это скачается или создастся заново
const SKIP: &[&str] = &[
    ".cache", ".local/share/Trash", ".local/share/flatpak", ".local/share/containers", ".local/share/gvfs-metadata", ".var/app/*/cache", ".var/app/*/.cache",
    ".local/share/Steam/steamapps/common", ".local/share/Steam/steamapps/downloading", ".local/share/Steam/steamapps/shadercache", ".local/share/Steam/steamapps/temp",
    ".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/common", ".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/shadercache",
];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Номер раздела: имя вроде /dev/sdb1 при каждом подключении может быть другим
    pub uuid: String,
    pub name: String,
    /// Папки, которые человек решил не копировать, от домашней папки
    pub skip: Vec<String>,
    pub locked: bool,
    pub since: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct State { last: i64, error: String, reminded: i64 }

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Op {
    /// Выбрать диск. Если копии на нём уже есть, продолжаем их
    Setup { device: String, password: String },
    Skip { folders: Vec<String> },
    Run,
    /// Проверить, что копии целы
    Check,
    /// Вернуть из копии. aside: в отдельную папку, иначе на прежнее место, ничего не заменяя
    Restore { id: String, home: String, path: String, folder: bool, aside: bool },
    /// Больше не копировать. Сами копии остаются на диске
    Off,
}

fn config_path() -> PathBuf { ai::config_dir().join("backup.json") }
fn key_path() -> PathBuf { ai::config_dir().join("backup.key") }
fn state_path() -> PathBuf { ai::state_dir().with_file_name("backup.json") }

fn read<T: for<'a> Deserialize<'a>>(path: &Path) -> Option<T> { serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok() }
fn write(path: &Path, value: &impl Serialize) -> Res<()> { ai::save(path, &serde_json::to_string_pretty(value).map_err(|e| e.to_string())?) }
fn config() -> Option<Config> { read(&config_path()) }

/// Хранилище копий на диске
struct Store { folder: PathBuf, password: String }

impl Store {
    fn new(folder: PathBuf, password: String) -> Self { Self { folder, password } }
    fn exists(&self) -> bool { self.folder.join("config").is_file() }

    fn command(&self, args: &[&str]) -> Command {
        // Копия уступает процессор и диск всему остальному
        let mut command = Command::new("nice");
        command.args(["-n", "10", "ionice", "-c", "3", "restic", "--json", "--retry-lock", "2m", "--repo"]).arg(&self.folder);
        // Пароль идёт через переменную: в списке процессов его не видно
        if self.password.is_empty() { command.arg("--insecure-no-password"); } else { command.env("RESTIC_PASSWORD", &self.password); }
        command.args(args).env("LC_ALL", "C.UTF-8").env("RESTIC_PROGRESS_FPS", "2").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        command
    }

    /// Запустить и передавать строки ответа. Возвращает, что прочитать не удалось
    fn run(&self, mut command: Command, stop: &AtomicBool, mut line: impl FnMut(&Value)) -> Res<Vec<String>> {
        let mut child = command.spawn().map_err(|e| format!("Не запустилась программа копирования: {e}"))?;
        let mut errors = child.stderr.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let ended = AtomicBool::new(false);
        let pid = rustix::process::Pid::from_child(&child);
        let (status, errors) = std::thread::scope(|scope| {
            let errors = scope.spawn(move || { let mut text = vec![]; let _ = errors.read_to_end(&mut text); String::from_utf8_lossy(&text).into_owned() });
            scope.spawn(|| while !ended.load(Relaxed) {
                // После сигнала restic сам снимает свою отметку с хранилища
                if stop.load(Relaxed) { let _ = rustix::process::kill_process(pid, rustix::process::Signal::INT); return; }
                std::thread::sleep(Duration::from_millis(200));
            });
            for text in output.lines().map_while(Result::ok) {
                if let Ok(value) = serde_json::from_str(&text) { line(&value); }
            }
            let errors = errors.join().unwrap_or_default();
            // Пока не забрали код завершения, номер процесса никому другому не достанется
            ended.store(true, Relaxed);
            (child.wait(), errors)
        });
        if stop.load(Relaxed) { return Err("Остановлено".into()); }
        let messages: Vec<Value> = errors.lines().filter_map(|line| serde_json::from_str(line).ok()).collect();
        let missed = messages.iter().filter(|value| value["message_type"] == "error").map(|value| value["item"].as_str().unwrap_or_default().to_string()).collect();
        match status.map_err(|e| e.to_string())?.code() {
            // 3: копия сделана, но часть файлов прочитать не удалось
            Some(0 | 3) => Ok(missed),
            code => Err(explain(code, messages.iter().rev().find_map(|value| value["message"].as_str()).unwrap_or(&errors))),
        }
    }
    fn ask(&self, args: &[&str]) -> Res<Vec<Value>> {
        let mut all = vec![];
        self.run(self.command(args), &AtomicBool::new(false), |value| all.push(value.clone()))?;
        Ok(all)
    }
    fn copies(&self) -> Res<Vec<Value>> { Ok(self.ask(&["snapshots", "--no-lock"])?.first().map(parse_copies).unwrap_or_default()) }
}

fn explain(code: Option<i32>, text: &str) -> String {
    let has = |part: &str| text.contains(part);
    if code == Some(12) { return "Пароль к копиям не подходит".into(); }
    if code == Some(11) || has("already locked") { return "С копиями сейчас работает другая программа. Попробуйте позже".into(); }
    if code == Some(10) { return "Папки с копиями на этом диске нет".into(); }
    if has("no space left") { return "На диске для копий кончилось место".into(); }
    if has("permission denied") { return "Нет прав на эту папку".into(); }
    if has("read-only file system") { return "Диск открылся только для чтения: он повреждён или защищён от записи".into(); }
    if has("input/output error") { return "Диск не отвечает или повреждён".into(); }
    format!("Не получилось: {}", text.lines().rev().map(str::trim).find(|line| !line.is_empty()).unwrap_or("программа копирования остановилась"))
}

fn parse_copies(value: &Value) -> Vec<Value> {
    let mut all: Vec<Value> = value.as_array().into_iter().flatten().filter_map(|copy| {
        let time = chrono::DateTime::parse_from_rfc3339(copy["time"].as_str()?).ok()?.timestamp();
        Some(json!({ "id": copy["id"], "time": time, "host": copy["hostname"], "home": copy["paths"][0], "size": copy["summary"]["total_bytes_processed"], "added": copy["summary"]["data_added_packed"] }))
    }).collect();
    all.sort_by_key(|copy| std::cmp::Reverse(copy["time"].as_i64()));
    all
}

/// Звёздочки и скобки в именах папок restic принял бы за шаблон
fn plain(path: &str) -> String {
    path.chars().flat_map(|sign| if "*?[]\\".contains(sign) { vec!['\\', sign] } else { vec![sign] }).collect()
}
fn excludes(home: &Path, skip: &[String]) -> Vec<String> {
    let base = plain(&home.to_string_lossy());
    SKIP.iter().map(|item| format!("--exclude={base}/{item}")).chain(skip.iter().map(|item| format!("--exclude={base}/{}", plain(item)))).collect()
}

/// Диск из настроек, если он подключён
fn disk(uuid: &str) -> Option<Value> { places::disks().into_iter().find(|disk| !uuid.is_empty() && disk["uuid"] == uuid) }

/// Что показать в настройках. Сам диск не подключает
pub fn status() -> Value {
    let config = config();
    let disk = config.as_ref().and_then(|config| disk(&config.uuid));
    let state: State = read(&state_path()).unwrap_or_default();
    let mut answer = json!({ "config": config, "disk": disk, "last": state.last, "error": state.error, "disks": places::disks(), "folders": places::folders(), "copies": [] });
    if let Some(place) = disk.as_ref().and_then(|disk| disk["path"].as_str()) {
        match open(place).copies() {
            Ok(copies) => answer["copies"] = json!(copies),
            Err(error) => answer["problem"] = json!(error),
        }
    }
    answer
}

fn password() -> String { std::fs::read_to_string(key_path()).unwrap_or_default() }
fn open(place: &str) -> Store { Store::new(Path::new(place).join(FOLDER), password()) }

/// Сделать дело на диске с копиями. Если диск подключили мы сами, после работы отключим
fn with_disk<T>(ask: bool, work: impl FnOnce(&Store, &Config) -> Res<T>) -> Res<T> {
    let config = config().ok_or("Сначала выберите диск для копий")?;
    let disk = disk(&config.uuid).ok_or_else(|| format!("Диск «{}» не подключён", config.name))?;
    if let Some(place) = disk["path"].as_str() { return work(&open(place), &config); }
    let device = disk["device"].as_str().unwrap_or_default();
    let place = places::mount(device, ask)?["path"].as_str().unwrap_or_default().to_string();
    let result = work(&open(&place), &config);
    let _ = crate::cmd::run(&["udisksctl", "unmount", "--no-user-interaction", "--block-device", device]);
    result
}

fn setup(device: &str, password: &str, progress: Progress) -> Res<()> {
    let found = || places::disks().into_iter().find(|disk| disk["device"] == device).ok_or("Этого диска уже нет");
    let disk = found()?;
    let uuid = disk["uuid"].as_str().filter(|uuid| !uuid.is_empty()).ok_or("У этого диска нет номера, по которому его узнать в следующий раз")?;
    if disk["system"] == true { return Err("Это тот же диск, на котором стоит система. Если он сломается, пропадут и файлы, и копия".into()); }
    if disk["readonly"] == true { return Err("Этот диск защищён от записи".into()); }
    let place = match disk["path"].as_str() { Some(place) => place.to_string(), None => places::mount(device, true)?["path"].as_str().unwrap_or_default().to_string() };
    let store = Store::new(Path::new(&place).join(FOLDER), password.to_string());
    if store.exists() {
        progress(None, "На диске уже есть копии, открываю их");
        store.copies()?;
    } else {
        progress(None, "Готовлю диск");
        if let Err(error) = std::fs::create_dir(&store.folder).or_else(|error| if store.folder.is_dir() && std::fs::read_dir(&store.folder).is_ok_and(|mut all| all.next().is_none()) { Ok(()) } else { Err(error) }) {
            if error.kind() != std::io::ErrorKind::PermissionDenied { return Err(format!("Не получилось создать папку на диске: {error}")); }
            // Диск отформатирован под Linux, и хозяин у него администратор. Папку создаст служба
            let login = crate::users::name_of(rustix::process::getuid().as_raw()).ok_or("Неизвестный пользователь")?;
            crate::bus::ask_daemon(&crate::action::Action::BackupFolder { place: place.clone(), login }, progress)?;
        }
        store.ask(&["init"])?;
    }
    if password.is_empty() { let _ = std::fs::remove_file(key_path()); } else { ai::save(&key_path(), password)?; }
    let before = config().unwrap_or_default();
    let last = store.copies()?.iter().filter(|copy| copy["host"] == host()).filter_map(|copy| copy["time"].as_i64()).max().unwrap_or(0);
    write(&state_path(), &State { last, ..State::default() })?;
    write(&config_path(), &Config { uuid: uuid.into(), name: disk["name"].as_str().unwrap_or("Диск").into(), skip: before.skip, locked: !password.is_empty(), since: ai::now() })
}

fn host() -> String { std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default().trim().into() }

/// Сделать копию и убрать лишние старые
fn copy(store: &Store, config: &Config, stop: &AtomicBool, progress: Progress) -> Res<Vec<String>> {
    if !store.exists() { return Err("На диске больше нет папки с копиями. Выберите диск заново".into()); }
    let home = ai::home();
    // Отметка могла остаться, если в прошлый раз выключили питание. Чужую живую эта команда не трогает
    let _ = store.ask(&["unlock"]);
    progress(None, "Смотрю, что изменилось");
    let mut command = store.command(&["backup", "--one-file-system", "--exclude-caches"]);
    command.args(excludes(&home, &config.skip)).arg("--").arg(&home);
    let missed = store.run(command, stop, |value| if value["message_type"] == "status" {
        let (done, all) = (value["bytes_done"].as_u64().unwrap_or(0), value["total_bytes"].as_u64().unwrap_or(0));
        // Пока всё не посчитано, процент скачет
        let percent = (value["seconds_elapsed"].as_u64().unwrap_or(0) > 3 && all > 0).then(|| (value["percent_done"].as_f64().unwrap_or(0.0) * 100.0) as u8);
        progress(percent, &format!("Проверено {} из {}", size(done), size(all)));
    })?;
    progress(None, "Убираю лишние старые копии");
    store.ask(&["forget", "--host", &host(), "--keep-daily", "7", "--keep-weekly", "4", "--keep-monthly", "6", "--prune"])?;
    Ok(missed)
}

fn size(bytes: u64) -> String {
    let (mut value, mut unit) = (bytes as f64, 0);
    while value >= 1024.0 && unit < 4 { value /= 1024.0; unit += 1; }
    format!("{value:.*} {}", if value < 10.0 && unit > 2 { 1 } else { 0 }, ["Б", "КБ", "МБ", "ГБ", "ТБ"][unit]).replace('.', ",")
}

fn record(result: &Res<Vec<String>>) {
    let mut state: State = read(&state_path()).unwrap_or_default();
    match result { Ok(_) => { state.last = ai::now(); state.error.clear(); } Err(error) => state.error = error.clone() }
    let _ = write(&state_path(), &state);
}

pub fn check_id(id: &str) -> Res<()> {
    if (8..=64).contains(&id.len()) && id.bytes().all(|sign| sign.is_ascii_hexdigit()) { Ok(()) } else { Err("Нет такой копии".into()) }
}
fn check_path(path: &str) -> Res<&Path> {
    let path = Path::new(path);
    if path.is_absolute() && path.components().all(|part| matches!(part, Component::RootDir | Component::Normal(_))) { Ok(path) } else { Err("Непонятный путь в копии".into()) }
}

/// Содержимое одной папки внутри копии
pub fn browse(id: &str, path: &str) -> Res<Value> {
    check_id(id)?;
    check_path(path)?;
    with_disk(false, |store, _| {
        let kinds = kind::Kinds::load();
        let mut items: Vec<Value> = store.ask(&["ls", "--no-lock", id, path])?.iter().filter_map(|node| {
            let full = node["path"].as_str()?;
            // Саму папку restic тоже присылает
            if node["message_type"] != "node" || Path::new(full).parent() != Some(Path::new(path)) { return None; }
            let (name, folder) = (node["name"].as_str()?, node["type"] == "dir");
            Some(json!({ "name": name, "path": full, "folder": folder, "size": node["size"], "icon": if folder { "folder".into() } else { kinds.of(name, false).1 },
                "time": node["mtime"].as_str().and_then(|time| chrono::DateTime::parse_from_rfc3339(time).ok()).map(|time| time.timestamp()) }))
        }).collect();
        items.sort_by_key(|item| (item["folder"] != true, item["name"].as_str().unwrap_or_default().to_lowercase()));
        Ok(json!({ "items": items }))
    })
}

/// Куда вернуть: (что взять из копии, куда положить, имя одного файла)
fn route(home_then: &Path, path: &Path, folder: bool, target: &Path, aside: bool) -> Res<(PathBuf, PathBuf, Option<String>)> {
    let inside = path.strip_prefix(home_then).map_err(|_| "Этого нет в копии домашней папки")?;
    let name = || path.file_name().map(|name| name.to_string_lossy().into_owned()).ok_or("Непонятный путь в копии");
    if folder {
        let place = if inside.as_os_str().is_empty() { target.to_path_buf() } else if aside { target.join(name()?) } else { target.join(inside) };
        return Ok((path.into(), place, None));
    }
    let parent = inside.parent().ok_or("Непонятный путь в копии")?;
    Ok((home_then.join(parent), if aside { target.into() } else { target.join(parent) }, Some(name()?)))
}

fn restore(op: (&str, &str, &str, bool, bool), stop: &AtomicBool, progress: Progress) -> Res<Value> {
    let (id, home_then, path, folder, aside) = op;
    check_id(id)?;
    let (then, path) = (check_path(home_then)?, check_path(path)?);
    with_disk(true, |store, _| {
        let time = store.copies()?.iter().find(|copy| copy["id"] == id).and_then(|copy| copy["time"].as_i64()).ok_or("Такой копии на диске нет")?;
        let base = if aside { free(&ai::home().join(format!("Из копии {}", day(time)))) } else { ai::home() };
        let (from, place, one) = route(then, path, folder, &base, aside)?;
        // Ссылка на полпути увела бы файлы в другое место
        if !aside && place.ancestors().take_while(|part| *part != base).any(|part| part.is_symlink()) { return Err("На пути к этой папке стоит ссылка. Верните файлы в отдельную папку".into()); }
        let mut command = store.command(&["restore", "--overwrite", "never"]);
        command.arg("--target").arg(&place);
        if let Some(name) = &one { command.arg(format!("--include=/{}", plain(name))); }
        command.arg("--").arg(format!("{id}:{}", from.display()));
        progress(None, "Ищу файлы в копии");
        let mut sum = Value::Null;
        let missed = store.run(command, stop, |value| match value["message_type"].as_str() {
            Some("status") => progress(value["percent_done"].as_f64().map(|part| (part * 100.0) as u8), &format!("Возвращено {} из {}", size(value["bytes_restored"].as_u64().unwrap_or(0)), size(value["total_bytes"].as_u64().unwrap_or(0)))),
            Some("summary") => sum = value.clone(),
            _ => {}
        })?;
        Ok(json!({ "place": if aside { &base } else { &place }, "restored": sum["files_restored"].as_u64().unwrap_or(0), "skipped": sum["files_skipped"].as_u64().unwrap_or(0), "missed": missed.len() }))
    })
}

fn day(time: i64) -> String {
    chrono::DateTime::from_timestamp(time, 0).map(|time| time.with_timezone(&chrono::Local).format("%d.%m.%Y %H-%M").to_string()).unwrap_or_default()
}
fn free(path: &Path) -> PathBuf {
    std::iter::once(path.to_path_buf()).chain((2..).map(|number| PathBuf::from(format!("{} ({number})", path.display())))).find(|path| path.symlink_metadata().is_err()).unwrap()
}

pub fn perform(op: &Op, stop: &AtomicBool, progress: Progress) -> Res<Value> {
    match op {
        Op::Setup { device, password } => setup(device, password, progress).map(|()| json!({})),
        Op::Skip { folders } => {
            let mut config = config().ok_or("Сначала выберите диск для копий")?;
            if folders.iter().any(|folder| folder.is_empty() || Path::new(folder).components().any(|part| !matches!(part, Component::Normal(_)))) { return Err("Непонятная папка".into()); }
            config.skip = folders.clone();
            write(&config_path(), &config).map(|()| json!({}))
        }
        Op::Run => {
            let result = with_disk(true, |store, config| copy(store, config, stop, progress));
            record(&result);
            result.map(|missed| json!({ "missed": missed.len(), "first": missed.first() }))
        }
        Op::Check => with_disk(true, |store, _| {
            progress(None, "Проверяю копии. Большие копии проверяются долго");
            let mut errors = 0;
            // Читаем целиком десятую часть: за несколько проверок пройдём всё
            store.run(store.command(&["check", "--read-data-subset=10%"]), stop, |value| if value["message_type"] == "summary" { errors = value["num_errors"].as_u64().unwrap_or(0); })
                .map_err(|error| if error == "Остановлено" { error } else { format!("Копии повреждены, на них нельзя рассчитывать. Сделайте новые на другом диске. {error}") })?;
            if errors > 0 { return Err("Копии повреждены, на них нельзя рассчитывать. Сделайте новые на другом диске".into()); }
            Ok(json!({}))
        }),
        Op::Restore { id, home, path, folder, aside } => restore((id, home, path, *folder, *aside), stop, progress),
        Op::Off => {
            for path in [config_path(), key_path(), state_path()] { if path.exists() { std::fs::remove_file(path).map_err(|e| e.to_string())?; } }
            Ok(json!({}))
        }
    }
}

/// Копия раз в день, если диск подключён. Иначе раз в неделю напоминаем
pub fn auto() -> Res<Value> {
    let Some(config) = config() else { return Ok(json!({ "skipped": "не настроено" })) };
    let state: State = read(&state_path()).unwrap_or_default();
    if ai::now() - state.last < 20 * 3600 { return Ok(json!({ "skipped": "копия свежая" })); }
    if !games::playing().is_empty() { return Ok(json!({ "skipped": "идёт игра" })); }
    let result = match disk(&config.uuid) {
        // Пароль среди дня не спрашиваем
        Some(_) => { let result = with_disk(false, |store, config| copy(store, config, &AtomicBool::new(false), &|_, _| {})); record(&result); result.err() }
        None => Some(format!("Диск «{}» не подключён", config.name)),
    };
    let Some(error) = result else { return Ok(json!({ "copied": true })) };
    let mut state: State = read(&state_path()).unwrap_or_default();
    if remind(ai::now(), &config, &state) {
        let text = if state.last == 0 { format!("Первой копии ещё нет. {error}") } else { format!("Последняя копия: {}. {error}", day(state.last).split(' ').next().unwrap_or_default()) };
        let _ = crate::cmd::run(&["notify-send", "--app-name=Копии", "Давно не было копии личных файлов", &text]);
        state.reminded = ai::now();
        write(&state_path(), &state)?;
    }
    Ok(json!({ "error": error }))
}
fn remind(now: i64, config: &Config, state: &State) -> bool { now - state.last.max(config.since) > 7 * DAY && now - state.reminded > 7 * DAY }

/// Служба: создать папку для копий на диске, где хозяин - администратор, и отдать её человеку
pub fn check_place(place: &str) -> Res<()> {
    if (place.starts_with("/media/") || place.starts_with("/run/media/")) && places::mounts().iter().any(|mount| mount == Path::new(place)) { Ok(()) } else { Err("Это не подключённый диск".into()) }
}
pub fn create_folder(place: &str, login: &str) -> Res<()> {
    use rustix::fs::{Mode, OFlags, fchown, mkdirat, open, openat, unlinkat, AtFlags};
    check_place(place)?;
    let passwd = std::fs::read_to_string("/etc/passwd").map_err(|e| e.to_string())?;
    let ids: Option<(u32, u32)> = passwd.lines().map(|line| line.split(':').collect::<Vec<_>>()).find(|item| item[0] == login).and_then(|item| Some((item.get(2)?.parse().ok()?, item.get(3)?.parse().ok()?)));
    let (user, group) = ids.ok_or("Нет такого пользователя")?;
    let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let failed = |e: rustix::io::Errno| format!("Не получилось создать папку на диске: {e}");
    let root = open(place, flags, Mode::empty()).map_err(failed)?;
    // Если папка уже есть, она чья-то: не трогаем
    mkdirat(&root, FOLDER, Mode::RWXU).map_err(failed)?;
    openat(&root, FOLDER, flags, Mode::empty()).and_then(|folder| fchown(&folder, Some(rustix::fs::Uid::from_raw(user)), Some(rustix::fs::Gid::from_raw(group))))
        .map_err(|error| { let _ = unlinkat(&root, FOLDER, AtFlags::REMOVEDIR); failed(error) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Temp;
    use std::fs;

    #[test]
    fn patterns_are_plain() {
        let all = excludes(Path::new("/home/a[1]"), &["Видео".into(), "x*".into()]);
        assert!(all.contains(&"--exclude=/home/a\\[1\\]/.cache".to_string()) && all.contains(&"--exclude=/home/a\\[1\\]/x\\*".to_string()));
        assert!(check_id("../x").is_err() && check_id("a7c2d4b9").is_ok());
        assert!(check_path("/home/me/../root").is_err() && check_path("x").is_err());
        assert_eq!((size(900), size(5_368_709_120)), ("900 Б".into(), "5,0 ГБ".into()));
    }

    #[test]
    fn script_for_fedora_skips_the_same() {
        let script = include_str!("../../scripts/fedora-backup.sh");
        let list: Vec<&str> = script.split_once("<<'LIST'\n").unwrap().1.split_once("\nLIST").unwrap().0.lines().collect();
        assert_eq!(list, SKIP);
    }

    #[test]
    fn where_files_return() {
        let (then, now) = (Path::new("/home/old"), Path::new("/home/me"));
        let go = |path: &str, folder, aside| route(then, Path::new(path), folder, now, aside);
        assert_eq!(go("/home/old", true, false).unwrap(), ("/home/old".into(), "/home/me".into(), None));
        assert_eq!(go("/home/old/a/b", true, false).unwrap(), ("/home/old/a/b".into(), "/home/me/a/b".into(), None));
        assert_eq!(go("/home/old/a/b", true, true).unwrap(), ("/home/old/a/b".into(), "/home/me/b".into(), None));
        assert_eq!(go("/home/old/a/f", false, false).unwrap(), ("/home/old/a".into(), "/home/me/a".into(), Some("f".into())));
        assert!(go("/etc/passwd", false, false).is_err());
    }

    #[test]
    fn reminder_is_rare() {
        let (config, now) = (Config { since: 100 * DAY, ..Config::default() }, 105 * DAY);
        assert!(!remind(now, &config, &State::default()));
        assert!(remind(now + 3 * DAY, &config, &State::default()));
        assert!(!remind(now + 4 * DAY, &config, &State { reminded: now + 3 * DAY, ..State::default() }));
        assert!(!remind(now + 4 * DAY, &config, &State { last: now, ..State::default() }));
    }

    /// Настоящий restic: копия, просмотр, возврат одного файла, неверный пароль
    #[test]
    fn real_copy() {
        if Command::new("restic").arg("version").output().is_err() { eprintln!("restic не установлен, проверка пропущена"); return; }
        let temp = Temp::new(&std::env::temp_dir()).unwrap();
        let (home, out) = (temp.0.join("дом"), temp.0.join("out"));
        fs::create_dir_all(home.join("Папка [1]")).unwrap();
        fs::write(home.join("Папка [1]/файл*.txt"), "один").unwrap();
        fs::write(home.join("Папка [1]/файл2.txt"), "два").unwrap();
        fs::create_dir(&out).unwrap();
        let store = Store::new(temp.0.join(FOLDER), "секрет".into());
        store.ask(&["init"]).unwrap();
        let mut command = store.command(&["backup"]);
        command.arg(&home);
        assert!(store.run(command, &AtomicBool::new(false), |_| {}).unwrap().is_empty());
        let copies = store.copies().unwrap();
        assert_eq!((copies.len(), copies[0]["home"].as_str()), (1, home.to_str()));
        let id = copies[0]["id"].as_str().unwrap();
        fs::write(out.join("файл*.txt"), "новее").unwrap();
        let get = |name: &str| {
            let (from, place, one) = route(&home, &home.join("Папка [1]").join(name), false, &out, true).unwrap();
            let mut command = store.command(&["restore", "--overwrite", "never"]);
            command.arg("--target").arg(place).arg(format!("--include=/{}", plain(&one.unwrap()))).arg("--").arg(format!("{id}:{}", from.display()));
            store.run(command, &AtomicBool::new(false), |_| {}).unwrap();
        };
        get("файл*.txt");
        assert_eq!(fs::read_to_string(out.join("файл*.txt")).unwrap(), "новее");
        assert!(!out.join("файл2.txt").exists());
        get("файл2.txt");
        assert_eq!(fs::read_to_string(out.join("файл2.txt")).unwrap(), "два");
        assert_eq!(Store::new(store.folder.clone(), "не тот".into()).copies().unwrap_err(), "Пароль к копиям не подходит");
        assert_eq!(Store::new(temp.0.join("нет"), String::new()).copies().unwrap_err(), "Папки с копиями на этом диске нет");
    }
}

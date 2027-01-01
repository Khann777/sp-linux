//! Игры Steam: что установлено, версия Proton и параметры запуска.
//! Это личные файлы пользователя, права администратора не нужны. Настройки те же, что видны
//! в самом Steam, своей копии мы не держим.
use crate::vdf::{self, Node};
use crate::{Progress, Res, apt, cmd};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const TOOLS: &[&str] = &["InstallConfigStore", "Software", "Valve", "Steam", "CompatToolMapping"];
const APPS: &[&str] = &["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"];

#[derive(Debug, Default, Serialize)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub folder: String,
    /// Обложка, которую скачал Steam. Пусто, если её ещё нет
    pub cover: String,
    pub bytes: u64,
    /// Последний запуск, секунды с 1970 года
    pub played: u64,
    pub minutes: u64,
    /// Скачана полностью
    pub ready: bool,
    /// Выбранная версия Proton. Пусто: решает Steam
    pub proton: String,
    pub options: String,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Tool {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct Library {
    /// missing - не установлен, new - ни разу не вошли, ready - можно играть
    pub steam: &'static str,
    pub running: bool,
    /// Чем занят первый запуск или почему не удался
    pub stage: String,
    /// Номер игры, которая запущена сейчас
    pub playing: String,
    pub games: Vec<Game>,
    pub tools: Vec<Tool>,
}

fn home() -> PathBuf { std::env::var("HOME").unwrap_or_default().into() }

fn root(home: &Path) -> Option<PathBuf> {
    [".steam/steam", ".steam/debian-installation", ".local/share/Steam"].iter()
        .find_map(|place| home.join(place).canonicalize().ok()).filter(|path| path.is_dir())
}

fn read(path: &Path) -> Res<Node> {
    let text = fs::read_to_string(path).map_err(|e| format!("Не прочитан файл Steam {}: {e}", path.display()))?;
    vdf::parse(&text)
}
fn number(node: &Node, key: &str) -> u64 { node.text(&[key]).parse().unwrap_or(0) }

/// Файл с личными настройками того, кто входил в Steam последним
fn personal(root: &Path) -> Option<PathBuf> {
    let users = read(&root.join("config/loginusers.vdf")).ok()?;
    let users = users.get(&["users"])?.items();
    let (id, _) = users.iter().find(|(_, user)| user.text(&["MostRecent"]) == "1")
        .or_else(|| users.iter().max_by_key(|(_, user)| number(user, "Timestamp")))?;
    // Папка называется младшей половиной номера
    let short = id.parse::<u64>().ok()? & 0xffff_ffff;
    Some(root.join(format!("userdata/{short}/config/localconfig.vdf"))).filter(|path| path.is_file())
}

/// Папки с играми, в том числе на других дисках
fn libraries(root: &Path) -> Vec<PathBuf> {
    let mut all = vec![root.join("steamapps")];
    if let Ok(list) = read(&root.join("steamapps/libraryfolders.vdf")) {
        for (_, item) in list.get(&["libraryfolders"]).map_or(&[][..], Node::items) {
            let path = Path::new(item.text(&["path"])).join("steamapps");
            match path.canonicalize() { Ok(path) if !all.contains(&path) => all.push(path), _ => {} }
        }
    }
    all
}

/// Служебные части Steam лежат рядом с играми
fn is_tool(name: &str) -> bool {
    name.starts_with("Proton ") || name.starts_with("Steam Linux Runtime") || name.starts_with("Steamworks Common")
}

fn cover(root: &Path, id: &str) -> String {
    let cache = root.join("appcache/librarycache");
    let old = cache.join(format!("{id}_library_600x900.jpg"));
    if old.is_file() { return old.to_string_lossy().into_owned(); }
    let folder = cache.join(id);
    let inner = fs::read_dir(&folder).into_iter().flatten().flatten().map(|item| item.path()).filter(|path| path.is_dir());
    let places: Vec<PathBuf> = std::iter::once(folder.clone()).chain(inner).collect();
    ["library_600x900.jpg", "library_capsule.jpg", "header.jpg", "library_header.jpg"].iter()
        .find_map(|name| places.iter().map(|place| place.join(name)).find(|path| path.is_file()))
        .map_or(String::new(), |path| path.to_string_lossy().into_owned())
}

fn tool_name(id: &str) -> Option<String> {
    let version = id.strip_prefix("proton_")?;
    match version {
        "experimental" => Some("Experimental, самая новая".into()),
        "hotfix" => Some("Hotfix, срочные исправления".into()),
        // Старые версии записаны слитно: 63 это 6.3
        _ => version.parse::<u32>().ok().filter(|n| (7..40).contains(n)).map(|n| format!("Proton {n}")),
    }
}

/// Версии Proton. Их точные имена берём из данных самого Steam: если имя неверное,
/// Steam молча запустит игру без Proton. Скачает нужную версию он тоже сам.
fn tools(root: &Path) -> Vec<Tool> {
    let data = fs::read(root.join("appcache/appinfo.vdf")).unwrap_or_default();
    let mut found: Vec<Tool> = vec![];
    for part in data.split(|byte| *byte == 0).filter(|part| part.starts_with(b"proton_")) {
        let Ok(id) = std::str::from_utf8(part) else { continue };
        match tool_name(id) { Some(name) if !found.iter().any(|tool| tool.id == id) => found.push(Tool { id: id.into(), name }), _ => {} }
    }
    if found.is_empty() { found.push(Tool { id: "proton_experimental".into(), name: tool_name("proton_experimental").unwrap() }); }
    // Сначала experimental, затем номера от новых к старым
    found.sort_by_key(|tool| std::cmp::Reverse(match &tool.id[7..] { "experimental" => 1000, "hotfix" => 0, n => n.parse().unwrap_or(1) }));
    // Свои сборки, например GE-Proton
    let mut own: Vec<Tool> = fs::read_dir(root.join("compatibilitytools.d")).into_iter().flatten().flatten().flat_map(|item| {
        let list = read(&item.path().join("compatibilitytool.vdf")).ok();
        list.as_ref().and_then(|list| list.get(&["compatibilitytools", "compat_tools"])).map_or(&[][..], Node::items).iter()
            .map(|(id, tool)| Tool { id: id.clone(), name: Some(tool.text(&["display_name"])).filter(|name| !name.is_empty()).unwrap_or(id).into() })
            .collect::<Vec<_>>()
    }).collect();
    own.sort_by(|a, b| b.name.cmp(&a.name));
    found.extend(own);
    found
}

fn games(root: &Path) -> Vec<Game> {
    let shared = read(&root.join("config/config.vdf")).unwrap_or(Node::Map(vec![]));
    let own = personal(root).and_then(|path| read(&path).ok()).unwrap_or(Node::Map(vec![]));
    let mut all: Vec<Game> = vec![];
    for library in libraries(root) {
        for item in fs::read_dir(&library).into_iter().flatten().flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            if !name.starts_with("appmanifest_") || !name.ends_with(".acf") { continue; }
            let Ok(file) = read(&item.path()) else { continue };
            let Some(app) = file.get(&["AppState"]) else { continue };
            let id = app.text(&["appid"]).to_string();
            if check_id(&id).is_err() || is_tool(app.text(&["name"])) || all.iter().any(|game| game.id == id) { continue; }
            let mine = own.get(&[APPS, &[&id]].concat());
            let time = |key| mine.map_or(0, |mine| number(mine, key));
            all.push(Game {
                name: app.text(&["name"]).into(),
                folder: library.join("common").join(app.text(&["installdir"])).to_string_lossy().into_owned(),
                cover: cover(root, &id),
                bytes: number(app, "SizeOnDisk"),
                played: time("LastPlayed").max(number(app, "LastPlayed")),
                minutes: time("Playtime"),
                ready: number(app, "StateFlags") & 4 != 0,
                proton: shared.text(&[TOOLS, &[&id, "name"]].concat()).into(),
                options: mine.map_or("", |mine| mine.text(&["LaunchOptions"])).into(),
                id,
            });
        }
    }
    all.sort_by(|a, b| b.played.cmp(&a.played).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    all
}

/// Командные строки своих процессов
fn processes() -> impl Iterator<Item = (String, Vec<String>)> {
    fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|item| {
        // environ чужого процесса не открыть: так отсеиваются другие пользователи
        fs::File::open(item.path().join("environ")).ok()?;
        let name = fs::read_to_string(item.path().join("comm")).ok()?.trim().to_string();
        let line = fs::read(item.path().join("cmdline")).ok()?;
        Some((name, line.split(|byte| *byte == 0).map(|part| String::from_utf8_lossy(part).into_owned()).collect()))
    })
}
/// steam.sh остаётся, пока Steam обновляет и перезапускает сам себя
fn running() -> bool { processes().any(|(name, line)| name == "steam" || line.iter().any(|part| part.ends_with("/steam.sh"))) }

/// Первый запуск качает около 1 ГБ, а своё окно Steam сначала не показывает. Ход берём из его журнала
fn stage(log: &str, running: bool) -> String {
    let last = log.rsplit("Startup - updater").next().unwrap_or_default();
    if !running { return if last.contains("needs to be online") { "Steam не смог скачать себя. Проверьте интернет и откройте его ещё раз".into() } else { String::new() }; }
    let line = last.lines().rfind(|line| !line.trim().is_empty()).unwrap_or_default();
    if let Some((done, all)) = line.split_once("Downloading update (").and_then(|(_, rest)| rest.split_once(" KB")?.0.split_once(" of ")) {
        let mb = |text: &str| text.replace(',', "").parse::<u64>().map(|kb| kb / 1000).unwrap_or(0);
        return format!("Скачано {} из {} МБ", mb(done), mb(all));
    }
    if line.contains("Extracting") || line.contains("Installing") { "Распаковываю скачанное".into() } else { String::new() }
}
/// Steam запускает игру так: reaper SteamLaunch AppId=570 -- ...
pub fn playing() -> String {
    processes().filter(|(_, line)| line.iter().any(|part| part == "SteamLaunch"))
        .find_map(|(_, line)| line.iter().find_map(|part| part.strip_prefix("AppId=").map(String::from))).unwrap_or_default()
}

pub fn library() -> Library {
    let installed = Path::new("/usr/games/steam").exists() && Path::new("/usr/bin/sp-steam").exists();
    let folder = root(&home());
    let running = running();
    let log = folder.as_ref().and_then(|root| fs::read(root.join("logs/bootstrap_log.txt")).ok()).unwrap_or_default();
    let root = folder.filter(|root| installed && personal(root).is_some());
    Library {
        steam: if !installed { "missing" } else if root.is_none() { "new" } else { "ready" },
        running,
        stage: if root.is_none() { stage(&String::from_utf8_lossy(&log), running) } else { String::new() },
        playing: playing(),
        games: root.as_deref().map(games).unwrap_or_default(),
        tools: root.as_deref().map(tools).unwrap_or_default(),
    }
}

fn check_id(id: &str) -> Res<()> {
    if !id.is_empty() && id.len() <= 10 && id.bytes().all(|b| b.is_ascii_digit()) && id != "0" { Ok(()) } else { Err("Неверный номер игры".into()) }
}

pub fn name(id: &str) -> Option<String> {
    check_id(id).ok()?;
    root(&home()).and_then(|root| games(&root).into_iter().find(|game| game.id == id)).map(|game| game.name)
}

/// Заменить файл целиком, оставив рядом прежний
fn replace(path: &Path, node: &Node) -> Res<()> {
    let text = vdf::write(node);
    let fail = |e: std::io::Error| format!("Не удалось сохранить настройки Steam: {e}");
    if vdf::parse(&text)? != *node { return Err("Не удалось подготовить настройки Steam, ничего не изменено".into()); }
    fs::copy(path, path.with_extension("vdf.sp-backup")).map_err(fail)?;
    let draft = path.with_extension("vdf.sp-new");
    fs::write(&draft, text).map_err(fail)?;
    fs::set_permissions(&draft, fs::metadata(path).map_err(fail)?.permissions()).map_err(fail)?;
    fs::rename(&draft, path).map_err(fail)
}

fn start(args: &[&str]) -> Res<()> {
    let base = ["systemd-run", "--user", "--scope", "--quiet", "--collect", "--slice=app.slice", "sp-steam"];
    let line = [&base[..], args].concat();
    std::process::Command::new(line[0]).args(&line[1..]).stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map(drop).map_err(|e| format!("Steam не запустился: {e}"))
}

/// Пока один закрывает Steam или меняет настройки, второй ждёт. Замок снимается сам вместе с файлом
fn lock() -> Res<fs::File> {
    let fail = |e: std::io::Error| format!("Не удалось начать работу со Steam: {e}");
    let folder = std::env::var("XDG_RUNTIME_DIR").map_err(|_| "Нет папки сеанса")?;
    let file = fs::File::create(Path::new(&folder).join("sp-steam.lock")).map_err(fail)?;
    rustix::fs::flock(&file, rustix::fs::FlockOperation::LockExclusive).map_err(|e| fail(e.into()))?;
    Ok(file)
}

pub fn stop(progress: Progress) -> Res<()> {
    let _lock = lock()?;
    close(progress)
}

fn close(progress: Progress) -> Res<()> {
    if !playing().is_empty() { return Err("Сначала закройте игру: вместе со Steam закроется и она".into()); }
    if !running() { return Ok(()); }
    progress(None, "Закрываю Steam");
    cmd::run(&["/usr/games/steam", "-shutdown"])?;
    let begin = Instant::now();
    while running() {
        if begin.elapsed() > Duration::from_secs(60) { return Err("Steam не закрылся за минуту. Закройте его сами и повторите".into()); }
        std::thread::sleep(Duration::from_millis(300));
    }
    Ok(())
}

/// Версия Proton и параметры запуска
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub proton: String,
    pub options: String,
}

/// Steam читает эти файлы при запуске, а при выходе записывает поверх свои значения.
/// Поэтому менять их можно, только пока он закрыт.
pub fn change(id: &str, new: &Choice, old: &Choice, progress: Progress) -> Res<()> {
    check_id(id)?;
    if new.options.chars().any(char::is_control) || new.options.len() > 2000 { return Err("Параметры запуска: одна строка, без лишних знаков".into()); }
    let _lock = lock()?;
    let root = root(&home()).ok_or("Steam ещё ни разу не запускали")?;
    if !new.proton.is_empty() && new.proton != old.proton && !tools(&root).iter().any(|tool| tool.id == new.proton) { return Err("Такой версии Proton нет".into()); }
    let was = running();
    close(progress)?;
    let result = write_choice(&root, id, new, old);
    if was {
        progress(None, "Открываю Steam");
        // Не открылся: настройки всё равно сохранены, об этом и сообщаем
        let _ = start(&["-silent"]);
    }
    result
}

fn write_choice(root: &Path, id: &str, new: &Choice, old: &Choice) -> Res<()> {
    let shared_path = root.join("config/config.vdf");
    let own_path = personal(root).ok_or("Сначала войдите в Steam")?;
    let (mut shared, mut own) = (read(&shared_path)?, read(&own_path)?);
    let before = shared.clone();
    let tool: Vec<&str> = [TOOLS, &[id]].concat();
    let options: Vec<&str> = [APPS, &[id, "LaunchOptions"]].concat();
    // Пока окно было открыто, настройку могли поменять в самом Steam
    let now = Choice { proton: shared.text(&[&tool[..], &["name"]].concat()).into(), options: own.text(&options).into() };
    if now != *old { return Err("Настройки игры уже изменились в Steam. Посмотрите новые значения и повторите".into()); }
    if new.proton != now.proton {
        // 250 Steam ставит сам, когда версию выбирает человек
        shared.set(&tool, (!new.proton.is_empty()).then(|| Node::Map(vec![
            ("name".into(), Node::Text(new.proton.clone())), ("config".into(), Node::Text(String::new())), ("priority".into(), Node::Text("250".into())),
        ])));
        replace(&shared_path, &shared)?;
    }
    if new.options != now.options {
        own.set(&options, (!new.options.is_empty()).then(|| Node::Text(new.options.clone())));
        // Либо меняется всё, либо ничего
        if let Err(error) = replace(&own_path, &own) {
            if shared != before { replace(&shared_path, &before)?; }
            return Err(error);
        }
    }
    Ok(())
}

pub fn play(id: &str) -> Res<()> {
    check_id(id)?;
    let _lock = lock()?;
    // Окно самого Steam при этом не открывается
    start(&["-silent", &format!("steam://rungameid/{id}")])
}

/// Steam и 32-битные библиотеки. Нужен после обновления с версии, где игр ещё не было.
pub fn install(progress: Progress) -> Res<()> {
    let added = !cmd::run(&["dpkg", "--print-foreign-architectures"])?.lines().any(|line| line == "i386");
    if added { cmd::run(&["dpkg", "--add-architecture", "i386"])?; }
    let result = install_package(progress);
    // Не вышло: возвращаем как было. Если 32-битные пакеты уже встали, dpkg откажет, и это верно
    if added && result.is_err() { let _ = cmd::run(&["dpkg", "--remove-architecture", "i386"]); }
    result
}

/// После удаления Steam наш ярлык в домашней папке ведёт в никуда. Чужой не трогаем
pub fn forget_shortcut() {
    let data = std::env::var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|_| home().join(".local/share"));
    let path = data.join("applications/steam.desktop");
    let ours = fs::read_to_string(&path).is_ok_and(|text| text.lines().any(|line| line == "Exec=sp-steam %U"));
    if ours && !Path::new("/usr/bin/sp-steam").exists() { let _ = fs::remove_file(path); }
}

fn install_package(progress: Progress) -> Res<()> {
    apt::refresh(progress)?;
    // Пакет лежит в источнике SP Linux, а не Debian: объясняем понятнее, чем APT
    if cmd::run(&["apt-cache", "show", "sp-games"]).is_err() {
        return Err("В источнике обновлений SP Linux нет пакета sp-games. Проверьте интернет и попробуйте ещё раз".into());
    }
    apt::install("sp-games", progress)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Temp;

    fn put(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn choice(proton: &str, options: &str) -> Choice { Choice { proton: proton.into(), options: options.into() } }

    fn steam() -> Temp {
        let temp = Temp::new(&std::env::temp_dir()).unwrap();
        let root = &temp.0;
        put(root, "config/loginusers.vdf", r#""users" { "76561197960265729" { "MostRecent" "0" } "76561197960265730" { "MostRecent" "1" } }"#);
        put(root, "config/config.vdf", r#""InstallConfigStore" { "Software" { "Valve" { "Steam" { "CompatToolMapping" { "620" { "name" "proton_9" "config" "" "priority" "250" } } "Accounts" { "me" { "SteamID" "1" } } } } } }"#);
        put(root, "userdata/2/config/localconfig.vdf", r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" { "570" { "LastPlayed" "1700000000" "Playtime" "90" "LaunchOptions" "-novid" } } } } } }"#);
        put(root, "disk2/steamapps/appmanifest_620.acf", r#""AppState" { "appid" "620" "name" "Portal 2" "StateFlags" "1026" "installdir" "Portal 2" }"#);
        put(root, "steamapps/libraryfolders.vdf", &format!(r#""libraryfolders" {{ "0" {{ "path" "{0}" }} "1" {{ "path" "{0}/disk2" }} "2" {{ "path" "/no/such/disk" }} }}"#, root.display()));
        put(root, "steamapps/appmanifest_570.acf", r#""AppState" { "appid" "570" "name" "Dota 2" "StateFlags" "4" "installdir" "dota 2 beta" "SizeOnDisk" "60000000000" }"#);
        put(root, "steamapps/appmanifest_1493710.acf", r#""AppState" { "appid" "1493710" "name" "Proton Experimental" "StateFlags" "4" }"#);
        put(root, "appcache/librarycache/570/abc/library_600x900.jpg", "x");
        put(root, "appcache/appinfo.vdf", "x\0proton_9\0proton_63\0proton_experimental\0proton_11\0proton_11\0proton_bad name\0");
        put(root, "compatibilitytools.d/GE/compatibilitytool.vdf", r#""compatibilitytools" { "compat_tools" { "GE-Proton10-1" { "install_path" "." "display_name" "GE-Proton10-1" } } }"#);
        temp
    }

    #[test]
    fn first_start() {
        let log = "[t] Startup - updater built A\n[t] Error: Steam needs to be online to update.\n[t] Shutdown\n";
        assert!(stage(log, false).contains("интернет") && stage(log, true).is_empty() && stage("", true).is_empty());
        let log = format!("{log}\n[t] Startup - updater built A\n[t] Downloading update (268,375 of 504,848 KB)...\n");
        assert_eq!(stage(&log, true), "Скачано 268 из 504 МБ");
        assert_eq!(stage(&log, false), "");
        assert_eq!(stage(&(log + "[t] Extracting package...\n"), true), "Распаковываю скачанное");
    }

    #[test]
    fn games_from_all_disks() {
        let steam = steam();
        let all = games(&steam.0);
        assert_eq!(all.iter().map(|game| game.name.as_str()).collect::<Vec<_>>(), ["Dota 2", "Portal 2"]);
        assert_eq!((all[0].options.as_str(), all[0].minutes, all[0].ready, all[0].proton.as_str()), ("-novid", 90, true, ""));
        assert!(all[0].cover.ends_with("570/abc/library_600x900.jpg") && all[0].folder.ends_with("common/dota 2 beta"));
        assert_eq!((all[1].proton.as_str(), all[1].ready), ("proton_9", false));
    }

    #[test]
    fn proton_names_come_from_steam() {
        let steam = steam();
        assert_eq!(tools(&steam.0).into_iter().map(|tool| tool.id).collect::<Vec<_>>(), ["proton_experimental", "proton_11", "proton_9", "GE-Proton10-1"]);
    }

    #[test]
    fn choice_is_written_and_rest_is_kept() {
        let steam = steam();
        let (none, new) = (choice("", "-novid"), choice("proton_11", "PROTON_LOG=1 %command% \"-x\""));
        write_choice(&steam.0, "570", &new, &none).unwrap();
        let all = games(&steam.0);
        assert_eq!((all[0].proton.as_str(), all[0].options.as_str(), all[0].minutes), ("proton_11", "PROTON_LOG=1 %command% \"-x\"", 90));
        assert_eq!(all[1].proton, "proton_9");
        assert!(fs::read_to_string(steam.0.join("config/config.vdf")).unwrap().contains("SteamID"));
        // Настройка успела измениться: чужое не затираем
        assert!(write_choice(&steam.0, "570", &none, &none).is_err());
        write_choice(&steam.0, "570", &choice("", ""), &new).unwrap();
        assert_eq!(games(&steam.0)[0].options, "");
        assert!(!fs::read_to_string(steam.0.join("config/config.vdf")).unwrap().contains("570"));
    }

    #[test]
    fn half_of_a_choice_is_not_left() {
        let steam = steam();
        let own = steam.0.join("userdata/2/config/localconfig.vdf");
        // На месте запасной копии папка: второй файл заменить не выйдет
        fs::create_dir(own.with_extension("vdf.sp-backup")).unwrap();
        assert!(write_choice(&steam.0, "570", &choice("proton_11", "-x"), &choice("", "-novid")).is_err());
        let all = games(&steam.0);
        assert_eq!((all[0].proton.as_str(), all[0].options.as_str()), ("", "-novid"));
    }

    #[test]
    fn ids() {
        assert!(check_id("570").is_ok());
        for bad in ["", "0", "5 7", "../1", "12345678901"] { assert!(check_id(bad).is_err(), "{bad}"); }
    }
}

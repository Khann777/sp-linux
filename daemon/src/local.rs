//! Программы одного пользователя: Flathub, AppImage, архивы. Права администратора не нужны,
//! лежат они в домашней папке, поэтому откат системы их не затрагивает.
use crate::{Progress, Res, ai, autostart, catalog, cmd, files, folder, games, journal, look, relocate};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Local {
    FlathubInstall { package: String, name: String },
    FlathubRemove { package: String, name: String },
    /// AppImage или архив. program - что запускать внутри архива
    FileInstall { path: String, sha256: String, name: String, program: String },
    FileRemove { id: String },
    Unpack { path: String },
    /// Версия Proton и параметры запуска игры. old - что было, для кнопки «Отменить»
    GameChange { id: String, new: games::Choice, old: games::Choice },
    SteamStop,
    Look { new: look::Look, old: look::Look },
    Volume { new: u8, old: u8 },
    Autostart { id: String, on: bool },
    /// Перенос файлов внутри одной папки
    MoveFiles { folder: PathBuf, moves: Vec<folder::Move> },
    /// Утилита, которую написал помощник: черновик становится программой с ярлыком
    UtilityInstall { draft: String, name: String },
    RestartSound,
    Wireless { device: String, on: bool },
    /// from - где лежало, to - новое полное имя на другом диске
    MoveToDisk { from: PathBuf, to: PathBuf },
    MoveBack { from: PathBuf, to: PathBuf },
}

impl Local {
    pub fn title(&self) -> String {
        match self {
            Self::FlathubInstall { name, .. } => format!("Установить {name} из Flathub"),
            Self::FlathubRemove { name, .. } => format!("Удалить {name}"),
            Self::FileInstall { name, .. } => format!("Установить {name} из файла"),
            Self::FileRemove { id } => format!("Удалить {}", read_meta(id).map_or(id.clone(), |meta| meta.name)),
            Self::GameChange { id, .. } => format!("Изменить запуск {}", games::name(id).unwrap_or_else(|| "игры".into())),
            Self::SteamStop => "Закрыть Steam".into(),
            Self::Look { new, .. } => new.title(),
            Self::Volume { new, .. } => format!("Громкость {new}%"),
            Self::Autostart { id, on } => {
                let name = autostart::list().into_iter().find(|item| item.id == *id).map_or(id.clone(), |item| item.name);
                if *on { format!("Запускать {name} вместе с системой") } else { format!("Не запускать {name} вместе с системой") }
            }
            Self::MoveFiles { folder, moves } => format!("Перенести файлы в папке {}: {}", folder::show(folder), moves.len()),
            Self::UtilityInstall { name, .. } => format!("Установить утилиту {name}"),
            Self::Unpack { path } => format!("Распаковать {}", files::file_name(path)),
            Self::RestartSound => "Перезапустить звук".into(),
            Self::Wireless { device, on } => format!("{} {}", if *on { "Включить" } else { "Выключить" }, if device == "wifi" { "Wi-Fi" } else { "Bluetooth" }),
            Self::MoveToDisk { from, .. } => format!("Перенести {} на другой диск", folder::show(from)),
            Self::MoveBack { from, .. } => format!("Вернуть {} на прежнее место", folder::show(from)),
        }
    }
    pub fn undo(&self) -> Option<Local> {
        match self {
            Self::FlathubInstall { package, name } => Some(Self::FlathubRemove { package: package.clone(), name: name.clone() }),
            Self::FlathubRemove { package, name } => Some(Self::FlathubInstall { package: package.clone(), name: name.clone() }),
            Self::GameChange { id, new, old } => Some(Self::GameChange { id: id.clone(), new: old.clone(), old: new.clone() }),
            Self::FileInstall { name, .. } => Some(Self::FileRemove { id: slug(name) }),
            Self::Look { new, old } => Some(Self::Look { new: old.clone(), old: new.clone() }),
            Self::Volume { new, old } => Some(Self::Volume { new: *old, old: *new }),
            Self::Autostart { id, on } => Some(Self::Autostart { id: id.clone(), on: !on }),
            Self::MoveFiles { folder, moves } => Some(Self::MoveFiles { folder: folder.clone(),
                moves: moves.iter().rev().map(|item| folder::Move { from: item.to.clone(), to: item.from.clone() }).collect() }),
            // Новую версию поверх прежней так не отменить: удалилась бы вся программа
            Self::UtilityInstall { name, .. } if read_meta(&slug(name)).is_none() => Some(Self::FileRemove { id: slug(name) }),
            Self::Wireless { device, on } => Some(Self::Wireless { device: device.clone(), on: !on }),
            Self::MoveToDisk { from, to } => Some(Self::MoveBack { from: from.clone(), to: to.clone() }),
            Self::MoveBack { from, to } => Some(Self::MoveToDisk { from: from.clone(), to: to.clone() }),
            _ => None,
        }
    }
    pub fn execute(&self, progress: Progress) -> Res<()> {
        match self {
            Self::FlathubInstall { package, .. } => {
                check_package(package)?;
                add_flathub()?;
                flatpak(&["install", "--or-update", "flathub", package], progress)
            }
            Self::FlathubRemove { package, .. } => {
                check_package(package)?;
                flatpak(&["uninstall", package], progress)?;
                // Общие библиотеки, которые больше никому не нужны
                flatpak(&["uninstall", "--unused"], progress)
            }
            Self::FileInstall { path, sha256, name, program } => install_file(path, sha256, name, program, progress),
            Self::FileRemove { id } => remove_file(id),
            Self::GameChange { id, new, old } => games::change(id, new, old, progress),
            Self::SteamStop => games::stop(progress),
            Self::Look { new, .. } => look::change(new),
            Self::Volume { new, .. } => look::set_volume(*new),
            Self::Autostart { id, on } => autostart::switch(id, *on),
            Self::MoveFiles { folder, moves } => folder::move_files(&folder::check(&folder.to_string_lossy())?, moves),
            Self::UtilityInstall { draft, name } => ai::utility::install(draft, name),
            Self::Unpack { path } => { progress(None, "Распаковываю"); files::unpack_near(path).map(drop) }
            Self::RestartSound => cmd::run(&["systemctl", "--user", "restart", "pipewire.service", "pipewire-pulse.service", "wireplumber.service"]).map(drop),
            Self::Wireless { device, on } => {
                let state = if *on { "on" } else { "off" };
                if device == "wifi" { return cmd::run(&["nmcli", "radio", "wifi", state]).map(drop); }
                if *on { let _ = cmd::run(&["/usr/sbin/rfkill", "unblock", "bluetooth"]); }
                cmd::run(&["bluetoothctl", "power", state]).map(drop)
            }
            Self::MoveToDisk { from, to } => { progress(None, "Копирую и сверяю"); relocate::out(from, to) }
            Self::MoveBack { from, to } => { progress(None, "Копирую и сверяю"); relocate::back(from, to) }
        }
    }
}

fn check_package(package: &str) -> Res<()> {
    let good = package.contains('.') && !package.starts_with(['-', '.']) && package.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    if good { Ok(()) } else { Err(format!("Неверное имя программы: {package}")) }
}

fn flatpak(args: &[&str], progress: Progress) -> Res<()> {
    progress(None, "Работает Flatpak");
    let mut full = vec!["flatpak", args[0], "--user", "--assumeyes", "--noninteractive"];
    full.extend(&args[1..]);
    let mut last = String::new();
    cmd::run_lines(&full, &[], |line| {
        let line = line.trim();
        if !line.is_empty() {
            last = line.into();
            let what = if line.contains("runtime/") { "общие библиотеки" } else { "программу" };
            let text = [("Installing", "Скачиваю"), ("Updating", "Обновляю"), ("Uninstalling", "Удаляю")].iter()
                .find(|(word, _)| line.starts_with(word)).map(|(_, action)| format!("{action} {what}"));
            if let Some(text) = text { progress(None, &text); }
        }
    }).map_err(|error| if last.starts_with("error") || last.starts_with("Error") { last.clone() } else { format!("{error}. Проверьте интернет") })
}

/// Источник Flathub подключается при первом использовании, ключ его подписи лежит в системе.
fn add_flathub() -> Res<()> {
    cmd::run(&["flatpak", "remote-add", "--user", "--if-not-exists", "flathub", "/usr/share/sp-linux/flathub.flatpakrepo"]).map(drop)
}

pub fn refresh(progress: Progress) -> Res<()> {
    if cmd::run(&["flatpak", "--version"]).is_err() { return Ok(()); }
    progress(None, "Обновляю список Flathub");
    add_flathub()?;
    cmd::run(&["flatpak", "update", "--user", "--appstream", "--noninteractive"]).map_err(|e| format!("Flathub недоступен: {e}"))?;
    catalog::build_flathub()
}

pub fn upgrade(progress: Progress) -> Res<()> {
    if installed_flatpaks().is_empty() { return Ok(()); }
    flatpak(&["update"], progress)
}

/// Обновления программ Flathub: номер, название, новая версия
pub fn updates() -> Vec<(String, String, String)> {
    if installed_flatpaks().is_empty() { return vec![]; }
    columns(cmd::run(&["flatpak", "remote-ls", "--user", "--updates", "--app", "--columns=application,name,version"]))
}
fn installed_flatpaks() -> Vec<(String, String, String)> {
    columns(cmd::run(&["flatpak", "list", "--user", "--app", "--columns=application,name,version"]))
}
fn columns(text: Res<String>) -> Vec<(String, String, String)> {
    text.unwrap_or_default().lines().filter(|line| line.contains('\t')).map(|line| {
        let mut parts = line.split('\t').map(|part| part.trim().to_string());
        (parts.next().unwrap_or_default(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default())
    }).collect()
}

/// Права программы Flathub простыми словами
pub fn flathub_rights(package: &str) -> Res<Vec<String>> {
    check_package(package)?;
    let text = cmd::run(&["flatpak", "info", "--user", "--show-permissions", package])
        .or_else(|_| cmd::run(&["flatpak", "remote-info", "--user", "--show-metadata", "flathub", package]))
        .map_err(|_| "Не удалось узнать права: нет связи с Flathub".to_string())?;
    Ok(explain_rights(&text))
}

fn explain_rights(text: &str) -> Vec<String> {
    let list = |key: &str| -> Vec<String> {
        text.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix('=')).unwrap_or("")
            .split(';').filter(|item| !item.is_empty()).map(String::from).collect()
    };
    let mut rights = vec!["Работает в изоляции от системы".to_string()];
    let folders = list("filesystems");
    let base = |item: &String| item.split(':').next().unwrap_or("").to_string();
    if folders.iter().any(|item| base(item) == "host") {
        rights.push("Видит все файлы на компьютере".into());
    } else if folders.iter().any(|item| base(item) == "home") {
        rights.push("Видит все ваши личные файлы".into());
    } else {
        let names: Vec<String> = folders.iter().filter(|item| !item.starts_with('!') && !item.starts_with("xdg-run") && !item.starts_with("xdg-config") && !item.starts_with("/run"))
            .map(|item| match base(item).as_str() {
                "xdg-download" => "Загрузки".into(), "xdg-documents" => "Документы".into(), "xdg-music" => "Музыка".into(),
                "xdg-pictures" => "Изображения".into(), "xdg-videos" => "Видео".into(), "xdg-desktop" => "Рабочий стол".into(), other => other.to_string(),
            }).collect();
        rights.push(if names.is_empty() { "Видит только те файлы, которые вы ей откроете".into() } else { format!("Видит папки: {}", names.join(", ")) });
    }
    rights.push(if list("shared").iter().any(|item| item == "network") { "Есть доступ в интернет".into() } else { "Нет доступа в интернет".into() });
    if list("devices").iter().any(|item| item == "all") { rights.push("Видит камеру, геймпады и другие устройства".into()); }
    if list("sockets").iter().any(|item| item == "pulseaudio") { rights.push("Звук и микрофон".into()); }
    rights
}

// AppImage и архивы: папка программы, ярлык и запись о ней

#[derive(Serialize, Deserialize, Default)]
pub struct Meta {
    pub name: String,
    pub version: String,
    pub source: String,
    /// Утилиту написал ИИ: она всегда запускается в песочнице
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub utility: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub network: bool,
}

fn data_home() -> PathBuf {
    std::env::var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|_| Path::new(&std::env::var("HOME").unwrap_or_default()).join(".local/share"))
}
pub fn apps_folder() -> PathBuf {
    data_home().join("sp-apps")
}
pub fn shortcut(id: &str) -> PathBuf {
    data_home().join(format!("applications/sp-app-{id}.desktop"))
}

/// Имя папки из названия программы
pub fn slug(name: &str) -> String {
    let text: String = name.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    let text = text.split('-').filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-");
    if text.is_empty() { "program".into() } else { text }
}

pub fn read_meta(id: &str) -> Option<Meta> {
    serde_json::from_str(&fs::read_to_string(apps_folder().join(id).join("info.json")).ok()?).ok()
}

fn install_file(path: &str, sha256: &str, name: &str, program: &str, progress: Progress) -> Res<()> {
    progress(None, "Проверяю файл");
    let report = files::inspect(path)?;
    if report.sha256 != sha256 { return Err("Файл изменился после проверки. Откройте его ещё раз".into()); }
    if !report.problem.is_empty() { return Err(report.problem); }
    let id = slug(name);
    progress(None, "Распаковываю");
    let temp = files::Temp::new(&apps_folder())?;
    let new = temp.0.join("app");
    let folder = new.join("files");
    fs::create_dir_all(&new).map_err(|e| e.to_string())?;
    let program = match report.kind {
        "appimage" => {
            files::unsquash(path, files::appimage_layout(Path::new(path))?.0, &folder, &[])?;
            "AppRun".to_string()
        }
        "archive" if report.programs.iter().any(|item| item == program) => {
            fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            files::unpack(path, &folder)?;
            program.trim_start_matches("./").to_string()
        }
        _ => return Err("Выберите, какую программу из архива запускать".into()),
    };
    if !folder.join(&program).exists() { return Err("Внутри нет программы, которую нужно запускать".into()); }
    let meta = Meta { name: name.into(), version: report.version, source: files::file_name(path).into(), ..Meta::default() };
    fs::write(new.join("info.json"), serde_json::to_string(&meta).unwrap()).map_err(|e| e.to_string())?;

    let place = apps_folder().join(&id);
    let text = make_shortcut(name, &report.summary, &folder, &place.join("files"), &program);
    // Прежняя версия уходит только теперь, когда новая полностью готова
    if place.exists() { fs::remove_dir_all(&place).map_err(|e| format!("Не удалось убрать прежнюю версию: {e}"))?; }
    fs::rename(&new, &place).map_err(|e| e.to_string())?;
    let file = shortcut(&id);
    fs::create_dir_all(file.parent().unwrap()).and_then(|()| fs::write(&file, text)).map_err(|e| format!("Не удалось создать ярлык: {e}"))
}

/// Готовый ярлык программы с нашим путём, а если его нет, то новый.
fn make_shortcut(name: &str, summary: &str, folder: &Path, place: &Path, program: &str) -> String {
    let quoted = format!("\"{}\"", place.join(program).to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"").replace('`', "\\`").replace('$', "\\$").replace('%', "%%"));
    let root = folder.join(program).parent().unwrap_or(folder).to_path_buf();
    let own = files::find_desktop(&root).or_else(|| files::find_desktop(folder));
    let icon = icon(&root, own.as_deref().and_then(|text| files::desktop_value(text, "Icon")).as_deref())
        .and_then(|path| Some(place.join(path.strip_prefix(folder).ok()?).to_string_lossy().into_owned()));
    let Some(own) = own else {
        let one_line = |text: &str| text.replace(['\n', '\r'], " ");
        return format!("[Desktop Entry]\nType=Application\nName={}\nComment={}\nExec={quoted}\n{}", one_line(name), one_line(summary),
            icon.map_or(String::new(), |icon| format!("Icon={icon}\n")));
    };
    own.lines().filter(|line| !line.starts_with("TryExec")).map(|line| {
        if let Some(command) = line.strip_prefix("Exec=") {
            // Аргументы вроде %U оставляем, саму программу заменяем на нашу
            let args = command.split_once(' ').map_or("", |(_, args)| args);
            format!("Exec={quoted} {args}")
        } else if line.starts_with("Icon=") {
            icon.as_ref().map_or(line.into(), |icon| format!("Icon={icon}"))
        } else { line.into() }
    }).collect::<Vec<String>>().join("\n") + "\n"
}

fn icon(folder: &Path, name: Option<&str>) -> Option<PathBuf> {
    let named = name.into_iter().flat_map(|name| ["png", "svg"].map(|kind| folder.join(format!("{name}.{kind}")))).find(|path| path.is_file());
    named.or_else(|| Some(folder.join(".DirIcon")).filter(|path| path.is_file())).or_else(|| {
        // Самая крупная картинка рядом с программой
        fs::read_dir(folder).ok()?.flatten().map(|item| item.path())
            .filter(|path| path.extension().is_some_and(|e| e == "png" || e == "svg"))
            .max_by_key(|path| fs::metadata(path).map_or(0, |m| m.len()))
    })
}

fn remove_file(id: &str) -> Res<()> {
    if id.is_empty() || id.contains('/') || id.starts_with('.') || read_meta(id).is_none() { return Err("Нет такой программы".into()); }
    let _ = fs::remove_file(shortcut(id));
    fs::remove_dir_all(apps_folder().join(id)).map_err(|e| format!("Не удалось удалить: {e}"))
}

#[derive(Serialize)]
pub struct Installed {
    pub name: String,
    pub version: String,
    pub icon: String,
    /// debian, flathub или file
    pub from: &'static str,
    /// Готовое действие удаления
    pub remove: serde_json::Value,
    /// Имя ярлыка, чтобы программу можно было открыть
    pub entry: String,
}

/// Всё, у чего есть ярлык. Служебные пакеты здесь ни к чему.
pub fn installed() -> Vec<Installed> {
    let mut all = vec![];
    for (package, name, version) in installed_flatpaks() {
        all.push(Installed {
            icon: package.clone(), entry: package.clone(), version, from: "flathub",
            remove: serde_json::to_value(Local::FlathubRemove { package, name: name.clone() }).unwrap(), name,
        });
    }
    for item in fs::read_dir(apps_folder()).into_iter().flatten().flatten() {
        let id = item.file_name().to_string_lossy().into_owned();
        let Some(meta) = read_meta(&id) else { continue };
        let icon = fs::read_to_string(shortcut(&id)).ok().and_then(|text| files::desktop_value(&text, "Icon")).unwrap_or_default();
        all.push(Installed {
            name: meta.name, version: meta.version, icon, from: if meta.utility { "ai" } else { "file" }, entry: format!("sp-app-{id}"),
            remove: serde_json::to_value(Local::FileRemove { id }).unwrap(),
        });
    }
    all.extend(debian_programs());
    all.sort_by_key(|item| item.name.to_lowercase());
    all
}

fn debian_programs() -> Vec<Installed> {
    let folder = "/usr/share/applications";
    let visible: Vec<(String, String)> = fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|item| {
        let path = item.path().to_str()?.to_string();
        let id = path.strip_suffix(".desktop")?.rsplit('/').next()?.to_string();
        // Наш ярлык с тем же именем важнее: там понятное название или пометка «не показывать»
        let text = fs::read_to_string(format!("/usr/share/sp-linux/applications/{id}.desktop")).or_else(|_| fs::read_to_string(&path)).ok()?;
        (files::desktop_value(&text, "NoDisplay").as_deref() != Some("true") && files::desktop_value(&text, "Hidden").as_deref() != Some("true")).then_some((path, text))
    }).collect();
    if visible.is_empty() { return vec![]; }
    let mut args = vec!["dpkg-query", "--search"];
    args.extend(visible.iter().map(|(path, _)| path.as_str()));
    // Ярлык без пакета даёт ошибку, но остальные ответы при этом верные
    let owners = std::process::Command::new(args[0]).args(&args[1..]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let versions = crate::apt::installed();
    let mut seen = std::collections::HashSet::new();
    let mut all: Vec<(String, Installed)> = visible.into_iter().filter_map(|(path, text)| {
        let package = owners.lines().find_map(|line| line.strip_suffix(&format!(": {path}")))?.split([',', ':']).next()?.to_string();
        // Части самой системы удалить нельзя, поэтому и не показываем
        if package.starts_with("sp-") || !seen.insert(package.clone()) { return None; }
        Some((package.clone(), Installed {
            name: files::desktop_value(&text, "Name")?,
            version: versions.get(&package).cloned().unwrap_or_default(),
            icon: files::desktop_value(&text, "Icon").unwrap_or_default(),
            entry: path.rsplit('/').next()?.trim_end_matches(".desktop").into(),
            from: "debian",
            remove: serde_json::json!({ "do": "remove", "package": package }),
        }))
    }).collect();
    let origins = crate::apt::origins(&all.iter().map(|(package, _)| package.as_str()).collect::<Vec<_>>());
    for (package, item) in &mut all {
        item.from = match origins.get(package) { None => "deb", Some(true) => "debian", Some(false) => "other" };
    }
    all.into_iter().map(|(_, item)| item).collect()
}

/// Выполнить и записать в личный журнал
pub fn perform(action: &Local, progress: Progress) -> Res<()> {
    // Название и отмену узнаём заранее: после удаления спросить уже не у кого
    let (title, undo) = (action.title(), action.undo().map(|undo| serde_json::to_value(undo).unwrap()));
    let result = action.execute(progress);
    let user = std::env::var("USER").unwrap_or_default();
    journal::write(&journal::personal(), &journal::Entry::new(&user, title, undo, &result))?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(slug("Мой Редактор 2.0"), "мой-редактор-2-0");
        assert_eq!(slug("../../etc"), "etc");
        assert_eq!(slug("///"), "program");
    }

    #[test]
    fn shortcut_points_to_our_copy() {
        let temp = files::Temp::new(&std::env::temp_dir()).unwrap();
        fs::write(temp.0.join("a.desktop"), "[Desktop Entry]\nName=A\nExec=a --flag %U\nTryExec=a\nIcon=a\n[Desktop Action new]\nExec=a --new\n").unwrap();
        fs::write(temp.0.join("a.png"), "x").unwrap();
        let text = make_shortcut("A", "", &temp.0, Path::new("/home/me/100% $x"), "AppRun");
        assert!(text.contains("Exec=\"/home/me/100%% \\$x/AppRun\" --flag %U"), "{text}");
        assert!(text.contains("Exec=\"/home/me/100%% \\$x/AppRun\" --new"));
        assert!(text.contains("Icon=/home/me/100% $x/a.png"));
        assert!(!text.contains("TryExec"));
    }

    #[test]
    fn rights_in_plain_words() {
        let rights = explain_rights("[Context]\nshared=network;ipc;\nsockets=x11;pulseaudio;\ndevices=dri;\nfilesystems=xdg-download;xdg-run/pipewire-0;\n");
        assert_eq!(rights[1..], ["Видит папки: Загрузки", "Есть доступ в интернет", "Звук и микрофон"]);
        assert!(explain_rights("filesystems=host;").contains(&"Видит все файлы на компьютере".to_string()));
    }
}

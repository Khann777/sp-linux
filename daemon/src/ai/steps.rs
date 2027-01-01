//! Полный список того, что помощник может предложить. Названия и подробности для карточки
//! считает сама система, а не модель: человек соглашается на то, что действительно произойдёт.
use super::agents::{self, Task};
use super::rules::Limit;
use crate::action::Action;
use crate::games::Choice;
use crate::relocate;
use crate::local::Local;
use crate::look::{self, Look};
use crate::{Progress, Res, apt, autostart, bus, catalog, folder, local};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Step {
    Install { package: String },
    Remove { package: String },
    FlathubInstall { package: String },
    FlathubRemove { package: String },
    Upgrade {},
    Snapshot { note: String },
    Keyboard { layouts: String },
    Look(Look),
    Volume { percent: u8 },
    Autostart { id: String, on: bool },
    Files { folder: String, moves: Vec<folder::Move> },
    Agent { task: String, folders: Vec<String> },
    Restart { service: String },
    Wireless { device: String, on: bool },
    Game { game: String, proton: String, options: String },
    MoveToDisk { path: String, to: String },
    Rollback { id: String },
}

pub enum Work { System(Action), Own(Local), Agent(Task) }

pub struct Ready {
    pub kind: &'static str,
    pub title: String,
    pub details: Vec<String>,
    pub work: Work,
    pub undo: Option<Value>,
}

/// Описание для модели
pub fn schema() -> Value {
    let step = |name: &str, about: &str, fields: Value| {
        let mut properties = fields.as_object().unwrap().clone();
        let required: Vec<String> = std::iter::once("do".to_string()).chain(properties.keys().filter(|_| name != "look").cloned()).collect();
        properties.insert("do".into(), json!({ "const": name }));
        json!({ "type": "object", "description": about, "properties": properties, "required": required, "additionalProperties": false })
    };
    let text = |about: &str| json!({ "type": "string", "description": about });
    json!({ "anyOf": [
        step("install", "Установить пакет Debian. Точное имя возьми из find_programs", json!({ "package": text("имя пакета") })),
        step("remove", "Удалить пакет Debian", json!({ "package": text("имя пакета") })),
        step("flathub-install", "Установить программу из Flathub, она работает в изоляции", json!({ "package": text("номер вида org.gimp.GIMP из find_programs") })),
        step("flathub-remove", "Удалить программу Flathub", json!({ "package": text("номер программы") })),
        step("upgrade", "Обновить все пакеты Debian и SP Linux. Снимок перед этим делается сам", json!({})),
        step("snapshot", "Сделать снимок системы, к нему можно вернуться", json!({ "note": text("подпись, до 80 знаков") })),
        step("keyboard", "Раскладки клавиатуры для всей системы, переключение Alt+Shift", json!({ "layouts": text("через запятую, например us,ru") })),
        step("look", "Вид рабочего стола. Указывай только то, что меняешь", json!({
            "dark": { "type": "boolean" }, "accent": { "enum": ["orange", "blue", "green", "pink"] },
            "text_size": { "enum": [13, 14, 16, 18], "description": "14 - обычный" },
            "quiet": { "type": "boolean", "description": "не показывать всплывающие уведомления" } })),
        step("volume", "Громкость звука", json!({ "percent": { "type": "integer", "minimum": 0, "maximum": 100 } })),
        step("autostart", "Запускать ли программу вместе с системой", json!({ "id": text("из списка autostart"), "on": { "type": "boolean" } })),
        step("files", "Перенести или переименовать файлы внутри одной папки. Удалять нельзя", json!({
            "folder": text("полный путь"),
            "moves": { "type": "array", "items": { "type": "object", "properties": { "from": text("имя внутри папки"), "to": text("новое имя или подпапка/имя") }, "required": ["from", "to"], "additionalProperties": false } } })),
        step("agent", "Долгое задание, которое не сделать остальными шагами: отдельный агент Claude Code в песочнице, с терминалом и интернетом, без прав администратора. Работает в фоне", json!({
            "task": text("задание целиком, агент не видит этот разговор"),
            "folders": { "type": "array", "items": { "type": "string" }, "description": "папки человека, которые ему нужны; можно пустой список" } })),
        step("restart", "Перезапустить службу, если звук, сеть или Bluetooth зависли", json!({ "service": { "enum": ["sound", "network", "bluetooth"] } })),
        step("wireless", "Включить или выключить Wi-Fi или Bluetooth", json!({ "device": { "enum": ["wifi", "bluetooth"] }, "on": { "type": "boolean" } })),
        step("game", "Версия Proton и параметры запуска игры Steam. Steam при этом закроется. Передай оба значения, даже неизменное", json!({
            "game": text("номер игры из games"), "proton": text("номер версии из games или пустая строка - решает Steam"), "options": text("параметры запуска целиком") })),
        step("move-to-disk", "Перенести папку или большой файл на другой диск. На старом месте останется ярлык, программы найдут всё по прежнему пути", json!({
            "path": text("что перенести"), "to": text("папка на другом диске") })),
        step("rollback", "Вернуть всю систему к снимку после перезагрузки. Личные файлы не трогает", json!({ "id": text("номер из snapshots") }))
    ] })
}

pub const KEYBOARD_OPTIONS: &str = "grp:alt_shift_toggle";

fn plan(args: &[&str], title: &str) -> Res<Vec<String>> {
    let plan = apt::plan(args)?;
    let names = |list: Vec<String>| {
        let more = list.len().saturating_sub(12);
        list[..list.len().min(12)].join(", ") + &if more > 0 { format!(" и ещё {more}") } else { String::new() }
    };
    let mut lines = vec![];
    if !plan.install.is_empty() { lines.push(format!("Поставит: {}", names(plan.install.into_iter().map(|c| c.name).collect()))); }
    if !plan.upgrade.is_empty() { lines.push(format!("Обновит пакетов: {}", plan.upgrade.len())); }
    if !plan.remove.is_empty() { lines.push(format!("Удалит: {}", names(plan.remove))); }
    if !plan.download.is_empty() && plan.download != "0 B" { lines.push(format!("Скачает: {}", plan.download)); }
    if plan.reboot { lines.push("Понадобится перезагрузка".into()); }
    if lines.is_empty() { Err(format!("{title}: менять нечего, уже сделано")) } else { Ok(lines) }
}

fn or_steam(proton: &str) -> &str { if proton.is_empty() { "решает Steam" } else { proton } }

fn flathub_name(package: &str) -> Option<String> {
    catalog::search(package, 20).into_iter().find(|found| found.sources.iter().any(|source| source.from == "flathub" && source.package == package)).map(|found| found.name)
}

impl Step {
    /// Проверить и подготовить к показу. Здесь ещё ничего не меняется
    pub fn prepare(&self) -> Res<Ready> {
        let (kind, details, work) = match self {
            Self::Install { package } => {
                apt::check_name(package)?;
                let mut lines = vec![];
                // apt понимает и то, чего нет в обычных источниках; человеку важно, кто сделал программу
                if apt::origins(&[package]).get(package) != Some(&true) { lines.push("Источник: не Debian".to_string()); }
                lines.extend(plan(&["install", package], package)?);
                ("install", lines, Work::System(Action::Install { package: package.clone() }))
            }
            Self::Remove { package } => {
                apt::check_name(package)?;
                if !apt::installed().contains_key(package) { return Err(format!("Пакет {package} не установлен")); }
                ("remove", plan(&["--autoremove", "remove", package], package)?, Work::System(Action::Remove { package: package.clone() }))
            }
            Self::FlathubInstall { package } => {
                let name = flathub_name(package).ok_or_else(|| format!("В Flathub нет программы {package}"))?;
                if catalog::flathub_installed(package) { return Err(format!("{name} уже установлена")); }
                let mut lines = vec!["Ставится только для вас, пароль не нужен".to_string()];
                lines.extend(local::flathub_rights(package).unwrap_or_else(|error| vec![error]));
                ("flathub-install", lines, Work::Own(Local::FlathubInstall { package: package.clone(), name }))
            }
            Self::FlathubRemove { package } => {
                let found = local::installed().into_iter().find(|item| item.from == "flathub" && item.entry == *package).ok_or_else(|| format!("Программа {package} не установлена"))?;
                ("flathub-remove", vec!["Личные данные программы останутся".into()], Work::Own(Local::FlathubRemove { package: package.clone(), name: found.name }))
            }
            Self::Upgrade {} => {
                let mut lines = vec!["Перед обновлением сделает снимок, к нему можно вернуться".to_string()];
                lines.extend(plan(&["--autoremove", "full-upgrade"], "Обновление")?);
                ("upgrade", lines, Work::System(Action::Upgrade))
            }
            Self::Snapshot { note } => ("snapshot", vec!["Личные файлы в снимок не входят".into()], Work::System(Action::SnapshotCreate { note: note.clone() })),
            Self::Keyboard { layouts } => ("keyboard", vec!["Для всей системы и экрана входа. Переключение: Alt + Shift".into()],
                Work::System(Action::Keyboard { layouts: layouts.clone(), options: KEYBOARD_OPTIONS.into() })),
            Self::Look(new) => {
                new.check()?;
                ("look", vec![], Work::Own(Local::Look { new: new.clone(), old: look::before(new)? }))
            }
            Self::Volume { percent } if *percent > 100 => return Err("Громкость бывает от 0 до 100".into()),
            Self::Volume { percent } => {
                let old = look::volume()?;
                ("volume", vec![format!("Сейчас {old}%")], Work::Own(Local::Volume { new: *percent, old }))
            }
            Self::Autostart { id, on } => {
                let item = autostart::list().into_iter().find(|item| item.id == *id).ok_or("Такой программы нет в автозапуске")?;
                if item.on == *on { return Err(format!("{}: уже так", item.name)); }
                ("autostart", vec![], Work::Own(Local::Autostart { id: id.clone(), on: *on }))
            }
            Self::Files { folder, moves } => {
                let folder = folder::check(folder)?;
                folder::check_moves(&folder, moves)?;
                ("files", moves.iter().map(|item| format!("{} → {}", item.from, item.to)).collect(), Work::Own(Local::MoveFiles { folder, moves: moves.clone() }))
            }
            Self::Agent { task, folders } => {
                let task = Task { task: task.clone(), folders: folders.clone() };
                let folders = task.check()?;
                ("agent", agents::describe(&task, &folders), Work::Agent(task))
            }
            Self::Restart { service } => match service.as_str() {
                "sound" => ("restart", vec!["Звук пропадёт на секунду".into()], Work::Own(Local::RestartSound)),
                "network" | "bluetooth" => ("restart", vec!["Связь пропадёт на несколько секунд".into()], Work::System(Action::Restart { service: service.clone() })),
                _ => return Err("Перезапустить можно sound, network или bluetooth".into()),
            },
            Self::Wireless { device, on } => {
                if device != "wifi" && device != "bluetooth" { return Err("Можно wifi или bluetooth".into()); }
                ("wireless", vec![], Work::Own(Local::Wireless { device: device.clone(), on: *on }))
            }
            Self::Game { game, proton, options } => {
                let found = crate::games::library().games.into_iter().find(|item| item.id == *game).ok_or("Такой игры нет в Steam")?;
                let old = Choice { proton: found.proton, options: found.options };
                let new = Choice { proton: proton.clone(), options: options.clone() };
                if old == new { return Err(format!("{}: уже так", found.name)); }
                let mut lines = vec!["Steam закроется и откроется заново".to_string()];
                if old.proton != new.proton { lines.push(format!("Proton: {} → {}", or_steam(&old.proton), or_steam(&new.proton))); }
                if old.options != new.options { lines.push(format!("Параметры запуска: «{}» → «{}»", old.options, new.options)); }
                ("game", lines, Work::Own(Local::GameChange { id: game.clone(), new, old }))
            }
            Self::MoveToDisk { path, to } => {
                let (from, to) = relocate::check(path, to)?;
                ("move-to-disk", vec![format!("{} → {}", folder::show(&from), folder::show(&to)), format!("Размер: {} МБ", relocate::size(&from) / (1024 * 1024)),
                    "Сначала копия и сверка, только потом освобождается старое место".into()], Work::Own(Local::MoveToDisk { from, to }))
            }
            Self::Rollback { id } => {
                crate::snapshots::check_id(id)?;
                ("rollback", vec!["Сработает после перезагрузки. Личные файлы не изменятся".into()], Work::System(Action::Rollback { id: id.clone() }))
            }
        };
        Ok(Ready::new(kind, details, work))
    }
}

/// Раскладки служба меняет без возможности узнать прежние, поэтому запоминаем их здесь
fn old_keyboard() -> Option<Value> {
    let text = std::fs::read_to_string("/etc/default/keyboard").ok()?;
    let value = |key: &str| text.lines().find_map(|line| line.trim().strip_prefix(key)?.strip_prefix('=')).map(|v| v.trim_matches('"').to_string()).unwrap_or_default();
    let (layouts, options) = (value("XKBLAYOUT"), value("XKBOPTIONS"));
    crate::users::check_keyboard(&layouts, &options).ok()?;
    serde_json::to_value(Action::Keyboard { layouts, options }).ok()
}

impl Ready {
    pub fn new(kind: &'static str, details: Vec<String>, work: Work) -> Self {
        let (title, undo) = match &work {
            Work::System(action) => (action.title(), match action { Action::Keyboard { .. } => old_keyboard(), _ => action.undo().map(|a| serde_json::to_value(a).unwrap()) }),
            Work::Own(action) => (action.title(), action.undo().map(|a| serde_json::to_value(a).unwrap())),
            Work::Agent(_) => ("Запустить агента".into(), None),
        };
        Self { kind, title, details, work, undo }
    }
    pub fn limit(&self) -> Limit { super::rules::limit(self.kind) }
    pub fn check(&self) -> Res<()> {
        match &self.work { Work::System(action) => action.check(&std::env::var("USER").unwrap_or_default()), Work::Own(_) | Work::Agent(_) => Ok(()) }
    }
    pub fn run(&self, progress: Progress) -> Res<()> {
        match &self.work { Work::System(action) => bus::ask_daemon(action, progress), Work::Own(action) => local::perform(action, progress), Work::Agent(task) => agents::start(task).map(drop) }
    }
}

/// Выполнить сохранённое обратное действие
pub fn undo(action: &Value, progress: Progress) -> Res<()> {
    if let Ok(action) = serde_json::from_value::<Local>(action.clone()) { return local::perform(&action, progress); }
    bus::ask_daemon(&serde_json::from_value(action.clone()).map_err(|_| "Такого действия нет".to_string())?, progress)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(text: &str) -> Result<Step, serde_json::Error> { serde_json::from_str(text) }

    #[test]
    fn only_listed_steps() {
        assert!(step(r#"{"do":"look","dark":true}"#).is_ok());
        for bad in [r#"{"do":"run","command":"id"}"#, r#"{"do":"user-add","login":"x"}"#, r#"{"do":"user-remove","login":"x"}"#, r#"{"do":"install-file","path":"/x.deb"}"#,
            r#"{"do":"ai-remove"}"#, r#"{"do":"install","package":"gimp","yes":true}"#] { assert!(step(bad).is_err(), "{bad}"); }
    }

    #[test]
    fn every_step_in_schema_is_understood() {
        let schema = schema();
        let names: Vec<&str> = schema["anyOf"].as_array().unwrap().iter().map(|s| s["properties"]["do"]["const"].as_str().unwrap()).collect();
        assert_eq!(names.len(), 17);
        for name in names {
            let error = serde_json::from_value::<Step>(json!({ "do": name, "лишнее": 1 })).unwrap_err().to_string();
            assert!(!error.contains("unknown variant"), "{name}: {error}");
        }
    }
}

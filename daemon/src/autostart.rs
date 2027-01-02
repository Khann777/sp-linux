//! Автозапуск: программы, которые стартуют вместе с рабочим столом. Обычные ярлыки
//! в /etc/xdg/autostart (от пакетов) и ~/.config/autostart (личные, они важнее).
use crate::{Res, files::desktop_value};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Debug)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub comment: String,
    pub icon: String,
    pub on: bool,
    /// Добавил сам человек, а не пакет
    pub own: bool,
}

const SYSTEM: &str = "/etc/xdg/autostart";

fn personal() -> PathBuf {
    std::env::var("XDG_CONFIG_HOME").map(PathBuf::from)
        .unwrap_or_else(|_| Path::new(&std::env::var("HOME").unwrap_or_default()).join(".config")).join("autostart")
}

fn read(folder: &Path) -> BTreeMap<String, String> {
    fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|item| {
        let id = item.file_name().to_str()?.strip_suffix(".desktop")?.to_string();
        Some((id, fs::read_to_string(item.path()).ok()?))
    }).collect()
}

/// Ярлыки, предназначенные только для GNOME, KDE и других рабочих столов, у нас не запускаются
fn for_us(text: &str) -> bool {
    let has = |key| desktop_value(text, key).map(|list| list.split(';').any(|name| name == "Hyprland"));
    has("OnlyShowIn") != Some(false) && has("NotShowIn") != Some(true)
}

fn collect(system: BTreeMap<String, String>, own: BTreeMap<String, String>) -> Vec<Item> {
    let mut all: Vec<Item> = system.keys().chain(own.keys().filter(|id| !system.contains_key(*id))).filter_map(|id| {
        let text = own.get(id).or(system.get(id))?;
        // У выключенного личного файла может не быть названия, тогда оно из пакета
        let value = |key| desktop_value(text, key).or_else(|| desktop_value(system.get(id)?, key)).unwrap_or_default();
        if !for_us(system.get(id).unwrap_or(text)) { return None; }
        let name = value("Name");
        Some(Item {
            name: if name.is_empty() { id.clone() } else { name },
            comment: value("Comment"),
            icon: value("Icon"),
            on: desktop_value(text, "Hidden").as_deref() != Some("true"),
            own: !system.contains_key(id),
            id: id.clone(),
        })
    }).collect();
    all.sort_by_key(|item| item.name.to_lowercase());
    all
}

pub fn list() -> Vec<Item> {
    let mut all = collect(read(Path::new(SYSTEM)), read(&personal()));
    // Для программ с непонятными английскими названиями у нас есть свои
    for item in all.iter_mut().filter(|item| !item.own) {
        let Ok(text) = fs::read_to_string(format!("/usr/share/sp-linux/applications/{}.desktop", item.id)) else { continue };
        let ours = |key, old: &String| desktop_value(&text, key).unwrap_or_else(|| old.clone());
        (item.name, item.comment, item.icon) = (ours("Name", &item.name), ours("Comment", &item.comment), ours("Icon", &item.icon));
    }
    all
}

fn file(id: &str) -> Res<PathBuf> {
    if id.is_empty() || id.contains('/') || id.starts_with('.') { return Err("Нет такой программы".into()); }
    Ok(personal().join(format!("{id}.desktop")))
}

fn hidden(text: &str, hide: bool) -> String {
    let mut lines: Vec<&str> = text.lines().filter(|line| !line.starts_with("Hidden=")).collect();
    let place = lines.iter().position(|line| line.trim() == "[Desktop Entry]").map_or(0, |index| index + 1);
    if hide { lines.insert(place, "Hidden=true"); }
    lines.join("\n") + "\n"
}

pub fn switch(id: &str, on: bool) -> Res<()> {
    let target = file(id)?;
    let text = fs::read_to_string(&target).or_else(|_| fs::read_to_string(format!("{SYSTEM}/{id}.desktop"))).map_err(|_| "Нет такой программы".to_string())?;
    save(&target, &hidden(&text, !on))
}

/// Файл ярлыка по его имени, личные важнее
pub fn shortcut(id: &str) -> Option<PathBuf> {
    let folders = std::env::var("XDG_DATA_DIRS").unwrap_or("/usr/local/share:/usr/share".into());
    let home = std::env::var("HOME").unwrap_or_default() + "/.local/share";
    std::iter::once(home.as_str()).chain(folders.split(':')).map(|folder| PathBuf::from(format!("{folder}/applications/{id}.desktop"))).find(|path| path.is_file())
}

/// Добавить программу по имени её ярлыка
pub fn add(id: &str) -> Res<()> {
    let target = file(id)?;
    let text = shortcut(id).and_then(|path| fs::read_to_string(path).ok()).ok_or("Нет ярлыка этой программы")?;
    save(&target, &hidden(&text, false))
}

pub fn remove(id: &str) -> Res<()> {
    fs::remove_file(file(id)?).map_err(|e| e.to_string())
}

fn save(target: &Path, text: &str) -> Res<()> {
    fs::create_dir_all(target.parent().unwrap()).and_then(|()| fs::write(target, text)).map_err(|e| format!("Не удалось сохранить: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_file_wins() {
        let system = BTreeMap::from([
            ("a".to_string(), "[Desktop Entry]\nName=A\n".to_string()),
            ("gnome".to_string(), "[Desktop Entry]\nName=G\nOnlyShowIn=GNOME;\n".to_string()),
        ]);
        let own = BTreeMap::from([("a".to_string(), hidden(&system["a"], true)), ("b".to_string(), "[Desktop Entry]\nName=B\n".to_string())]);
        let all = collect(system, own);
        assert_eq!(all.iter().map(|i| (i.id.as_str(), i.on, i.own)).collect::<Vec<_>>(), [("a", false, false), ("b", true, true)]);
        assert_eq!(hidden(&hidden("[Desktop Entry]\nName=A\n", true), false), "[Desktop Entry]\nName=A\n");
    }
}

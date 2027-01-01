//! Вид рабочего стола и громкость. Вид лежит в ~/.config/sp-linux/shell.json, оболочка следит за файлом сама.
use crate::{Res, ai, cmd};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// Пустое поле не меняем
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_size: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quiet: Option<bool>,
}

const ACCENTS: &[(&str, &str)] = &[("orange", "оранжевый"), ("blue", "синий"), ("green", "зелёный"), ("pink", "розовый")];
const SIZES: &[(u8, &str)] = &[(13, "мелкий"), (14, "обычный"), (16, "крупный"), (18, "очень крупный")];

impl Look {
    pub fn check(&self) -> Res<()> {
        if *self == Self::default() { return Err("Не указано, что менять".into()); }
        if self.accent.as_ref().is_some_and(|name| !ACCENTS.iter().any(|(id, _)| id == name)) { return Err("Нет такого цвета".into()); }
        if self.text_size.is_some_and(|size| !SIZES.iter().any(|(id, _)| *id == size)) { return Err("Нет такого размера текста".into()); }
        Ok(())
    }
    pub fn title(&self) -> String {
        let accent = self.accent.as_ref().and_then(|name| ACCENTS.iter().find(|(id, _)| id == name));
        let size = self.text_size.and_then(|size| SIZES.iter().find(|(id, _)| *id == size));
        let parts: Vec<String> = [
            self.dark.map(|dark| if dark { "тёмная тема".into() } else { "светлая тема".into() }),
            accent.map(|(_, name)| format!("цвет {name}")),
            size.map(|(_, name)| format!("текст {name}")),
            self.quiet.map(|quiet| if quiet { "уведомления не всплывают".into() } else { "уведомления всплывают".into() }),
        ].into_iter().flatten().collect();
        format!("Вид: {}", parts.join(", "))
    }
}

fn file() -> std::path::PathBuf { ai::config_dir().join("shell.json") }
fn read() -> Res<Map<String, Value>> {
    match std::fs::read_to_string(file()) {
        Ok(text) => serde_json::from_str(&text).map_err(|_| "Файл shell.json повреждён, ничего не изменено".into()),
        Err(_) => Ok(Map::new()),
    }
}

pub fn current() -> Res<Look> {
    let all = read()?;
    Ok(Look {
        dark: Some(all.get("dark").and_then(Value::as_bool).unwrap_or(true)),
        accent: Some(all.get("accent").and_then(Value::as_str).unwrap_or("orange").into()),
        text_size: Some(all.get("textSize").and_then(Value::as_u64).unwrap_or(14) as u8),
        quiet: Some(all.get("quiet").and_then(Value::as_bool).unwrap_or(false)),
    })
}

/// Прежние значения только тех полей, которые собираемся менять
pub fn before(new: &Look) -> Res<Look> {
    let now = current()?;
    Ok(Look {
        dark: now.dark.filter(|_| new.dark.is_some()),
        accent: now.accent.filter(|_| new.accent.is_some()),
        text_size: now.text_size.filter(|_| new.text_size.is_some()),
        quiet: now.quiet.filter(|_| new.quiet.is_some()),
    })
}

pub fn change(new: &Look) -> Res<()> {
    new.check()?;
    let mut all = read()?;
    for (key, value) in [("dark", new.dark.map(|v| json!(v))), ("accent", new.accent.as_ref().map(|v| json!(v))),
        ("textSize", new.text_size.map(|v| json!(v))), ("quiet", new.quiet.map(|v| json!(v)))] {
        if let Some(value) = value { all.insert(key.into(), value); }
    }
    ai::save(&file(), &(serde_json::to_string_pretty(&all).unwrap() + "\n"))
}

const SINK: &str = "@DEFAULT_AUDIO_SINK@";
pub fn volume() -> Res<u8> {
    let text = cmd::run(&["wpctl", "get-volume", SINK]).map_err(|_| "Нет устройства для звука".to_string())?;
    text.split_whitespace().nth(1).and_then(|part| part.parse::<f32>().ok()).map(|value| (value * 100.0).round() as u8).ok_or_else(|| "Нет устройства для звука".into())
}
pub fn set_volume(percent: u8) -> Res<()> {
    if percent > 100 { return Err("Громкость бывает от 0 до 100".into()); }
    cmd::run(&["wpctl", "set-volume", SINK, &format!("{percent}%")]).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_values() {
        let look = |text: &str| serde_json::from_str::<Look>(text).map_err(|e| e.to_string()).and_then(|look| look.check().map(|()| look.title()));
        assert_eq!(look(r#"{"dark":false,"text_size":16}"#).unwrap(), "Вид: светлая тема, текст крупный");
        for bad in [r#"{}"#, r#"{"accent":"red; rm"}"#, r#"{"text_size":90}"#, r#"{"pinned":[]}"#] { assert!(look(bad).is_err(), "{bad}"); }
    }
}

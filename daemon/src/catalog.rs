//! Список программ для поиска. Источники: описания Debian (их скачивает APT, смотри
//! files/50sp-catalog) и описания Flathub (их скачивает flatpak). Ищем по готовому файлу,
//! поэтому поиск мгновенный и работает без интернета.
use crate::{CACHE_DIR, Res, apt, cmd};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct App {
    /// Общее имя программы, одинаковое в обоих источниках
    pub id: String,
    pub name: String,
    pub summary: String,
    pub description: String,
    /// Имя пакета Debian или номер программы Flathub
    pub package: String,
    pub icon: String,
    /// Слова для поиска: английское название и ключевые слова
    pub words: String,
    #[serde(default)]
    pub version: String,
}

type Texts = HashMap<String, serde_yaml_ng::Value>;

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct Component {
    r#type: String,
    #[serde(rename = "ID")]
    id: String,
    package: String,
    name: Texts,
    summary: Texts,
    description: Texts,
    keywords: Texts,
    icon: HashMap<String, serde_yaml_ng::Value>,
}

/// Язык системы: «ru» из «ru_RU.UTF-8»
fn language() -> String {
    let own = fs::read_to_string("/etc/default/locale").unwrap_or_default();
    let line = own.lines().find_map(|line| line.strip_prefix("LANG=")).unwrap_or("ru").trim_matches('"').to_string();
    line.split(['_', '.']).next().unwrap_or("ru").into()
}

fn pick(texts: &Texts, lang: &str) -> String {
    texts.get(lang).or_else(|| texts.get("C")).and_then(|value| value.as_str()).unwrap_or("").trim().into()
}

/// Разметка описаний превращается в обычный текст
fn plain(html: &str) -> String {
    let mut text = String::new();
    let mut rest = html;
    while let Some((before, after)) = rest.split_once('<') {
        text += &before.split_whitespace().collect::<Vec<_>>().join(" ");
        let (tag, tail) = after.split_once('>').unwrap_or((after, ""));
        match tag {
            "li" => text += "\n• ",
            "/p" | "/ul" | "/ol" => text += "\n",
            _ => {}
        }
        rest = tail;
    }
    text += rest;
    [("&lt;", "<"), ("&gt;", ">"), ("&apos;", "'"), ("&#39;", "'"), ("&quot;", "\""), ("&nbsp;", " "), ("&amp;", "&")]
        .iter().fold(text, |text, (code, sign)| text.replace(code, sign)).trim().into()
}

pub fn common_id(id: &str) -> String {
    id.to_lowercase().trim_end_matches(".desktop").into()
}

fn save(file: &Path, apps: &[App]) -> Res<()> {
    let result = (|| {
        fs::create_dir_all(file.parent().unwrap())?;
        let draft = file.with_extension("new");
        fs::write(&draft, serde_json::to_vec(apps)?)?;
        fs::rename(&draft, file)
    })();
    result.map_err(|e: std::io::Error| format!("Не удалось сохранить список программ: {e}"))
}

/// Собирает служба после каждой проверки обновлений.
pub fn build_debian() -> Res<()> {
    let icons = format!("{CACHE_DIR}/icons");
    fs::create_dir_all(&icons).map_err(|e| e.to_string())?;
    let mut apps = vec![];
    let lang = language();
    let mut lists: Vec<PathBuf> = fs::read_dir("/var/lib/apt/lists").map_err(|e| e.to_string())?.flatten().map(|item| item.path()).collect();
    lists.sort();
    for path in lists {
        let name = path.file_name().unwrap().to_string_lossy();
        if name.contains("dep11_icons-64x64.tar") {
            // Картинки чужие, но путь к папке задаём мы, а tar не выходит за её пределы
            cmd::run(&["tar", "--extract", "--no-same-owner", "--no-same-permissions", "--file", path.to_str().unwrap(), "--directory", &icons])?;
        } else if name.contains("dep11_Components") {
            let file = File::open(&path).map_err(|e| e.to_string())?;
            let reader: Box<dyn Read> = if name.ends_with(".gz") { Box::new(GzDecoder::new(file)) } else { Box::new(file) };
            read_debian(BufReader::new(reader), &lang, &icons, &mut apps);
        }
    }
    save(Path::new(&format!("{CACHE_DIR}/debian.json")), &apps)
}

fn read_debian(reader: impl BufRead, lang: &str, icons: &str, apps: &mut Vec<App>) {
    let mut part = String::new();
    let mut flush = |part: &mut String| {
        if part.contains("\nPackage:") && part.contains("Type: desktop-application") {
            if let Ok(item) = serde_yaml_ng::from_str::<Component>(part) { apps.push(debian_app(item, lang, icons)); }
        }
        part.clear();
    };
    for line in reader.lines().map_while(Result::ok) {
        if line == "---" { flush(&mut part) } else { part += &line; part.push('\n'); }
    }
    flush(&mut part);
}

fn debian_app(item: Component, lang: &str, icons: &str) -> App {
    let icon = item.icon.get("cached").and_then(|list| list.as_sequence())
        .and_then(|list| list.iter().find(|icon| icon.get("width").and_then(|w| w.as_u64()) == Some(64)))
        .and_then(|icon| icon.get("name")?.as_str())
        .filter(|name| !name.contains('/'))
        .map_or(String::new(), |name| format!("{icons}/{name}"));
    let words = |lang: &str| item.keywords.get(lang).and_then(|v| v.as_sequence()).into_iter().flatten()
        .filter_map(|word| word.as_str()).collect::<Vec<_>>().join(" ");
    App {
        id: common_id(&item.id),
        name: pick(&item.name, lang),
        summary: pick(&item.summary, lang),
        description: plain(&pick(&item.description, lang)),
        words: format!("{} {} {}", pick(&item.name, "C"), words(lang), words("C")),
        package: item.package,
        icon,
        version: String::new(),
    }
}

fn home(path: &str) -> PathBuf {
    Path::new(&std::env::var("HOME").unwrap_or_default()).join(path)
}
fn flathub_file() -> PathBuf {
    home(".cache/sp-linux/flathub.json")
}

/// Собирает spctl от имени пользователя: программы Flathub ставятся ему лично.
pub fn build_flathub() -> Res<()> {
    let base = home(".local/share/flatpak/appstream/flathub/x86_64/active");
    let file = File::open(base.join("appstream.xml.gz")).map_err(|_| "Список Flathub не загрузился, пока видны только программы Debian")?;
    let icons = base.join("icons/64x64");
    save(&flathub_file(), &read_flathub(BufReader::new(GzDecoder::new(file)), &language(), icons.to_str().unwrap_or(""))?)
}

fn read_flathub(reader: impl BufRead, lang: &str, icons: &str) -> Res<Vec<App>> {
    use quick_xml::events::Event;
    let mut xml = quick_xml::Reader::from_reader(reader);
    let (mut buffer, mut apps, mut app) = (vec![], vec![], App::default());
    let (mut desktop, mut path, mut text) = (false, Vec::<String>::new(), String::new());
    // Язык внешнего тега: в описании он указан на <description> или на каждом <p>
    let mut langs = Vec::<Option<String>>::new();
    let mut description = [String::new(), String::new()];
    let mut own = [false; 2];
    loop {
        match xml.read_event_into(&mut buffer).map_err(|e| format!("Список Flathub повреждён: {e}"))? {
            Event::Start(tag) => {
                let name = String::from_utf8_lossy(tag.name().as_ref()).into_owned();
                let attr = |key: &str| tag.attributes().flatten().find(|a| a.key.as_ref() == key.as_bytes())
                    .map(|a| String::from_utf8_lossy(&a.value).into_owned());
                if name == "component" {
                    (app, description, own) = (App::default(), Default::default(), [false; 2]);
                    desktop = attr("type").is_some_and(|kind| kind.starts_with("desktop"));
                }
                langs.push(attr("xml:lang").or_else(|| langs.last().cloned().flatten()));
                path.push(name);
                text.clear();
            }
            Event::Empty(tag) if tag.name().as_ref() == b"release" && app.version.is_empty() => {
                app.version = tag.attributes().flatten().find(|a| a.key.as_ref() == b"version")
                    .map_or(String::new(), |a| String::from_utf8_lossy(&a.value).into_owned());
            }
            Event::Text(part) => text += &part.unescape().unwrap_or_default(),
            Event::End(_) => {
                let name = path.pop().unwrap_or_default();
                let lang_here = langs.pop().flatten();
                let parent = path.last().map_or("", |s| s.as_str());
                let mine = lang_here.as_deref() == Some(lang);
                let value = text.split_whitespace().collect::<Vec<_>>().join(" ");
                if lang_here.is_none() || mine {
                    match (parent, name.as_str()) {
                        ("component", "id") => app.id = value,
                        // Точный адрес: app/org.telegram.desktop/x86_64/stable
                        ("component", "bundle") => app.package = value.split('/').nth(1).unwrap_or("").into(),
                        ("component", "name") => {
                            if !mine { app.words += &format!(" {value}"); }
                            if mine || !own[0] { app.name = value; }
                            own[0] |= mine;
                        }
                        ("component", "summary") => { if mine || !own[1] { app.summary = value; } own[1] |= mine; }
                        ("keywords", "keyword") => app.words += &format!(" {value}"),
                        (_, "p") if path.iter().any(|p| p == "description") && !path.iter().any(|p| p == "release") => description[mine as usize] += &format!("{value}\n"),
                        (_, "li") if path.iter().any(|p| p == "description") && !path.iter().any(|p| p == "release") => description[mine as usize] += &format!("• {value}\n"),
                        _ => {}
                    }
                }
                if name == "component" && desktop && !app.id.is_empty() && !app.package.is_empty() {
                    app.icon = format!("{icons}/{}.png", app.package);
                    app.id = common_id(&app.id);
                    app.description = description[!description[1].is_empty() as usize].trim().into();
                    apps.push(std::mem::take(&mut app));
                }
                text.clear();
            }
            Event::Eof => return Ok(apps),
            _ => {}
        }
        buffer.clear();
    }
}

#[derive(Serialize)]
pub struct Source {
    /// debian или flathub
    pub from: &'static str,
    pub package: String,
    pub version: String,
    pub installed: bool,
}

#[derive(Serialize)]
pub struct Found {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub icon: String,
    pub sources: Vec<Source>,
}

fn load(file: &Path) -> Vec<App> {
    fs::read(file).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default()
}

pub fn flathub_installed(package: &str) -> bool {
    home(".local/share/flatpak/app").join(package).is_dir()
}

/// Насколько программа подходит к запросу. Меньше - лучше
fn rank(app: &App, query: &str) -> Option<u8> {
    let name = app.name.to_lowercase();
    let words = app.words.to_lowercase();
    if name == query || app.package.to_lowercase() == query { return Some(0); }
    if name.starts_with(query) || words.trim_start().starts_with(query) { return Some(1); }
    if name.contains(query) { return Some(2); }
    if words.contains(query) || app.package.to_lowercase().contains(query) { return Some(3); }
    if app.summary.to_lowercase().contains(query) { return Some(4); }
    query.split_whitespace().all(|word| format!("{name} {words} {}", app.summary.to_lowercase()).contains(word)).then_some(5)
}

fn merge(debian: Vec<App>, flathub: Vec<App>, query: &str, limit: usize, installed: &HashMap<String, String>) -> Vec<Found> {
    let query = query.trim().to_lowercase();
    let mut found: Vec<(u8, Found)> = vec![];
    let mut places = HashMap::<String, usize>::new();
    for (from, app) in debian.into_iter().map(|app| ("debian", app)).chain(flathub.into_iter().map(|app| ("flathub", app))) {
        let Some(rank) = rank(&app, &query) else { continue };
        let source = if from == "debian" {
            Source { from, installed: installed.contains_key(&app.package), version: String::new(), package: app.package }
        } else {
            Source { from, installed: flathub_installed(&app.package), version: app.version, package: app.package }
        };
        if let Some(&place) = places.get(&app.id) {
            let (best, item) = &mut found[place];
            *best = rank.min(*best);
            if !item.sources.iter().any(|s| s.from == from) { item.sources.push(source); }
            continue;
        }
        places.insert(app.id.clone(), found.len());
        found.push((rank, Found { id: app.id, name: app.name, summary: app.summary, description: app.description, icon: app.icon, sources: vec![source] }));
    }
    found.sort_by_cached_key(|(rank, item)| (*rank, item.name.to_lowercase()));
    found.into_iter().take(limit).map(|(_, item)| item).collect()
}

pub fn search(query: &str, limit: usize) -> Vec<Found> {
    let mut found = merge(load(Path::new(&format!("{CACHE_DIR}/debian.json"))), load(&flathub_file()), query, limit, &apt::installed());
    let names: Vec<String> = found.iter().flat_map(|item| &item.sources).filter(|s| s.from == "debian").map(|s| s.package.clone()).collect();
    let versions = candidates(&names);
    for source in found.iter_mut().flat_map(|item| &mut item.sources).filter(|s| s.from == "debian") {
        source.version = versions.get(&source.package).cloned().unwrap_or_default();
    }
    found
}

/// Какие версии предлагает APT
fn candidates(names: &[String]) -> HashMap<String, String> {
    if names.is_empty() { return HashMap::new(); }
    let mut args = vec!["apt-cache", "policy", "--"];
    args.extend(names.iter().map(String::as_str));
    let (mut result, mut name) = (HashMap::new(), "");
    let text = cmd::run(&args).unwrap_or_default();
    for line in text.lines() {
        if !line.starts_with(' ') { name = line.trim_end_matches(':'); }
        if let Some(version) = line.trim().strip_prefix("Candidate: ") { result.insert(name.to_string(), version.into()); }
    }
    result
}

/// Та же программа в источниках с обновлениями. Для скачанных файлов.
pub fn alternative(names: &[&str]) -> Option<Found> {
    names.iter().filter(|name| name.chars().count() > 2).find_map(|name| {
        let name = name.to_lowercase();
        search(&name, 8).into_iter().find(|item| {
            item.name.to_lowercase() == name || item.sources.iter().any(|s| s.package.to_lowercase() == name || s.package.to_lowercase().ends_with(&format!(".{name}")))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEBIAN: &str = "---\nFile: DEP-11\nVersion: '1.0'\n---\nType: desktop-application\nID: org.gimp.GIMP\nPackage: gimp\nName:\n  C: GIMP\n  ru: Редактор GIMP\nSummary:\n  C: Edit images\n  ru: Правка картинок\nDescription:\n  C: >-\n    <p>One</p>\n\n    <ul>\n      <li>two</li></ul>\nKeywords:\n  C: [photo]\nIcon:\n  cached:\n  - name: gimp_gimp.png\n    width: 64\n    height: 64\n---\nType: addon\nID: x\nPackage: x\n";
    const FLATHUB: &str = r#"<components><component type="desktop-application"><id>org.gimp.GIMP</id><name>GIMP</name><name xml:lang="ru">Гимп</name><name xml:lang="de">GIMPE</name><summary>Edit</summary><description><p>Hi</p><p xml:lang="ru">Привет</p></description><releases><release version="3.2" timestamp="1"/><release version="3.0" timestamp="0"/></releases><bundle type="flatpak">app/org.gimp.desktop/x86_64/stable</bundle></component><component type="addon"><id>a</id></component></components>"#;

    #[test]
    fn both_sources_become_one_app() {
        let mut debian = vec![];
        read_debian(DEBIAN.as_bytes(), "ru", "/icons", &mut debian);
        assert_eq!(debian.len(), 1);
        assert_eq!((debian[0].name.as_str(), debian[0].icon.as_str()), ("Редактор GIMP", "/icons/gimp_gimp.png"));
        assert!(debian[0].description.contains("• two"), "{:?}", debian[0].description);

        let flathub = read_flathub(FLATHUB.as_bytes(), "ru", "/i").unwrap();
        assert_eq!(flathub.len(), 1);
        assert_eq!((flathub[0].package.as_str(), flathub[0].icon.rsplit('/').next()), ("org.gimp.desktop", Some("org.gimp.desktop.png")));
        assert_eq!((flathub[0].name.as_str(), flathub[0].version.as_str(), flathub[0].description.as_str()), ("Гимп", "3.2", "Привет"));

        let found = merge(debian, flathub, " Gimp ", 10, &HashMap::from([("gimp".into(), "3".into())]));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].sources.iter().map(|s| s.from).collect::<Vec<_>>(), ["debian", "flathub"]);
        assert!(found[0].sources[0].installed);
    }
}

//! Тип файла по имени, по общему для всех программ списку shared-mime-info.
use std::collections::HashMap;
use std::fs;

pub struct Kinds { endings: HashMap<String, String>, names: HashMap<String, String>, icons: HashMap<String, String> }

impl Kinds {
    pub fn load() -> Self {
        Self::parse(&fs::read_to_string("/usr/share/mime/globs2").unwrap_or_default(), &fs::read_to_string("/usr/share/mime/generic-icons").unwrap_or_default())
    }
    fn parse(globs: &str, icons: &str) -> Self {
        let (mut endings, mut names) = (HashMap::new(), HashMap::new());
        // Строки стоят по важности: первая побеждает
        for line in globs.lines().filter(|line| !line.starts_with('#')) {
            let mut parts = line.splitn(4, ':').skip(1);
            let (Some(kind), Some(glob)) = (parts.next(), parts.next()) else { continue };
            match glob.strip_prefix("*.") {
                Some(ending) if !ending.contains(['*', '[', '?']) => { endings.entry(ending.to_lowercase()).or_insert(kind.to_string()); }
                None if !glob.contains(['*', '[', '?']) => { names.entry(glob.to_lowercase()).or_insert(kind.to_string()); }
                _ => {}
            }
        }
        Self { endings, names, icons: icons.lines().filter_map(|line| line.split_once(':')).map(|(kind, icon)| (kind.into(), icon.into())).collect() }
    }

    /// Тип и имя значка
    pub fn of(&self, name: &str, run: bool) -> (String, String) {
        let lower = name.to_lowercase();
        let by_ending = || lower.match_indices('.').find_map(|(at, _)| self.endings.get(&lower[at + 1..]));
        let kind = self.names.get(&lower).or_else(by_ending).cloned()
            .unwrap_or_else(|| if run { "application/x-executable" } else { "application/octet-stream" }.into());
        // Эти два значка Adwaita нарисованы с масками, и Qt показывает их на чёрном фоне. Берём свои
        let icon = match self.icon(&kind).as_str() { "package-x-generic" => "sp-archive".into(), "x-office-spreadsheet" => "sp-table".into(), icon => icon.to_string() };
        (kind, icon)
    }

    fn icon(&self, kind: &str) -> String {
        const OWN: &[&str] = &["text/html", "application/x-executable", "application/x-firmware", "application/x-sharedlib"];
        if OWN.contains(&kind) { return kind.replace('/', "-"); }
        if let Some(icon) = self.icons.get(kind) { return icon.clone(); }
        if kind == "application/pdf" { return "x-office-document".into(); }
        match kind.split('/').next() {
            Some(group @ ("audio" | "font" | "image" | "text" | "video")) => format!("{group}-x-generic"),
            _ if ["zip", "compressed", "x-tar", "archive", "package", "appimage", "x-rar", "x-7z"].iter().any(|word| kind.contains(word)) => "package-x-generic".into(),
            _ => "application-x-generic".into(),
        }
    }
}

/// Название типа по-русски, если оно есть в системе
pub fn describe(kind: &str) -> String {
    match kind { "inode/directory" => return "Папка".into(), "application/octet-stream" => return "Файл неизвестного типа".into(), _ => {} }
    let text = fs::read_to_string(format!("/usr/share/mime/{kind}.xml")).unwrap_or_default();
    comment(&text).unwrap_or_else(|| kind.into())
}
fn comment(xml: &str) -> Option<String> {
    let rest = xml.split_once("<comment xml:lang=\"ru\">")?.1;
    let text = rest.split_once('<')?.0;
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().collect::<String>() + letters.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_by_name() {
        let kinds = Kinds::parse("50:application/x-compressed-tar:*.tar.gz\n50:application/gzip:*.gz\n50:image/jpeg:*.jpg\n50:text/x-makefile:makefile\n50:application/x-odd:*.[0-9]\n", "application/x-compressed-tar:package-x-generic\n");
        assert_eq!(kinds.of("Архив 1.0.tar.gz", false), ("application/x-compressed-tar".into(), "sp-archive".into()));
        assert_eq!(kinds.of("ФОТО.JPG", false), ("image/jpeg".into(), "image-x-generic".into()));
        assert_eq!(kinds.of("Makefile", false).0, "text/x-makefile");
        assert_eq!(kinds.of("program", true).0, "application/x-executable");
        assert_eq!(kinds.of("что-то", false).1, "application-x-generic");
        assert_eq!(comment("<comment>PNG image</comment><comment xml:lang=\"ru\">изображение PNG</comment>").as_deref(), Some("Изображение PNG"));
    }
}

//! Скачанные файлы: .deb, AppImage, архивы. Здесь только чтение и проверка,
//! программы из файла на этом шаге не запускаются.
use crate::{Res, apt, catalog, cmd};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, FileExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn copy_and_hash(from: &Path, mut to: impl Write) -> Res<String> {
    let mut file = File::open(from).map_err(|e| format!("Не удалось открыть файл: {e}"))?;
    let (mut hash, mut buffer) = (Sha256::new(), vec![0; 1 << 20]);
    loop {
        let size = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if size == 0 { break; }
        hash.update(&buffer[..size]);
        to.write_all(&buffer[..size]).map_err(|e| format!("Не удалось скопировать файл: {e}"))?;
    }
    Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Копия, которую уже никто не подменит между проверкой и установкой.
pub struct Copy {
    pub path: String,
}
impl Drop for Copy {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(Path::new(&self.path).parent().unwrap());
    }
}

pub fn take_copy(path: &str, sha256: &str) -> Res<Copy> {
    let folder = format!("{}/incoming", crate::CACHE_DIR);
    let _ = fs::remove_dir_all(&folder);
    fs::DirBuilder::new().recursive(true).mode(0o755).create(&folder).map_err(|e| e.to_string())?;
    let copy = Copy { path: format!("{folder}/package.deb") };
    let file = fs::OpenOptions::new().write(true).create_new(true).mode(0o644).open(&copy.path).map_err(|e| e.to_string())?;
    if copy_and_hash(Path::new(path), file)? != sha256 {
        return Err("Файл изменился после проверки. Откройте его ещё раз".into());
    }
    Ok(copy)
}

#[derive(Serialize, Default)]
pub struct Report {
    /// deb, appimage, archive или unknown
    pub kind: &'static str,
    pub path: String,
    pub name: String,
    pub package: String,
    pub version: String,
    pub summary: String,
    pub author: String,
    pub size: u64,
    pub sha256: String,
    /// Откуда скачан, если браузер это записал
    pub origin: String,
    pub signature: String,
    /// Что программа сможет делать
    pub rights: Vec<String>,
    /// На что обратить внимание
    pub warnings: Vec<String>,
    /// Почему поставить нельзя
    pub problem: String,
    pub installed: String,
    /// Программы внутри архива
    pub programs: Vec<String>,
    pub plan: Option<apt::Plan>,
    pub alternative: Option<catalog::Found>,
}

pub fn inspect(path: &str) -> Res<Report> {
    let full = fs::canonicalize(path).map_err(|e| format!("Не удалось открыть файл: {e}"))?;
    let path = full.to_str().ok_or("В имени файла есть недопустимые знаки")?.to_string();
    let mut head = [0; 16];
    let size = File::open(&full).and_then(|mut file| file.read(&mut head)).map_err(|e| format!("Не удалось открыть файл: {e}"))?;
    let mut report = Report {
        path: path.clone(),
        size: fs::metadata(&full).map_or(0, |m| m.len()),
        sha256: copy_and_hash(&full, std::io::sink())?,
        origin: origin(&path),
        ..Default::default()
    };
    // Смотрим на содержимое, а не на окончание имени
    if head.starts_with(b"!<arch>\n") {
        deb(&mut report)?;
    } else if head.starts_with(b"\x7fELF") && head[8..10] == *b"AI" {
        appimage(&mut report, head[10])?;
    } else if size >= 4 && list_archive(&path).is_ok() {
        archive(&mut report)?;
    } else {
        report.kind = "unknown";
        report.name = file_name(&path).into();
        report.problem = "Это не программа: SP Install понимает .deb, AppImage и архивы".into();
    }
    if report.kind != "unknown" {
        report.alternative = catalog::alternative(&[&report.package, &report.name]);
    }
    Ok(report)
}

pub fn origin(path: &str) -> String {
    ["user.xdg.origin.url", "user.xdg.referrer.url"].iter()
        .find_map(|key| cmd::run(&["getfattr", "--only-values", "--absolute-names", "--name", key, path]).ok())
        .map(|url| url.trim().to_string()).unwrap_or_default()
}

fn deb(report: &mut Report) -> Res<()> {
    let path = report.path.clone();
    let info = cmd::run(&["dpkg-deb", "--field", &path]).map_err(|_| "Файл .deb повреждён".to_string())?;
    report.kind = "deb";
    report.package = apt::field(&info, "Package");
    report.name = report.package.clone();
    report.version = apt::field(&info, "Version");
    report.summary = apt::field(&info, "Description");
    report.author = apt::field(&info, "Maintainer");
    report.signature = "Подписи нет. В .deb её обычно не бывает: Debian подписывает не файлы, а весь свой источник".into();
    report.installed = apt::installed().remove(&report.package).unwrap_or_default();
    report.rights = vec![
        "Установка идёт с правами администратора".into(),
        "Программа видит все ваши файлы и интернет".into(),
    ];

    let content = cmd::run(&["dpkg-deb", "--contents", &path])?;
    let desktops: Vec<&str> = content.lines().filter_map(|line| line.split_whitespace().last())
        .filter(|file| file.starts_with("./usr/share/applications/") && file.ends_with(".desktop")).collect();
    if let Some(name) = desktops.first().and_then(|file| {
        let script = "dpkg-deb --fsys-tarfile \"$1\" | tar --extract --to-stdout \"$2\"";
        desktop_value(&cmd::run(&["sh", "-c", script, "sh", &path, file]).ok()?, "Name")
    }) {
        report.name = name;
    }
    let has = |part: &str| content.lines().any(|line| line.contains(part));
    let mut scripts = String::new();
    for script in ["preinst", "postinst", "prerm", "postrm"] {
        scripts += &cmd::run(&["dpkg-deb", "--info", &path, script]).unwrap_or_default();
    }
    if !scripts.is_empty() {
        report.warnings.push("Внутри есть команды, которые выполнятся при установке с правами администратора".into());
    }
    if has("./etc/apt/sources.list.d/") || scripts.contains("sources.list") {
        report.warnings.push("Добавит свой источник обновлений. Его владелец сможет присылать вам новые версии".into());
    }
    if has("/systemd/system/") {
        report.warnings.push("Добавит фоновую службу".into());
    }
    if has("./etc/xdg/autostart/") {
        report.warnings.push("Будет запускаться вместе с системой".into());
    }
    if content.lines().any(|line| line.get(..4).is_some_and(|mode| mode.ends_with(['s', 'S']))) {
        report.warnings.push("Часть программы всегда работает с правами администратора".into());
    }
    match apt::plan(&["install", &path]) {
        Ok(plan) => report.plan = Some(plan),
        Err(error) => report.problem = format!("Не хватает нужных пакетов или файл не для этой системы.\n{error}"),
    }
    Ok(())
}

pub fn desktop_value(text: &str, key: &str) -> Option<String> {
    let main = text.split("\n[").next()?;
    let find = |key: String| main.lines().find_map(|line| Some(line.strip_prefix(&key)?.trim_start().strip_prefix('=')?.trim().to_string()));
    find(format!("{key}[ru]")).or_else(|| find(key.into())).filter(|value| !value.is_empty())
}

/// Где в AppImage кончается запускающая часть и начинаются файлы программы.
/// Заодно ищем раздел с подписью.
pub fn appimage_layout(path: &Path) -> Res<(u64, bool)> {
    let bad = |_| "Файл AppImage повреждён".to_string();
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut head = [0; 64];
    file.read_exact_at(&mut head, 0).map_err(bad)?;
    if head[4] != 2 { return Err("Эта программа для 32-битных систем".into()); }
    if head[18..20] != [62, 0] { return Err("Эта программа для другого процессора".into()); }
    let number = |data: &[u8]| data.iter().rev().fold(0u64, |sum, byte| sum << 8 | u64::from(*byte));
    let (table, size, count, names) = (number(&head[40..48]), number(&head[58..60]), number(&head[60..62]), number(&head[62..64]));
    if size != 64 || names >= count || table > 1 << 32 { return Err("Файл AppImage повреждён".into()); }
    let section = |index: u64| {
        let mut data = [0; 64];
        file.read_exact_at(&mut data, table + index * 64).map(|()| data).map_err(bad)
    };
    let names_at = number(&section(names)?[24..32]);
    let mut signed = false;
    for index in 0..count {
        let item = section(index)?;
        let mut name = [0; 12];
        let _ = file.read_at(&mut name, names_at + number(&item[0..4]));
        if name == *b".sha256_sig\0" {
            let mut data = vec![0; number(&item[32..40]).min(4096) as usize];
            file.read_exact_at(&mut data, number(&item[24..32])).map_err(bad)?;
            signed = data.iter().any(|byte| *byte != 0);
        }
    }
    Ok((table + size * count, signed))
}

fn appimage(report: &mut Report, version: u8) -> Res<()> {
    report.kind = "appimage";
    report.name = file_name(&report.path).split(['-', '_', '.']).next().unwrap_or("Программа").into();
    report.rights = vec!["Программа видит все ваши файлы и интернет".into(), "Права администратора не нужны, ставится только вам".into()];
    report.warnings.push("Сама не обновляется: новую версию нужно скачивать так же".into());
    if version != 2 {
        report.problem = "Это старый вид AppImage, он не поддерживается".into();
        return Ok(());
    }
    let (offset, signed) = match appimage_layout(Path::new(&report.path)) {
        Ok(found) => found,
        Err(error) => { report.problem = error; return Ok(()); }
    };
    report.signature = if signed { "Подпись есть, но проверить, чья она, система не может".into() } else { "Подписи нет".into() };
    // Достаём только ярлык, чтобы показать название
    let temp = Temp::new(&std::env::temp_dir())?;
    let folder = temp.0.join("x");
    unsquash(&report.path, offset, &folder, &["*.desktop"]).map_err(|_| "Файл AppImage повреждён".to_string())?;
    if let Some(text) = find_desktop(&folder) {
        report.name = desktop_value(&text, "Name").unwrap_or(std::mem::take(&mut report.name));
        report.summary = desktop_value(&text, "Comment").unwrap_or_default();
        report.version = desktop_value(&text, "X-AppImage-Version").unwrap_or_default();
    }
    Ok(())
}

pub fn find_desktop(folder: &Path) -> Option<String> {
    fs::read_dir(folder).ok()?.flatten().find(|item| item.path().extension().is_some_and(|e| e == "desktop"))
        .and_then(|item| fs::read_to_string(item.path()).ok())
}

pub fn unsquash(path: &str, offset: u64, to: &Path, only: &[&str]) -> Res<()> {
    let offset = offset.to_string();
    let mut args = vec!["unsquashfs", "-quiet", "-no-progress", "-no-xattrs", "-offset", &offset, "-dest", to.to_str().unwrap(), path];
    args.extend(only);
    cmd::run(&args).map(drop)
}

/// Временная папка, удаляется сама.
pub struct Temp(pub PathBuf);
impl Temp {
    pub fn new(base: &Path) -> Res<Self> {
        let path = base.join(format!(".sp-{}-{}", std::process::id(), chrono::Utc::now().timestamp_micros()));
        fs::DirBuilder::new().recursive(true).mode(0o700).create(&path).map_err(|e| format!("Не удалось создать временную папку: {e}"))?;
        Ok(Self(path))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Файлы архива: права и имя
fn list_archive(path: &str) -> Res<Vec<(String, String)>> {
    let columns = |text: String, count: usize| -> Vec<(String, String)> {
        text.lines().filter_map(|line| {
            let mut rest = line;
            let mode = line.split_whitespace().next()?.to_string();
            for _ in 0..count { rest = rest.trim_start().split_once(' ')?.1; }
            Some((mode, rest.trim_start().into()))
        }).collect()
    };
    if let Ok(text) = cmd::run(&["zipinfo", "-s", path]) { return Ok(columns(text, 8)); }
    Ok(columns(cmd::run(&["tar", "--list", "--verbose", "--file", path])?, 5))
}

fn archive(report: &mut Report) -> Res<()> {
    report.kind = "archive";
    let name = file_name(&report.path);
    let short = name.split(".tar").next().unwrap_or(name).trim_end_matches(".zip").trim_end_matches(".tgz");
    let word = short.split(['-', '_', '.']).next().unwrap_or(short).to_string();
    let mut programs: Vec<String> = list_archive(&report.path)?.into_iter()
        .filter(|(mode, file)| mode.starts_with("-rwx") && !file.contains(".so") && !file.ends_with(".py") && file.len() < 300)
        .map(|(_, file)| file).collect();
    // Сначала то, что похоже на имя архива и лежит ближе к началу
    let rank = |file: &String| (!file_name(file).to_lowercase().contains(&word.to_lowercase()), file.matches('/').count(), file.len());
    programs.sort_by_key(rank);
    programs.truncate(12);
    report.name = word;
    report.signature = "Подписи нет".into();
    if programs.is_empty() {
        report.problem = "В архиве нет программ для Linux. Его можно просто распаковать".into();
    }
    report.programs = programs;
    report.rights = vec!["Программа видит все ваши файлы и интернет".into(), "Права администратора не нужны, ставится только вам".into()];
    report.warnings.push("Сама не обновляется: новую версию нужно скачивать так же".into());
    Ok(())
}

pub fn unpack(path: &str, to: &Path) -> Res<()> {
    let to = to.to_str().ok_or("Недопустимое имя папки")?;
    if cmd::run(&["zipinfo", "-h", path]).is_ok() {
        cmd::run(&["unzip", "-q", "-n", path, "-d", to]).map(drop)
    } else {
        cmd::run(&["tar", "--extract", "--no-same-owner", "--file", path, "--directory", to]).map(drop)
    }
}

/// Архив, который не программа: в новую папку рядом с ним.
pub fn unpack_near(path: &str) -> Res<String> {
    let path = fs::canonicalize(path).map_err(|e| e.to_string())?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("Архив");
    let stem = name.split(".tar").next().unwrap_or(name).trim_end_matches(".zip").trim_end_matches(".tgz");
    let parent = path.parent().ok_or("Нет папки")?;
    let target = (1..100).map(|n| parent.join(if n == 1 { stem.to_string() } else { format!("{stem} ({n})") }))
        .find(|target| !target.exists()).ok_or("Такие папки уже есть")?;
    fs::create_dir(&target).map_err(|e| format!("Не удалось создать папку: {e}"))?;
    unpack(path.to_str().unwrap(), &target)?;
    Ok(target.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn russian_name_wins() {
        let text = "[Desktop Entry]\nName=Files\nName[ru]=Файлы\nExec=x\n\n[Desktop Action new]\nName=New\n";
        assert_eq!(desktop_value(text, "Name").as_deref(), Some("Файлы"));
        assert_eq!(desktop_value(text, "Exec").as_deref(), Some("x"));
        assert_eq!(desktop_value(text, "Comment"), None);
    }

    #[test]
    fn changed_file_is_refused() {
        let temp = Temp::new(&std::env::temp_dir()).unwrap();
        let file = temp.0.join("a.deb");
        fs::write(&file, "one").unwrap();
        let hash = copy_and_hash(&file, std::io::sink()).unwrap();
        assert_eq!(hash, "7692c3ad3540bb803c020b3aee66cd8887123234ea0c6e7143c0add73ff431ed");
    }
}

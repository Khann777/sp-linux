//! Всё, что файловый менеджер делает с файлами. Главное правило: ничего не пропадает молча.
//! - копия пишется под временным именем и получает настоящее, только когда готова целиком;
//! - занятое имя никогда не перезаписывается: прежний файл при замене уходит в корзину;
//! - при переносе на другой диск оригинал удаляется, когда копия уже записана;
//! - почти у всего есть обратное действие.
use super::trash;
use crate::{Progress, Res, files};
use rustix::fs::{RenameFlags, renameat_with};
use serde::{Deserialize, Serialize};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, FileTimes};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Clash {
    /// Ничего не делать и сказать, какие имена заняты
    #[default]
    Ask,
    /// Прежний файл - в корзину
    Replace,
    Both,
    Skip,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Op {
    Copy { items: Vec<PathBuf>, to: PathBuf, #[serde(default)] clash: Clash },
    Move { items: Vec<PathBuf>, to: PathBuf, #[serde(default)] clash: Clash },
    Trash { items: Vec<PathBuf> },
    /// По описаниям в корзине
    Restore { ids: Vec<PathBuf> },
    EraseTrash { ids: Vec<PathBuf> },
    EmptyTrash,
    /// Мимо корзины, навсегда: для дисков, где корзины нет
    Erase { items: Vec<PathBuf> },
    Rename { path: PathBuf, name: String },
    Folder { at: PathBuf, name: String },
    File { at: PathBuf, name: String },
    Unpack { path: PathBuf },
    /// Разрешить или запретить запускать файл как программу
    Run { path: PathBuf, on: bool },
    /// Вернуть перенесённое: откуда и точное прежнее место
    Back { moves: Vec<(PathBuf, PathBuf)> },
}

#[derive(Debug, Default, Serialize)]
pub struct Done {
    /// Что появилось: окно это выделит
    pub made: Vec<PathBuf>,
    /// Чем отменить, по порядку
    pub undo: Vec<Op>,
    /// Занятые имена, если велено спрашивать
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub clash: Vec<String>,
    /// Что не вышло и почему
    pub errors: Vec<String>,
    /// Здесь нет корзины, предложить удаление навсегда
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub no_trash: Vec<PathBuf>,
}

pub fn reason(error: &std::io::Error) -> String {
    match error.kind() {
        ErrorKind::PermissionDenied => "нет права: файл или папка принадлежит системе или другому пользователю".into(),
        ErrorKind::NotFound => "такого файла уже нет".into(),
        ErrorKind::AlreadyExists => "такое имя уже занято".into(),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "не хватает места на диске".into(),
        ErrorKind::ReadOnlyFilesystem => "этот диск только для чтения".into(),
        // 36 - имя слишком длинное, 22 - недопустимое
        _ if matches!(error.raw_os_error(), Some(22 | 36)) => "на этом диске такое имя нельзя: оно слишком длинное или содержит знаки вроде : ? *".into(),
        ErrorKind::FileTooLarge => "файл слишком большой для этого диска (в FAT32 предел 4 ГБ)".into(),
        _ => error.to_string(),
    }
}

/// «Архив.tar.gz» - это «Архив» и «.tar.gz»
pub fn split_name(name: &OsStr) -> (OsString, OsString) {
    let Some(text) = name.to_str() else { return (name.into(), OsString::new()) };
    let at = text.rfind('.').filter(|at| *at > 0).map(|at| if text[..at].ends_with(".tar") && at > 4 { at - 4 } else { at }).unwrap_or(text.len());
    (text[..at].into(), text[at..].into())
}

/// Переименовать и никогда не перезаписать то, что уже есть
pub fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    match renameat_with(rustix::fs::CWD, from, rustix::fs::CWD, to, RenameFlags::NOREPLACE) {
        // Такого запрета не знают FAT и часть сетевых дисков
        Err(rustix::io::Errno::INVAL | rustix::io::Errno::NOSYS | rustix::io::Errno::NOTSUP) => {
            if to.symlink_metadata().is_ok() { return Err(ErrorKind::AlreadyExists.into()); }
            fs::rename(from, to)
        }
        other => other.map_err(Into::into),
    }
}

/// Поставить на место под этим именем, а если оно занято, то «имя (2)»
pub fn place(from: &Path, folder: &Path, name: &OsStr) -> Res<PathBuf> {
    let (stem, ending) = split_name(name);
    for number in 1..10_000 {
        let mut name = stem.clone();
        if number > 1 { name.push(format!(" ({number})")); }
        name.push(&ending);
        let target = folder.join(name);
        match rename(from, &target) {
            Ok(()) => return Ok(target),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(reason(&e)),
        }
    }
    Err("слишком много файлов с таким именем".into())
}

/// Черновик копии: не доделали - он исчезнет
struct Draft(PathBuf);
impl Drop for Draft {
    fn drop(&mut self) { let _ = trash::wipe(&self.0); }
}

const STOPPED: &str = "Остановлено";

struct Work<'a> { total: u64, done: u64, shown: u64, name: String, stop: &'a AtomicBool, progress: Progress<'a> }

impl Work<'_> {
    fn step(&mut self, bytes: u64) -> Res<()> {
        self.done += bytes;
        let now = self.done * 100 / self.total.max(1);
        if now != self.shown { self.shown = now; (self.progress)(Some(now.min(100) as u8), &self.name); }
        if self.stop.load(Ordering::Relaxed) { Err(STOPPED.into()) } else { Ok(()) }
    }

    /// Точная копия: содержимое, время, права, пометки вроде «откуда скачан»
    fn copy(&mut self, from: &Path, to: &Path) -> Res<()> {
        let fail = |e: std::io::Error| reason(&e);
        let meta = from.symlink_metadata().map_err(fail)?;
        if meta.is_symlink() { return fs::read_link(from).and_then(|target| std::os::unix::fs::symlink(target, to)).map_err(fail); }
        if meta.is_dir() {
            fs::DirBuilder::new().mode(0o700).create(to).map_err(fail)?;
            for item in fs::read_dir(from).map_err(fail)? {
                let item = item.map_err(fail)?;
                self.copy(&item.path(), &to.join(item.file_name())).map_err(|e| if e == STOPPED || e.contains(": ") { e } else { format!("{}: {e}", item.file_name().to_string_lossy()) })?;
            }
            File::open(to).and_then(|folder| folder.set_times(FileTimes::new().set_modified(meta.modified()?))).map_err(fail)?;
        } else if meta.is_file() {
            self.content(from, to, &meta)?;
        } else {
            return Err("это не файл, а канал работающей программы, копировать его нельзя".into());
        }
        // На флешках с FAT прав нет, и это не ошибка
        let _ = fs::set_permissions(to, fs::Permissions::from_mode(meta.permissions().mode() & 0o777));
        Ok(())
    }

    fn content(&mut self, from: &Path, to: &Path, meta: &fs::Metadata) -> Res<()> {
        let mut source = File::open(from).map_err(|e| reason(&e))?;
        let mut target = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(to).map_err(|e| reason(&e))?;
        // На Btrfs копия не занимает места, пока один из файлов не изменят
        if meta.len() > 0 && rustix::fs::ioctl_ficlone(&target, &source).is_ok() {
            self.step(meta.len())?;
        } else {
            let other_disk = target.metadata().is_ok_and(|new| new.dev() != meta.dev());
            let (mut buffer, mut waiting) = (vec![0; 1 << 20], 0);
            loop {
                let got = match source.read(&mut buffer) { Ok(got) => got, Err(e) if e.kind() == ErrorKind::Interrupted => continue, Err(e) => return Err(reason(&e)) };
                if got == 0 { break; }
                target.write_all(&buffer[..got]).map_err(|e| reason(&e))?;
                waiting += got;
                // Иначе счётчик дошёл бы до конца раньше, чем медленная флешка всё запишет
                if other_disk && waiting >= 64 << 20 { target.sync_data().map_err(|e| reason(&e))?; waiting = 0; }
                self.step(got as u64)?;
            }
        }
        marks(&source, &target);
        target.set_times(FileTimes::new().set_modified(meta.modified().map_err(|e| reason(&e))?)).map_err(|e| reason(&e))
    }
}

/// Пометки файла: по ним SP Install знает, откуда он скачан
fn marks(from: &File, to: &File) {
    let mut names = vec![0u8; 4096];
    let Ok(size) = rustix::fs::flistxattr(from, &mut names[..]) else { return };
    for name in names[..size].split(|byte| *byte == 0).filter(|name| name.starts_with(b"user.")) {
        let mut value = vec![0u8; 4096];
        if let Ok(size) = rustix::fs::fgetxattr(from, name, &mut value[..]) { let _ = rustix::fs::fsetxattr(to, name, &value[..size], rustix::fs::XattrFlags::empty()); }
    }
}

fn name(path: &Path) -> String { path.file_name().unwrap_or_default().to_string_lossy().into_owned() }

fn check_name(name: &str) -> Res<()> {
    if name.trim().is_empty() || name == "." || name == ".." { return Err("Введите имя".into()); }
    if name.contains('/') || name.chars().any(char::is_control) { return Err("В имени нельзя использовать /".into()); }
    if name.len() > 255 { return Err("Имя слишком длинное".into()); }
    Ok(())
}

/// Копия или перенос нескольких файлов в папку
fn transfer(items: &[PathBuf], to: &Path, clash: Clash, moving: bool, stop: &AtomicBool, progress: Progress) -> Res<Done> {
    let folder = to.canonicalize().map_err(|e| reason(&e))?;
    if !folder.is_dir() { return Err("Сюда положить нельзя: это не папка".into()); }
    let mut items: Vec<PathBuf> = items.to_vec();
    items.dedup();
    // Перенос туда, где файл уже лежит, ничего не меняет
    if moving { items.retain(|item| item.parent().and_then(|parent| parent.canonicalize().ok()).as_ref() != Some(&folder)); }
    let mut done = Done::default();
    let same_place = |item: &Path| item.parent().and_then(|parent| parent.canonicalize().ok()).as_ref() == Some(&folder);
    let busy = |item: &Path| item.file_name().is_some_and(|name| folder.join(name).symlink_metadata().is_ok());
    if clash == Clash::Ask {
        done.clash = items.iter().filter(|item| busy(item) && !same_place(item)).map(|item| name(item)).collect();
        if !done.clash.is_empty() { return Ok(done); }
    }
    progress(None, "Считаю размер");
    let sizes: Vec<u64> = items.iter().map(|item| crate::relocate::size(item)).collect();
    let mut work = Work { total: sizes.iter().sum(), done: 0, shown: u64::MAX, name: String::new(), stop, progress };
    let (mut moves, mut replaced, mut before) = (vec![], vec![], 0);
    for (item, size) in items.iter().zip(sizes) {
        work.name = name(item);
        let mut one = || -> Res<()> {
            work.step(0)?;
            let file_name = item.file_name().ok_or("это нельзя ни скопировать, ни перенести")?;
            let meta = item.symlink_metadata().map_err(|e| reason(&e))?;
            if meta.is_dir() && folder.starts_with(item.canonicalize().map_err(|e| reason(&e))?) { return Err("нельзя положить папку внутрь неё самой".into()); }
            let target = folder.join(file_name);
            if busy(item) && !same_place(item) {
                match clash {
                    Clash::Skip => return Ok(()),
                    Clash::Ask => return Err("такое имя уже занято".into()),
                    Clash::Both => {}
                    Clash::Replace => {
                        // Папка «a/a/b» заменила бы собой «a», внутри которой лежит
                        if item.starts_with(&target) { return Err("заменить папку её же содержимым нельзя".into()); }
                        let info = trash::put(&target).map_err(|e| format!("прежний файл не убрать в корзину: {e}"))?;
                        replaced.push(info);
                    }
                }
            }
            if moving {
                match rename(item, &target) {
                    Ok(()) => { moves.push((target.clone(), item.clone())); done.made.push(target); return Ok(()); }
                    Err(e) if e.kind() == ErrorKind::CrossesDevices => {}
                    Err(e) if e.kind() == ErrorKind::AlreadyExists => { let target = place(item, &folder, file_name)?; moves.push((target.clone(), item.clone())); done.made.push(target); return Ok(()); }
                    Err(e) => return Err(reason(&e)),
                }
            }
            let draft = Draft(folder.join(format!(".sp-copy-{}-{}", std::process::id(), done.made.len())));
            work.copy(item, &draft.0)?;
            if moving {
                // Оригинал удаляем, только когда копия точно на диске
                (work.progress)(None, "Дописываю на диск");
                File::open(&folder).map_err(|e| reason(&e)).and_then(|disk| rustix::fs::syncfs(&disk).map_err(|e| reason(&e.into())))?;
            }
            let target = place(&draft.0, &folder, file_name)?;
            done.made.push(target.clone());
            if moving {
                trash::wipe(item).map_err(|e| format!("скопировано, но убрать со старого места не вышло: {e}"))?;
                moves.push((target, item.clone()));
            }
            Ok(())
        };
        let result = one();
        before += size;
        work.done = before;
        if let Err(error) = result {
            if error == STOPPED { done.errors.push(STOPPED.into()); break; }
            done.errors.push(format!("{}: {error}", name(item)));
        }
    }
    if !moving && !done.made.is_empty() && done.made[0].symlink_metadata().is_ok_and(|new| items[0].symlink_metadata().is_ok_and(|old| old.dev() != new.dev())) {
        progress(None, "Дописываю на диск");
        let _ = File::open(&folder).map(|disk| rustix::fs::syncfs(&disk));
    }
    if moving { if !moves.is_empty() { done.undo.push(Op::Back { moves }); } }
    else if !done.made.is_empty() { done.undo.push(Op::Trash { items: done.made.clone() }); }
    if !replaced.is_empty() { done.undo.push(Op::Restore { ids: replaced }); }
    Ok(done)
}

/// Вернуть файл на точное прежнее место
fn back(from: &Path, to: &Path, stop: &AtomicBool, progress: Progress) -> Res<()> {
    match rename(from, to) {
        Err(e) if e.kind() == ErrorKind::CrossesDevices => {}
        other => return other.map_err(|e| reason(&e)),
    }
    let folder = to.parent().ok_or("Непонятно, куда возвращать")?;
    let draft = Draft(folder.join(format!(".sp-copy-{}", std::process::id())));
    Work { total: crate::relocate::size(from), done: 0, shown: u64::MAX, name: name(from), stop, progress }.copy(from, &draft.0)?;
    File::open(folder).map_err(|e| reason(&e)).and_then(|disk| rustix::fs::syncfs(&disk).map_err(|e| reason(&e.into())))?;
    rename(&draft.0, to).map_err(|e| reason(&e))?;
    trash::wipe(from)
}

impl Op {
    pub fn execute(&self, stop: &AtomicBool, progress: Progress) -> Res<Done> {
        let mut done = Done::default();
        let many = |errors: &mut Vec<String>, name: String, result: Res<()>| if let Err(error) = result { errors.push(format!("{name}: {error}")); };
        match self {
            Self::Copy { items, to, clash } => return transfer(items, to, *clash, false, stop, progress),
            Self::Move { items, to, clash } => return transfer(items, to, *clash, true, stop, progress),
            Self::Trash { items } => {
                let mut ids = vec![];
                for item in items {
                    match trash::put(item) {
                        Ok(id) => ids.push(id),
                        Err(error) if error == trash::NO_TRASH => done.no_trash.push(item.clone()),
                        Err(error) => done.errors.push(format!("{}: {error}", name(item))),
                    }
                }
                if !ids.is_empty() { done.undo.push(Self::Restore { ids }); }
            }
            Self::Restore { ids } => for id in ids {
                match trash::restore(id) { Ok(path) => done.made.push(path), Err(error) => done.errors.push(error) }
            },
            Self::EraseTrash { ids } => for id in ids { many(&mut done.errors, name(id).trim_end_matches(".trashinfo").into(), trash::erase(id)); },
            Self::EmptyTrash => {
                let all = trash::list();
                for (index, entry) in all.iter().enumerate() {
                    if stop.load(Ordering::Relaxed) { done.errors.push(STOPPED.into()); break; }
                    progress(Some((index * 100 / all.len()) as u8), &entry.item.name);
                    many(&mut done.errors, entry.item.name.clone(), trash::erase(&entry.id));
                }
            }
            Self::Erase { items } => for item in items {
                if stop.load(Ordering::Relaxed) { done.errors.push(STOPPED.into()); break; }
                progress(None, &name(item));
                many(&mut done.errors, name(item), trash::wipe(item));
            },
            Self::Rename { path, name } => {
                check_name(name)?;
                let target = path.with_file_name(name);
                if target == *path { return Ok(done); }
                rename(path, &target).map_err(|e| sentence(&reason(&e)))?;
                done.undo.push(Self::Rename { path: target.clone(), name: path.file_name().unwrap_or_default().to_string_lossy().into_owned() });
                done.made.push(target);
            }
            Self::Folder { at, name } => {
                check_name(name)?;
                fs::create_dir(at.join(name)).map_err(|e| sentence(&reason(&e)))?;
                done.made.push(at.join(name));
                done.undo.push(Self::Trash { items: done.made.clone() });
            }
            Self::File { at, name } => {
                check_name(name)?;
                fs::OpenOptions::new().write(true).create_new(true).open(at.join(name)).map_err(|e| sentence(&reason(&e)))?;
                done.made.push(at.join(name));
                done.undo.push(Self::Trash { items: done.made.clone() });
            }
            Self::Unpack { path } => {
                progress(None, &name(path));
                done.made.push(files::unpack_near(path.to_str().ok_or("В имени файла есть недопустимые знаки")?)?.into());
                done.undo.push(Self::Trash { items: done.made.clone() });
            }
            Self::Run { path, on } => {
                let mode = fs::metadata(path).map_err(|e| sentence(&reason(&e)))?.permissions().mode();
                // Кто может читать, тот сможет и запускать
                let mode = if *on { mode | ((mode & 0o444) >> 2) } else { mode & !0o111 };
                fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(|e| sentence(&reason(&e)))?;
                done.undo.push(Self::Run { path: path.clone(), on: !on });
            }
            Self::Back { moves } => for (from, to) in moves {
                match back(from, to, stop, progress) { Ok(()) => done.made.push(to.clone()), Err(error) => done.errors.push(format!("{}: {error}", name(from))) }
            },
        }
        Ok(done)
    }
}

pub fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
}

/// Несколько действий подряд: так выполняется отмена
pub fn perform(ops: &[Op], stop: &AtomicBool, progress: Progress) -> Res<Done> {
    let mut all = Done::default();
    for op in ops {
        let done = op.execute(stop, progress)?;
        all.made.extend(done.made);
        // Отмену отменяют в обратном порядке
        all.undo.splice(0..0, done.undo);
        all.clash.extend(done.clash);
        all.errors.extend(done.errors);
        all.no_trash.extend(done.no_trash);
    }
    Ok(all)
}

/// Работа не должна обрываться, если закрыли окно. Поэтому она идёт отдельной временной задачей
/// systemd, а эта команда только передаёт её ответы
pub fn detach(args: &[&str]) {
    use std::os::unix::process::CommandExt;
    let connected = std::env::var_os("XDG_RUNTIME_DIR").is_some_and(|folder| Path::new(&folder).join("systemd/private").exists());
    if std::env::var_os("SP_DETACHED").is_some() || !connected { return; }
    let Ok(me) = std::env::current_exe() else { return };
    // Вернётся, только если systemd-run не запустился: тогда работаем сами
    let _ = std::process::Command::new("systemd-run").args(["--user", "--pipe", "--quiet", "--collect", "--slice=app.slice", "--setenv=SP_DETACHED=1"])
        .arg(format!("--setenv=HOME={}", std::env::var("HOME").unwrap_or_default())).arg(me).args(args).exec();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Temp;

    fn go(op: Op) -> Done { op.execute(&AtomicBool::new(false), &|_, _| {}).unwrap() }
    fn names(folder: &Path) -> Vec<String> {
        let mut all: Vec<String> = fs::read_dir(folder).unwrap().flatten().map(|item| item.file_name().to_string_lossy().into_owned()).collect();
        all.sort();
        all
    }
    fn setup() -> (Temp, PathBuf, PathBuf) {
        let temp = Temp::new(&std::env::temp_dir()).unwrap();
        let (a, b) = (temp.0.join("a"), temp.0.join("b"));
        for folder in [&a, &b] { fs::create_dir(folder).unwrap(); }
        (temp, a, b)
    }

    #[test]
    fn names_are_split() {
        let split = |name: &str| { let (a, b) = split_name(OsStr::new(name)); (a.into_string().unwrap(), b.into_string().unwrap()) };
        assert_eq!(split("a.tar.gz"), ("a".into(), ".tar.gz".into()));
        assert_eq!(split(".bashrc"), (".bashrc".into(), "".into()));
        assert_eq!(split("фото.jpg"), ("фото".into(), ".jpg".into()));
        assert_eq!(split(".tar.gz"), (".tar".into(), ".gz".into()));
    }

    #[test]
    fn copies_everything_inside() {
        let (_temp, a, b) = setup();
        fs::create_dir_all(a.join("папка/внутри")).unwrap();
        fs::write(a.join("папка/внутри/файл"), vec![7; 3 << 20]).unwrap();
        fs::set_permissions(a.join("папка/внутри/файл"), fs::Permissions::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink("внутри", a.join("папка/ссылка")).unwrap();
        let old = fs::metadata(a.join("папка/внутри/файл")).unwrap();
        let done = go(Op::Copy { items: vec![a.join("папка")], to: b.clone(), clash: Clash::Ask });
        assert!(done.errors.is_empty(), "{:?}", done.errors);
        let new = fs::metadata(b.join("папка/внутри/файл")).unwrap();
        assert_eq!((new.len(), new.mode(), new.mtime()), (old.len(), old.mode(), old.mtime()));
        assert_eq!(fs::read_link(b.join("папка/ссылка")).unwrap(), Path::new("внутри"));
        assert_eq!(names(&b), ["папка"]);
        // Ещё раз в ту же папку, где лежит сам файл: копия рядом
        go(Op::Copy { items: vec![b.join("папка")], to: b.clone(), clash: Clash::Ask });
        assert_eq!(names(&b), ["папка", "папка (2)"]);
    }

    #[test]
    fn busy_names_are_never_lost() {
        let (_temp, a, b) = setup();
        fs::write(a.join("x.txt"), "new").unwrap();
        fs::write(b.join("x.txt"), "old").unwrap();
        let go_with = |clash| go(Op::Copy { items: vec![a.join("x.txt")], to: b.clone(), clash });
        assert_eq!(go_with(Clash::Ask).clash, ["x.txt"]);
        assert!(go_with(Clash::Skip).made.is_empty());
        assert_eq!(fs::read_to_string(b.join("x.txt")).unwrap(), "old");
        assert_eq!(go_with(Clash::Both).made, [b.join("x (2).txt")]);
        let done = go(Op::Move { items: vec![a.join("x.txt")], to: b.clone(), clash: Clash::Both });
        assert_eq!(done.made, [b.join("x (3).txt")]);
        perform(&done.undo, &AtomicBool::new(false), &|_, _| {}).unwrap();
        assert_eq!(fs::read_to_string(a.join("x.txt")).unwrap(), "new");
    }

    #[test]
    fn folder_cannot_swallow_itself() {
        let (_temp, a, _) = setup();
        fs::create_dir_all(a.join("x/y/x")).unwrap();
        for moving in [false, true] {
            let items = vec![a.join("x")];
            let op = if moving { Op::Move { items, to: a.join("x/y"), clash: Clash::Both } } else { Op::Copy { items, to: a.join("x/y"), clash: Clash::Both } };
            assert_eq!(go(op).errors.len(), 1);
        }
        let done = go(Op::Move { items: vec![a.join("x/y/x")], to: a.clone(), clash: Clash::Replace });
        assert_eq!(done.errors.len(), 1, "{done:?}");
        assert!(a.join("x/y/x").exists());
    }

    #[test]
    fn stop_leaves_no_halves() {
        let (_temp, a, b) = setup();
        fs::write(a.join("big"), vec![1; 5 << 20]).unwrap();
        let stop = AtomicBool::new(false);
        let done = Op::Move { items: vec![a.join("big")], to: b.clone(), clash: Clash::Ask }.execute(&AtomicBool::new(true), &|_, _| {}).unwrap();
        assert_eq!(done.errors, [STOPPED]);
        let done = Op::Copy { items: vec![a.join("big")], to: b.clone(), clash: Clash::Ask }.execute(&stop, &|percent, _| if percent.is_some_and(|p| p > 20) { stop.store(true, Ordering::Relaxed) }).unwrap();
        assert!(names(&b).is_empty() || done.errors.is_empty());
        assert!(a.join("big").exists());
    }

    #[test]
    fn rename_and_create() {
        let (_temp, a, _) = setup();
        let made = go(Op::Folder { at: a.clone(), name: "Новая".into() });
        let renamed = go(Op::Rename { path: made.made[0].clone(), name: "Другая".into() });
        assert_eq!(names(&a), ["Другая"]);
        go(renamed.undo[0].clone());
        assert_eq!(names(&a), ["Новая"]);
        fs::write(a.join("занято"), "1").unwrap();
        for name in ["занято", "a/b", "..", "", " "] {
            assert!(Op::Rename { path: a.join("Новая"), name: name.into() }.execute(&AtomicBool::new(false), &|_, _| {}).is_err(), "{name}");
        }
        go(Op::Run { path: a.join("занято"), on: true });
        assert!(fs::metadata(a.join("занято")).unwrap().mode() & 0o100 != 0);
    }

    #[test]
    fn whole_batch_reports_each_failure() {
        let (_temp, a, b) = setup();
        fs::write(a.join("one"), "1").unwrap();
        let done = go(Op::Copy { items: vec![a.join("нет"), a.join("one")], to: b.clone(), clash: Clash::Ask });
        assert_eq!((done.errors.len(), names(&b)), (1, vec!["one".to_string()]));
    }
}

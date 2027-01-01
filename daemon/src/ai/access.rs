//! Что помощник может читать. Читает не модель, а этот код, поэтому запреты нельзя обойти словами.
//! Путь сначала раскрывается до настоящего: ссылка из обычной папки в ~/.ssh не поможет.
use super::rules::Access;
use crate::{Res, folder};
use std::io::Read;
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// Здесь лежат не файлы, а внутренности работающей системы: в том числе чужие переменные с токенами
const NEVER: &[&str] = &["/proc", "/sys", "/dev", "/run", "/root"];
const SECRET_NAMES: &[&str] = &["shadow", "gshadow", "id_rsa", "id_ed25519", "id_ecdsa", "credentials", "secrets", "password", "passwd-s", "парол"];
const SECRET_KINDS: &[&str] = &["pem", "key", "kdbx", "kdb", "p12", "pfx", "gpg", "asc", "keystore", "ovpn", "nmconnection"];

/// Похоже ли на пароли, ключи или данные программ
pub fn secret(path: &Path, home: &Path) -> bool {
    if NEVER.iter().any(|place| path.starts_with(place)) { return true; }
    // Скрытые папки в домашней: браузеры, мессенджеры, ssh, токены
    if path.strip_prefix(home).is_ok_and(|inside| inside.components().any(|part| part.as_os_str().to_string_lossy().starts_with('.'))) { return true; }
    let name = path.file_name().map(|name| name.to_string_lossy().to_lowercase()).unwrap_or_default();
    if name == ".env" || name.starts_with(".env.") { return true; }
    SECRET_NAMES.iter().any(|word| name.contains(word)) || path.extension().is_some_and(|kind| SECRET_KINDS.iter().any(|secret| kind.eq_ignore_ascii_case(secret)))
        || ["/etc/ssl/private", "/etc/NetworkManager/system-connections", "/etc/wpa_supplicant"].iter().any(|place| path.starts_with(place))
}

/// Настоящий путь, если его можно читать без отдельного вопроса. Err(None) - спросить про папку
pub fn readable(path: &str, access: Access, home: &Path) -> Result<PathBuf, Option<String>> {
    let path = match path.strip_prefix("~/") { Some(rest) => home.join(rest), None if path == "~" => home.into(), None => path.into() };
    if !path.is_absolute() { return Err(Some("Нужен полный путь".into())); }
    let real = path.canonicalize().map_err(|_| Some(format!("Нет такого файла или папки: {}", path.display())))?;
    match access {
        Access::All => Ok(real),
        Access::Folders => Err(None),
        Access::Home if secret(&real, home) => Err(Some("Это пароли, ключи или данные программ: они закрыты от помощника".into())),
        Access::Home => Ok(real),
    }
}

/// Начало текстового файла
pub fn read(path: &Path) -> Res<String> {
    const LIMIT: usize = 60_000;
    let file = std::fs::OpenOptions::new().read(true).custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32).open(path)
        .map_err(|_| "Нет права читать этот файл".to_string())?;
    let kind = file.metadata().map_err(|e| e.to_string())?.file_type();
    if kind.is_dir() { return Err("Это папка, для неё есть list_folder".into()); }
    if kind.is_fifo() || kind.is_socket() || kind.is_char_device() || kind.is_block_device() { return Err("Это не обычный файл".into()); }
    let mut data = vec![];
    file.take(LIMIT as u64 + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
    if data.contains(&0) { return Err("Это не текстовый файл".into()); }
    let cut = data.len() > LIMIT;
    let text = String::from_utf8_lossy(&data[..data.len().min(LIMIT)]).into_owned();
    // Ключ, лежащий в файле с обычным именем
    if text.contains("PRIVATE KEY-----") { return Err("Внутри закрытый ключ, такой файл помощнику не отдаётся".into()); }
    Ok(if cut { text + "\n[файл длиннее, показано начало]" } else { text })
}

/// Описание для человека
pub fn show(path: &Path) -> String { folder::show(path) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Temp;

    #[test]
    fn secrets_stay_closed() {
        let home = Path::new("/home/me");
        for path in ["/home/me/.ssh/config", "/home/me/.mozilla/x/logins.json", "/home/me/Документы/пароли.txt", "/home/me/a/server.key",
            "/etc/shadow", "/proc/1/environ", "/run/user/1000/x", "/home/me/project/.env", "/etc/NetworkManager/system-connections/wifi"] {
            assert!(secret(Path::new(path), home), "{path}");
        }
        for path in ["/home/me/Загрузки/a.pdf", "/etc/fstab", "/var/log/apt/history.log", "/home/me/keyboard.txt"] { assert!(!secret(Path::new(path), home), "{path}"); }
    }

    #[test]
    fn link_does_not_open_secrets() {
        let temp = Temp::new(&std::env::temp_dir()).unwrap();
        let home = temp.0.canonicalize().unwrap();
        std::fs::create_dir(home.join(".ssh")).unwrap();
        std::fs::write(home.join(".ssh/config"), "x").unwrap();
        std::fs::write(home.join("notes"), "-----BEGIN OPENSSH PRIVATE KEY-----").unwrap();
        std::os::unix::fs::symlink(".ssh/config", home.join("plain")).unwrap();
        let path = |name: &str| home.join(name).to_string_lossy().into_owned();
        assert!(readable(&path("plain"), Access::Home, &home).is_err());
        assert!(readable(&path("plain"), Access::All, &home).is_ok());
        assert_eq!(readable(&path("notes"), Access::Folders, &home), Err(None));
        assert!(read(&home.join("notes")).is_err());
    }
}

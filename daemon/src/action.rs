//! Полный список того, что служба умеет делать с системой. Другого пути нет:
//! запрос, который не совпал ни с одной строкой, отклоняется при разборе.
use crate::ai::providers::{self, Provider};
use crate::{Progress, Res, apt, catalog, files, games, snapshots, users};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Action {
    /// Узнать о новых версиях программ
    Refresh,
    /// Снимок, затем обновление всех пакетов Debian и SP Linux
    Upgrade,
    /// Программа из подключённых источников APT
    Install { package: String },
    Remove { package: String },
    /// Скачанный файл .deb. Сумма доказывает, что ставим тот файл, который показали человеку
    InstallFile { path: String, sha256: String },
    /// Steam, 32-битные библиотеки для игр и показ FPS
    GamesInstall,
    /// Источник Anthropic и Claude Code из него
    AiInstall { #[serde(default)] ai: Provider },
    AiRemove { #[serde(default)] ai: Provider },
    AiSpace { gb: u32 },
    SnapshotCreate { note: String },
    SnapshotDelete { id: String },
    /// Вернуть систему к снимку, сработает после перезагрузки
    Rollback { id: String },
    /// Сейчас загружен снимок «на пробу»: сделать его основной системой
    KeepTry,
    UserAdd { login: String, name: String, password: String, admin: bool },
    UserRemove { login: String, files: bool },
    UserPassword { login: String, password: String },
    UserAdmin { login: String, admin: bool },
    /// Раскладки клавиатуры для всей системы и экрана входа
    Keyboard { layouts: String, options: String },
    /// Папка для копий на диске, где хозяин - администратор
    BackupFolder { place: String, login: String },
    /// Перезапустить зависшую службу сети или Bluetooth
    Restart { service: String },
}

impl Action {
    /// Что увидит человек в запросе пароля и в журнале. Паролей здесь нет.
    pub fn title(&self) -> String {
        match self {
            Self::Refresh => "Проверить обновления".into(),
            Self::Upgrade => "Обновить систему".into(),
            Self::Install { package } => format!("Установить {package}"),
            Self::Remove { package } => format!("Удалить {package}"),
            Self::InstallFile { path, .. } => format!("Установить файл {}", files::file_name(path)),
            Self::GamesInstall => "Установить Steam".into(),
            Self::AiInstall { ai } => format!("Установить {}", ai.name()),
            Self::AiRemove { ai } => format!("Удалить {}", ai.name()),
            Self::AiSpace { gb: 0 } => "Место для ИИ без предела".into(),
            Self::AiSpace { gb } => format!("Место для ИИ: не больше {gb} ГБ"),
            Self::SnapshotCreate { note } if note.is_empty() => "Сделать снимок системы".into(),
            Self::SnapshotCreate { note } => format!("Сделать снимок системы: {note}"),
            Self::SnapshotDelete { id } => format!("Удалить снимок от {}", snapshots::date(id)),
            Self::Rollback { id } => format!("Вернуть систему к {}", snapshots::date(id)),
            Self::KeepTry => "Оставить восстановленную систему".into(),
            Self::UserAdd { login, admin: true, .. } => format!("Добавить администратора {login}"),
            Self::UserAdd { login, .. } => format!("Добавить пользователя {login}"),
            Self::UserRemove { login, files: true } => format!("Удалить пользователя {login} вместе с файлами"),
            Self::UserRemove { login, .. } => format!("Удалить пользователя {login}, файлы оставить"),
            Self::UserPassword { login, .. } => format!("Сменить пароль пользователя {login}"),
            Self::UserAdmin { login, admin: true } => format!("Дать {login} права администратора"),
            Self::UserAdmin { login, .. } => format!("Забрать у {login} права администратора"),
            Self::Keyboard { layouts, .. } => format!("Раскладки клавиатуры: {layouts}"),
            Self::BackupFolder { place, .. } => format!("Создать папку для копий на диске {}", files::file_name(place)),
            Self::Restart { service } => format!("Перезапустить {}", if service == "network" { "сеть" } else { "Bluetooth" }),
        }
    }

    /// Право polkit. Кому и с паролем ли его давать, написано в files/org.splinux.policy
    pub fn permission(&self) -> &'static str {
        match self {
            Self::Refresh => "org.splinux.refresh",
            Self::Upgrade | Self::SnapshotCreate { .. } | Self::Restart { .. } => "org.splinux.update",
            Self::Install { .. } | Self::Remove { .. } | Self::InstallFile { .. } | Self::GamesInstall | Self::AiInstall { .. } | Self::AiRemove { .. } | Self::AiSpace { .. } | Self::BackupFolder { .. } => "org.splinux.software",
            Self::SnapshotDelete { .. } | Self::Rollback { .. } | Self::KeepTry => "org.splinux.rollback",
            Self::UserAdd { .. } | Self::UserRemove { .. } | Self::UserPassword { .. } | Self::UserAdmin { .. } => "org.splinux.users",
            Self::Keyboard { .. } => "org.splinux.keyboard",
        }
    }

    /// Обратное действие для кнопки «Отменить» в журнале.
    pub fn undo(&self) -> Option<Action> {
        match self {
            Self::Install { package } => Some(Self::Remove { package: package.clone() }),
            Self::Remove { package } => Some(Self::Install { package: package.clone() }),
            Self::GamesInstall => Some(Self::Remove { package: "sp-games".into() }),
            Self::AiInstall { ai } => Some(Self::AiRemove { ai: *ai }),
            Self::AiRemove { ai } => Some(Self::AiInstall { ai: *ai }),
            Self::AiSpace { .. } => Some(Self::AiSpace { gb: crate::ai::space::current_limit() as u32 }),
            Self::UserAdmin { login, admin } => Some(Self::UserAdmin { login: login.clone(), admin: !admin }),
            _ => None,
        }
    }

    /// Проверка до запроса пароля: зачем спрашивать, если всё равно откажем.
    pub fn check(&self, caller: &str) -> Res<()> {
        match self {
            Self::Install { package } | Self::Remove { package } => apt::check_name(package),
            Self::InstallFile { path, .. } if !path.starts_with('/') || !path.ends_with(".deb") => Err("Нужен полный путь к файлу .deb".into()),
            Self::SnapshotCreate { note } if note.chars().count() > 80 || note.chars().any(char::is_control) => Err("Слишком длинная подпись снимка".into()),
            Self::SnapshotDelete { id } | Self::Rollback { id } => snapshots::check_id(id),
            Self::UserAdd { login, name, password, .. } => users::check_new(login, name, password),
            Self::UserPassword { login, password } => users::check_password(password).and(users::check_exists(login)),
            Self::UserRemove { login, .. } | Self::UserAdmin { login, admin: false } => {
                users::check_exists(login)?;
                if login == caller { return Err("Со своей учётной записью так сделать нельзя: попросите другого администратора".into()); }
                Ok(())
            }
            Self::UserAdmin { login, .. } => users::check_exists(login),
            Self::BackupFolder { login, .. } if login != caller => Err("Папку можно создать только для себя".into()),
            Self::BackupFolder { place, .. } => crate::backup::check_place(place),
            Self::Keyboard { layouts, options } => users::check_keyboard(layouts, options),
            Self::Restart { service } if !["network", "bluetooth"].contains(&service.as_str()) => Err("Эту службу перезапускать нельзя".into()),
            _ => Ok(()),
        }
    }

    pub fn execute(&self, progress: Progress) -> Res<()> {
        match self {
            Self::Restart { service } => crate::cmd::run(&["systemctl", "restart", if service == "network" { "NetworkManager.service" } else { "bluetooth.service" }]).map(drop),
            Self::BackupFolder { place, login } => crate::backup::create_folder(place, login),
            Self::Refresh => {
                apt::refresh(progress)?;
                progress(None, "Готовлю список программ");
                catalog::build_debian()
            }
            Self::Upgrade => {
                progress(None, "Делаю снимок системы");
                snapshots::create_if_supported("Перед обновлением")?;
                apt::upgrade(progress)
            }
            Self::Install { package } => apt::install(package, progress),
            Self::Remove { package } => apt::remove(package, progress),
            Self::InstallFile { path, sha256 } => {
                let copy = files::take_copy(path, sha256)?;
                progress(None, "Делаю снимок системы");
                snapshots::create_if_supported(&format!("Перед установкой {}", files::file_name(path)))?;
                apt::install(&copy.path, progress)
            }
            Self::GamesInstall => games::install(progress),
            Self::AiInstall { ai } => providers::install(*ai, progress),
            Self::AiRemove { ai } => providers::remove(*ai, progress),
            Self::AiSpace { gb } => crate::ai::space::set_limit(*gb),
            Self::SnapshotCreate { note } => snapshots::create(if note.is_empty() { "Сделан вручную" } else { note }, false).map(drop),
            Self::SnapshotDelete { id } => snapshots::delete(id),
            Self::Rollback { id } => snapshots::rollback(id),
            Self::KeepTry => snapshots::keep_try(),
            Self::UserAdd { login, name, password, admin } => users::add(login, name, password, *admin),
            Self::UserRemove { login, files } => users::remove(login, *files),
            Self::UserPassword { login, password } => users::set_password(login, password),
            Self::UserAdmin { login, admin } => users::set_admin(login, *admin),
            Self::Keyboard { layouts, options } => users::set_keyboard(layouts, options),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Action, serde_json::Error> {
        serde_json::from_str(text)
    }

    #[test]
    fn only_known_actions() {
        assert_eq!(parse(r#"{"do":"install","package":"gimp"}"#).unwrap(), Action::Install { package: "gimp".into() });
        assert!(parse(r#"{"do":"run","command":"rm -rf /"}"#).is_err());
        assert!(parse(r#"{"do":"install","package":"gimp","extra":1}"#).is_err());
    }

    #[test]
    fn bad_values_are_refused() {
        for text in [
            r#"{"do":"install","package":"-oDPkg::Pre-Invoke=sh"}"#,
            r#"{"do":"install","package":"./evil.deb"}"#,
            r#"{"do":"remove","package":"a b"}"#,
            r#"{"do":"backup-folder","place":"/etc","login":"me"}"#,
            r#"{"do":"backup-folder","place":"/media/me/x","login":"root"}"#,
            r#"{"do":"rollback","id":"../../etc"}"#,
            r#"{"do":"snapshot-delete","id":""}"#,
            r#"{"do":"install-file","path":"x.deb","sha256":""}"#,
            r#"{"do":"user-add","login":"root","name":"","password":"12345678","admin":true}"#,
            r#"{"do":"user-add","login":"new","name":"a:b","password":"12345678","admin":true}"#,
            r#"{"do":"user-add","login":"new","name":"a","password":"1\nroot:1","admin":true}"#,
            r#"{"do":"keyboard","layouts":"us\"; rm","options":""}"#,
        ] {
            assert!(parse(text).unwrap().check("me").is_err(), "{text}");
        }
    }

    #[test]
    fn password_is_not_in_title() {
        let action = parse(r#"{"do":"user-password","login":"anna","password":"секрет123"}"#).unwrap();
        assert!(!action.title().contains("секрет"));
        assert!(action.undo().is_none());
    }
}

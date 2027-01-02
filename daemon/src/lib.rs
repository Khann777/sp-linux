//! Общий код службы sp-daemon и команды spctl.
//!
//! Правило простое: всё, что меняет систему, делает sp-daemon и только из списка
//! `action::Action`. Всё, что можно сделать без прав администратора, делает spctl.
pub mod action;
pub mod ai;
pub mod apt;
pub mod autostart;
pub mod backup;
pub mod bus;
pub mod catalog;
pub mod claude;
pub mod cmd;
pub mod files;
pub mod folder;
pub mod relocate;
pub mod games;
pub mod journal;
pub mod known;
pub mod local;
pub mod look;
pub mod manager;
pub mod monitor;
pub mod snapshots;
pub mod users;
pub mod vdf;

/// Ошибка - это готовая фраза для человека.
pub type Res<T> = Result<T, String>;

/// Ход работы: сколько процентов (если известно) и что происходит.
pub type Progress<'a> = &'a (dyn Fn(Option<u8>, &str) + Sync);

pub const BUS_NAME: &str = "org.splinux.Daemon";
pub const BUS_PATH: &str = "/org/splinux/Daemon";
/// Лежит в @cache, поэтому откат системы её не трогает.
pub const CACHE_DIR: &str = "/var/cache/sp-linux";

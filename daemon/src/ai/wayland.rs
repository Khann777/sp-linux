//! Отдельный вход на экран для программ из песочницы. Через обычный сокет Wayland программа могла бы
//! снимать экран, читать буфер обмена в фоне и нажимать клавиши за человека. Протокол security-context
//! говорит Hyprland, что за этим сокетом чужая программа, и такие возможности он ей не показывает.
use crate::Res;
use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg};
use std::io::{IoSlice, Read};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::time::Duration;

/// Пока живёт, сокет действует
pub struct Door(#[allow(dead_code)] OwnedFd);

fn text(value: &str) -> Vec<u8> {
    let mut out = (value.len() as u32 + 1).to_ne_bytes().to_vec();
    out.extend(value.as_bytes());
    out.push(0);
    while out.len() % 4 != 0 { out.push(0); }
    out
}
fn message(object: u32, code: u16, body: &[u8]) -> Vec<u8> {
    let mut out = object.to_ne_bytes().to_vec();
    out.extend((((body.len() as u32 + 8) << 16) | u32::from(code)).to_ne_bytes());
    out.extend(body);
    out
}
fn send(stream: &UnixStream, data: &[u8], fds: &[BorrowedFd]) -> Res<()> {
    let mut space = [std::mem::MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(2))];
    let mut extra = SendAncillaryBuffer::new(&mut space);
    if !fds.is_empty() { extra.push(SendAncillaryMessage::ScmRights(fds)); }
    let sent = sendmsg(stream, &[IoSlice::new(data)], &mut extra, SendFlags::NOSIGNAL).map_err(|e| format!("Экран не отвечает: {e}"))?;
    if sent == data.len() { Ok(()) } else { Err("Экран не отвечает".into()) }
}
fn number(data: &[u8], at: usize) -> u32 { data.get(at..at + 4).map_or(0, |b| u32::from_ne_bytes(b.try_into().unwrap())) }

/// Читать ответы, пока не придёт подтверждение с этим номером
fn wait(stream: &mut UnixStream, callback: u32, mut each: impl FnMut(u32, u16, &[u8])) -> Res<()> {
    loop {
        let mut head = [0; 8];
        stream.read_exact(&mut head).map_err(|e| format!("Экран не отвечает: {e}"))?;
        let (object, size, code) = (number(&head, 0), number(&head, 4) >> 16, (number(&head, 4) & 0xffff) as u16);
        let mut body = vec![0; (size as usize).saturating_sub(8)];
        stream.read_exact(&mut body).map_err(|e| format!("Экран не отвечает: {e}"))?;
        match (object, code) {
            (1, 0) => return Err("Экран отказал программе из песочницы".into()),
            (object, 0) if object == callback => return Ok(()),
            _ => each(object, code, &body),
        }
    }
}

/// Создать сокет path, через который окна открываются без лишних прав
pub fn door(path: &Path, app: &str) -> Res<Door> {
    let display = std::env::var("WAYLAND_DISPLAY").map_err(|_| "Нет рабочего стола")?;
    let mut stream = UnixStream::connect(super::runtime_dir()?.join(display)).map_err(|e| format!("Нет связи с экраном: {e}"))?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).map_err(|e| e.to_string())?;
    // wl_display: get_registry -> 2, sync -> 3
    send(&stream, &[message(1, 1, &2u32.to_ne_bytes()), message(1, 0, &3u32.to_ne_bytes())].concat(), &[])?;
    let mut manager = None;
    wait(&mut stream, 3, |object, code, body| {
        let name = b"wp_security_context_manager_v1\0";
        if object == 2 && code == 0 && body.get(8..8 + name.len()) == Some(name) { manager = Some(number(body, 0)); }
    })?;
    let manager = manager.ok_or("Композитор не умеет изолировать окна, поэтому программа не запущена")?;
    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path).map_err(|e| format!("Не удалось создать сокет: {e}"))?;
    let (theirs, ours) = rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC).map_err(|e| e.to_string())?;
    let bind = [&manager.to_ne_bytes()[..], &text("wp_security_context_manager_v1"), &1u32.to_ne_bytes(), &4u32.to_ne_bytes()].concat();
    send(&stream, &message(2, 0, &bind), &[])?;
    send(&stream, &message(4, 1, &5u32.to_ne_bytes()), &[listener.as_fd(), theirs.as_fd()])?;
    send(&stream, &[message(5, 1, &text("org.splinux")), message(5, 2, &text(app)), message(5, 4, &[]), message(1, 0, &6u32.to_ne_bytes())].concat(), &[])?;
    wait(&mut stream, 6, |_, _, _| ())?;
    Ok(Door(ours))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_are_padded() {
        assert_eq!(text("abc").len(), 8);
        assert_eq!(text("abcd").len(), 12);
        assert_eq!(number(&message(5, 4, &[]), 4), 8 << 16 | 4);
    }
}

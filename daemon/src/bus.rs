//! Связь со службой sp-daemon через D-Bus.
use crate::action::Action;
use crate::{BUS_NAME, BUS_PATH, Progress, Res};

pub fn proxy(connection: &zbus::blocking::Connection) -> Res<zbus::blocking::Proxy<'static>> {
    zbus::blocking::Proxy::new(connection, BUS_NAME, BUS_PATH, BUS_NAME).map_err(explain)
}
pub fn explain(error: zbus::Error) -> String {
    match error {
        zbus::Error::MethodError(_, Some(text), _) => text,
        other => format!("Служба sp-daemon не отвечает: {other}"),
    }
}
pub fn connect() -> Res<zbus::blocking::Connection> {
    zbus::blocking::Connection::system().map_err(explain)
}

/// Передать действие службе и показывать ход работы
pub fn ask_daemon(action: &Action, progress: Progress) -> Res<()> {
    let connection = connect()?;
    let daemon = proxy(&connection)?;
    let signals = daemon.receive_signal("Progress").map_err(explain)?;
    std::thread::scope(|scope| {
        scope.spawn(move || {
            for signal in signals {
                if let Ok((percent, text)) = signal.body().deserialize::<(i32, String)>() {
                    progress(u8::try_from(percent).ok(), &text);
                }
            }
        });
        let result = daemon.call_method("Run", &(serde_json::to_string(action).unwrap(),)).map(drop).map_err(explain);
        // Связь закрыта - поток с сообщениями заканчивается
        let _ = connection.clone().close();
        result
    })
}

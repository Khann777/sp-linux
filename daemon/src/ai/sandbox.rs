//! Изоляция через bubblewrap, тот же способ, что у программ Flathub. Внутри видно саму систему
//! (только для чтения) и то, что перечислено явно. Домашняя папка пуста, чужих процессов нет.
use super::{CLAUDE, claude_home, home, private_dir};
use crate::Res;
use std::path::Path;
use std::process::Command;

pub struct Sandbox(Vec<String>);

/// Из /etc нужны имена сайтов, сертификаты, шрифты и часовой пояс. Паролей и настроек сети там нет
const ETC: &[&str] = &["alternatives", "ca-certificates", "fonts", "gai.conf", "group", "hosts", "ld.so.cache", "ld.so.conf", "ld.so.conf.d",
    "localtime", "mime.types", "nsswitch.conf", "passwd", "profile", "resolv.conf", "services", "ssl", "timezone"];

impl Sandbox {
    pub fn new(network: bool) -> Self {
        let mut it = Self(vec![]);
        it.add(&["bwrap", "--unshare-all", "--unshare-user", "--disable-userns", "--die-with-parent", "--new-session", "--clearenv",
            "--ro-bind", "/usr", "/usr", "--symlink", "usr/bin", "/bin", "--symlink", "usr/sbin", "/sbin", "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib64", "/lib64",
            "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--dir", "/run", "--dir", "/var", "--symlink", "../tmp", "/var/tmp"]);
        if network { it.add(&["--share-net"]); }
        for name in ETC {
            let path = format!("/etc/{name}");
            it.add(&["--ro-bind-try", &path, &path]);
        }
        let home = home().to_string_lossy().into_owned();
        it.add(&["--perms", "0700", "--tmpfs", &home]);
        it.env("HOME", &home);
        it.env("PATH", "/usr/local/bin:/usr/bin:/bin:/usr/games");
        // По этой пометке список агентов отличает свои процессы от чужих
        it.env("SP_AI", "1");
        for name in ["LANG", "LC_ALL", "USER", "TZ"] { it.pass(name); }
        it
    }

    fn add(&mut self, args: &[&str]) { self.0.extend(args.iter().map(|arg| arg.to_string())); }
    pub fn env(&mut self, name: &str, value: &str) { self.add(&["--setenv", name, value]); }
    pub fn pass(&mut self, name: &str) {
        if let Ok(value) = std::env::var(name) { self.env(name, &value); }
    }
    /// Папка или файл на том же месте, что и снаружи
    pub fn show(&mut self, path: &Path) { self.show_as(path, path); }
    pub fn show_as(&mut self, path: &Path, inside: &Path) { self.add(&["--ro-bind", &path.to_string_lossy(), &inside.to_string_lossy()]); }
    pub fn device(&mut self, path: &Path) { self.add(&["--dev-bind-try", &path.to_string_lossy(), &path.to_string_lossy()]); }
    pub fn open(&mut self, path: &Path) { self.open_as(path, path); }
    pub fn open_as(&mut self, path: &Path, inside: &Path) { self.add(&["--bind", &path.to_string_lossy(), &inside.to_string_lossy()]); }

    pub fn command(mut self, folder: &Path, line: &[&str]) -> Command {
        self.add(&["--chdir", &folder.to_string_lossy(), "--"]);
        self.add(line);
        let mut command = Command::new(&self.0[0]);
        command.args(&self.0[1..]);
        command
    }

    /// Изоляция для Claude Code. talks - где хранить запись разговора: у каждого агента своя,
    /// чтобы один не читал работу другого
    pub fn claude(talks: &Path) -> Res<Self> {
        if !Path::new(CLAUDE).exists() { return Err("Claude Code не установлен".into()); }
        let place = claude_home();
        private_dir(&place.join("projects"))?;
        private_dir(talks)?;
        let mut it = Self::new(true);
        it.open(&place);
        it.open_as(talks, &place.join("projects"));
        it.env("CLAUDE_CONFIG_DIR", &place.to_string_lossy());
        // Никакой статистики, отчётов об ошибках и самостоятельных обновлений: обновляет APT
        for name in ["CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "DISABLE_TELEMETRY", "DISABLE_ERROR_REPORTING", "DISABLE_UPDATES"] { it.env(name, "1"); }
        // Прокси и свой ключ, если человек сам указал их для системы
        for name in ["ANTHROPIC_API_KEY", "ANTHROPIC_BASE_URL", "HTTPS_PROXY", "https_proxy", "NO_PROXY", "no_proxy", "NODE_EXTRA_CA_CERTS"] { it.pass(name); }
        Ok(it)
    }
}

/// Понятная причина вместо вывода чужой программы
pub fn explain(error: std::io::Error) -> String { format!("Не запустилась изоляция (bwrap): {error}") }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd;

    #[test]
    fn home_and_processes_are_hidden() {
        // В сборочной среде пространства имён бывают запрещены, там проверять нечего
        if cmd::run(&["bwrap", "--unshare-all", "--ro-bind", "/", "/", "true"]).is_err() { return; }
        let out = Sandbox::new(false).command(Path::new("/"), &["sh", "-c", "ls -A \"$HOME\" | wc -l; ls /proc | grep -c '^[0-9]'; ls /etc/shadow /root /sys 2>/dev/null | wc -l; env | grep -c DBUS; touch /usr/x 2>/dev/null && echo bad"]).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "0", "{text} {}", String::from_utf8_lossy(&out.stderr));
        assert!(lines[1].parse::<u32>().unwrap() < 8, "{text}");
        assert_eq!(lines[2..], ["0", "0"], "{text}");
    }
}

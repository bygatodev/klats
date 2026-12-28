//! Завдання: файл .toml із кроками або звичайний скрипт із коментарями вгорі.
use crate::Res;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shell { Powershell, Pwsh, Cmd, Bash, Sh, Python, Wsl, Ssh, Manual, /// Послідовний порт плати.
    Serial, /// Людина показує вікно знімком.
    Shot }
impl Shell {
    pub const ALL: [Shell; 11] = [Shell::Powershell, Shell::Pwsh, Shell::Cmd, Shell::Bash, Shell::Sh, Shell::Python, Shell::Wsl, Shell::Ssh, Shell::Manual, Shell::Serial, Shell::Shot];
    pub fn native() -> Self { if cfg!(windows) { Shell::Powershell } else { Shell::Bash } }
    pub fn key(self) -> &'static str { match self { Shell::Powershell => "powershell", Shell::Pwsh => "pwsh", Shell::Cmd => "cmd", Shell::Bash => "bash", Shell::Sh => "sh", Shell::Python => "python", Shell::Wsl => "wsl", Shell::Ssh => "ssh", Shell::Manual => "manual", Shell::Serial => "serial", Shell::Shot => "shot" } }
    /// Крок, який робить людина, а не команда.
    pub fn by_hand(self) -> bool { matches!(self, Shell::Manual | Shell::Shot) }
    pub fn name(self) -> &'static str { match self { Shell::Powershell => "PowerShell", Shell::Pwsh => "PowerShell 7", Shell::Cmd => "CMD", Shell::Bash => "Bash", Shell::Sh => "sh", Shell::Python => "Python", Shell::Wsl => "WSL", Shell::Ssh => "SSH", Shell::Manual => "Вручну", Shell::Serial => "COM-порт", Shell::Shot => "Знімок вікна" } }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.trim().to_lowercase().as_str() { "powershell" | "ps1" | "ps" | "posh" => Shell::Powershell, "pwsh" => Shell::Pwsh, "cmd" | "bat" | "batch" | "batchfile" | "dos" => Shell::Cmd, "bash" | "shell" | "console" | "zsh" => Shell::Bash, "sh" => Shell::Sh, "python" | "py" | "python3" => Shell::Python, "wsl" => Shell::Wsl, "ssh" => Shell::Ssh, "manual" => Shell::Manual, "serial" => Shell::Serial, "shot" => Shell::Shot, _ => return None })
    }
    pub fn ext(self) -> &'static str { match self { Shell::Powershell | Shell::Pwsh => "ps1", Shell::Cmd => "cmd", Shell::Python => "py", _ => "sh" } }
    pub fn here(self) -> bool { match self { Shell::Powershell | Shell::Cmd | Shell::Wsl => cfg!(windows), Shell::Sh => cfg!(unix), _ => true } }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { #[default] Text, Secret, Choice, File, Folder }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ask {
    pub id: String,
    #[serde(default)] pub label: String,
    #[serde(default)] pub kind: Kind,
    #[serde(default)] pub default: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub options: Vec<String>,
    #[serde(default, skip_serializing_if = "no")] pub optional: bool,
}
impl Ask { pub fn var(&self) -> String { format!("KLATS_{}", self.id.to_uppercase()) } }
fn no(b: &bool) -> bool { !*b }
fn zero(b: &u64) -> bool { *b == 0 }
fn nul(b: &u16) -> bool { *b == 0 }
fn nil(b: &u32) -> bool { *b == 0 }
/// Файл, який крок передає між цим комп'ютером і пристроєм. Відносний шлях на цьому боці рахується від теки завдання.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Copy { pub from: String, #[serde(default, skip_serializing_if = "String::is_empty")] pub to: String }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    #[serde(default)] pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")] pub about: String,
    #[serde(default = "Shell::native")] pub shell: Shell,
    #[serde(default, skip_serializing_if = "no")] pub admin: bool,
    /// Окреме вікно консолі: для програм, яким потрібен справжній термінал.
    #[serde(default, skip_serializing_if = "no")] pub terminal: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")] pub cwd: String,
    /// Назва пристрою зі списку людини. Код іде туди через SSH, адресу й ключ знає лише Клац.
    #[serde(default, skip_serializing_if = "String::is_empty")] pub device: String,
    /// Кілька пристроїв: крок повторюється на кожному.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub devices: Vec<String>,
    /// ssh: user@host; wsl: назва дистрибутива; serial: порт, наприклад COM5.
    #[serde(default, skip_serializing_if = "String::is_empty")] pub host: String,
    #[serde(default, skip_serializing_if = "String::is_empty")] pub key: String,
    /// Порт SSH; 0 означає типовий.
    #[serde(default, skip_serializing_if = "nul")] pub port: u16,
    /// Швидкість послідовного порту; 0 означає 115200.
    #[serde(default, skip_serializing_if = "nil")] pub baud: u32,
    /// Секунди; 0 означає без обмеження.
    #[serde(default, skip_serializing_if = "zero")] pub timeout: u64,
    /// Збій цього кроку не зупиняє «Виконати все».
    #[serde(default, skip_serializing_if = "no")] pub may_fail: bool,
    /// Коди виходу, що теж означають успіх (robocopy: 1..7).
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub ok_codes: Vec<i32>,
    #[serde(default, skip_serializing_if = "String::is_empty")] pub danger: String,
    /// Файли й теки, які треба скопіювати перед кроком, щоб їх можна було повернути.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub backup: Vec<String>,
    /// Файли на пристрій перед кодом і з пристрою після нього.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub upload: Vec<Copy>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub download: Vec<Copy>,
    #[serde(default)] pub code: String,
}
impl Default for Step { fn default() -> Self { Step { title: String::new(), about: String::new(), shell: Shell::native(), admin: false, terminal: false, cwd: String::new(), device: String::new(), devices: vec![], host: String::new(), key: String::new(), port: 0, baud: 0, timeout: 0, may_fail: false, ok_codes: vec![], danger: String::new(), backup: vec![], upload: vec![], download: vec![], code: String::new() } } }
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    #[serde(skip)] pub id: String,
    #[serde(skip)] pub hash: String,
    #[serde(default)] pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")] pub about: String,
    /// Невеликі текстові файли від Claude: з'являються в теці завдання перед запуском, людина бачить їх тут же.
    #[serde(default, rename = "file", skip_serializing_if = "Vec::is_empty")] pub files: Vec<Attach>,
    /// Кроки PowerShell і Bash ідуть в одній консолі.
    #[serde(default, skip_serializing_if = "no")] pub session: bool,
    #[serde(default, rename = "ask", skip_serializing_if = "Vec::is_empty")] pub asks: Vec<Ask>,
    #[serde(default, rename = "step")] pub steps: Vec<Step>,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attach { pub name: String, #[serde(default)] pub text: String }
pub const EXTS: [&str; 7] = ["toml", "ps1", "cmd", "bat", "sh", "bash", "py"];

/// Для скриптів назва разом із розширенням: a.toml і a.ps1 різні завдання.
pub fn id_of(p: &Path) -> String { let e = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("toml")); if e { p.file_stem() } else { p.file_name() }.map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() }
impl Task {
    pub fn read(p: &Path) -> Res<Task> {
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let id = id_of(p);
        if std::fs::metadata(p).map_err(|e| e.to_string())?.len() > 2_000_000 { return Err("Файл завдання завеликий.".into()); }
        Self::parse(&id, &ext, &std::fs::read(p).map_err(|e| e.to_string())?)
    }
    pub fn parse(id: &str, ext: &str, raw: &[u8]) -> Res<Task> {
        let s = std::str::from_utf8(raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(raw)).map_err(|_| "Файл не в UTF-8.".to_string())?.replace("\r\n", "\n");
        let mut t = if ext == "toml" { toml::from_str::<Task>(&s).map_err(|e| format!("Помилка у файлі завдання: {e}"))? } else { script(&s, Shell::parse(ext).ok_or("Невідомий тип файлу.")?) };
        t.fix(); t.id = id.into();
        // Розширення входить у відбиток: той самий текст у .cmd і .ps1 робить різне.
        t.hash = crate::hash(&[ext.as_bytes(), b"\0", raw].concat());
        if t.title.trim().is_empty() { t.title = id.into(); }
        let n = t.steps.len();
        for (i, s) in t.steps.iter_mut().enumerate() { if s.title.trim().is_empty() { s.title = if n == 1 { t.title.clone() } else { crate::lang::tf("Крок {}", &[&(i + 1)]) }; } }
        t.check()?;
        Ok(t)
    }
    /// Крок для пристрою завжди йде через SSH, хоч би як було записано оболонку.
    pub fn fix(&mut self) {
        let mut v = vec![]; for mut s in std::mem::take(&mut self.steps) { let d = std::mem::take(&mut s.devices); if d.is_empty() { v.push(s); } else { for d in d { let title = if s.title.trim().is_empty() { d.clone() } else { format!("{}: {d}", s.title.trim()) }; v.push(Step { device: d, title, ..s.clone() }); } } } self.steps = v;
        for s in &mut self.steps { s.device = s.device.trim().into(); if !s.device.is_empty() && (matches!(s.shell, Shell::Bash | Shell::Sh | Shell::Powershell) || s.shell == Shell::native()) { s.shell = Shell::Ssh; } }
    }
    pub fn check(&self) -> Res<()> {
        if self.steps.is_empty() { return Err("У завданні немає жодного кроку.".into()); }
        for (i, s) in self.steps.iter().enumerate() {
            let bad = |m: &str| Err(format!("Крок {}: {m}", i + 1));
            let copies = s.upload.len() + s.download.len();
            if s.code.trim().is_empty() && !s.shell.by_hand() && s.shell != Shell::Serial && copies == 0 { return bad("порожній code."); }
            if copies > 0 && s.device.is_empty() { return bad("upload і download працюють лише разом із device."); }
            if copies > 100 || s.upload.iter().chain(&s.download).any(|c| c.from.trim().is_empty() || [&c.from, &c.to].iter().any(|p| p.chars().any(|x| x.is_control()))) { return bad("у файла для передачі має бути звичайний шлях from."); }
            if !s.device.is_empty() {
                if s.shell != Shell::Ssh { return bad("на іншому пристрої працюють лише bash, sh і powershell."); }
                if !s.host.is_empty() || !s.key.is_empty() || s.port > 0 { return bad("вкажіть або device, або host: адресу пристрою знає Клац."); }
            }
            if s.shell == Shell::Serial && !crate::serial::fits(&s.host) { return bad("для serial вкажіть host: порт із klats_info, наприклад COM5 або /dev/ttyUSB0."); }
            if !s.backup.is_empty() && matches!(s.shell, Shell::Serial | Shell::Shot | Shell::Manual) { return bad("backup для цього типу не діє."); }
            if s.shell == Shell::Ssh && s.device.is_empty() && !s.backup.is_empty() { return bad("backup працює з файлами цього комп'ютера або пристрою зі списку (device), а не з host."); }
            if s.shell == Shell::Ssh && s.device.is_empty() && (s.host.is_empty() || s.host.starts_with('-') || s.host.contains(char::is_whitespace)) { return bad("для ssh потрібен device зі списку або host, наприклад user@192.168.1.10."); }
            if s.shell == Shell::Wsl && (s.host.starts_with('-') || s.host.contains(char::is_whitespace)) { return bad("неправильна назва дистрибутива."); }
            if s.admin && s.terminal && s.shell == Shell::Ssh { return bad("на пристрої admin і terminal разом не потрібні: пароль питає сам Клац."); }
            if s.admin && (s.shell == Shell::Ssh && s.device.is_empty() || matches!(s.shell, Shell::Wsl | Shell::Manual | Shell::Serial | Shell::Shot)) { return bad("admin тут не діє, використайте sudo в самій команді."); }
            if s.terminal && matches!(s.shell, Shell::Wsl | Shell::Manual | Shell::Serial | Shell::Shot) { return bad("terminal для цього типу не підтримується."); }
        }
        let name = |n: &str| !n.is_empty() && n.len() <= 100 && !n.starts_with('.') && n.trim() == n && !n.ends_with('.') && !n.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) && !n.chars().any(|c| c.is_control());
        if self.files.len() > 20 || self.files.iter().any(|f| !name(&f.name)) || self.files.iter().enumerate().any(|(i, f)| self.files[..i].iter().any(|x| x.name.to_lowercase() == f.name.to_lowercase())) { return Err("Файли завдання: до 20, з різними простими назвами без теки.".into()); }
        for a in &self.asks {
            if a.id.is_empty() || !a.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { return Err(format!("Поле «{}»: id лише з латинських літер, цифр і _.", a.id)); }
            if ["SCRIPT", "FILES", "LOG", "RC", "TOKEN", "RUN", "WINDOW"].contains(&a.id.to_uppercase().as_str()) || self.asks.iter().filter(|b| b.var() == a.var()).count() > 1 { return Err(format!("Поле «{}»: такий id зайнятий.", a.id)); }
            if a.kind == Kind::Choice && a.options.is_empty() { return Err(format!("Поле «{}»: порожні options.", a.id)); }
        }
        Ok(())
    }
    pub fn to_toml(&self) -> Res<String> { toml::to_string_pretty(self).map_err(|e| e.to_string()) }
}
/// Скрипт: перші рядки-коментарі «# title: …», «rem title: …», «:: admin: yes».
fn script(s: &str, shell: Shell) -> Task {
    let (mut t, mut st) = (Task::default(), Step { shell, code: s.into(), ..Default::default() });
    for l in s.lines().take(20) {
        let l = l.trim();
        if l.is_empty() || l.starts_with("#!") || l.eq_ignore_ascii_case("@echo off") { continue; }
        let low = l.to_lowercase();
        let Some(b) = l.strip_prefix('#').or_else(|| l.strip_prefix("::")).or_else(|| if low.starts_with("@rem ") { l.get(5..) } else if low.starts_with("rem ") { l.get(4..) } else { None }) else { break };
        let Some((k, v)) = b.split_once(':') else { continue };
        let v = v.trim();
        let yes = matches!(v.to_lowercase().as_str(), "yes" | "true" | "1" | "так");
        match k.trim().to_lowercase().as_str() { "title" => t.title = v.into(), "about" => t.about = v.into(), "admin" => st.admin = yes, "terminal" => st.terminal = yes, "cwd" => st.cwd = v.into(), "danger" => st.danger = v.into(), "timeout" => st.timeout = v.parse().unwrap_or(0), _ => {} }
    }
    t.steps.push(st);
    t
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn toml_and_scripts() {
        let t = Task::parse("a", "toml", "title='Т'\n[[ask]]\nid='host'\n[[step]]\nshell='cmd'\ncode='''\ndir \"C:\\x\"\n'''\n[[step]]\nshell='manual'\nabout='Вийми диск'".as_bytes()).unwrap();
        assert_eq!((t.steps.len(), t.steps[0].code.as_str(), t.asks[0].var().as_str()), (2, "dir \"C:\\x\"\n", "KLATS_HOST"));
        let back = Task::parse("a", "toml", t.to_toml().unwrap().as_bytes()).unwrap();
        assert_eq!(back.steps, t.steps);
        let t = Task::parse("b", "ps1", "\u{feff}# title: Привіт\r\n# admin: yes\r\nGet-Date".as_bytes()).unwrap();
        assert!(t.steps[0].admin && t.title == "Привіт" && t.steps[0].title == "Привіт");
        assert_ne!(Task::parse("b", "cmd", b"dir").unwrap().hash, Task::parse("b", "ps1", b"dir").unwrap().hash);
        for s in ["", "shell='bash'\n", "shell='sh'\n", "shell='ssh'\n", "shell='powershell'\n"] { let t = Task::parse("d", "toml", format!("[[step]]\ndevice=' NAS '\n{s}code='x'").as_bytes()).unwrap(); assert_eq!((t.steps[0].shell, t.steps[0].device.as_str()), (Shell::Ssh, "NAS")); }
        let t = Task::parse("d", "toml", b"[[step]]\ndevice='NAS'\nupload=[{from='a.txt',to='/tmp/'}]\ndownload=[{from='/b'}]").unwrap(); assert_eq!(Task::parse("d", "toml", t.to_toml().unwrap().as_bytes()).unwrap().steps, t.steps);
        let t = Task::parse("d", "toml", b"[[file]]\nname='a.conf'\ntext='x'\n[[step]]\ntitle='T'\ndevices=['A','B']\nadmin=true\nbackup=['/etc/x']\ncode='x'\n[[step]]\nshell='serial'\nhost='com5'\n[[step]]\nshell='shot'").unwrap(); assert!(t.steps.len() == 4 && t.steps[1].device == "B" && t.steps[1].title == "T: B" && t.steps[1].shell == Shell::Ssh); assert_eq!(Task::parse("d", "toml", t.to_toml().unwrap().as_bytes()).unwrap().steps, t.steps);
        for bad in ["[[step]]\nupload=[{from='a'}]\ncode='x'", "[[step]]\ndevice='NAS'\ndownload=[{from=' '}]", "title='x'", "[[step]]\ncode=''", "[[step]]\ncode='x'\ntypo=1", "[[step]]\nshell='ssh'\nhost='-oProxyCommand=x'\ncode='x'", "[[ask]]\nid='a b'\n[[step]]\ncode='x'", "[[step]]\ndevice='NAS'\nhost='a@b'\ncode='x'", "[[step]]\ndevice='NAS'\nshell='python'\ncode='x'", "[[step]]\nshell='ssh'\nhost='a@b'\nbackup=['/x']\ncode='x'", "[[step]]\nshell='serial'\nhost='NAS'", "[[step]]\nshell='serial'\nhost='/dev/../etc/x'", "[[file]]\nname='../x'\n[[step]]\ncode='x'", "[[file]]\nname='a'\n[[file]]\nname='A'\n[[step]]\ncode='x'"] { assert!(Task::parse("c", "toml", bad.as_bytes()).is_err(), "{bad}"); }
    }
}

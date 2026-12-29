//! Тека обміну: inbox (нові завдання), results (підсумки), archive (виконані), library (збережені), files (вкладення).
use crate::{run::{find, program}, task::{id_of, Shell, Task, EXTS}, Res};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const PROTOCOL: &str = include_str!("../../../assets/CLAUDE.md");
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place { Inbox, Library, Archive }
impl Place { pub fn dir(self) -> &'static str { match self { Place::Inbox => "inbox", Place::Library => "library", Place::Archive => "archive" } } }
#[derive(Clone)]
pub struct Entry { pub id: String, pub file: PathBuf, pub time: SystemTime, pub task: Res<Task> }
pub type Cache = std::collections::HashMap<PathBuf, ((SystemTime, u64), Entry)>;
#[derive(Clone)]
pub struct Store { pub root: PathBuf }

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings { pub root: PathBuf, pub on_top: bool, pub zoom: f32, pub list: bool, pub size: [f32; 2], pub tray: bool, pub notify: bool, /// Скільки днів зберігати історію; 0 означає завжди.
    pub keep: u32, pub told: bool, /// Людина підключила Claude Desktop.
    pub claude: bool, /// Виконані завдання самі йдуть в історію, коли приходить нове.
    pub tidy: bool, /// «uk», «en» або порожньо: мова системи.
    pub lang: String, /// Раз на добу питати GitHub про нову версію.
    pub updates: bool, /// Версія, що запускалася востаннє.
    pub ver: String, /// Ширина списку, висота полів коду й виводу.
    pub side: f32, pub code_h: f32, pub out_h: f32, /// Підтвердження з телефона.
    pub phone: bool, /// Код кроків, у яких немає попереджень, згорнуто до назви й опису.
    pub fold: bool }
pub const SIDE: f32 = 206.0;
pub const CODE_H: f32 = 220.0;
pub const OUT_H: f32 = 280.0;
impl Default for Settings { fn default() -> Self { Self { root: dirs::document_dir().or_else(dirs::home_dir).unwrap_or_else(std::env::temp_dir).join("Klats"), on_top: false, zoom: 1.0, list: true, size: [840.0, 600.0], tray: true, notify: true, keep: 0, told: false, claude: false, tidy: true, lang: String::new(), updates: true, ver: String::new(), side: SIDE, code_h: CODE_H, out_h: OUT_H, phone: false, fold: true } } }
pub fn config_dir() -> PathBuf { std::env::var_os("KLATS_CONFIG").map(PathBuf::from).unwrap_or_else(|| dirs::config_dir().unwrap_or_else(std::env::temp_dir).join(if cfg!(windows) { "Klats" } else { "klats" })) }
impl Settings {
    pub fn load() -> Self { let mut s: Self = std::fs::read(config_dir().join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); if let Some(r) = std::env::var_os("KLATS_ROOT") { s.root = r.into(); } s.zoom = s.zoom.clamp(0.7, 2.0); s.size = [s.size[0].clamp(420.0, 4000.0), s.size[1].clamp(320.0, 3000.0)]; s.side = s.side.clamp(52.0, 900.0); s.code_h = s.code_h.clamp(60.0, 2000.0); s.out_h = s.out_h.clamp(60.0, 2000.0); s }
    pub fn save(&self) -> Res<()> { write(&config_dir().join("settings.json"), serde_json::to_string_pretty(self).map_err(|e| e.to_string())?.as_bytes()) }
}
/// Спершу поруч, потім заміна: обірваний запис не зіпсує старий файл.
pub fn write(p: &Path, b: &[u8]) -> Res<()> {
    let e = |e: std::io::Error| format!("Не вдалося записати {}: {e}", p.display());
    if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(e)?; }
    // Власна назва в кожного запису: вікно й міст можуть писати той самий файл водночас.
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let mut t = p.as_os_str().to_owned(); t.push(format!(".{}-{}.tmp", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed))); let t = PathBuf::from(t);
    let r = std::fs::write(&t, b).and_then(|_| std::fs::rename(&t, p)); if r.is_err() { let _ = std::fs::remove_file(&t); } r.map_err(e)
}
impl Store {
    pub fn open(root: &Path) -> Res<Self> {
        let s = Store { root: root.into() };
        for d in ["inbox", "results/.state", "archive", "library", "files"] { std::fs::create_dir_all(root.join(d)).map_err(|e| format!("Не вдалося створити {}: {e}", root.display()))?; }
        let p = root.join("CLAUDE.md");
        if std::fs::read(&p).ok().as_deref() != Some(PROTOCOL.as_bytes()) { write(&p, PROTOCOL.as_bytes())?; }
        s.describe()?;
        Ok(s)
    }
    /// Опис комп'ютера й пристроїв для Claude.
    pub fn describe(&self) -> Res<()> { write(&self.root.join("machine.json"), serde_json::to_string_pretty(&machine(&self.root)).unwrap_or_default().as_bytes()) }
    pub fn dir(&self, p: Place) -> PathBuf { self.root.join(p.dir()) }
    pub fn files(&self, id: &str) -> PathBuf { self.root.join("files").join(id) }
    pub fn copies(&self, id: &str) -> PathBuf { self.root.join("files").join(id).join(".backup") }
    pub fn result(&self, id: &str) -> PathBuf { self.root.join("results").join(format!("{id}.md")) }
    pub fn state(&self, id: &str) -> PathBuf { self.root.join("results").join(".state").join(format!("{id}.json")) }
    /// Claude отримав цей підсумок: міст записує сюди його час.
    pub fn seen(&self, id: &str) -> PathBuf { self.root.join("results").join(".state").join(format!("{id}.seen")) }
    pub fn scan(&self, p: Place) -> Vec<Entry> { self.scan_with(p, &mut Cache::new()) }
    /// Нові зверху. Файл, який щойно змінився, почекає: він може бути записаний не до кінця.
    pub fn scan_with(&self, p: Place, old: &mut Cache) -> Vec<Entry> {
        let mut c = Cache::new();
        let mut v: Vec<Entry> = std::fs::read_dir(self.dir(p)).into_iter().flatten().flatten().filter_map(|e| {
            let f = e.path(); let m = std::fs::metadata(&f).ok()?;
            if !m.is_file() || e.file_name().to_string_lossy().starts_with('.') || !f.extension().is_some_and(|x| EXTS.iter().any(|k| x.eq_ignore_ascii_case(k))) { return None; }
            let k = (m.modified().ok()?, m.len());
            let had = old.remove(&f);
            let fresh = k.0.elapsed().is_ok_and(|d| d.as_millis() < 300);
            let x = match had { Some(h) if h.0 == k || fresh => h, _ if fresh => return None, _ => (k, Entry { id: id_of(&f), task: Task::read(&f), file: f.clone(), time: k.0 }) };
            c.insert(f, x.clone()); Some(x.1)
        }).collect();
        *old = c;
        v.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| a.id.cmp(&b.id)));
        v
    }
    /// Вільна назва файлу в теці.
    fn free(&self, p: Place, stem: &str, ext: &str) -> PathBuf {
        let n = |i: u32| self.dir(p).join(if i == 1 { format!("{stem}.{ext}") } else { format!("{stem}-{i}.{ext}") });
        let mut i = 1; while n(i).exists() || p == Place::Inbox && (self.result(&id_of(&n(i))).exists() || self.state(&id_of(&n(i))).exists()) { i += 1; } n(i)
    }
    pub fn put(&self, p: Place, stem: &str, t: &Task) -> Res<PathBuf> {
        t.check()?; let s = t.to_toml()?;
        // Спершу займаємо назву: два завдання тієї самої секунди інакше перезаписали б одне одного.
        let f = loop { let f = self.free(p, stem, "toml"); match std::fs::OpenOptions::new().write(true).create_new(true).open(&f) { Ok(_) => break f, Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {} Err(e) => return Err(format!("Не вдалося записати {}: {e}", f.display())) } };
        write(&f, s.as_bytes()).inspect_err(|_| { let _ = std::fs::remove_file(&f); })?; Ok(f)
    }
    /// Копія до іншої теки, з новою назвою за потреби.
    pub fn copy(&self, from: &Path, p: Place, stamp: bool) -> Res<PathBuf> {
        let ext = from.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let stem = from.file_stem().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        let f = self.free(p, &if stamp { format!("{}-{stem}", now("%m%d-%H%M")) } else { stem }, &ext);
        write(&f, &std::fs::read(from).map_err(|e| e.to_string())?)?;
        Ok(f)
    }
    /// Чи належить збережений стан саме цьому файлу. Файл, новіший за стан, покладено знову: починаємо спочатку.
    pub fn fresh(&self, e: &Entry) -> bool { std::fs::metadata(self.state(&e.id)).and_then(|m| m.modified()).is_ok_and(|t| t >= e.time) }
    /// Завдання замінили: попередній підсумок лишається поруч.
    pub fn set_aside(&self, id: &str) { let _ = std::fs::rename(self.result(id), self.root.join("results").join(format!("{id}.prev.md"))); }
    /// Прибирає з історії завершене понад стільки днів тому.
    pub fn trim(&self, days: u32) { if days > 0 { let v: Vec<Entry> = self.scan(Place::Archive).into_iter().filter(|e| e.time.elapsed().is_ok_and(|d| d.as_secs() > days as u64 * 86_400)).collect(); if !v.is_empty() { self.forget_all(&v, Place::Archive); } } }
    pub fn archive(&self, e: &Path) -> Res<PathBuf> {
        let _ = std::fs::create_dir_all(self.dir(Place::Archive));
        let d = self.dir(Place::Archive).join(e.file_name().ok_or("Немає назви файлу.")?);
        let _ = std::fs::remove_file(&d);
        std::fs::rename(e, &d).map_err(|e| format!("Не вдалося перенести в історію: {e}"))?;
        // Час показує, коли завдання завершено.
        if let Ok(f) = std::fs::OpenOptions::new().write(true).open(&d) { let _ = f.set_modified(SystemTime::now()); }
        Ok(d)
    }
    /// Видаляє завдання. З історії разом із підсумками, виводом і вкладеннями.
    pub fn forget(&self, e: &Entry, p: Place) -> Res<()> { self.forget_all(std::slice::from_ref(e), p).pop().map_or(Ok(()), Err) }
    /// Видаляє багато завдань за один перегляд теки. Повертає помилки; решту видалено.
    pub fn forget_all(&self, v: &[Entry], p: Place) -> Vec<String> {
        let mut bad = vec![]; let mut gone = std::collections::HashSet::new();
        for e in v { match std::fs::remove_file(&e.file) { Err(m) if m.kind() != std::io::ErrorKind::NotFound => bad.push(m.to_string()), _ => { gone.insert(e.id.clone()); } } }
        if p == Place::Archive { self.leave(|id, _| gone.contains(id)).iter().for_each(|f| wipe(f)); self.sweep(); }
        bad
    }
    /// Прибирає залишки: результати й вкладення, чиїх завдань давно немає.
    pub fn sweep(&self) { self.leavings().iter().for_each(|f| wipe(f)); }
    fn leavings(&self) -> Vec<PathBuf> { self.leave(|_, p| age(p) > 86_400) }
    /// Файли завдань, яких немає ні в черзі, ні в збережених, ні в історії. Те, про що згадує інше завдання або що людина поклала сама, лишається.
    fn leave(&self, want: impl Fn(&str, &Path) -> bool) -> Vec<PathBuf> {
        let (mut ids, mut texts) = (std::collections::HashSet::new(), String::new());
        // Черга перша: завдання, яке саме зараз переходить в історію, не загубиться. Тека не читається: нічого не чіпаємо.
        for p in [Place::Inbox, Place::Library, Place::Archive] { let Ok(d) = std::fs::read_dir(self.dir(p)) else { return vec![] }; for e in d.flatten() { ids.insert(id_of(&e.path())); if let Ok(t) = std::fs::read(e.path()) { texts += &String::from_utf8_lossy(&t); texts.push('\n'); } } }
        let list = |d: &str| std::fs::read_dir(self.root.join(d)).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()));
        let lost = |id: &str| !id.is_empty() && !id.starts_with('.') && !ids.contains(id);
        let mut v: Vec<PathBuf> = ["results", "results/.state"].iter().flat_map(|d| list(d)).filter(|(n, p)| p.is_file() && owner(n).is_some_and(|id| lost(id) && want(id, p))).map(|x| x.1).collect();
        v.extend(list("files").filter(|(n, p)| (stamped(n) || self.result(n).exists() || self.state(n).exists() || want(n, Path::new(""))) && p.is_dir() && lost(n) && want(n, p) && !texts.contains(n.as_str())).map(|x| x.1)); v
    }
    pub fn room(&self) -> Room { let sum = |v: &[PathBuf]| v.iter().map(|p| weigh(p)).sum(); Room { all: weigh(&self.root), rest: sum(&self.leavings()), tasks: self.scan(Place::Archive).len() } }
}
/// Місце в теці: усього, зайвого; завдань в історії.
#[derive(Clone, Debug, PartialEq)]
pub struct Room { pub all: u64, pub rest: u64, pub tasks: usize }
/// Чий це файл у results: «id.md», «id.prev.md», «id.3.log», «id.json», «id.seen».
fn owner(n: &str) -> Option<&str> {
    if let Some(r) = n.strip_suffix(".log") { return r.rsplit_once('.').filter(|(_, i)| !i.is_empty() && i.bytes().all(|c| c.is_ascii_digit())).map(|x| x.0); }
    n.strip_suffix(".prev.md").or_else(|| [".md", ".json", ".seen"].iter().find_map(|x| n.strip_suffix(x)))
}
/// Назва, яку дає сам Клац: 1230-014500.
fn stamped(n: &str) -> bool { let b = n.as_bytes(); b.len() >= 11 && b[4] == b'-' && b[..11].iter().enumerate().all(|(i, c)| i == 4 || c.is_ascii_digit()) && (b.len() == 11 || b[11] == b'-') }
/// Секунд від останньої зміни. Для теки береться найновіший файл.
fn age(p: &Path) -> u64 { let s = |p: &Path| std::fs::symlink_metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(0, |d| d.as_secs()); let mut a = s(p); each(p, &mut |f, _| a = a.min(s(f))); a }
fn weigh(p: &Path) -> u64 { let mut n = 0; each(p, &mut |_, z| n += z); n }
/// Усі файли теки. За посиланнями не ходимо.
fn each(p: &Path, f: &mut dyn FnMut(&Path, u64)) {
    let Ok(m) = std::fs::symlink_metadata(p) else { return }; if m.is_file() { return f(p, m.len()); } if !m.is_dir() { return; }
    for e in std::fs::read_dir(p).into_iter().flatten().flatten() { each(&e.path(), f); }
}
fn wipe(p: &Path) { let _ = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }; }
pub fn now(f: &str) -> String { chrono::Local::now().format(f).to_string() }
pub fn machine_name() -> String { std::env::var("COMPUTERNAME").ok().or_else(|| std::fs::read_to_string("/etc/hostname").ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "ПК".into()) }
fn os() -> String {
    #[cfg(windows)] {
        let k = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
        let g = |n: &str| k.as_ref().ok().and_then(|k| k.get_value::<String, _>(n).ok()).unwrap_or_default();
        let b = g("CurrentBuild");
        // У Windows 11 у цьому полі досі написано Windows 10.
        let name = if b.parse::<u32>().is_ok_and(|b| b >= 22000) { g("ProductName").replace("Windows 10", "Windows 11") } else { g("ProductName") };
        return format!("{name} {} (build {b})", g("DisplayVersion"));
    }
    #[cfg(not(windows))]
    std::fs::read_to_string("/etc/os-release").ok().and_then(|s| Some(s.lines().find_map(|l| l.strip_prefix("PRETTY_NAME="))?.trim_matches('"').to_string())).unwrap_or_else(|| std::env::consts::OS.into())
}
fn machine(root: &Path) -> serde_json::Value {
    let shells: serde_json::Map<String, serde_json::Value> = Shell::ALL.iter().filter(|s| **s != Shell::Manual).filter_map(|s| Some((s.key().to_string(), program(*s).ok()?.display().to_string().into()))).collect();
    let tools: Vec<&str> = ["git", "docker", "node", "npm", "cargo", "winget", "adb", "ffmpeg", "curl", "7z", "tar", "systemctl", "apt", "dnf", "pacman"].into_iter().filter(|t| find(t).is_some()).collect();
    serde_json::json!({ "klats": env!("CARGO_PKG_VERSION"), "platform": std::env::consts::OS, "os": os(), "arch": std::env::consts::ARCH, "name": machine_name(), "home": dirs::home_dir(), "root": root, "running_as_admin": crate::elevate::elevated(), "shells": shells, "tools_in_path": tools, "devices": crate::device::list() })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cleans() {
        let d = std::env::temp_dir().join(format!("pt-{}", crate::random().unwrap())); let s = Store::open(&d).unwrap();
        let put = |n: &str, t: &str| { let p = d.join(n); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(&p, t).unwrap(); p };
        let old = |p: PathBuf| std::fs::File::options().write(true).open(p).unwrap().set_modified(SystemTime::now() - std::time::Duration::from_secs(200_000)).unwrap();
        let task = |c: &str| format!("title='x'\n[[step]]\ncode='echo {c}'\n");
        // Двоє в історії, на вкладення другого посилається збережене. Схожі назви не плутаємо.
        for id in ["a", "a.1", "1230-010101", "1230-020202"] { old(put(&format!("archive/{id}.toml"), &task("1"))); for f in [format!("results/{id}.md"), format!("results/{id}.prev.md"), format!("results/{id}.2.log"), format!("results/.state/{id}.json"), format!("results/.state/{id}.seen"), format!("files/{id}/x/y.bin"), format!("files/{id}/.backup/z")] { put(&f, "12345"); } }
        put("library/keep.toml", &task("files/1230-020202/x/y.bin")); put("files/keep/f", "1"); put("inbox/1230-030303.toml", &task("2")); put("files/1230-030303/f", "1"); put("files/моє/f", "1"); put("files/нотатка.txt", "1"); put("results/чуже.txt", "1");
        std::thread::sleep(std::time::Duration::from_millis(350));
        let by = |id: &str| s.scan(Place::Archive).into_iter().find(|e| e.id == id).unwrap(); let has = |f: &str| d.join(f).exists();
        assert_eq!((s.room().tasks, s.room().rest), (4, 0)); s.forget(&by("a"), Place::Archive).unwrap();
        for f in ["archive/a.toml", "results/a.md", "results/a.prev.md", "results/a.2.log", "results/.state/a.json", "results/.state/a.seen", "files/a"] { assert!(!has(f), "{f}"); }
        for f in ["results/a.1.md", "results/a.1.2.log", "files/a.1/x/y.bin"] { assert!(has(f), "{f}"); }
        assert!(s.forget_all(&s.scan(Place::Archive), Place::Archive).is_empty());
        assert!(!has("files/1230-010101") && !has("files/a.1") && has("files/1230-020202/x/y.bin") && !has("results/1230-020202.md"));
        for f in ["library/keep.toml", "files/keep/f", "inbox/1230-030303.toml", "files/1230-030303/f", "files/моє/f", "files/нотатка.txt", "results/чуже.txt", "CLAUDE.md", "machine.json"] { assert!(has(f), "{f}"); }
        // Залишки давнього завдання прибираються, свіжі почекають: це може бути знімок, якого Claude ще не бачив.
        old(put("files/1225-111111/f", "123")); put("files/1225-222222/f", "1"); put("results/1225-333333-window.md", "1"); old(put("results/1225-111111.md", "12"));
        #[cfg(unix)] { std::os::unix::fs::symlink(&d, d.join("files/1225-444444")).unwrap(); }
        let _ = std::process::Command::new("touch").args(["-d", "3 days ago"]).arg(d.join("files/1225-111111")).status();
        #[cfg(unix)] assert_eq!(s.room().rest, 5);
        s.sweep(); #[cfg(unix)] assert!(!has("files/1225-111111")); assert!(!has("results/1225-111111.md") && has("files/1225-222222/f") && has("results/1225-333333-window.md") && has("inbox"));
        // Тека недоступна: краще нічого, ніж усе.
        std::fs::remove_dir_all(d.join("inbox")).unwrap(); old(put("results/1225-111111.md", "12")); s.sweep(); assert!(has("results/1225-111111.md"));
        assert_eq!([owner("a.b.3.log"), owner("a.log"), owner("a.txt"), owner("x.prev.md")], [Some("a.b"), None, None, Some("x")]); let _ = std::fs::remove_dir_all(d);
    }
}

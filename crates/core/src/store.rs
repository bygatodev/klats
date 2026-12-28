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
    pub fn trim(&self, days: u32) { if days > 0 { for e in self.scan(Place::Archive) { if e.time.elapsed().is_ok_and(|d| d.as_secs() > days as u64 * 86_400) { let _ = self.forget(&e, Place::Archive); } } } }
    pub fn archive(&self, e: &Path) -> Res<PathBuf> {
        let _ = std::fs::create_dir_all(self.dir(Place::Archive));
        let d = self.dir(Place::Archive).join(e.file_name().ok_or("Немає назви файлу.")?);
        let _ = std::fs::remove_file(&d);
        std::fs::rename(e, &d).map_err(|e| format!("Не вдалося перенести в історію: {e}"))?;
        // Час показує, коли завдання завершено.
        if let Ok(f) = std::fs::OpenOptions::new().write(true).open(&d) { let _ = f.set_modified(SystemTime::now()); }
        Ok(d)
    }
    /// Видаляє завдання з історії разом із підсумками. Вкладення у files не чіпає.
    pub fn forget(&self, e: &Entry, p: Place) -> Res<()> { self.forget_all(std::slice::from_ref(e), p).pop().map_or(Ok(()), Err) }
    /// Видаляє багато завдань за один перегляд теки. Повертає помилки; решту видалено.
    pub fn forget_all(&self, v: &[Entry], p: Place) -> Vec<String> {
        let (mut bad, mut gone) = (vec![], std::collections::HashSet::new());
        for e in v { match self.drop_one(e, p) { Ok(()) => { gone.insert(e.id.as_str()); } Err(m) => bad.push(m) } }
        if p == Place::Archive { for f in std::fs::read_dir(self.root.join("results")).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            if n.strip_suffix(".log").and_then(|r| r.rsplit_once('.')).is_some_and(|(id, i)| !i.is_empty() && i.bytes().all(|c| c.is_ascii_digit()) && gone.contains(id)) { let _ = std::fs::remove_file(f.path()); }
        } }
        bad
    }
    fn drop_one(&self, e: &Entry, p: Place) -> Res<()> {
        std::fs::remove_file(&e.file).map_err(|e| e.to_string())?;
        if p == Place::Archive { let _ = std::fs::remove_dir_all(self.copies(&e.id)); for f in [self.result(&e.id), self.state(&e.id), self.seen(&e.id), self.root.join("results").join(format!("{}.prev.md", e.id))] { let _ = std::fs::remove_file(f); } }
        Ok(())
    }
}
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

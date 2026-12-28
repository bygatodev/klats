//! Перехід зі старої назви «Pult»: налаштування, тека обміну й запис у Claude Desktop переїжджають один раз.
use crate::{store::{config_dir, write, Settings}, Res};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub fn old_config() -> Option<PathBuf> { if std::env::var_os("KLATS_CONFIG").is_some() { return None; } Some(dirs::config_dir()?.join(if cfg!(windows) { "Pult" } else { "pult" })).filter(|d| d.join("settings.json").is_file()) }
/// Просить стару програму закритися й чекає на це.
pub fn stop_old(old: &Path) {
    let free = || std::fs::OpenOptions::new().write(true).open(old.join("lock")).map_or(true, |f| f.try_lock().is_ok());
    if free() { return; }
    let _ = std::fs::write(old.join("quit"), ""); let t = Instant::now();
    while !free() && t.elapsed() < Duration::from_secs(8) { std::thread::sleep(Duration::from_millis(150)); }
}
/// Тека «Pult» стає «Klats» поруч. Якщо щось заважає, лишається стара назва: дані важливіші.
fn root(r: &Path) -> PathBuf {
    if r.file_name().is_none_or(|n| n != "Pult") { return r.into(); }
    let n = r.with_file_name("Klats");
    // Порожню теку могла створити нова програма.
    let _ = std::fs::remove_dir(&n);
    if !n.exists() && std::fs::rename(r, &n).is_ok() { n } else { r.into() }
}
fn carry(old: &Path, new: &Path) -> Res<Settings> {
    let mut s: Settings = serde_json::from_slice(&std::fs::read(old.join("settings.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    s.root = root(&s.root);
    write(&new.join("settings.json"), serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?.as_bytes())?;
    // Старий міст працює, доки Claude не перезапустять: хай кладе завдання вже в нову теку.
    if let Some(mut v) = std::fs::read(old.join("settings.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) { v["root"] = s.root.display().to_string().into(); let _ = write(&old.join("settings.json"), v.to_string().as_bytes()); }
    Ok(s)
}
/// true: щось перенесено.
pub fn run() -> bool {
    let new = config_dir(); if new.join("settings.json").exists() { return false; }
    let Some(old) = old_config() else { return false };
    stop_old(&old);
    let Ok(s) = carry(&old, &new) else { return false };
    if s.claude { let _ = crate::connect::on(); }
    true
}
/// Старий міст живе, доки Claude Desktop не перезапустять. Він сам відкривав старе вікно «Пульт», а те повертало свій запис у налаштування Claude.
/// Тому під час кожного запуску: старе вікно закрити, самочинне підключення вимкнути, а на місце старого моста покласти теперішню програму.
pub fn retire() {
    let Some(old) = old_config() else { return };
    let _ = calm(&old); stop_old(&old); let _ = calm(&old);
    let _ = crate::connect::forget_old();
    let p = old.join("bridge").join(OLD_BRIDGE); if !p.is_file() { return; }
    if let Some(me) = std::env::current_exe().ok().and_then(|e| std::fs::read(e).ok()) { let _ = crate::connect::swap(&p, &me); }
}
const OLD_BRIDGE: &str = "pult-mcp.exe";
fn calm(old: &Path) -> Res<()> {
    let p = old.join("settings.json"); let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    if v["claude"] == false { return Ok(()); }
    v["claude"] = false.into(); write(&p, v.to_string().as_bytes())
}
/// Нас запустив старий міст замість свого вікна.
pub fn from_old_bridge() -> bool { std::env::current_exe().is_ok_and(|e| e.file_name().is_some_and(|n| n.eq_ignore_ascii_case(OLD_BRIDGE))) }
#[cfg(test)]
mod tests {
    #[test]
    fn carries_everything() {
        let d = std::env::temp_dir().join(format!("pm-{}", crate::random().unwrap())); let (o, n, r) = (d.join("old"), d.join("new"), d.join("Pult"));
        std::fs::create_dir_all(r.join("library")).unwrap(); std::fs::write(r.join("library/a.toml"), "x").unwrap(); std::fs::create_dir_all(&o).unwrap();
        std::fs::write(o.join("settings.json"), serde_json::json!({ "root": r, "zoom": 1.2, "claude": true, "extra": 1 }).to_string()).unwrap();
        let s = super::carry(&o, &n).unwrap(); assert_eq!((s.root.clone(), s.zoom, s.claude), (d.join("Klats"), 1.2, true)); assert!(d.join("Klats/library/a.toml").is_file() && !r.exists() && n.join("settings.json").is_file());
        assert!(std::fs::read_to_string(o.join("settings.json")).unwrap().contains("Klats"));
        super::calm(&o).unwrap(); let v: serde_json::Value = serde_json::from_slice(&std::fs::read(o.join("settings.json")).unwrap()).unwrap(); assert!(v["claude"] == false && v["extra"] == 1 && v["root"].as_str().unwrap().ends_with("Klats"));
        // Зайняте місце: дані лишаються, де були.
        std::fs::create_dir_all(&r).unwrap(); assert_eq!(super::root(&r), r); let _ = std::fs::remove_dir_all(d);
    }
}

//! Підключення до Claude Desktop: запис «klats» у його claude_desktop_config.json. Решта файлу лишається, як була.
use crate::{store::{config_dir, write}, Res};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
const FILE: &str = "claude_desktop_config.json";

/// Теки налаштувань Claude Desktop. Версія-пакет Windows читає свою, приховану, тому беремо всі наявні.
pub fn places() -> Vec<PathBuf> {
    let mut v = vec![];
    if cfg!(windows) {
        if let Some(l) = std::env::var_os("LOCALAPPDATA") { for e in std::fs::read_dir(PathBuf::from(l).join("Packages")).into_iter().flatten().flatten() { if e.file_name().to_string_lossy().starts_with("Claude_") { v.push(e.path().join("LocalCache").join("Roaming").join("Claude")); } } }
        if let Some(a) = std::env::var_os("APPDATA") { v.push(PathBuf::from(a).join("Claude")); }
    } else if let Some(c) = dirs::config_dir() { v.push(c.join("Claude")); }
    v.retain(|d| d.is_dir()); v
}
fn load(p: &Path) -> Res<Map<String, Value>> {
    let b = match std::fs::read(p) { Ok(b) => b, Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()), Err(e) => return Err(format!("{}: {e}", p.display())) };
    let b = b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b);
    if b.iter().all(|c| c.is_ascii_whitespace() || *c == 0) { return Ok(Map::new()); }
    // Пошкоджений файл не чіпаємо: у ньому можуть бути чужі налаштування.
    match serde_json::from_slice(b) { Ok(Value::Object(m)) => Ok(m), _ => Err(format!("Файл налаштувань Claude пошкоджено, я його не змінював: {}", p.display())) }
}
fn put(dir: &Path, exe: Option<&str>) -> Res<bool> {
    let p = dir.join(FILE); let mut m = load(&p)?;
    let had = m.get("mcpServers").and_then(|s| s.get("klats")).cloned();
    let want = exe.map(|e| json!({ "command": e, "args": ["--mcp"] }));
    // Запис під старою назвою програми.
    let stale = stale(&m);
    if had == want && !stale { return Ok(false); }
    let s = m.entry("mcpServers").or_insert_with(|| json!({})).as_object_mut().ok_or(format!("Незвичний вміст mcpServers, я його не змінював: {}", p.display()))?;
    if stale { s.shift_remove("pult"); }
    match want { Some(w) => { s.insert("klats".into(), w); } None => { s.shift_remove("klats"); } }
    let copy = dir.join(format!("{FILE}.klats-backup")); if p.is_file() { std::fs::copy(&p, &copy).map_err(|e| format!("Не вдалося зробити копію налаштувань Claude: {e}"))?; }
    write(&p, serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?.as_bytes())?;
    Ok(true)
}
/// Файл, який запускає Claude. У Windows це окрема копія: інакше Claude тримав би програму відкритою й заважав оновленню.
fn bridge() -> Res<PathBuf> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    if !cfg!(windows) { return Ok(me); }
    let d = config_dir().join("bridge"); let p = d.join("klats-mcp.exe");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(&d).into_iter().flatten().flatten() { if e.path().extension().is_some_and(|x| x == "old") { let _ = std::fs::remove_file(e.path()); } }
    let b = std::fs::read(&me).map_err(|e| e.to_string())?;
    swap(&p, &b)?; Ok(p)
}
/// Ставить новий вміст на місце програми, яка може бути запущена: такий файл не можна перезаписати, але можна перейменувати.
pub fn swap(p: &Path, b: &[u8]) -> Res<()> {
    if std::fs::read(p).ok().as_deref() == Some(b) { return Ok(()); }
    if p.exists() { std::fs::rename(p, p.with_file_name(format!("{}.old", crate::random()?))).map_err(|e| format!("Не вдалося оновити зв'язок із Claude: {e}"))?; }
    write(p, b)
}
/// Прибирає запис старої програми, навіть коли Клац до Claude не підключено.
pub fn forget_old() -> Res<()> {
    for d in places() { let p = d.join(FILE); let mut m = load(&p)?; if !stale(&m) { continue; } if let Some(s) = m.get_mut("mcpServers").and_then(|s| s.as_object_mut()) { s.shift_remove("pult"); } let copy = d.join(format!("{FILE}.klats-backup")); std::fs::copy(&p, copy).map_err(|e| e.to_string())?; write(&p, serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?.as_bytes())?; }
    Ok(())
}
fn stale(m: &Map<String, Value>) -> bool { m.get("mcpServers").and_then(|s| s.get("pult")).is_some_and(|v| v["args"][0] == "--mcp") }
/// Claude запускав міст як розширення: запис у файлі налаштувань уже зайвий, інструменти були б подвоєні.
pub fn ext() -> bool { config_dir().join("claude-ext").is_file() }
/// Розширення для відкритого Claude Desktop, якщо система знає, чим його відкрити.
pub fn bundle() -> Res<Option<PathBuf>> { if places().is_empty() || !crate::bundle::opens() { return Ok(None); } crate::bundle::make(&bridge()?.display().to_string()).map(Some) }
fn drop_entry() -> Res<()> { let mut r = Ok(()); for d in places() { if d.join(FILE).is_file() { if let Err(e) = put(&d, None) { r = Err(e); } } } r }
/// Клац має в Claude власне підключення.
pub fn linked() -> bool { ext() || places().iter().any(|d| load(&d.join(FILE)).is_ok_and(|m| m.get("mcpServers").and_then(|s| s.get("klats")).is_some())) }
/// Після оновлення Клаца: свіжий міст і лише один спосіб зв'язку.
pub fn keep() -> Res<()> { if ext() { bridge()?; drop_entry() } else { on().map(|_| ()) } }
/// true: щось записано, Claude Desktop треба перезапустити.
pub fn on() -> Res<bool> {
    let v = places(); if v.is_empty() { return Err("Claude Desktop на цьому комп'ютері не знайдено.".into()); }
    let e = bridge()?.display().to_string();
    let mut any = false; let mut bad = None; let mut good = 0;
    for d in &v { match put(d, Some(&e)) { Ok(c) => { any |= c; good += 1; } Err(e) => bad = Some(e) } }
    match bad { Some(e) if good == 0 => Err(e), _ => Ok(any) }
}
/// Налаштування для інших програм, які розуміють MCP.
pub fn config() -> Res<String> { let e = bridge()?.display().to_string(); serde_json::to_string_pretty(&json!({ "mcpServers": { "klats": { "command": e, "args": ["--mcp"] } } })).map_err(|e| e.to_string()) }
pub fn off() -> Res<()> { let _ = std::fs::remove_file(config_dir().join("claude-ext")); drop_entry() }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_the_rest() {
        let d = std::env::temp_dir().join(format!("pc-{}", crate::random().unwrap())); std::fs::create_dir_all(&d).unwrap(); let p = d.join(FILE);
        assert!(put(&d, Some("C:\\a b\\x.exe")).unwrap()); assert!(!put(&d, Some("C:\\a b\\x.exe")).unwrap());
        std::fs::write(&p, "\u{feff}{\"zoom\": 1.5, \"mcpServers\": {\"solidcraft\": {\"command\": \"s\", \"env\": {\"Ї\": \"1\"}}}, \"a\": [1]}").unwrap();
        put(&d, Some("x")).unwrap(); let m = load(&p).unwrap();
        assert_eq!(m.keys().collect::<Vec<_>>(), ["zoom", "mcpServers", "a"]); assert_eq!(m["mcpServers"]["solidcraft"]["env"]["Ї"], "1"); assert_eq!(m["mcpServers"]["klats"]["args"][0], "--mcp");
        std::fs::write(&p, "{\"mcpServers\": {\"pult\": {\"command\": \"o\", \"args\": [\"--mcp\"]}, \"solidcraft\": {\"command\": \"s\", \"env\": {\"Ї\": \"1\"}}}}").unwrap(); assert!(put(&d, Some("x")).unwrap()); let m = load(&p).unwrap(); assert!(m["mcpServers"].get("pult").is_none() && m["mcpServers"].get("klats").is_some());
        put(&d, None).unwrap(); assert_eq!(load(&p).unwrap()["mcpServers"], json!({ "solidcraft": { "command": "s", "env": { "Ї": "1" } } })); assert!(d.join(format!("{FILE}.klats-backup")).exists());
        for s in ["{oops", "[]", "{\"mcpServers\": 5}"] { std::fs::write(&p, s).unwrap(); assert!(put(&d, Some("x")).is_err()); assert_eq!(std::fs::read_to_string(&p).unwrap(), s); }
        let _ = std::fs::remove_dir_all(d);
    }
}

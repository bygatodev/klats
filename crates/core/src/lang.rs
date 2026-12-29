//! Мова інтерфейсу. Тексти в коді українські, у words.rs їхні англійські відповідники.
//! Помилки ядра приходять готовими рядками, тому їх перекладає `msg` під час показу. Назви й код завдань не перекладаються.
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::{atomic::{AtomicBool, Ordering}, OnceLock};

static EN: AtomicBool = AtomicBool::new(false);
pub fn english() -> bool { EN.load(Ordering::Relaxed) }
/// `uk`, `en` або будь-що інше: мова системи.
pub fn set(code: &str) { EN.store(match code { "uk" => false, "en" => true, _ => !system_is_ukrainian() }, Ordering::Relaxed); }
/// Українська або російська система отримує українську, решта англійську.
fn system_is_ukrainian() -> bool {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" { fn GetUserDefaultUILanguage() -> u16; }
        unsafe { windows_code(GetUserDefaultUILanguage()) }
    }
    #[cfg(not(windows))]
    { ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty())).is_some_and(|l| unix_code(&l)) }
}
#[cfg(any(windows, test))]
fn windows_code(l: u16) -> bool { matches!(l & 0x3ff, 0x22 | 0x19) }
#[cfg(any(not(windows), test))]
fn unix_code(l: &str) -> bool { matches!(l.split(['_', '.', '@']).next(), Some("uk" | "ru")) }
fn table() -> &'static HashMap<&'static str, &'static str> { static T: OnceLock<HashMap<&str, &str>> = OnceLock::new(); T.get_or_init(|| WORDS.iter().copied().collect()) }
pub fn tr(s: &'static str) -> &'static str { if english() { table().get(s).copied().unwrap_or(s) } else { s } }
fn fill(t: &str, args: &[String]) -> String {
    let mut p = t.split("{}"); let mut o = p.next().unwrap_or_default().to_string();
    for (i, x) in p.enumerate() { if let Some(a) = args.get(i) { o += a; } o += x; } o
}
/// Шаблон із `{}`: підставляє значення по черзі.
pub fn tf(s: &'static str, args: &[&dyn Display]) -> String { fill(tr(s), &args.iter().map(|a| a.to_string()).collect::<Vec<_>>()) }
/// Частини рядка, що стоять на місці `{}` у шаблоні.
fn holes<'a>(t: &str, s: &'a str) -> Option<Vec<&'a str>> {
    let p: Vec<&str> = t.split("{}").collect();
    if p.len() < 2 || p.iter().all(|x| x.trim().len() < 4) { return None; }
    let mut r = s.strip_prefix(p[0])?; let mut v = vec![];
    for (i, x) in p[1..].iter().enumerate() {
        let k = if i + 2 == p.len() { if !r.ends_with(x) { return None; } r.len() - x.len() } else { r.find(x)? };
        v.push(&r[..k]); r = &r[k + x.len()..];
    }
    Some(v)
}
/// Готовий рядок ядра: шукаємо цілком, потім за шаблоном.
pub fn msg(s: &str) -> String {
    if !english() { return s.into(); }
    if let Some(t) = table().get(s) { return (*t).into(); }
    // Довший шаблон точніший.
    WORDS.iter().filter_map(|(k, v)| Some((k.len(), v, holes(k, s)?))).max_by_key(|x| x.0).map_or_else(|| s.into(), |(_, v, h)| fill(v, &h.iter().map(|x| msg(x)).collect::<Vec<_>>()))
}
include!("words.rs");
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn system_language() {
        for (l, uk) in [("uk_UA.UTF-8", true), ("ru_RU.UTF-8", true), ("ru", true), ("en_US.UTF-8", false), ("C.UTF-8", false), ("pl_PL", false), ("run", false)] { assert_eq!(unix_code(l), uk, "{l}"); }
        for (l, uk) in [(0x0422, true), (0x0419, true), (0x0819, true), (0x0409, false), (0x0415, false)] { assert_eq!(windows_code(l), uk, "{l:x}"); }
    }
    /// Кожен український рядок у коді має англійську пару.
    #[test]
    fn nothing_is_left_untranslated() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."); let mut files = vec![];
        for d in ["app/src", "crates/ui/src", "crates/core/src", "crates/setup/src"] { for f in std::fs::read_dir(root.join(d)).unwrap().flatten() { files.push(f.path()); } }
        let (lit, hole) = (regex_lite::Regex::new(r#""(?:[^"\\]|\\.)*""#).unwrap(), regex_lite::Regex::new(r"\{[a-z][^}]*\}").unwrap());
        let cy = |s: &str| s.chars().any(|c| ('\u{400}'..='\u{52f}').contains(&c)); let mut bad = vec![];
        for f in files {
            let n = f.file_name().unwrap().to_string_lossy().into_owned(); if ["lang.rs", "words.rs", "want.rs"].contains(&n.as_str()) { continue; }
            let s = std::fs::read_to_string(&f).unwrap(); let s = s.split("#[cfg(test)]").next().unwrap().split("#[cfg(all(test").next().unwrap();
            let s: String = s.lines().filter(|l| !l.trim_start().starts_with("//")).map(|l| format!("{l}\n")).collect();
            for m in lit.find_iter(&s) {
                let t = m.as_str(); if !cy(t) || t.chars().filter(|c| c.is_alphabetic()).count() < 2 { continue; }
                let t = hole.replace_all(&t[1..t.len() - 1], "{}").replace("\\n", "\n").replace("\\\"", "\"");
                if table().contains_key(t.as_str()) || ["так", "ні", "Клац.lnk", "Пульт.lnk"].contains(&t.as_str()) || crate::cable::GENERIC.concat().contains(&t.as_str()) { continue; }
                bad.push(format!("{n}: {t}"));
            }
        }
        assert!(bad.is_empty(), "без перекладу:\n{}", bad.join("\n"));
        for (k, v) in WORDS { assert!(!cy(v), "{v}"); assert_eq!(k.matches("{}").count(), v.matches("{}").count(), "{k}"); }
        assert_eq!(holes("Не вдалося запустити {}: {}", "Не вдалося запустити Bash: немає"), Some(vec!["Bash", "немає"]));
    }
}

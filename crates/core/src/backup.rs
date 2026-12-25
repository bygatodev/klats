//! Копія файлів перед кроком і повернення її назад.
use crate::{store::{now, write}, Res};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
const LIMIT: u64 = 1 << 30;
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Item { pub path: PathBuf, pub existed: bool }
fn size(p: &Path, n: &mut u64) -> Res<()> {
    let m = std::fs::symlink_metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
    if m.is_file() { *n += m.len(); } else if m.is_dir() { for e in std::fs::read_dir(p).map_err(|e| format!("{}: {e}", p.display()))?.flatten() { size(&e.path(), n)?; if *n > LIMIT { return Ok(()); } } }
    Ok(())
}
/// Посилання не розгортаються: копіюються лише справжні файли.
fn copy(a: &Path, b: &Path, n: &mut u32) -> Res<()> {
    let m = std::fs::symlink_metadata(a).map_err(|e| format!("{}: {e}", a.display()))?;
    if m.is_dir() { std::fs::create_dir_all(b).map_err(|e| format!("{}: {e}", b.display()))?; for e in std::fs::read_dir(a).map_err(|e| format!("{}: {e}", a.display()))? { let e = e.map_err(|e| e.to_string())?; copy(&e.path(), &b.join(e.file_name()), n)?; } }
    else if m.is_file() { if let Some(d) = b.parent() { std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?; } std::fs::copy(a, b).map_err(|e| format!("{}: {e}", a.display()))?; *n += 1; }
    Ok(())
}
/// Повертає теку копії. Будь-яка невдача скасовує крок: краще не запустити, ніж запустити без копії.
pub fn make(paths: &[String], dir: &Path) -> Res<(PathBuf, u32)> {
    let list: Vec<PathBuf> = paths.iter().map(|p| PathBuf::from(crate::run::expand(p))).collect();
    let mut n = 0;
    for p in &list { if !p.is_absolute() { return Err(format!("Для копії потрібен повний шлях: {}", p.display())); } if p.parent().is_none() { return Err("Цілий диск у копію не беру.".into()); } if p.exists() { size(p, &mut n)?; } }
    if n > LIMIT { return Err("Копія перед кроком завелика: понад 1 ГБ. Крок не запущено.".into()); }
    let d = (0..).map(|i| dir.join(format!("{}{}", now("%m%d-%H%M%S"), if i == 0 { String::new() } else { format!("-{i}") }))).find(|d| !d.exists()).unwrap();
    let mut files = 0; let mut items = vec![];
    for (i, p) in list.into_iter().enumerate() { let e = std::fs::symlink_metadata(&p).is_ok(); if e { copy(&p, &d.join(i.to_string()), &mut files).map_err(|e| format!("Не вдалося зробити копію, крок не запущено. {e}"))?; } items.push(Item { path: p, existed: e }); }
    write(&d.join("list.json"), &serde_json::to_vec_pretty(&items).map_err(|e| e.to_string())?)?;
    Ok((d, files))
}
/// Повертає файли на місце. Нові файли, яких у копії немає, не чіпає.
pub fn restore(d: &Path) -> Res<u32> {
    let items: Vec<Item> = serde_json::from_slice(&std::fs::read(d.join("list.json")).map_err(|_| "Копії вже немає.".to_string())?).map_err(|e| e.to_string())?;
    let mut n = 0; for (i, it) in items.iter().enumerate() { if it.existed { copy(&d.join(i.to_string()), &it.path, &mut n).map_err(|e| format!("Повернуто не все. {e}"))?; } } Ok(n)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let d = std::env::temp_dir().join(format!("pb-{}", crate::random().unwrap())); std::fs::create_dir_all(d.join("a/b")).unwrap(); std::fs::write(d.join("a/b/x"), "1").unwrap(); std::fs::write(d.join("f"), "2").unwrap();
        let p = |s: &str| d.join(s).display().to_string();
        let (c, n) = make(&[p("a"), p("f"), p("none")], &d.join("copy")).unwrap(); assert_eq!(n, 2);
        std::fs::remove_dir_all(d.join("a")).unwrap(); std::fs::write(d.join("f"), "зіпсовано").unwrap(); std::fs::write(d.join("new"), "").unwrap();
        assert_eq!(restore(&c).unwrap(), 2); assert_eq!((std::fs::read_to_string(d.join("a/b/x")).unwrap(), std::fs::read_to_string(d.join("f")).unwrap()), ("1".into(), "2".into())); assert!(d.join("new").exists());
        assert!(make(&["відносний".into()], &d).is_err()); let _ = std::fs::remove_dir_all(d);
    }
}

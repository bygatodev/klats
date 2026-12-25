//! Розширення для Claude Desktop (.mcpb): ставиться у відкритий Claude одним клацом, без перезапуску.
//! Усередині лише опис: сам міст лежить у теці Клаца й оновлюється разом із ним.
use crate::{store::{config_dir, write}, Res};
use serde_json::json;
use std::path::PathBuf;

fn crc(b: &[u8]) -> u32 { !b.iter().fold(!0u32, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 })) }
/// Zip без стиснення: файлів три, і всі малі.
fn zip(v: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut o, mut dir): (Vec<u8>, Vec<u8>) = Default::default();
    for (n, b) in v {
        let at = o.len() as u32; let mut h = vec![];
        // Версія, прапорці (UTF-8), без стиснення, час, дата 1980-01-01.
        for x in [20u16, 0x800, 0, 0, 0x21] { h.extend(x.to_le_bytes()); }
        for x in [crc(b), b.len() as u32, b.len() as u32] { h.extend(x.to_le_bytes()); }
        for x in [n.len() as u16, 0] { h.extend(x.to_le_bytes()); }
        o.extend(b"PK\x03\x04"); o.extend(&h); o.extend(n.as_bytes()); o.extend(*b);
        dir.extend(b"PK\x01\x02"); dir.extend(20u16.to_le_bytes()); dir.extend(&h); dir.extend([0; 10]); dir.extend(at.to_le_bytes()); dir.extend(n.as_bytes());
    }
    let at = o.len() as u32; let n = v.len() as u16;
    o.extend(&dir); o.extend(b"PK\x05\x06"); for x in [0u16, 0, n, n] { o.extend(x.to_le_bytes()); }
    for x in [dir.len() as u32, at] { o.extend(x.to_le_bytes()); } o.extend([0; 2]); o
}
/// Записує файл розширення, який запускає міст `exe`.
pub fn make(exe: &str) -> Res<PathBuf> {
    let m = json!({
        "manifest_version": "0.3", "name": "klats", "display_name": "Klats", "version": env!("CARGO_PKG_VERSION"),
        "description": crate::lang::tr("Claude пропонує команди, ви переглядаєте їх і запускаєте у вікні Клаца."),
        "author": { "name": "gato", "url": "https://github.com/bygatodev" }, "license": "Apache-2.0", "icon": "icon.png",
        "server": { "type": "binary", "entry_point": "about.txt", "mcp_config": { "command": exe, "args": ["--mcp", "--ext"], "env": {} } },
        "compatibility": { "platforms": [if cfg!(windows) { "win32" } else { "linux" }] }
    });
    let p = config_dir().join("klats.mcpb");
    let m = serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?;
    write(&p, &zip(&[("manifest.json", &m), ("icon.png", include_bytes!("../../../assets/icon.png")), ("about.txt", format!("Klats bridge: {exe}\n").as_bytes())]))?;
    Ok(p)
}
/// Чи знає система, що .mcpb відкриває Claude Desktop.
pub fn opens() -> bool {
    #[cfg(windows)] { winreg::RegKey::predef(winreg::enums::HKEY_CLASSES_ROOT).open_subkey(".mcpb").is_ok() }
    #[cfg(not(windows))] {
        let Ok(p) = make("klats") else { return false };
        let ask = |a: &[&str]| std::process::Command::new("xdg-mime").args(a).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        let kind = ask(&["query", "filetype", &p.display().to_string()]);
        !kind.is_empty() && ask(&["query", "default", &kind]).to_lowercase().contains("claude")
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn sums() { assert_eq!(super::crc(b"123456789"), 0xCBF4_3926); assert_eq!(super::zip(&[("a", b"b")]).len(), 30 + 1 + 1 + 46 + 1 + 22); }
}

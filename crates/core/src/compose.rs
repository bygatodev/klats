//! Перетворює вставлений із чату текст на кроки: блоки ```…```, запрошення «PS C:\>», «$», вгадує оболонку.
use crate::task::{Shell, Step};
use regex_lite::Regex;
fn has(s: &str, r: &str) -> bool { Regex::new(&format!("(?im){r}")).is_ok_and(|r| r.is_match(s)) }
pub fn guess(s: &str) -> Shell {
    if s.starts_with("#!") { return if s.lines().next().is_some_and(|l| l.contains("python")) { Shell::Python } else { Shell::Bash }; }
    if has(s, r"^\s*(import \w+|from \w+ import|def \w+\(.*\):|print\()") { return Shell::Python; }
    if has(s, r"(^|[\s(|;])(get|set|new|remove|start|stop|test|invoke|write|copy|move|select|where|foreach|add|install|enable|disable|restart|out|convertto|import|expand|compress|register|unregister)-[a-z]+|\$env:|^\s*\$\w+\s*=|\[[\w.]+\]::") { return Shell::Powershell; }
    if has(s, r"^\s*(sudo|apt|apt-get|chmod|chown|export|systemctl|ls|cat|grep|dnf|pacman|mkdir -p|source|journalctl)\b|\$\(|/dev/|^\s*(if \[|for \w+ in .*; do)") { return Shell::Bash; }
    if has(s, r"^\s*@?(echo off|setlocal|rem|ipconfig|chkdsk|sfc|dism|attrib|dir|cls|copy|xcopy|robocopy|del|netsh|taskkill|tasklist|diskpart)\b|%\w+%|/(all|s|q|f|scannow)\b") { return if cfg!(windows) { Shell::Cmd } else { Shell::Bash }; }
    Shell::native()
}
fn strip(s: &str) -> (Option<Shell>, String) {
    let ps = Regex::new(r"^PS [A-Za-z]:\\[^>]*>\s?").unwrap(); let cmd = Regex::new(r"^[A-Za-z]:\\[^>]*>\s?").unwrap(); let sh = Regex::new(r"^(\w[\w.-]*@[\w.-]+:[^$#]*)?[$] ").unwrap();
    for (r, k) in [(ps, Shell::Powershell), (cmd, Shell::Cmd), (sh, Shell::Bash)] {
        // Із запрошеннями копіюють разом і вивід: лишаються тільки команди.
        if s.lines().find(|l| !l.trim().is_empty()).is_some_and(|l| r.is_match(l.trim_start())) { return (Some(k), s.lines().filter(|l| r.is_match(l.trim_start())).map(|l| r.replace(l.trim_start(), "").into_owned()).collect::<Vec<_>>().join("\n")); }
    }
    (None, s.trim_matches('\n').trim_end().into())
}
pub fn steps(text: &str) -> Vec<Step> {
    let text = text.replace("\r\n", "\n");
    let mut v: Vec<(Option<Shell>, String)> = vec![];
    if text.lines().any(|l| l.trim_start().starts_with("```")) {
        let mut open: Option<(Option<Shell>, String)> = None;
        for l in text.lines() {
            if let Some(lang) = l.trim_start().strip_prefix("```") { match open.take() { Some(b) => v.push(b), None => open = Some((Shell::parse(lang), String::new())) } } else if let Some(b) = &mut open { b.1 += l; b.1.push('\n'); }
        }
        v.extend(open);
    } else { v.push((None, text)); }
    v.into_iter().filter_map(|(k, s)| { let (k2, s) = strip(&s); if s.trim().is_empty() { return None; } Some(Step { shell: k2.or(k).unwrap_or_else(|| guess(&s)), code: s, ..Default::default() }) }).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paste() {
        let v = steps("Спершу:\n```powershell\nGet-Date\n```\nпотім\n```cmd\nipconfig /all\n```"); assert_eq!(v.iter().map(|s| (s.shell, s.code.as_str())).collect::<Vec<_>>(), [(Shell::Powershell, "Get-Date"), (Shell::Cmd, "ipconfig /all")]);
        let v = steps("PS C:\\Users\\Admin> dir\n\n  Directory: x\nPS C:\\Users\\Admin> cd x"); assert_eq!((v[0].shell, v[0].code.as_str()), (Shell::Powershell, "dir\ncd x"));
        for (s, k) in [("$a = 1\n$a", Shell::Powershell), ("sudo apt update", Shell::Bash), ("import os\nprint(1)", Shell::Python), ("Get-ChildItem | Where-Object Name", Shell::Powershell), ("user@nas:~$ ls -la", Shell::Bash)] { assert_eq!(steps(s)[0].shell, k, "{s}"); }
        assert!(steps("  \n").is_empty());
    }
}

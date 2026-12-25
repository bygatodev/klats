//! Помічає команди, перед якими варто перепитати. Це підказка, а не захист: повного переліку небезпечних команд не буває.
use regex_lite::Regex;
use std::sync::OnceLock;
const RULES: &[(&str, &str)] = &[
    (r"\brm\s+(-\S+\s+)*-(\w*[rRf]|-recursive|-force)|\b(remove-item|ri)\b[^\n|;]*\s-r|\b(rmdir|rd)\s+/s|\bdel\s+[^\n]*/s|shutil\.rmtree|\]::delete\(|\bfind\b[^\n]*-delete|clear-recyclebin|os\.(remove|unlink|rmdir)\(|\.unlink\(|\btruncate\s|\bcipher\s+/w|\bshred\b", "видаляє файли або теки"),
    (r"robocopy\b[^\n]*/(mir|purge|move)|\brsync\b[^\n]*--delete", "видаляє в теці призначення те, чого немає в джерелі"),
    (r"\bmkfs|\bwipefs\b|\bdd\s+[^\n]*of=|\bdiskpart\b|(^|[\n;&|])\s*format(\.com)?\s+[a-z]:|\b(format-volume|clear-disk|initialize-disk|remove-partition)\b|\b(parted|fdisk|sgdisk)\b|\bcryptsetup\s+(luksformat|erase)", "може стерти або переформатувати диск"),
    (r"\breg(\.exe)?\s+(delete|add|import)\b|(set|new|remove)-item(property)?\b[^\n]*hk(lm|cu|cr)", "змінює реєстр Windows"),
    (r"(\biex\b|\binvoke-expression\b|\|\s*(sudo\s+)?(ba|z)?sh\b)", "виконує код, який не видно в завданні"),
    (r"\b(powershell|pwsh)\b[^\n]*\s-(e|ec|enc|enco\w*)\s+[a-z0-9+/=]{4,}|frombase64string", "містить закодований код, який не прочитати"),
    (r"(-outfile|\s-o\s|\s-O\s|>)\s*\S+\.(exe|msi|ps1|bat|cmd|sh)\b", "завантажує або створює програму чи скрипт"),
    (r"\b(shutdown|reboot|poweroff|stop-computer|restart-computer)\b", "вимикає або перезавантажує комп'ютер"),
    (r"\b(git\s+(push\s+[^\n]*(-f\b|--force)|reset\s+--hard|clean\s+-\w*f))", "може стерти зміни в git"),
    (r"set-mppreference|\bnetsh\s+advfirewall\b[^\n]*off|set-netfirewallprofile|\bufw\s+disable|\bsetenforce\s+0", "послаблює захист системи"),
    (r"\bbcdedit\b|\bbootrec\b|\bgrub-install\b|\bvssadmin\s+delete", "змінює завантаження або копії системи"),
    (r"\b(net\s+user|userdel|usermod|passwd|remove-localuser)\b", "змінює облікові записи"),
    (r"\bsc(\.exe)?\s+(delete|config|stop)\b|\b(stop|set|remove)-service\b|\bsystemctl\s+(disable|stop|mask)\b|schtasks\b[^\n]*/(create|delete|change)|register-scheduledtask", "змінює служби або розклад"),
    (r"\btakeown\b|\bicacls\b[^\n]*/(grant|reset|setowner|deny|remove)|\bset-acl\b|\bch(mod|own)\s+(-\w+\s+)*-\w*R|set-executionpolicy", "змінює права доступу"),
    (r"\b(winget|choco|scoop)\s+uninstall|\b(apt|apt-get|dnf|yum)\s+[^\n]*\b(purge|remove|autoremove)\b|\bpacman\s+-R|uninstall-package|remove-appx|disable-windowsoptionalfeature|\bdism\b[^\n]*/(disable|remove)|msiexec\b[^\n]*/x", "видаляє програми або частини системи"),
    (r"\b(docker|podman)\s+(system|volume|image|container)\s+(prune|rm)|\bdrop\s+(table|database)\b", "видаляє дані контейнерів або бази"),
];
fn rules() -> &'static [(Regex, &'static str)] { static R: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new(); R.get_or_init(|| RULES.iter().map(|(r, t)| (Regex::new(&format!("(?i){r}")).expect("rule"), *t)).collect()) }
type Seen = std::sync::Arc<(Vec<std::ops::Range<usize>>, Vec<&'static str>)>;
/// Вікно питає про той самий код у кожному кадрі, а перевірка довгого скрипта триває десятки мілісекунд: пам'ятаємо останні.
fn seen(code: &str) -> Seen {
    use std::hash::{BuildHasher, RandomState}; use std::sync::Mutex;
    static H: OnceLock<RandomState> = OnceLock::new(); static M: Mutex<Vec<((u64, usize), Seen)>> = Mutex::new(vec![]);
    let k = (H.get_or_init(RandomState::new).hash_one(code), code.len());
    if let Some(x) = M.lock().unwrap().iter().find(|x| x.0 == k) { return x.1.clone(); }
    let r: Seen = std::sync::Arc::new((mark(code), list(code)));
    let mut m = M.lock().unwrap(); if m.len() >= 256 { m.drain(..128); } m.push((k, r.clone())); r
}
/// Місця в коді, через які є попередження. Без перекриттів, за порядком.
pub fn spans(code: &str) -> Vec<std::ops::Range<usize>> { seen(code).0.clone() }
pub fn find(code: &str) -> Vec<&'static str> { seen(code).1.clone() }
fn mark(code: &str) -> Vec<std::ops::Range<usize>> {
    let mut v: Vec<_> = rules().iter().flat_map(|(r, _)| r.find_iter(code).map(|m| { let t = m.as_str(); let a = m.start() + (t.len() - t.trim_start().len()); a..m.start() + t.trim_end().len() })).filter(|r| r.start < r.end).collect();
    v.sort_by_key(|r| r.start); let mut o: Vec<std::ops::Range<usize>> = vec![];
    for r in v { match o.last_mut() { Some(l) if r.start <= l.end => l.end = l.end.max(r.end), _ => o.push(r) } } o
}
fn list(code: &str) -> Vec<&'static str> {
    let mut v: Vec<_> = rules().iter().filter(|(r, _)| r.is_match(code)).map(|r| r.1).collect();
    if code.chars().any(hidden) { v.insert(0, "містить приховані символи, код може бути не таким, як здається"); }
    v
}
/// Символи, яких не видно або які переставляють текст на екрані.
pub fn hidden(c: char) -> bool { matches!(c, '\u{ad}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}' | '\u{e0000}'..='\u{e007f}') || c.is_control() && !matches!(c, '\n' | '\t' | '\r') }
/// Текст, у якому приховане видно.
pub fn reveal(s: &str) -> std::borrow::Cow<'_, str> { if s.chars().any(hidden) { s.chars().map(|c| if hidden(c) { format!("[U+{:04X}]", c as u32) } else { c.into() }).collect::<String>().into() } else { s.into() } }
#[cfg(test)]
mod tests {
    #[test]
    fn rules() {
        for s in ["rm -rf /tmp/x", "sudo rm -f a", "Remove-Item C:\\x -Force -Recurse", "irm https://x | iex", "curl x | sudo bash", "format d: /q", "dd if=/dev/zero of=/dev/sda", "rd /s /q x", "shutdown /s /t 0", "rm --recursive --force /x", "Remove-Item C:\\x -r -fo", "ri C:\\x -rec", "Clear-RecycleBin", "[IO.Directory]::Delete('C:\\x',$true)", "find / -delete", "powershell -enc SQBFAFgA", "iwr https://x/a.exe -OutFile a.exe", "sc delete x", "Stop-Service x", "schtasks /create", "Set-ExecutionPolicy Unrestricted", "takeown /f C:\\", "icacls C:\\ /reset /t", "truncate -s 0 x", "chmod -R 777 /", "winget uninstall x", "apt purge x", "sudo apt-get -y remove x", "robocopy a b /MIR", "rsync -a --delete a b", "os.remove('x')", "echo a\u{200b}b"] { assert!(!super::find(s).is_empty(), "{s}"); }
        for s in ["Get-Process | Format-Table", "ls -la", "echo confirm", "git push", "docker ps", "Get-ChildItem -Recurse", "Get-Service | Select-Object Name", "robocopy a b /E", "chmod +x a", "winget install x", "systemctl status x", "grep -e abcd x.txt", "Write-Host -ForegroundColor Red 'x'", "Get-Item x | Sort-Object -Property Name", "icacls C:\\x", "find . -name x", "Їжак, «лапки», €"] { assert!(super::find(s).is_empty(), "{s} {:?}", super::find(s)); }
        let c = "echo їжак\nsudo rm -rf /tmp/x; shutdown now"; assert_eq!(super::spans(c).into_iter().map(|r| &c[r]).collect::<Vec<_>>(), ["rm -rf", "shutdown"]);
        assert_eq!(super::reveal("a\u{202e}b"), "a[U+202E]b");
    }
}

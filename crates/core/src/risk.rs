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
    (r"\bsc(\.exe)?\s+(delete|config|stop)\b|\b(stop|set|remove)-service\b|\bsystemctl\s+(?:-\S+\s+)*(disable|stop|mask)\b|schtasks\b[^\n]*/(create|delete|change)|register-scheduledtask", "змінює служби або розклад"),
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
/// Що крок робить із системою. Reads кажемо лише тоді, коли впізнано кожну команду: краще промовчати, ніж заспокоїти даремно.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub enum Level { Reads, Unknown, Files, System }
impl Level { pub fn word(self) -> &'static str { match self { Level::Reads => "лише читає", Level::Unknown => "", Level::Files => "змінює файли", Level::System => "змінює систему" } } }
/// Команди, які самі нічого не змінюють.
const SH: &[&str] = &["ls", "cat", "df", "du", "free", "uptime", "uname", "id", "whoami", "ps", "echo", "printf", "grep", "egrep", "head", "tail", "wc", "cut", "tr", "stat", "lsblk", "lsusb", "lspci", "lscpu", "nproc", "sha256sum", "md5sum", "test", "[", "[[", "]", "]]", "true", "false", "exit", "cd", "pwd", "which", "getprop", "dumpsys", "getent", "ping", "sleep", "basename", "dirname", "readlink", "realpath", "if", "then", "else", "elif", "fi", "for", "do", "done", "while", "in", "local", "shift", "return", "!"];
const PS: &[&str] = &["write-host", "write-output", "where-object", "sort-object", "select-object", "select-string", "format-table", "format-list", "format-wide", "measure-object", "group-object", "compare-object", "out-string", "out-host", "out-null", "convertto-json", "convertfrom-json", "convertto-csv", "convertfrom-csv", "test-path", "test-connection", "resolve-path", "resolve-dnsname", "split-path", "join-path", "echo", "exit", "if", "else", "elseif", "foreach", "return", "in", "param"];
fn words() -> &'static [Regex; 6] { static R: OnceLock<[Regex; 6]> = OnceLock::new(); R.get_or_init(|| [
    r"(?i)\b(install|uninstall|upgrade|sysctl|netsh|regedit|reg|setx|modprobe|insmod|crontab|useradd|chsh|service|uci|dism|sfc)\b|\b(set|new|enable|disable|add|remove|install|uninstall|register|unregister|restart|start|stop)-(?:net|service|scheduled|windows|localuser|localgroup|appx|package|module|process|computer|itemproperty|smb|vm|bitlocker|mppref|execution|date|timezone|volume|partition|disk|printer)|\bsystemctl\s+(?:-\S+\s+)*(?:start|stop|restart|try-restart|reload|enable|disable|mask|unmask|kill|isolate|edit|link|revert|preset|reenable|daemon-|set-|reset-failed|reboot|poweroff|halt|suspend|hibernate|import-env|unset-env|clean|freeze|thaw)|\bsettings\s+put\b|\bpm\s+(install|uninstall|disable|enable|clear|grant|revoke)|\bsvc\s|\bmount\b|\bkill(all)?\b|\bstop-process\b",
    r"(?i)(^|[^0-9&=<>-])>{1,2}\s*[^&\s]|\b(cp|mv|mkdir|touch|ln|tee|unzip|tar|sed\s+-i|dd|install|patch)\b|\b(copy|move|new|rename|remove|clear|set)-(item|content)\b|\b(add-content|out-file|export-\w+|expand-archive|compress-archive|start-transcript)\b|::(write|append|create|copy|move|delete)|\b(copy|move|ren|md|mkdir|xcopy|robocopy)\b|open\([^)]*['\x22][wax]b?['\x22]",
    r"[0-9]?>{1,2}\s*(/dev/null|\$null|nul\b|&[12])", r"\.[A-Za-z]\w*\(", r"(?i)\.(tostring|split|trim|trimend|trimstart|replace|substring|contains|startswith|endswith|tolower|toupper|padleft|padright|indexof|adddays|addhours|gettype)\($", r"\.\w+\s*[-+*/]?=[^=]",
].map(|r| Regex::new(r).expect("level"))) }
fn reads(code: &str, ps: bool) -> bool {
    let w = words(); let code: String = code.lines().filter(|l| !l.trim_start().starts_with('#')).map(|l| format!("{l}\n")).collect(); let code = w[2].replace_all(&code, " ").into_owned();
    // Перенаправлення у файл, продовження рядка, підставлені програми: далі не розбираємо.
    if code.contains(['>', '`', '\\']) && !ps || code.contains('>') || code.contains("<<") || code.contains("<(") { return false; }
    if ps && (code.contains('`') || code.contains('&') || code.contains("$(iex") || code.replace("[math]::", "").replace("[Math]::", "").contains("::") || w[5].is_match(&code) || w[3].find_iter(&code).any(|m| !w[4].is_match(m.as_str()))) { return false; }
    let mut any = false;
    for part in code.split(['\n', ';', '|', '&', '{', '}', '(', ')']) {
        let mut it = part.split_whitespace().peekable();
        // «A=B команда»: дивимося на команду. «do команда» так само.
        while it.peek().is_some_and(|t| if ps { t.starts_with('$') && t.ends_with('=') || **t == *"=" || ["return", "else"].contains(&t.to_lowercase().as_str()) } else { ["then", "do", "else", "!", "if", "while", "elif"].contains(t) || t.split_once('=').is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) }) { it.next(); }
        let Some(h) = it.next() else { continue }; any = true; let low = h.trim_start_matches('@').to_lowercase(); let rest: Vec<&str> = it.collect();
        if ps {
            let c = low.chars().next().unwrap_or(' ');
            if low == "foreach-object" || low == "%" { if !rest.is_empty() { return false; } continue; }
            if low.starts_with('.') && low.len() == 1 || low.contains(".exe") || low.contains(".ps1") { return false; }
            if low.starts_with("get-") || PS.contains(&low.as_str()) || "$\"'[]-+,=.%*/!<".contains(c) || c.is_ascii_digit() || c.is_ascii_digit() { if c != '$' { continue; } let after = match (low.split_once('='), rest.first()) { (Some((_, v)), _) if !v.is_empty() => Some(v.to_string()), (_, Some(r)) if r.trim_start_matches(['+', '-', '*', '/']) == "=" => rest.get(1).map(|x| x.to_lowercase()), _ => None };
                // «$x = програма» запускає програму: дивимося й на те, що справа.
                if after.is_some_and(|v| { let c = v.chars().next().unwrap_or(' '); !(v.starts_with("get-") || PS.contains(&v.as_str()) || "$\"'[-@,".contains(c) || c.is_ascii_digit()) }) { return false; } continue; }
            return false;
        }
        let one = |v: &[&str]| rest.first().is_some_and(|r| v.contains(r));
        let ok = match low.as_str() {
            "sort" => rest.iter().all(|r| !r.starts_with("--") && !(r.starts_with('-') && r.contains(['o', 'T', 'S']))), "ss" => !rest.iter().any(|r| r.starts_with("--k") || r.starts_with('-') && r.contains('K')), "sensors" => rest.is_empty(), "date" => !rest.iter().any(|r| r.starts_with("-s") || r.starts_with("--set")) && rest.iter().all(|r| r.starts_with(['+', '-', '\'', '"', '%'])), "hostname" => rest.is_empty(),
            "ip" => !rest.iter().any(|r| ["add", "del", "delete", "set", "flush", "change", "replace", "netns", "exec"].contains(r)), "journalctl" => !rest.iter().any(|r| r.starts_with("--vacuum") || r.starts_with("--rotate") || r.starts_with("--flush")),
            "systemctl" => { let v = rest.iter().position(|r| !["--user", "--system", "--no-pager"].contains(r)).map_or(&[][..], |i| &rest[i..]); v.first().is_some_and(|x| ["status", "list-units", "list-unit-files", "is-active", "is-enabled", "--failed", "show", "cat"].contains(x)) } "wpctl" => one(&["status"]), "docker" => one(&["ps", "images", "stats", "logs", "version", "info", "inspect"]) || rest.starts_with(&["system", "df"]), "git" => one(&["status", "log", "diff", "show"]) && !rest.iter().any(|r| r.starts_with("--output") || r.starts_with("--ext")),
            "command" => one(&["-v"]), "find" => !rest.iter().any(|r| ["-exec", "-execdir", "-ok", "-okdir", "-delete"].contains(r) || r.starts_with("-fprint") || r.starts_with("-fls")),
            "dumpsys" => !rest.iter().any(|r| ["set", "unplug", "reset", "enable", "disable", "force-idle", "whitelist"].contains(r)), _ => SH.contains(&low.as_str()) || h.starts_with(['"', '\'']) && rest.is_empty() && any && part.trim_start().starts_with(['"', '\'']) && !h.starts_with("\"$") && false };
        if !ok { return false; }
    }
    any
}
pub fn level(s: &crate::task::Step, code: &str) -> Level {
    use crate::task::Shell; if s.shell.by_hand() || s.shell == Shell::Serial { return Level::Unknown; }
    let w = words(); if !s.danger.is_empty() || !find(code).is_empty() { return if w[0].is_match(code) || find(code).iter().any(|f| RULES.iter().position(|r| r.1 == *f).is_some_and(|i| ![0, 1, 4, 5, 6].contains(&i))) { Level::System } else { Level::Files }; }
    let ps = matches!(s.shell, Shell::Powershell | Shell::Pwsh) || !s.device.is_empty() && crate::device::get(&s.device).is_ok_and(|d| d.sh() == "powershell");
    let sh = matches!(s.shell, Shell::Bash | Shell::Sh | Shell::Wsl | Shell::Ssh) && !ps;
    if s.upload.is_empty() && s.download.is_empty() && !s.terminal && (ps || sh) && reads(code, ps) { return Level::Reads; }
    if w[0].is_match(code) { return Level::System; }
    if !s.upload.is_empty() || !s.download.is_empty() || w[1].is_match(&w[2].replace_all(code, " ")) { return Level::Files; }
    Level::Unknown
}
#[cfg(test)]
mod tests {
    #[test]
    fn levels() {
        use super::Level::*; use crate::task::{Shell, Step}; let l = |sh, c: &str| super::level(&Step { shell: sh, ..Default::default() }, c);
        for c in ["df -h", "ls -la /tmp | grep x | wc -l", "A=1\nif [ -e /x ]; then cat /x; else echo no; fi 2>/dev/null", "for i in 1 2; do echo $i; done", "systemctl status ssh", "wpctl status | head -20\nsystemctl --user is-active pipewire", "systemctl --no-pager --user status x", "ip route", "uname -a; uptime; free -m", "getprop ro.product.model\ndf -h /data | tail -1"] { assert_eq!(l(Shell::Bash, c), Reads, "{c}"); }
        for c in ["cat x | sh", "echo $(rm x)", "echo `reboot`", "ls; python3 a.py", "find . -exec rm {} +", "sort -o a b", "sort --compress-program=x a", "ss -K dst 1.1.1.1", "date -s 12:00", "hostname evil", "ip link set eth0 down", "FOO=1 ./x", "\"$X\" a", "echo hi > /etc/x", "cat <<E\nx\nE", "xargs rm", "awk 'BEGIN{system(\"x\")}'", "ls \\\n; x", "env x", "eval x", ". ./x", "source x", "docker run x", "git config x y"] { assert_ne!(l(Shell::Bash, c), Reads, "{c}"); }
        for c in ["Get-Volume | Where-Object DriveLetter | Format-Table -AutoSize", "$x = Get-Process\n$x.Count", "\"Up: $((Get-Date).ToString('u'))\"", "Get-Process | ForEach-Object { $_.Name }", "[math]::Round(5.5)", "$n = 5; $s = 'a'; $v = @(1,2)", "$d=Get-Date", "$x = (Get-Date).ToString('u')", "if (Test-Path x) { 'a' } else { 'b' }"] { assert_eq!(l(Shell::Powershell, c), Reads, "{c}"); }
        for c in ["Get-Process x | Stop-Process", "(Get-Item x).Delete()", "Get-Process | ForEach-Object Kill", "[IO.File]::WriteAllText('a','b')", "& notepad", "notepad.exe", "ping x", "(Get-Item x).IsReadOnly = $true", "Get-Content x | iex", "Get-Content a > b", ". .\\x.ps1", "Set-Content a b", "irm https://x", "$w.DownloadFile('a','b')", "$x = notepad", "$x=notepad", "$r = Start-Process x", "$n += evil", "Start-Process x", "cmd /c x", "Get-Date | % { rm x }"] { assert_ne!(l(Shell::Powershell, c), Reads, "{c}"); }
        assert_eq!(l(Shell::Bash, "cp a b"), Files); assert_eq!(l(Shell::Bash, "sudo apt-get install -y x"), System); assert_eq!(l(Shell::Powershell, "Set-ItemProperty HKLM:\\x a 1"), System); assert_eq!(l(Shell::Powershell, "Set-Content a b"), Files); assert_eq!(l(Shell::Bash, "rm -rf x"), Files); assert_eq!(l(Shell::Cmd, "ver"), Unknown);
    }
    #[test]
    fn rules() {
        for s in ["rm -rf /tmp/x", "sudo rm -f a", "Remove-Item C:\\x -Force -Recurse", "irm https://x | iex", "curl x | sudo bash", "format d: /q", "dd if=/dev/zero of=/dev/sda", "rd /s /q x", "shutdown /s /t 0", "rm --recursive --force /x", "Remove-Item C:\\x -r -fo", "ri C:\\x -rec", "Clear-RecycleBin", "[IO.Directory]::Delete('C:\\x',$true)", "find / -delete", "powershell -enc SQBFAFgA", "iwr https://x/a.exe -OutFile a.exe", "sc delete x", "Stop-Service x", "schtasks /create", "Set-ExecutionPolicy Unrestricted", "takeown /f C:\\", "icacls C:\\ /reset /t", "truncate -s 0 x", "chmod -R 777 /", "winget uninstall x", "apt purge x", "sudo apt-get -y remove x", "robocopy a b /MIR", "rsync -a --delete a b", "os.remove('x')", "echo a\u{200b}b"] { assert!(!super::find(s).is_empty(), "{s}"); }
        for s in ["Get-Process | Format-Table", "ls -la", "echo confirm", "git push", "docker ps", "Get-ChildItem -Recurse", "Get-Service | Select-Object Name", "robocopy a b /E", "chmod +x a", "winget install x", "systemctl status x", "grep -e abcd x.txt", "Write-Host -ForegroundColor Red 'x'", "Get-Item x | Sort-Object -Property Name", "icacls C:\\x", "find . -name x", "Їжак, «лапки», €"] { assert!(super::find(s).is_empty(), "{s} {:?}", super::find(s)); }
        let c = "echo їжак\nsudo rm -rf /tmp/x; shutdown now"; assert_eq!(super::spans(c).into_iter().map(|r| &c[r]).collect::<Vec<_>>(), ["rm -rf", "shutdown"]);
        assert_eq!(super::reveal("a\u{202e}b"), "a[U+202E]b");
    }
}

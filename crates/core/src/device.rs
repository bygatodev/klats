//! Інші пристрої: список, власний ключ Клаца, перевірка зв'язку й запуск через SSH.
//! Список лежить у налаштуваннях, а не в теці обміну: Claude знає лише назви й не може змінити, куди вони ведуть.
use crate::{run::{find, Temp}, store::{config_dir, now, write}, Res};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Device {
    /// Сталий ідентифікатор: під ним SSH пам'ятає ключ пристрою, хоч би яка була адреса.
    pub id: String,
    pub name: String, pub user: String, pub host: String, pub port: u16,
    /// Що сказав сам пристрій: система й оболонка (bash або sh).
    pub system: String, pub shell: String,
    /// Відкритий ключ пристрою, який людина підтвердила: «ssh-ed25519 AAAA…».
    pub key: String,
    pub checked: String,
    /// Порожньо: SSH. «adb»: телефон Android по кабелю, host тоді серійний номер.
    pub via: String,
}
/// Чи відповідає пристрій: лише відкриває порт, входу не пробує.
pub fn near(d: &Device) -> bool { use std::net::ToSocketAddrs; let p = if d.port == 0 { 22 } else { d.port }; (d.host.as_str(), p).to_socket_addrs().is_ok_and(|v| v.take(3).any(|a| std::net::TcpStream::connect_timeout(&a, std::time::Duration::from_millis(1800)).is_ok())) }
fn file() -> PathBuf { config_dir().join("devices.json") }
/// Помилку читання показуємо: мовчки порожній список під час збереження стер би пристрої.
pub fn load() -> Res<Vec<Device>> {
    match std::fs::read(file()) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("Список пристроїв пошкоджено: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(format!("Список пристроїв не читається: {e}")),
    }
}
pub fn save(v: &[Device]) -> Res<()> { write(&file(), serde_json::to_string_pretty(v).map_err(|e| e.to_string())?.as_bytes()) }
fn same(a: &str, b: &str) -> bool { a.trim().to_lowercase() == b.trim().to_lowercase() }
pub fn get(name: &str) -> Res<Device> { load()?.into_iter().find(|d| same(&d.name, name)).ok_or_else(|| format!("Пристрою «{name}» немає у списку. Додайте його: Налаштування, Пристрої.")) }
/// Додає або замінює.
pub fn put(d: Device) -> Res<()> { d.check()?; let mut v = load()?; if v.iter().any(|x| x.id != d.id && same(&x.name, &d.name)) { return Err(format!("Пристрій «{}» уже є.", d.name)); } match v.iter_mut().find(|x| x.id == d.id) { Some(x) => *x = d, None => v.push(d) } save(&v) }
pub fn remove(id: &str) -> Res<()> { let mut v = load()?; v.retain(|d| d.id != id); save(&v) }

impl Device {
    pub fn new() -> Res<Self> { Ok(Device { id: format!("klats-{}", crate::random()?), ..Default::default() }) }
    pub fn address(&self) -> String { if self.via == "adb" { return crate::lang::tr("по кабелю").into(); } format!("{}@{}{}", self.user, self.host, if self.port > 0 && self.port != 22 { format!(":{}", self.port) } else { String::new() }) }
    pub fn check(&self) -> Res<()> {
        let n = self.name.trim();
        if n.is_empty() || n.chars().count() > 24 || n.chars().any(crate::risk::hidden) { return Err("Назва пристрою: від 1 до 24 символів.".into()); }
        if self.via == "adb" { return if self.host.is_empty() || self.host.starts_with('-') || !self.host.chars().all(|c| c.is_ascii_alphanumeric() || ".-_:()[]".contains(c)) { Err("Телефон має незвичний серійний номер.".into()) } else { Ok(()) }; }
        // Лише звичайні символи: SSH частину з них розкриває сам.
        if self.user.is_empty() || self.user.starts_with('-') || self.user.contains(" -") || self.user.trim() != self.user || !self.user.chars().all(|c| c.is_alphanumeric() || "._-+\\$ ".contains(c)) { return Err("Вкажіть користувача пристрою, без знака @.".into()); }
        if self.host.is_empty() || self.host.starts_with('-') || !self.host.chars().all(|c| c.is_alphanumeric() || ".-_:%".contains(c)) { return Err("Вкажіть адресу пристрою, наприклад 192.168.1.20.".into()); }
        Ok(())
    }
    /// Спільні параметри: без сторонніх налаштувань, лише наш ключ і лише підтверджений пристрій.
    pub(crate) fn args(&self, t: &Path, tty: bool, checking: &str) -> Vec<String> {
        let mut a: Vec<String> = vec!["-F".into(), "none".into(), if tty { "-t" } else { "-T" }.into(), "-l".into(), self.user.clone(), "-p".into(), (if self.port == 0 { 22 } else { self.port }).to_string()];
        for o in [&format!("IdentityFile=\"{}\"", esc(&key_path())) as &str, &format!("HostKeyAlias={}", self.id), &format!("UserKnownHostsFile=\"{}\"", esc(&t.join("known"))), "GlobalKnownHostsFile=none", &format!("StrictHostKeyChecking={checking}"), "UpdateHostKeys=no", "IdentitiesOnly=yes", "IdentityAgent=none", "ForwardAgent=no", "ForwardX11=no", "ClearAllForwardings=yes", "ConnectTimeout=10", "ServerAliveInterval=10", "ServerAliveCountMax=3", "LogLevel=ERROR"] { a.extend(["-o".into(), o.into()]); }
        if !tty { a.extend(["-o".into(), "BatchMode=yes".into()]); }
        a
    }
    /// Параметри для кроку завдання. Незнайомий пристрій не приймається.
    pub(crate) fn ready(&self, t: &Path, tty: bool) -> Res<Vec<String>> {
        self.check()?;
        if self.via == "adb" { return Ok(vec!["-s".into(), self.host.clone(), "shell".into(), if tty { "-t" } else { "-T" }.into()]); }
        if self.key.is_empty() { return Err(format!("Пристрій «{}» ще не перевірено: Налаштування, Пристрої.", self.name)); }
        std::fs::write(t.join("known"), format!("{} {}\n", self.id, self.key)).map_err(|e| e.to_string())?;
        let mut a = self.args(t, tty, "yes"); a.extend(["--".into(), self.host.clone()]); Ok(a)
    }
    pub fn sh(&self) -> &str { match self.shell.as_str() { "sh" => "sh", "powershell" => "powershell", _ => "bash" } }
    /// Програма, через яку Клац говорить із пристроєм.
    pub(crate) fn exe(&self) -> Res<PathBuf> { if self.via == "adb" { crate::far::adb().ok_or_else(|| crate::far::NO_ADB.into()) } else { tool("ssh") } }
}
/// SSH сам розкриває % у шляхах, а зворотні скісні у лапках читає як керівні.
fn esc(p: &Path) -> String { let s = p.display().to_string().replace('%', "%%"); if cfg!(windows) { s.replace('\\', "/") } else { s } }
/// Розбирає те, що люди вставляють: user@192.168.1.5:8022 або «ssh -p 8022 user@host».
pub fn parse(s: &str) -> (Option<String>, String, Option<u16>) {
    let mut port = None; let mut user = None; let mut host = String::new();
    let mut w = s.split_whitespace().filter(|x| *x != "ssh");
    while let Some(x) = w.next() { if x == "-p" { port = w.next().and_then(|p| p.parse().ok()); } else if x == "-l" { user = w.next().map(String::from); } else if !x.starts_with('-') && host.is_empty() { host = x.into(); } }
    let h = host.strip_prefix("ssh://").unwrap_or(&host).trim_end_matches('/').to_string();
    let h = match h.rsplit_once('@') { Some((u, r)) => { user = Some(u.into()); r.to_string() } None => h };
    let h = match h.rsplit_once(':') { Some((a, p)) if !a.contains(':') || a.ends_with(']') => match p.parse() { Ok(p) => { port = Some(p); a.to_string() } Err(_) => h }, _ => h };
    (user.filter(|u| !u.is_empty()), h.trim_matches(['[', ']']).into(), port)
}

fn key_dir() -> PathBuf { config_dir().join("ssh") }
fn key_path() -> PathBuf { key_dir().join("klats") }
/// Власний ключ Клаца. Створюється один раз, закрита частина не покидає комп'ютера.
pub fn public_key() -> Res<String> {
    let (d, k) = (key_dir(), key_path()); let p = d.join("klats.pub");
    if !k.is_file() {
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?; }
        let _ = std::fs::remove_file(&p);
        let name: String = crate::store::machine_name().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        let (ok, o) = talk(Command::new(tool("ssh-keygen")?).args(["-q", "-t", "ed25519", "-N", "", "-C", &format!("klats-{name}"), "-f"]).arg(&k), "", 20)?;
        if !ok || !k.is_file() { return Err(format!("Не вдалося створити ключ: {}", o.trim())); }
    }
    let s = match std::fs::read_to_string(&p) { Ok(s) => s, Err(_) => { let (ok, o) = talk(Command::new(tool("ssh-keygen")?).arg("-y").arg("-f").arg(&k), "", 20)?; if !ok { return Err(format!("Ключ Клаца не читається: {}", o.trim())); } let _ = write(&p, o.as_bytes()); o } };
    let s = s.trim().to_string();
    // Ключ потрапляє в команду для пристрою, тому лише очікувані символи.
    if !s.starts_with("ssh-ed25519 ") || !s.chars().all(|c| c.is_ascii_alphanumeric() || " +/=-.@_".contains(c)) { return Err("Ключ Клаца має незвичний вигляд.".into()); }
    Ok(s)
}
/// Команда, яку людина виконує на самому пристрої, щоб він приймав ключ Клаца.
pub fn invite(d: &Device) -> Res<String> {
    if d.sh() == "powershell" { return Ok(crate::far::invite(&public_key()?)); }
    // OpenWrt для root читає ключі лише з теки Dropbear. Без подвійних лапок: рядок іде ще й через командний рядок Windows.
    let k = public_key()?; Ok(format!("umask 077; f=~/.ssh/authorized_keys; if [ -f /etc/openwrt_release ] && [ ~ = /root ]; then f=/etc/dropbear/authorized_keys; fi; mkdir -p ${{f%/*}} && touch $f && {{ grep -qF '{0}' $f || printf '\\n%s\\n' '{0}' >> $f; }} && echo OK", k))
}
fn tool(n: &str) -> Res<PathBuf> { find(n).ok_or_else(|| if cfg!(windows) { "Немає програми SSH. Увімкніть «Клієнт OpenSSH» у додаткових компонентах Windows.".into() } else { "Немає програми SSH. Встановіть пакет openssh-client.".to_string() }) }
/// Коротка команда без вікна: текст у stdin, вивід назад, обмежений час.
pub(crate) fn talk(c: &mut Command, text: &str, secs: u64) -> Res<(bool, String)> {
    use std::io::{Read, Write};
    let (mut r, w) = std::io::pipe().map_err(|e| e.to_string())?;
    crate::run::clean(c); crate::run::detach(c);
    let mut p = c.stdin(Stdio::piped()).stdout(w.try_clone().map_err(|e| e.to_string())?).stderr(w).spawn().map_err(|e| e.to_string())?;
    // Інакше Command тримає свій кінець каналу, і читання не закінчиться.
    c.stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(mut i) = p.stdin.take() { let _ = i.write_all(text.as_bytes()); }
    let (tx, rx) = std::sync::mpsc::channel(); std::thread::spawn(move || { let mut b = vec![]; let _ = r.by_ref().take(1 << 20).read_to_end(&mut b); let _ = tx.send(b); });
    let t = Instant::now();
    let ok = loop { match p.try_wait() { Ok(Some(s)) => break s.success(), Ok(None) if t.elapsed().as_secs() < secs => std::thread::sleep(Duration::from_millis(20)), _ => { let _ = p.kill(); let _ = p.wait(); return Err("Пристрій не відповів вчасно.".into()); } } };
    Ok((ok, String::from_utf8_lossy(&rx.recv_timeout(Duration::from_secs(2)).unwrap_or_default()).into_owned()))
}
pub const CHANGED: &str = "Пристрій показав інший ключ. Його перевстановили, або за цією адресою інший пристрій. Перевірте його в налаштуваннях.";
/// Помилки SSH звичайними словами. None: причина не відома.
pub fn explain(o: &str) -> Option<&'static str> {
    let l = o.to_lowercase(); let has = |v: &[&str]| v.iter().any(|x| l.contains(x));
    Some(if has(&["device unauthorized", "device still authorizing"]) { "Телефон не дозволив доступ. Розблокуйте його й підтвердьте налагодження USB." }
        else if l.contains("device '") && l.contains("not found") || has(&["no devices/emulators", "device offline"]) { "Телефона немає на кабелі. Під'єднайте його й перевірте налагодження USB." }
        else if has(&["incorrect password", "no password was provided", "sorry, try again", "a password is required"]) { "Пароль sudo не підійшов. Введіть пароль користувача пристрою." }
        else if has(&["is not in the sudoers", "not allowed to execute", "may not run sudo"]) { "Цьому користувачу пристрою не дозволено sudo." }
        else if has(&["sudo: not found", "sudo: command not found", "sudo: inaccessible"]) { "На пристрої немає sudo. Додайте його як користувач root або приберіть права адміністратора з кроку." }
        else if has(&["identification has changed", "host key verification failed", "no matching host key"]) { CHANGED }
        else if has(&["permission denied", "too many authentication"]) { "Пристрій не прийняв ключ Клаца." }
        else if has(&["connection refused"]) { "Пристрій на місці, але SSH на ньому вимкнено або порт інший." }
        else if has(&["could not resolve", "name or service not known", "no such host"]) { "Такої адреси немає. Перевірте назву або вкажіть IP." }
        else if has(&["timed out", "no route to host", "network is unreachable", "host is down"]) { "Пристрій не відповідає. Перевірте, чи він увімкнений і в тій самій мережі." }
        else if has(&["bad permissions", "unprotected private key"]) { "До ключа Клаца мають доступ інші користувачі цього комп'ютера, тому SSH його не приймає." }
        else if has(&["connection closed", "connection reset", "broken pipe"]) { "Пристрій закрив з'єднання." } else { return None })
}
/// Чим закінчилася перевірка.
#[derive(Clone, Debug)]
pub enum Found { /// Усе працює, відомості записано.
    Ready(Device), /// Пристрій озвався, але ключа ще не приймає.
    Locked(Device) }
const PROBE: &str = r#"echo KLATS-PROBE; echo "sh=$(command -v bash >/dev/null 2>&1 && echo bash || echo sh)"; echo "os=$(uname -s 2>/dev/null)"; m=$(getprop ro.product.model 2>/dev/null); if [ -n "$m" ]; then echo "name=Android, $m"; elif [ -r /etc/os-release ]; then (. /etc/os-release; echo "name=$PRETTY_NAME"); elif command -v sw_vers >/dev/null 2>&1; then echo "name=macOS $(sw_vers -productVersion)"; fi; echo KLATS-END"#;
fn said(o: &str) -> String { format!("Не вдалося з'єднатися: {}", o.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("")) }
/// Записує те, що пристрій сказав про себе. false: відповідь неповна.
fn fill(d: &mut Device, o: &str) -> bool {
    let val = |k: &str| o.lines().find_map(|l| l.strip_prefix(k)).map(|s| s.chars().filter(|c| !crate::risk::hidden(*c)).take(60).collect::<String>().trim().to_string()).unwrap_or_default();
    if !o.contains("KLATS-PROBE") || !o.contains("KLATS-END") { return false; }
    d.shell = match val("sh=").as_str() { "bash" => "bash", "powershell" => "powershell", _ => "sh" }.into();
    d.system = [val("name="), val("os=")].into_iter().find(|s| !s.is_empty()).unwrap_or_default(); d.checked = now("%Y-%m-%d %H:%M"); true
}
/// З'єднується й дізнається про пристрій. Ключ пристрою, якого ще не знаємо, повертає для підтвердження.
pub fn probe(mut d: Device) -> Res<Found> {
    d.check()?;
    if d.via == "adb" {
        let (_, o) = talk(Command::new(d.exe()?).args(["-s", &d.host, "shell", "-T", "sh -s"]), &format!("{PROBE}\n"), 25)?;
        return if fill(&mut d, &o) { d.key = "adb".into(); Ok(Found::Ready(d)) } else { Err(explain(&o).map_or_else(|| said(&o), String::from)) };
    }
    public_key()?;
    // Windows упізнаємо за привітанням SSH, ще до входу.
    if crate::seek::banner(&d.host, if d.port == 0 { 22 } else { d.port }).to_lowercase().contains("for_windows") { d.shell = "powershell".into(); } else if d.sh() == "powershell" { d.shell.clear(); }
    let win = d.sh() == "powershell";
    let ssh = tool("ssh")?; let t = Temp::new()?; let known = t.0.join("known");
    if !d.key.is_empty() { std::fs::write(&known, format!("{} {}\n", d.id, d.key)).map_err(|e| e.to_string())?; }
    let mut c = Command::new(ssh); c.args(d.args(&t.0, false, if d.key.is_empty() { "accept-new" } else { "yes" })).arg("--").arg(&d.host).arg(if win { crate::far::who() } else { "sh -s".into() });
    let (_, o) = talk(&mut c, &if win { String::new() } else { format!("{PROBE}\n") }, 25)?;
    if d.key.is_empty() { d.key = std::fs::read_to_string(&known).unwrap_or_default().lines().find_map(|l| l.split_once(' ').filter(|x| x.0 == d.id).map(|x| x.1.trim().to_string())).unwrap_or_default(); }
    if !d.key.is_empty() && fill(&mut d, &o) { return Ok(Found::Ready(d)); }
    if !d.key.is_empty() && o.to_lowercase().contains("permission denied") { return Ok(Found::Locked(d)); }
    Err(explain(&o).map_or_else(|| said(&o), String::from))
}
/// Відбиток ключа, як його показує ssh-keygen -l: SHA256:…
pub fn print(key: &str) -> String {
    use base64::Engine; use sha2::Digest;
    let b = key.split_whitespace().nth(1).and_then(|k| base64::engine::general_purpose::STANDARD.decode(k).ok()).unwrap_or_default();
    format!("SHA256:{}", base64::engine::general_purpose::STANDARD_NO_PAD.encode(sha2::Sha256::digest(b)))
}
/// Окреме вікно, де людина вводить пароль самому SSH: Клац його не бачить. Повертається, коли вікно закрилося.
pub fn unlock(d: &Device) -> Res<()> {
    d.check()?; let cmd = invite(d)?; let cmd = if d.sh() == "powershell" { crate::far::encoded(&cmd) } else { format!("sh -c {}", crate::run::quote(&cmd)) }; let t = Temp::new()?;
    std::fs::write(t.0.join("known"), format!("{} {}\n", d.id, d.key)).map_err(|e| e.to_string())?;
    let mut a = d.args(&t.0, true, "yes"); a.extend(["-o".into(), "PreferredAuthentications=password,keyboard-interactive".into(), "-o".into(), "NumberOfPasswordPrompts=3".into(), "--".into(), d.host.clone(), cmd]);
    crate::run::window(tool("ssh")?, a, &t.0)
}
/// Для Claude: лише назви та системи, без адрес.
pub fn list() -> serde_json::Value { load().unwrap_or_default().iter().map(|d| serde_json::json!({ "name": d.name, "system": d.system, "shell": d.sh() })).collect::<Vec<_>>().into() }

/// Команда від імені root. Першим рядком каналу йде пароль: якщо sudo його не питає, рядок викидаємо, щоб він не став командою.
/// -k: без згадок про попередній вхід, інакше не знати, чи sudo забере цей рядок.
pub(crate) fn lift(cmd: &str) -> String {
    format!("sh -c {}", crate::run::quote(&format!("if [ \"$(id -u)\" = 0 ]; then IFS= read -r _k; exec {cmd}; elif sudo -k -n true 2>/dev/null; then IFS= read -r _k; exec sudo -n {cmd}; else exec sudo -k -S -p '' {cmd}; fi")))
}
/// Чи питатиме пристрій пароль sudo: root і Windows його не мають.
impl Device { pub fn asks_sudo(&self) -> bool { self.via != "adb" && self.sh() != "powershell" && self.user != "root" } }
/// Вхід паролем просто з вікна Клаца: пароль живе лише в пам'яті, SSH забирає його через помічника.
pub fn login(d: &Device, pass: &str) -> Res<()> {
    d.check()?; let cmd = invite(d)?; let cmd = if d.sh() == "powershell" { crate::far::encoded(&cmd) } else { format!("sh -c {}", crate::run::quote(&cmd)) }; let t = Temp::new()?;
    std::fs::write(t.0.join("known"), format!("{} {}\n", d.id, d.key)).map_err(|e| e.to_string())?;
    let mut a = d.args(&t.0, true, "yes"); if let Some(x) = a.iter_mut().find(|x| *x == "-t") { *x = "-T".into(); }
    a.extend(["-o".into(), "PreferredAuthentications=password,keyboard-interactive".into(), "-o".into(), "NumberOfPasswordPrompts=1".into(), "--".into(), d.host.clone(), cmd]);
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    // У перевірках помічником є окремий файл, а не сама програма перевірки.
    #[cfg(debug_assertions)] let me = std::env::var_os("KLATS_TEST_SAY").map_or(me, PathBuf::from);
    let mut c = Command::new(tool("ssh")?);
    c.args(a).env("SSH_ASKPASS", me).env("SSH_ASKPASS_REQUIRE", "force").env("KLATS_SAY", pass); if std::env::var_os("DISPLAY").is_none() { c.env("DISPLAY", "klats"); }
    let (ok, o) = talk(&mut c, "", 40)?;
    if ok && o.contains("OK") { return Ok(()); }
    Err(if o.to_lowercase().contains("permission denied") { "Пристрій не прийняв пароль. Перевірте користувача й пароль або введіть його в окремому вікні.".into() } else { explain(&o).map_or_else(|| said(&o), String::from) })
}
/// Помічник SSH: друкує пароль, який Клац передав саме цьому процесу.
pub fn askpass() -> bool { match std::env::var("KLATS_SAY") { Ok(p) => { use std::io::Write; let _ = std::io::stdout().write_all(format!("{p}\n").as_bytes()); true } Err(_) => false } }

/// Обгортка для коду на пристрої. Команди йдуть у власній групі процесів, а канал лишається відкритим:
/// щойно зв'язок зникне або людина натисне «Зупинити», пристрій сам зупинить роботу.
/// Позначки з випадковим словом показують, що код почався й закінчився, і з яким кодом.
pub(crate) fn wrap(shell: &str, code: &str, exports: &str, cwd: &str, mark: &str) -> String {
    let cd = if cwd.is_empty() { String::new() } else { let p = match cwd.strip_prefix("~/") { Some(r) => format!("\"$HOME\"/{}", crate::run::quote(r)), None if cwd == "~" => "\"$HOME\"".into(), None => crate::run::quote(cwd) }; format!("cd {p} || {{ printf '\\n%s\\n' '{mark}1'; exit 1; }}\n") };
    let end = format!("KLATS_{}", mark.chars().filter(char::is_ascii_alphanumeric).collect::<String>());
    // Код лежить у змінній, а не просто в тексті: незакрита лапка дасть помилку, а не вічне очікування.
    let body = if shell == "sh" {
        // У простому sh немає керування групами: окремий сеанс дає setsid.
        format!("_klats=$(cat <<'{end}'\n{code}\n{end}\n)\nif command -v setsid >/dev/null 2>&1; then setsid sh -c \"$_klats\" </dev/null 3<&- &\nelse sh -c \"$_klats\" </dev/null 3<&- &\nfi\n")
    } else { format!("IFS= read -r -d '' _klats <<'{end}'\n{code}\n{end}\nset -m\n{{ set +m; eval \"$_klats\"; }} </dev/null 3<&- &\n") };
    // Зовнішні дужки: оболонка читає все до запуску, і сторож не забере з каналу решту цього тексту.
    format!("{{\n{exports}exec 2>&1\nprintf '%s\\n' '{mark}+'\n{cd}exec 3<&0\n{body}_klats_p=$!\n{{ cat <&3; kill -TERM -$_klats_p || kill -TERM $_klats_p; sleep 2; kill -KILL -$_klats_p; }} >/dev/null 2>&1 &\n_klats_w=$!\nwait $_klats_p\n_klats_r=$?\nprintf '\\n%s\\n' \"{mark}$_klats_r\"\nkill -TERM -$_klats_w >/dev/null 2>&1 || kill -TERM $_klats_w >/dev/null 2>&1\nexit $_klats_r\n}}\n")
}
/// Стежить за позначками у виводі: прибирає їх і дізнається код завершення.
pub(crate) struct Marks { mark: Vec<u8>, hold: Vec<u8>, pub begun: bool, pub code: Option<i32>, pub early: Vec<u8> }
impl Marks {
    pub fn new(mark: &str) -> Self { Self { mark: mark.into(), hold: vec![], begun: false, code: None, early: vec![] } }
    /// Повертає те, що можна показати. Кінець, схожий на початок позначки, чекає наступної порції.
    pub fn feed(&mut self, b: &[u8]) -> Vec<u8> {
        if self.code.is_some() { return vec![]; }
        self.hold.extend_from_slice(b); let mut o = vec![];
        loop {
            let Some(i) = self.hold.windows(self.mark.len()).position(|w| w == self.mark) else { break };
            let Some(n) = self.hold[i..].iter().position(|c| *c == b'\n') else { return self.out(o, i) };
            let v = String::from_utf8_lossy(&self.hold[i + self.mark.len()..i + n]).trim().to_string();
            let mut pre: Vec<u8> = self.hold.drain(..i + n + 1).take(i).collect();
            if v == "+" { self.begun = true; self.early.extend(&pre); } else {
                // Перед останньою позначкою ми самі додали порожній рядок.
                if pre.last() == Some(&b'\n') { pre.pop(); } o.extend(pre); self.code = v.parse().ok(); self.hold.clear(); return o;
            }
        }
        // Можлива частина позначки разом із доданим перед нею переведенням рядка.
        let keep = (1..=self.mark.len().min(self.hold.len())).rev().find(|k| self.hold.ends_with(&self.mark[..*k])).map_or(0, |k| k + (self.hold.len() > k && self.hold[self.hold.len() - k - 1] == b'\n') as usize).max(self.hold.ends_with(b"\n") as usize);
        let n = self.hold.len() - keep; self.out(o, n)
    }
    fn out(&mut self, mut o: Vec<u8>, n: usize) -> Vec<u8> { let n = if n > 0 && n < self.hold.len() && self.hold[n - 1] == b'\n' && self.hold[n..].starts_with(&self.mark) { n - 1 } else { n }; let v: Vec<u8> = self.hold.drain(..n).collect(); if self.begun { o.extend(v); } else { self.early.extend(v); } o }
    pub fn rest(&mut self) -> Vec<u8> { let v = std::mem::take(&mut self.hold); if self.begun { v } else { self.early.extend(v); vec![] } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses() {
        let p = |s: &str| { let (u, h, p) = parse(s); (u.unwrap_or_default(), h, p.unwrap_or(0)) };
        for (s, u, h, n) in [("192.168.1.5", "", "192.168.1.5", 0), ("bob@nas.local:2222", "bob", "nas.local", 2222), ("ssh -p 8022 u0_a1@10.0.0.2", "u0_a1", "10.0.0.2", 8022), ("fe80::1", "", "fe80::1", 0), ("a@[::1]:22", "a", "::1", 22), ("", "", "", 0)] { assert_eq!(p(s), (u.into(), h.into(), n), "{s}"); }
        let d = |u: &str, h: &str| Device { name: "NAS".into(), user: u.into(), host: h.into(), ..Default::default() }.check().is_ok();
        assert!(d("bob", "nas") && d("Іван Коваль", "nas") && d("u0_a1", "fe80::1%eth0")); for (u, h) in [("-oX", "a"), ("a", "-oProxyCommand=x"), ("a -b", "c"), ("a ", "c"), ("a", "b;c"), ("a", "$(x)"), ("", "a"), ("a", ""), ("a@b", "c"), ("a`x`", "c")] { assert!(!d(u, h), "{u} {h}"); }
        assert_eq!(print("ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl"), "SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU");
    }
    /// Оболонки, які трапляються на NAS і телефонах.
    #[cfg(unix)]
    #[test]
    fn shells() {
        for (exe, sh) in [("bash", "bash"), ("dash", "sh"), ("busybox", "sh")] {
            let Some(p) = find(exe) else { continue };
            for (code, out, rc) in [("echo \"$KLATS_X\"; cat; echo \"це $(pwd)\"; exit 4", "a'б\nце /usr\n", 4), ("echo 'незакрито", "", -1), ("f() { echo f; }\nf\ncat <<Z\n$((1+1)) \\n\nZ", "f\n2 \\n\n", 0)] {
                let mut c = Command::new(&p); if exe == "busybox" { c.arg("sh"); }
                let mut c = c.arg("-s").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap(); let mut i = c.stdin.take().unwrap();
                std::io::Write::write_all(&mut i, wrap(sh, code, "export KLATS_X='a'\\''б'\n", "/usr", "\u{1}m:").as_bytes()).unwrap();
                let mut m = Marks::new("\u{1}m:"); let mut b = vec![]; let t = Instant::now(); std::io::Read::read_to_end(c.stdout.as_mut().unwrap(), &mut b).unwrap(); let o = String::from_utf8(m.feed(&b)).unwrap();
                assert!(m.begun && t.elapsed().as_secs() < 5, "{exe} {code}"); if rc < 0 { assert!(m.code.is_some_and(|c| c > 0), "{exe}"); } else { assert_eq!((o.as_str(), m.code), (out, Some(rc)), "{exe} {code}"); } drop(i); let _ = c.wait();
            }
        }
    }
    #[test]
    fn marks() {
        let m = "\u{1}abc:"; let all = format!("банер\n{m}+\nодин\n\nдва\n{m}7\nзайве");
        for n in 1..all.len() { let mut k = Marks::new(m); let mut o = vec![]; for c in all.as_bytes().chunks(n) { o.extend(k.feed(c)); } assert_eq!((String::from_utf8(o).unwrap().as_str(), k.code, k.begun, String::from_utf8_lossy(&k.early).as_ref()), ("один\n\nдва", Some(7), true, "банер\n"), "{n}"); }
        let mut k = Marks::new(m); let mut o = k.feed(format!("{m}+\nобрив\n").as_bytes()); o.extend(k.rest()); assert_eq!((String::from_utf8(o).unwrap().as_str(), k.code), ("обрив\n", None));
    }
}

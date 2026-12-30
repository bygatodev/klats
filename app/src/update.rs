//! Оновлення через GitHub. Програма бере з останнього релізу невеликий файл `Klats.sig`, де записано версію,
//! розмір і відбиток інсталятора. Файл підписаний: підмінений інсталятор не запуститься, навіть якщо хтось отримає доступ до GitHub.
use klats_core::{apk, link::Phoned, number};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Адреса й ключ для перевірки в тестовій збірці задаються змінними під час компіляції.
const BASE: &str = match option_env!("KLATS_TEST_BASE") { Some(b) => b, None => "https://github.com/bygatodev/klats/releases" };
const KEY: &str = match option_env!("KLATS_TEST_KEY") { Some(k) => k, None => include_str!("../../assets/update.pub").trim_ascii() };
/// Сертифікат, яким підписано `klats.apk`: інший не передаємо на телефон, навіть із правильним відбитком.
const CERT: &str = match option_env!("KLATS_TEST_CERT") { Some(c) => c, None => "5abb0f39374635289ecb75471b47b8c0f43f8fbae7e81a60c7a61aca2ed1724e" };
/// Відкриті ключі автора, основний і запасний, з програми «Підпис»: `assets/update.pub`. Таємні є лише в автора. Без них оновлення вимкнені.
pub fn enabled() -> bool { !KEY.is_empty() }
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, PartialEq)]
pub struct Info { pub version: String, size: u64, sha: Vec<u8>, uk: Vec<String>, en: Vec<String> }
impl Info {
    /// Що нового, мовою інтерфейсу.
    pub fn notes(&self) -> &[String] { if klats_core::lang::english() { &self.en } else { &self.uk } }
}
#[derive(Clone, PartialEq)]
pub enum State { Idle, Checking, Latest, Ready(Info), Loading(f32), Loaded(PathBuf), Failed(&'static str) }
/// Сторінка останнього випуску: у Linux нову версію ставить сама людина.
pub const PAGE: &str = "https://github.com/bygatodev/klats/releases/latest";

fn hex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() { return None; }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()).collect()
}
/// Підписана частина тексту, якщо підпис справжній.
fn signed(raw: &str, key: &str) -> Option<String> {
    let mut raw = raw.trim().replace('\r', "");
    let at = raw.rfind("\nsig ")? + 1;
    let sig = ed25519_compact::Signature::from_slice(&hex(raw[at + 4..].trim())?).ok()?;
    raw.truncate(at);
    key.split_whitespace().filter_map(|k| ed25519_compact::PublicKey::from_slice(&hex(k)?).ok()).any(|k| k.verify(&raw, &sig).is_ok()).then_some(raw)
}
/// Розбирає опис версії. Без правильного підпису повертає нічого.
fn parse(raw: &str, key: &str) -> Option<Info> {
    let body = signed(raw, key)?;
    let mut it = body.lines();
    if it.next()? != "nas-update 1" { return None; }
    // Назва всередині підпису: інсталятор іншої програми автора за Клац не видати.
    let mut app = "";
    let mut i = Info { version: String::new(), size: 0, sha: vec![], uk: vec![], en: vec![] };
    for l in it {
        let Some((k, v)) = l.split_once(' ') else { continue };
        match k {
            "version" => { number(v)?; i.version = v.into(); }
            "size" => i.size = v.parse().ok()?,
            "sha256" => i.sha = hex(v)?,
            "app" => app = v,
            "new" => match v.split_once(' ') { Some(("uk", t)) => i.uk.push(t.into()), Some(("en", t)) => i.en.push(t.into()), _ => { i.uk.push(v.into()); i.en.push(v.into()); } },
            _ => {}
        }
    }
    (app == "Klats" && !i.version.is_empty() && i.sha.len() == 32 && (1..400 << 20).contains(&i.size)).then_some(i)
}
/// Файл зі списку випуску `Klats-files.sig`, який «Підпис» робить для всієї теки: версія, розмір і відбиток.
fn listed(raw: &str, key: &str, name: &str) -> Option<(String, Option<(u64, Vec<u8>)>)> {
    let body = signed(raw, key)?;
    let mut it = body.lines();
    if it.next()? != "release 1" || it.next()? != "app Klats" { return None; }
    let (mut version, mut found) = (String::new(), None);
    for l in it {
        let Some((k, v)) = l.split_once(' ') else { continue };
        match k {
            "version" => { number(v)?; version = v.into(); }
            "file" => { let w: Vec<&str> = v.split(' ').collect(); let [n, size, sha] = w[..] else { return None }; let e = (size.parse().ok()?, hex(sha).filter(|h| h.len() == 32)?); if n == name && found.replace(e).is_some() { return None; } }
            _ => {}
        }
    }
    (!version.is_empty()).then_some((version, found))
}
/// Найбільший застосунок, який беремо. Зараз він менший за мегабайт.
const APK: u64 = 16 << 20;
/// Застосунок для телефона з останнього випуску. На телефон іде лише те, що збіглося з підписаним списком і має сертифікат автора.
pub fn phone(step: &mut dyn FnMut(f32)) -> Result<Phoned, &'static str> {
    let gone = |c| if c == 404 { "release" } else { "net" };
    let mut b = vec![];
    get(&format!("{BASE}/latest/download/Klats-files.sig"), 64 << 10, &mut b, &mut |_| {}).map_err(gone)?;
    let (version, found) = String::from_utf8(b).ok().and_then(|s| listed(&s, KEY, "klats.apk")).ok_or("sign")?;
    // Старішого за цю програму випуску не беремо, хоч він і підписаний.
    if number(&version) < number(VERSION) { return Err("release"); }
    let (size, sha) = found.ok_or("release")?;
    if !(1..=APK).contains(&size) { return Err("file"); }
    let mut apk = vec![];
    get(&format!("{BASE}/download/v{version}/klats.apk"), size, &mut apk, &mut |n| step(n as f32 / size as f32)).map_err(gone)?;
    genuine(&apk, size, &sha, CERT)?;
    Ok(Phoned { version, apk })
}
fn genuine(b: &[u8], size: u64, sha: &[u8], cert: &str) -> Result<(), &'static str> {
    if b.len() as u64 != size || Sha256::digest(b).as_slice() != sha { return Err("file"); }
    if apk::verify(b).is_ok_and(|c| apk::print(&c) == cert) { Ok(()) } else { Err("sign") }
}
/// Лише новіша за цю: старішу не підсунути, навіть підписану.
pub fn newer(raw: &str) -> Option<Info> { parse(raw, KEY).filter(|i| number(&i.version) > number(VERSION)) }

/// Питає GitHub. `None` - встановлено найновішу версію.
pub fn check() -> Result<Option<Info>, &'static str> {
    let mut b = vec![];
    match get(&format!("{BASE}/latest/download/Klats.sig"), 64 << 10, &mut b, &mut |_| {}) {
        Ok(()) => {}
        // Релізу або підпису ще немає.
        Err(404) => return Ok(None),
        Err(_) => return Err("Немає зв'язку з GitHub"),
    }
    let raw = String::from_utf8(b).map_err(|_| "Оновлення має неправильний підпис")?;
    parse(&raw, KEY).ok_or("Оновлення має неправильний підпис")?;
    Ok(newer(&raw))
}

/// Завантажує інсталятор і перевіряє його. `step` отримує частку від 0 до 1.
pub fn fetch(i: &Info, mut step: impl FnMut(f32)) -> Result<PathBuf, &'static str> {
    const DISK: &str = "Не вдалося зберегти оновлення на диск";
    // Випадкова тека, для адміністратора в системному Temp: перевірений файл ніхто не підмінить до запуску.
    let d = klats_core::run::Temp::new().map_err(|_| DISK)?;
    let path = d.0.join("klats-setup.exe");
    let mut w = Hashed { f: std::fs::File::create(&path).map_err(|_| DISK)?, h: Sha256::new(), n: 0 };
    let res = get(&format!("{BASE}/download/v{}/klats-setup.exe", i.version), i.size, &mut w, &mut |n| step(n as f32 / i.size as f32));
    let ok = w.f.sync_all().is_ok() && w.n == i.size && w.h.finalize().as_slice() == i.sha;
    drop(w.f);
    // Теку прибере наступний запуск Клаца за добу.
    if res.is_ok() && ok { std::mem::forget(d); return Ok(path); }
    Err(if res.is_err() { "Не вдалося завантажити оновлення" } else { "Завантажений файл пошкоджений, його видалено" })
}
struct Hashed { f: std::fs::File, h: Sha256, n: u64 }
impl Write for Hashed {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.f.write_all(b)?;
        self.h.update(b);
        self.n += b.len() as u64;
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> { self.f.flush() }
}
/// Запускає інсталятор. Він дочекається, поки Клац закриється, оновить його та запустить знову.
pub fn launch(setup: &Path) -> bool { std::process::Command::new(setup).arg("--update").spawn().is_ok() }

/// Завантаження засобами самої Windows: вони знають про проксі та сертифікати. Помилка - код відповіді або 0.
#[cfg(windows)]
fn get(url: &str, max: u64, out: &mut dyn Write, step: &mut dyn FnMut(u64)) -> Result<(), u32> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Networking::WinHttp::*;
    struct H(*mut core::ffi::c_void);
    impl Drop for H { fn drop(&mut self) { if !self.0.is_null() { unsafe { let _ = WinHttpCloseHandle(self.0); } } } }
    let open = |h: *mut core::ffi::c_void| if h.is_null() { Err(0u32) } else { Ok(H(h)) };
    let (tls, rest) = url.strip_prefix("https://").map(|r| (true, r)).or_else(|| Some((false, url.strip_prefix("http://")?))).ok_or(0u32)?;
    let (host, path) = rest.split_once('/').ok_or(0u32)?;
    let (host, port) = host.split_once(':').map_or((host, if tls { 443 } else { 80 }), |(h, p)| (h, p.parse().unwrap_or(80)));
    unsafe {
        let s = open(WinHttpOpen(&HSTRING::from(format!("klats/{VERSION}")), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))
            .or_else(|_| open(WinHttpOpen(&HSTRING::from(format!("klats/{VERSION}")), WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, PCWSTR::null(), PCWSTR::null(), 0)))?;
        let _ = WinHttpSetTimeouts(s.0, 10_000, 10_000, 15_000, 30_000);
        let c = open(WinHttpConnect(s.0, &HSTRING::from(host), port, 0))?;
        let r = open(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(format!("/{path}")), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), if tls { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }))?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0).map_err(|_| 0u32)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(|_| 0u32)?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut code as *mut _ as *mut _), &mut n, std::ptr::null_mut()).map_err(|_| 0u32)?;
        if code != 200 { return Err(code); }
        let (mut buf, mut total) = (vec![0u8; 128 << 10], 0u64);
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut n).map_err(|_| 0u32)?;
            if n == 0 { return Ok(()); }
            total += n as u64;
            // Більше, ніж обіцяно, не беремо.
            if total > max { return Err(0); }
            out.write_all(&buf[..n as usize]).map_err(|_| 0u32)?;
            step(total);
        }
    }
}
/// У Linux опис версії бере curl, якщо він є.
#[cfg(not(windows))]
fn get(url: &str, max: u64, out: &mut dyn Write, step: &mut dyn FnMut(u64)) -> Result<(), u32> {
    let c = klats_core::run::find("curl").ok_or(0u32)?;
    let o = std::process::Command::new(c).args(["-sSL", "--max-time", "30", "--max-filesize", &max.to_string(), "-w", "%{stderr}%{http_code}", "-A", &format!("klats/{VERSION}"), "--", url]).stdin(std::process::Stdio::null()).output().map_err(|_| 0u32)?;
    let code = String::from_utf8_lossy(&o.stderr).trim().rsplit('\n').next().and_then(|c| c.trim().parse().ok()).unwrap_or(0u32);
    if !o.status.success() || o.stdout.len() as u64 > max { return Err(0); }
    if code != 200 { return Err(code); }
    out.write_all(&o.stdout).map_err(|_| 0u32)?; step(o.stdout.len() as u64); Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn author_keys_are_valid() { let k: Vec<&str> = KEY.split_whitespace().collect(); assert!(k.is_empty() || k.len() == 2 && k[0] != k[1]); for x in k { assert!(hex(x).and_then(|k| ed25519_compact::PublicKey::from_slice(&k).ok()).is_some()); } }
    fn sign(body: &str) -> (String, String) {
        let k = ed25519_compact::KeyPair::from_seed(ed25519_compact::Seed::new([7; 32]));
        let h = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        (format!("{body}sig {}\n", h(k.sk.sign(body, None).as_ref())), h(k.pk.as_ref()))
    }
    #[test]
    fn only_signed_descriptions_pass() {
        let body = format!("nas-update 1\napp Klats\nversion 1.2.3\nfile Klats-setup-1.2.3.exe\nsize 10\nsha256 {}\nnew uk Швидше\nnew en Faster\n", "ab".repeat(32));
        let (raw, key) = sign(&body);
        let i = parse(&raw, &key).unwrap();
        assert_eq!((i.version.as_str(), i.size, i.uk[0].as_str(), i.en[0].as_str()), ("1.2.3", 10, "Швидше", "Faster"));
        // Windows-переноси та обрізані краї не заважають, а зміна хоч одного знака - так.
        assert!(parse(raw.replace('\n', "\r\n").trim(), &key).is_some());
        for (a, b) in [("1.2.3", "1.2.4"), ("size 10", "size 11"), ("abab", "abac"), ("sig ", "sig 00"), ("app Klats", "app Potik")] { assert!(parse(&raw.replacen(a, b, 1), &key).is_none(), "{a}"); }
        assert!(parse(&raw, KEY).is_none(), "без ключа не приймаємо нічого");
        assert!(parse("", &key).is_none() && parse("\nsig zz", &key).is_none());
        // Запасний ключ другим рядком, чужа програма того самого автора, пункт без мови.
        assert!(parse(&raw, &format!("{}\r\n{key}\n", "11".repeat(32))).is_some()); assert!(parse(&sign(&body.replace("app Klats", "app Potik")).0, &key).is_none());
        let i = parse(&sign(&body.replace("new en Faster", "new Просто")).0, &key).unwrap(); assert_eq!((i.uk.len(), i.en[0].as_str()), (2, "Просто"));
        let (bad, key) = sign("nas-update 1\napp Klats\nversion 1.2\nsize 10\n");
        assert!(parse(&bad, &key).is_none());
    }
    #[test]
    fn list_of_the_release_is_signed() {
        let body = format!("release 1\napp Klats\nversion 1.2.3\nfile klats-setup.exe 7 {}\nfile klats.apk 10 {}\nnew uk Швидше\n", "cd".repeat(32), "ab".repeat(32)); let (raw, key) = sign(&body);
        assert_eq!(listed(&raw, &key, "klats.apk"), Some(("1.2.3".into(), Some((10, vec![0xab; 32]))))); assert_eq!(listed(&raw, &key, "klats.dmg"), Some(("1.2.3".into(), None)));
        for (a, b) in [("1.2.3", "1.2.4"), ("apk 10", "apk 11"), ("abab", "abac"), ("app Klats", "app Potik"), ("release 1", "release 2")] { assert!(listed(&raw.replacen(a, b, 1), &key, "klats.apk").is_none(), "{a}"); assert!(a != "app Klats" && a != "release 1" || listed(&sign(&body.replacen(a, b, 1)).0, &key, "klats.apk").is_none(), "{a}"); }
        // Опис інсталятора й список не можна видати одне за одного, той самий файл двічі не приймаємо.
        assert!(parse(&raw, &key).is_none() && listed(&raw, KEY, "klats.apk").is_none()); for x in ["file klats.apk 11 ", "file klats.apk ", "file klats.apk 1 2 "] { assert!(listed(&sign(&format!("{body}{x}{}\n", "ef".repeat(32))).0, &key, "klats.apk").is_none(), "{x}"); }
        assert_eq!(genuine(b"PK", 3, &Sha256::digest(b"PK"), CERT), Err("file")); assert_eq!(genuine(b"PK", 2, &[0; 32], CERT), Err("file")); assert_eq!(genuine(b"PK", 2, &Sha256::digest(b"PK"), CERT), Err("sign"));
    }
    #[test]
    fn versions_compare_as_numbers() {
        assert!(number("0.10.0") > number("0.9.9") && number("1.0.0") > number("0.99.99"));
        assert!(number("1.0") .is_none() && number("a.b.c").is_none() && number(VERSION).is_some());
    }
}

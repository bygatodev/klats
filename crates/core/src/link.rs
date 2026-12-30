//! Підтвердження з телефона. Телефон з'єднується з цим комп'ютером напряму, без сторонніх серверів.
//! TLS 1.3, обидві сторони мають сталі ключі й пам'ятають відбиток одна одної з часу пари. Запуск іще й підписаний ключем,
//! який телефон дає лише після відбитка пальця або PIN-коду, і стосується саме того тексту завдання, який людина бачила.
use crate::{live::{Live, St, Wake}, run::Via, store::{config_dir, machine_name, now, write, Entry, Place, Settings, Store}, task::{Kind, Shell}, Res};
use base64::{engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD as URL}, Engine};
use rustls::{pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, UnixTime}, server::danger::{ClientCertVerified, ClientCertVerifier}, DigitallySignedStruct, DistinguishedName, ServerConfig, ServerConnection, SignatureScheme};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::{atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst}, Arc, Mutex};
use std::time::{Duration, Instant};

pub const PORT: u16 = 53351;
/// Найбільше повідомлення від телефона і скільки з'єднань водночас.
const MOST: usize = 256 * 1024;
const CROWD: usize = 24;
const EACH: usize = 6;
/// Код пари живе п'ять хвилин і годиться один раз.
const PAIR: Duration = Duration::from_secs(300);
pub type Shared = Arc<Mutex<Live>>;

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Phone { pub name: String, /// SHA-256 сертифіката телефона.
    pub cert: String, /// Відкритий ключ підтвердження: точка P-256 у Base64.
    pub key: String, pub added: String, #[serde(default)] pub seen: String }
#[derive(Serialize, Deserialize)]
struct Own { cert: String, key: String }
fn file() -> std::path::PathBuf { config_dir().join("phones.json") }
pub fn phones() -> Vec<Phone> { std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
static BOOK: Mutex<()> = Mutex::new(());
fn change(f: impl FnOnce(&mut Vec<Phone>)) -> Res<()> { let _g = BOOK.lock().unwrap(); let mut v = phones(); f(&mut v); write(&file(), serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?.as_bytes()) }
/// Прибраний телефон більше не з'єднається, а відкрите з'єднання обірветься.
pub fn forget(cert: &str) -> Res<()> { change(|v| v.retain(|p| p.cert != cert)) }
/// Ключ цього комп'ютера: створюється один раз. Для інших користувачів комп'ютера файл закрито.
fn own() -> Res<(Vec<u8>, Vec<u8>)> {
    let p = config_dir().join("link.json"); let _g = BOOK.lock().unwrap();
    if let Some(o) = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Own>(&b).ok()) { if let (Ok(c), Ok(k)) = (B64.decode(o.cert), B64.decode(o.key)) { return Ok((c, k)); } }
    let k = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).map_err(|e| e.to_string())?; let mut a = rcgen::CertificateParams::new(vec!["klats".into()]).map_err(|e| e.to_string())?;
    a.distinguished_name = rcgen::DistinguishedName::new(); a.distinguished_name.push(rcgen::DnType::CommonName, "Klats"); a.not_before = rcgen::date_time_ymd(2025, 1, 1); a.not_after = rcgen::date_time_ymd(2099, 1, 1);
    let c = a.self_signed(&k).map_err(|e| e.to_string())?; let (c, k) = (c.der().to_vec(), k.serialize_der());
    write(&p, serde_json::to_string(&Own { cert: B64.encode(&c), key: B64.encode(&k) }).map_err(|e| e.to_string())?.as_bytes())?;
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)); }
    Ok((c, k))
}
/// Приймаємо сертифікат будь-якого телефона, але лише з доказом, що ключ справді в нього. Чи знайомий він, вирішує greet.
#[derive(Debug)]
struct Any(Arc<rustls::crypto::CryptoProvider>);
impl ClientCertVerifier for Any {
    fn root_hint_subjects(&self) -> &[DistinguishedName] { &[] }
    fn verify_client_cert(&self, _: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: UnixTime) -> Result<ClientCertVerified, rustls::Error> { Ok(ClientCertVerified::assertion()) }
    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> { Err(rustls::Error::General("tls12".into())) }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> { rustls::crypto::verify_tls13_signature(m, c, d, &self.0.signature_verification_algorithms) }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { vec![SignatureScheme::ECDSA_NISTP256_SHA256] }
}
/// Застосунок для телефона: завантажений з GitHub і вже перевірений.
pub struct Phoned { pub version: String, pub apk: Vec<u8> }
/// Завантажує й перевіряє застосунок, повідомляє частку від 0 до 1. Помилка: коротке слово, яке телефон пояснить своєю мовою.
pub type Bring = Box<dyn Fn(&mut dyn FnMut(f32)) -> Result<Phoned, &'static str> + Send + Sync>;
#[derive(Clone, Default)]
enum Fresh { #[default] None, Loading(u32), Ready(Arc<Phoned>, Instant), Failed(&'static str) }
/// Частина застосунку в одному повідомленні. Телефон просить їх по черзі, тож повільна мережа нічого не накопичує.
const PART: usize = 64 * 1024;
/// Скільки пам'ятаємо завантажене: другий телефон або обрив не змушують качати знову.
const KEPT: Duration = Duration::from_secs(600);
struct Ticket { token: Vec<u8>, at: Instant, tries: u8 }
/// Завдання черги, спільні для вікна й телефона: другого запуску того самого завдання бути не може.
pub struct Hub { /// Найновіша версія, яку вікно знайшло на GitHub: телефон сам туди не звертається.
    pub latest: Mutex<String>, /// Звідки взяти застосунок для телефона. Немає: телефон пропонує браузер.
    pub bring: std::sync::OnceLock<Bring>, fresh: Mutex<Fresh>, pub store: Mutex<Option<Store>>, pub lives: Mutex<HashMap<String, Shared>>, via: Via, wake: Wake, on_add: Box<dyn Fn(&Shared) + Send + Sync>, on_event: Box<dyn Fn(Happened) + Send + Sync>, ticket: Mutex<Option<Ticket>>, on: AtomicBool, gen: AtomicUsize, crowd: Mutex<HashMap<IpAddr, usize>>, cache: Mutex<crate::store::Cache>, near: Mutex<HashMap<String, usize>>, port: AtomicUsize }
pub enum Happened { Paired(String), Ran(String, String), Moved }
impl Hub {
    pub fn new(store: Option<Store>, via: Via, wake: Wake, on_add: impl Fn(&Shared) + Send + Sync + 'static, on_event: impl Fn(Happened) + Send + Sync + 'static) -> Arc<Self> { Arc::new(Hub { latest: Default::default(), bring: Default::default(), fresh: Default::default(), store: Mutex::new(store), lives: Default::default(), via, wake, on_add: Box::new(on_add), on_event: Box::new(on_event), ticket: Mutex::new(None), on: AtomicBool::new(false), gen: AtomicUsize::new(0), crowd: Default::default(), cache: Default::default(), near: Default::default(), port: AtomicUsize::new(0) }) }
    /// Живе завдання для запису черги. Замінене Claude починається наново, як і у вікні. Другим: чи було замінено.
    pub fn live(&self, e: &Entry) -> Option<(Shared, bool)> {
        let t = e.task.as_ref().ok()?; let st = self.store.lock().unwrap().clone()?; let mut m = self.lives.lock().unwrap(); let mut had = false;
        if let Some(l) = m.get(&e.id) { let mut g = l.lock().unwrap(); if g.task.hash == t.hash || g.running() { drop(g); return Some((l.clone(), false)); } g.close(); had = true; }
        if had { st.set_aside(&e.id); }
        let l = Arc::new(Mutex::new(Live::new(&st, t.clone(), self.via, self.wake.clone(), !had && st.fresh(e)))); m.insert(e.id.clone(), l.clone()); (self.on_add)(&l); Some((l, had))
    }
    pub fn keep(&self, ids: &[String]) { self.lives.lock().unwrap().retain(|k, l| ids.contains(k) || l.lock().unwrap().running()); }
    /// Телефони, які зараз на зв'язку.
    pub fn near(&self) -> Vec<String> { self.near.lock().unwrap().iter().filter(|x| *x.1 > 0).map(|x| x.0.clone()).collect() }
    pub fn port(&self) -> u16 { self.port.load(SeqCst) as u16 }
    /// Чи працює ще той самий запуск: після вимкнення й нового ввімкнення старі потоки мають зупинитися.
    fn alive(&self, g: usize) -> bool { self.on.load(SeqCst) && self.gen.load(SeqCst) == g }
    pub fn stop(&self) { self.on.store(false, SeqCst); self.gen.fetch_add(1, SeqCst); *self.ticket.lock().unwrap() = None; }
    /// Адреса для телефона з одноразовим кодом. Показується QR-кодом або передається по кабелю.
    pub fn invite(&self) -> Res<String> {
        let (c, _) = own()?; let mut t = vec![0u8; 16]; getrandom::fill(&mut t).map_err(|e| e.to_string())?;
        let u = format!("klats://pair?n={}&p={}&f={}&t={}&a={}", percent(&machine_name()), self.port(), URL.encode(sha(&c)), URL.encode(&t), homes().join(",")); *self.ticket.lock().unwrap() = Some(Ticket { token: t, at: Instant::now(), tries: 0 }); Ok(u)
    }
    pub fn inviting(&self) -> bool { self.ticket.lock().unwrap().as_ref().is_some_and(|t| t.at.elapsed() < PAIR) }
    pub fn no_invite(&self) { *self.ticket.lock().unwrap() = None; }
    fn redeem(&self, t: &str) -> bool {
        let mut g = self.ticket.lock().unwrap(); let Some(k) = g.as_mut() else { return false }; if k.at.elapsed() >= PAIR { *g = None; return false; }
        let ok = URL.decode(t).is_ok_and(|b| b.len() == k.token.len() && b.iter().zip(&k.token).fold(0u8, |a, (x, y)| a | (x ^ y)) == 0);
        k.tries += 1; if ok || k.tries >= 5 { *g = None; } ok
    }
    /// Відкриває порт. Повторний виклик нічого не робить.
    pub fn start(self: &Arc<Self>, port: u16) -> Res<()> {
        if self.on.swap(true, SeqCst) { return Ok(()); } let g = self.gen.load(SeqCst);
        // Попередній запуск ще звільняє порт.
        for _ in 0..20 { if self.port() == 0 { break; } std::thread::sleep(Duration::from_millis(50)); }
        #[allow(deprecated)] // Телефони ще не мають постквантового обміну, а новий постачальник важить більше за весь Клац.
        let r = (|| { let (c, k) = own()?; let l = TcpListener::bind(("0.0.0.0", port)).map_err(|e| format!("Не вдалося відкрити порт {port}: {e}"))?; l.set_nonblocking(true).map_err(|e| e.to_string())?;
            let p = Arc::new(rustls::crypto::ring::default_provider()); let mut s = ServerConfig::builder_with_provider(p.clone()).with_protocol_versions(&[&rustls::version::TLS13]).map_err(|e| e.to_string())?.with_client_cert_verifier(Arc::new(Any(p))).with_single_cert(vec![CertificateDer::from(c.clone())], PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(k))).map_err(|e| e.to_string())?;
            // Кожне з'єднання заново доводить, хто він: без відновлення старих сеансів.
            s.send_tls13_tickets = 0; s.session_storage = Arc::new(rustls::server::NoServerSessionStorage {}); Ok::<_, String>((l, Arc::new(s), sha(&c))) })();
        let (l, s, id) = match r { Ok(x) => x, Err(e) => { self.on.store(false, SeqCst); return Err(e); } };
        let port = l.local_addr().map_or(port, |a| a.port()); self.port.store(port as usize, SeqCst);
        let me = self.clone(); std::thread::spawn(move || { while me.alive(g) { match l.accept() {
            Ok((c, a)) => { let ip = a.ip(); if !close(ip) { continue; } { let mut m = me.crowd.lock().unwrap(); if m.values().sum::<usize>() >= CROWD || m.get(&ip).is_some_and(|n| *n >= EACH) { continue; } *m.entry(ip).or_default() += 1; } let (me, s) = (me.clone(), s.clone()); std::thread::spawn(move || { let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { if let Err(e) = me.serve(c, s, g) { if std::env::var_os("KLATS_LINK_LOG").is_some() { eprintln!("link: {e}"); } } })); let mut m = me.crowd.lock().unwrap(); if let Some(n) = m.get_mut(&ip) { *n -= 1; if *n == 0 { m.remove(&ip); } } }); }
            Err(_) => std::thread::sleep(Duration::from_millis(150)),
        } } me.port.store(0, SeqCst); });
        let me = self.clone(); std::thread::spawn(move || { let u = (0..20).find_map(|_| UdpSocket::bind(("0.0.0.0", port)).ok().or_else(|| { std::thread::sleep(Duration::from_millis(100)); None })); if let Some(u) = u { let _ = u.set_read_timeout(Some(Duration::from_millis(700))); let mut b = [0u8; 64]; while me.alive(g) { if let Ok((n, a)) = u.recv_from(&mut b) { if close(a.ip()) { if let Some(r) = here(&b[..n], &id, port) { let _ = u.send_to(&r, a); } } } } } });
        Ok(())
    }
    fn queue(&self) -> Vec<Entry> { let s = self.store.lock().unwrap().clone(); s.map(|s| s.scan_with(Place::Inbox, &mut self.cache.lock().unwrap())).unwrap_or_default() }
    fn serve(self: &Arc<Self>, c: TcpStream, s: Arc<ServerConfig>, g: usize) -> Res<()> {
        let e = |e: std::io::Error| e.to_string(); c.set_nonblocking(false).map_err(e)?; let _ = c.set_nodelay(true); c.set_read_timeout(Some(Duration::from_millis(250))).map_err(e)?; c.set_write_timeout(Some(Duration::from_secs(15))).map_err(e)?;
        // Хто не назвався за десять секунд, того від'єднуємо ззовні: інакше повільне з'єднання тримало б місце скільки завгодно.
        let known = Arc::new(AtomicBool::new(false)); { let (k, c) = (known.clone(), c.try_clone().map_err(e)?); std::thread::spawn(move || { for _ in 0..50 { std::thread::sleep(Duration::from_millis(200)); if k.load(SeqCst) { return; } } let _ = c.shutdown(std::net::Shutdown::Both); }); }
        let mut w = Wire { t: rustls::StreamOwned::new(ServerConnection::new(s).map_err(|e| e.to_string())?, c), b: vec![], heard: Instant::now() };
        let t0 = Instant::now(); let hi = loop { if t0.elapsed() > Duration::from_secs(10) || !self.alive(g) { return Err("late".into()); } if let Some(v) = w.read(16 * 1024)? { break v; } };
        let cert = hex(&sha(w.t.conn.peer_certificates().and_then(|c| c.first()).ok_or("no cert")?));
        let phone = match self.greet(&hi, &cert) { Ok(p) => p, Err(e) => { let _ = w.send(&json!({ "t": "no", "why": e })); return Err(e.into()); } };
        known.store(true, SeqCst); *self.near.lock().unwrap().entry(cert.clone()).or_default() += 1; let _ = change(|v| if let Some(p) = v.iter_mut().find(|p| p.cert == cert) { p.seen = now("%Y-%m-%d %H:%M"); }); (self.wake)();
        let r = self.talk(&mut w, &phone, g); if let Some(n) = self.near.lock().unwrap().get_mut(&cert) { *n = n.saturating_sub(1); } (self.wake)(); r
    }
    fn greet(&self, v: &Value, cert: &str) -> Result<Phone, &'static str> {
        if let Some(t) = v["pair"].as_str() {
            if !self.redeem(t) { return Err("code"); }
            let key = v["key"].as_str().and_then(|k| B64.decode(k).ok()).filter(|k| k.len() == 65 && k[0] == 4).ok_or("key")?;
            let name: String = v["name"].as_str().unwrap_or("Android").chars().filter(|c| !crate::risk::hidden(*c) && *c != '\n').take(40).collect(); let p = Phone { name, cert: cert.into(), key: B64.encode(key), added: now("%Y-%m-%d %H:%M"), seen: String::new() };
            change(|v| { v.retain(|x| x.cert != p.cert); v.push(p.clone()); }).map_err(|_| "disk")?; (self.on_event)(Happened::Paired(p.name.clone())); return Ok(p);
        }
        phones().into_iter().find(|p| p.cert == cert).ok_or("unknown")
    }
    /// Починає завантаження, якщо воно ще не йде. Водночас іде лише одне, скільки б телефонів не просило.
    fn load(self: &Arc<Self>) {
        let mut f = self.fresh.lock().unwrap(); match &*f { Fresh::Loading(_) => return, Fresh::Ready(_, t) if t.elapsed() < KEPT => return, _ => {} } *f = Fresh::Loading(0); drop(f);
        let me = self.clone(); std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| me.bring.get().ok_or("net")?(&mut |p| *me.fresh.lock().unwrap() = Fresh::Loading((p.clamp(0.0, 1.0) * 100.0) as u32)))).unwrap_or(Err("file"));
            *me.fresh.lock().unwrap() = match r { Ok(a) => Fresh::Ready(Arc::new(a), Instant::now()), Err(e) => Fresh::Failed(e) };
        });
    }
    fn talk(self: &Arc<Self>, w: &mut Wire, phone: &Phone, g: usize) -> Res<()> {
        let nonce = crate::random()?; w.send(&json!({ "t": "hello", "pc": machine_name(), "version": env!("CARGO_PKG_VERSION"), "nonce": nonce, "addrs": homes(), "port": self.port(), "app": self.bring.get().is_some() }))?;
        let mut told = String::new();
        // Оновлення застосунку: версія телефона, поки він чекає; останній названий відсоток; те, що передаємо.
        let (mut have, mut said, mut give) = (None::<[u32; 3]>, None::<u32>, None::<Arc<Phoned>>);
        let (mut list, mut open, mut last, mut count, mut looked, mut beat) = (String::new(), None::<String>, String::new(), 0u64, None::<Instant>, Instant::now());
        loop {
            if !self.alive(g) { return Ok(()); }
            let got = w.read(MOST)?;
            if let Some(v) = got.as_ref().filter(|v| v["t"] == "app") {
                if let Some(at) = v["at"].as_u64() {
                    let r = give.as_ref().and_then(|a| { let at = usize::try_from(at).ok()?; let b = a.apk.get(at..)?; (!b.is_empty()).then(|| json!({ "t": "app", "st": "part", "at": at, "data": B64.encode(&b[..b.len().min(PART)]) })) });
                    w.send(&r.unwrap_or_else(|| json!({ "t": "app", "st": "no", "why": "file" })))?;
                } else if self.bring.get().is_none() { w.send(&json!({ "t": "app", "st": "no", "why": "net" }))?; }
                else { (have, said, give) = (Some(v["have"].as_str().and_then(crate::number).unwrap_or_default()), None, None); self.load(); }
            } else if let Some(v) = got {
                let id = v["id"].as_str().unwrap_or("").to_string(); let mut ack = |r: Result<(), String>| w.send(&json!({ "t": "ack", "n": v["n"], "ok": r.is_ok(), "why": r.err().unwrap_or_default() }));
                match v["t"].as_str().unwrap_or("") {
                    "ping" => w.send(&json!({ "t": "pong" }))?,
                    "open" => { open = Some(id).filter(|i| !i.is_empty()); last.clear(); }
                    "run" | "say" => { let r = signed(&v, phone, &nonce, &mut count).and_then(|a| self.act(&a, phone)); ack(r)?; last.clear(); }
                    "stop" => { let r = self.with(&id, |l| { l.stop(); Ok(()) }); ack(r)?; }
                    "ask" => { let s: String = v["text"].as_str().unwrap_or("").chars().take(4000).collect(); let r = self.with(&id, |l| { if l.running() { return Err("busy".into()); } l.note = s; l.ask(); Ok(()) }); ack(r)?; last.clear(); }
                    "done" | "skip" => { let r = self.with(&id, |l| { let i = v["step"].as_u64().unwrap_or(u64::MAX) as usize; let s = l.task.steps.get(i).ok_or("step")?; if l.running() || s.shell == Shell::Shot && v["t"] == "done" || !s.shell.by_hand() && v["t"] == "done" { return Err("step".into()); } l.mark(i, if v["t"] == "done" { St::Ok } else { St::Skipped }); Ok(()) }); ack(r)?; last.clear(); }
                    "decline" | "away" => { let r = self.put_away(&id, v["t"] == "decline"); ack(r)?; list.clear(); }
                    _ => {}
                }
                looked = None;
            }
            if let Some(h) = have {
                let f = self.fresh.lock().unwrap().clone(); match f {
                    Fresh::Loading(p) => if said != Some(p) { said = Some(p); w.send(&json!({ "t": "app", "st": "load", "p": p }))?; },
                    // Телефон уже має таку саму або новішу версію.
                    Fresh::Ready(a, _) if crate::number(&a.version) <= Some(h) => { have = None; w.send(&json!({ "t": "app", "st": "no", "why": "latest" }))?; }
                    Fresh::Ready(a, _) => { have = None; w.send(&json!({ "t": "app", "st": "start", "v": a.version, "size": a.apk.len(), "sha": hex(&sha(&a.apk)) }))?; give = Some(a); }
                    Fresh::Failed(e) => { have = None; w.send(&json!({ "t": "app", "st": "no", "why": e }))?; }
                    Fresh::None => have = None,
                }
            }
            if looked.is_none_or(|t| t.elapsed() > Duration::from_millis(600)) {
                looked = Some(Instant::now());
                // Телефон прибрали зі списку: з'єднання закривається.
                if !phones().iter().any(|p| p == phone || p.cert == phone.cert && p.key == phone.key) { let _ = w.send(&json!({ "t": "no", "why": "unknown" })); return Ok(()); }
                let new = self.latest.lock().unwrap().clone(); if new != told { w.send(&json!({ "t": "new", "v": new }))?; told = new; }
                let q = self.queue(); let v = json!({ "t": "tasks", "tasks": q.iter().filter_map(|e| { let (l, _) = self.live(e)?; let l = l.lock().unwrap(); Some(brief(&l, e)) }).collect::<Vec<_>>() }); let s = v.to_string(); if s != list { w.send(&v)?; list = s; }
                if let Some(id) = &open { let v = match q.iter().find(|e| e.id == *id).and_then(|e| self.live(e)) { Some((l, _)) => { let l = l.lock().unwrap(); json!({ "t": "task", "id": id, "body": body(&l), "state": state(&l) }) } None => json!({ "t": "gone", "id": id }) }; let s = v.to_string(); if s != last { w.send(&v)?; last = s; } }
            }
            if beat.elapsed() > Duration::from_secs(50) { beat = Instant::now(); w.send(&json!({ "t": "ping" }))?; }
            if w.heard.elapsed() > Duration::from_secs(150) { return Err("quiet".into()); }
        }
    }
    fn with<T>(&self, id: &str, f: impl FnOnce(&mut Live) -> Res<T>) -> Res<T> { let e = self.queue().into_iter().find(|e| e.id == id).ok_or("gone")?; let (l, _) = self.live(&e).ok_or("gone")?; let mut g = l.lock().unwrap(); if g.task.hash != e.task.as_ref().map_or("", |t| &t.hash) { return Err("changed".into()); } let r = f(&mut g); drop(g); (self.wake)(); r }
    fn put_away(&self, id: &str, no: bool) -> Res<()> {
        let file = self.queue().into_iter().find(|e| e.id == id).ok_or("gone")?.file; self.with(id, |l| { if l.running() { return Err("busy".into()); } if no { if l.runs.iter().any(|r| !r.at.is_empty()) { return Err("started".into()); } l.decline(); } else { l.save(); l.close(); } Ok(()) })?;
        let st = self.store.lock().unwrap().clone().ok_or("gone")?; st.archive(&file)?; self.lives.lock().unwrap().remove(id); (self.on_event)(Happened::Moved); Ok(())
    }
    /// Дія, підписана після відбитка пальця. Текст завдання має бути тим самим, що був на екрані телефона.
    fn act(&self, a: &Act, phone: &Phone) -> Res<()> {
        let title = self.with(&a.id, |l| {
            if hex(&sha(body(l).as_bytes())) != a.seen { return Err("changed".into()); }
            if a.kind == "say" { let r = l.runs.iter_mut().find(|r| r.st == St::Running).ok_or("step")?; if a.secret { r.input_secret(&a.text); } else { r.input(&a.text); } return Ok(None); }
            if l.running() { return Err("busy".into()); }
            let steps: Vec<usize> = match a.step { Some(i) if i < l.runs.len() => vec![i], Some(_) => return Err("step".into()), None => (0..l.runs.len()).filter(|i| l.finished() || !matches!(l.runs[*i].st, St::Ok | St::Skipped)).collect() };
            if !a.sure && steps.iter().any(|i| !l.risks(*i).is_empty()) { return Err("risk".into()); }
            for (i, k) in l.task.asks.iter().enumerate() { if let Some(v) = a.values.get(&k.id) { if k.kind == Kind::Choice && !k.options.contains(v) { return Err("value".into()); } l.values[i] = v.clone(); } }
            for k in &mut l.keys { if let Some(v) = a.values.get(&format!("sudo:{}", k.0)) { k.1 = v.clone(); } }
            l.by = phone.name.clone(); match a.step { Some(i) => l.run(i)?, None => l.run_all()? } Ok(Some(l.task.title.clone()))
        })?;
        if let Some(t) = title { (self.on_event)(Happened::Ran(phone.name.clone(), t)); } Ok(())
    }
}
struct Act { kind: String, id: String, step: Option<usize>, seen: String, sure: bool, values: HashMap<String, String>, text: String, secret: bool }
/// Підпис охоплює номер з'єднання, лічильник і весь вміст дії: її не можна ні повторити, ні змінити.
fn signed(v: &Value, p: &Phone, nonce: &str, count: &mut u64) -> Res<Act> {
    let act = v["act"].as_str().ok_or("act")?; let sig = v["sig"].as_str().and_then(|s| B64.decode(s).ok()).ok_or("sign")?; let key = B64.decode(&p.key).map_err(|_| "sign")?;
    ring::signature::UnparsedPublicKey::new(&ring::signature::ECDSA_P256_SHA256_ASN1, key).verify(format!("klats-act\n{nonce}\n{act}").as_bytes(), &sig).map_err(|_| "sign")?;
    let a: Value = serde_json::from_str(act).map_err(|_| "act")?; let n = a["count"].as_u64().ok_or("act")?; if n <= *count { return Err("sign".into()); } *count = n;
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string(); if a["t"] != v["t"] { return Err("act".into()); }
    Ok(Act { kind: s("t"), id: s("id"), step: a["step"].as_i64().filter(|n| *n >= 0).map(|n| n as usize), seen: s("seen"), sure: a["sure"].as_bool().unwrap_or(false), values: a["values"].as_object().map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.chars().take(4000).collect()))).collect()).unwrap_or_default(), text: s("text"), secret: a["secret"].as_bool().unwrap_or(false) })
}
fn brief(l: &Live, e: &Entry) -> Value { let (d, at) = l.progress(); json!({ "id": e.id, "title": l.task.title, "about": l.task.about, "status": l.status(), "done": d, "steps": l.runs.len(), "at": at, "touched": l.runs.iter().any(|r| !r.at.is_empty()), "time": e.time.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()), "level": key(l.level_all()) }) }
fn key(l: crate::risk::Level) -> &'static str { use crate::risk::Level::*; match l { Reads => "reads", Unknown => "", Files => "files", System => "system" } }
/// Усе, що людина має побачити до запуску. Саме з цього тексту рахується відбиток, який підписує телефон.
pub fn body(l: &Live) -> String {
    let show = |s: &str| crate::risk::reveal(s).into_owned(); let copy = |v: &[crate::task::Copy]| v.iter().map(|c| format!("{} → {}", c.from, if c.to.is_empty() { "…" } else { &c.to })).collect::<Vec<_>>();
    json!({ "title": l.task.title, "about": l.task.about, "hash": l.task.hash, "session": l.task.session,
        "asks": l.task.asks.iter().map(|a| json!({ "id": a.id, "label": if a.label.is_empty() { &a.id } else { &a.label }, "kind": match a.kind { Kind::Secret => "secret", Kind::Choice => "choice", _ => "text" }, "default": a.default, "options": a.options, "optional": a.optional })).collect::<Vec<_>>(),
        "sudo": l.locks().into_iter().map(|i| l.keys[i].0.clone()).collect::<Vec<_>>(), "files": l.task.files.iter().map(|f| json!({ "name": f.name, "text": show(&f.text) })).collect::<Vec<_>>(),
        "steps": l.task.steps.iter().enumerate().map(|(i, s)| json!({ "title": s.title, "about": s.about, "code": show(&l.runs[i].code), "shell": s.shell.name(), "hand": s.shell.by_hand(), "shot": s.shell == Shell::Shot, "terminal": s.terminal, "device": s.device, "admin": s.admin, "host": s.host, "cwd": s.cwd, "backup": s.backup, "upload": copy(&s.upload), "download": copy(&s.download), "risks": l.risks(i).iter().map(|r| crate::lang::msg(r)).collect::<Vec<_>>(), "level": key(l.level(i)), "may_fail": s.may_fail })).collect::<Vec<_>>() }).to_string()
}
fn state(l: &Live) -> Value {
    let (d, at) = l.progress();
    json!({ "status": l.status(), "done": d, "at": at, "finished": l.finished(), "running": l.running(), "seen": l.seen(), "question": l.question, "values": l.task.asks.iter().zip(&l.values).filter(|(a, _)| a.kind != Kind::Secret).map(|(a, v)| (a.id.clone(), Value::from(v.clone()))).collect::<serde_json::Map<_, _>>(),
        "runs": l.runs.iter().enumerate().map(|(i, r)| { let t = r.text(); let n = t.chars().count(); let t: String = t.chars().skip(n.saturating_sub(if r.st == St::Running { 6000 } else { 12_000 })).collect();
            let h = l.help(i).map(|h| json!({ "what": h.what, "changed": h.changed, "next": h.next })); json!({ "st": r.st.key(), "exit": r.exit, "secs": if r.st == St::Running { r.elapsed().floor() } else { (r.secs * 10.0).round() / 10.0 }, "out": t, "cut": n > 12_000, "help": h, "asks": r.st == St::Running && crate::want::want(&t).is_some(), "secret": r.st == St::Running && crate::want::want(&t) == Some(crate::want::Want::Secret) }) }).collect::<Vec<_>>() })
}
/// Рядок на повідомлення: чотири байти довжини й JSON.
struct Wire { t: rustls::StreamOwned<ServerConnection, TcpStream>, b: Vec<u8>, heard: Instant }
impl Wire {
    fn send(&mut self, v: &Value) -> Res<()> { let s = v.to_string(); let mut b = (s.len() as u32).to_be_bytes().to_vec(); b.extend(s.as_bytes()); self.t.write_all(&b).and_then(|_| self.t.flush()).map_err(|e| e.to_string()) }
    fn read(&mut self, most: usize) -> Res<Option<Value>> {
        if let Some(v) = self.take(most)? { return Ok(Some(v)); }
        let mut b = [0u8; 16 * 1024];
        match self.t.read(&mut b) { Ok(0) => Err("closed".into()), Ok(n) => { self.heard = Instant::now(); self.b.extend(&b[..n]); self.take(most) } Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted) => Ok(None), Err(e) => Err(e.to_string()) }
    }
    fn take(&mut self, most: usize) -> Res<Option<Value>> {
        let Some(h) = self.b.first_chunk::<4>() else { return Ok(None) }; let n = u32::from_be_bytes(*h) as usize; if n > most { return Err("big".into()); }
        if self.b.len() < 4 + n { return Ok(None); } let v = serde_json::from_slice(&self.b[4..4 + n]).map_err(|_| "json"); self.b.drain(..4 + n); Ok(Some(v?))
    }
}
fn sha(b: &[u8]) -> [u8; 32] { use sha2::Digest; sha2::Sha256::digest(b).into() }
fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn percent(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// Відповідь на пошук у мережі. Знає, що спитати, лише телефон, який уже бачив відбиток цього комп'ютера.
fn here(b: &[u8], id: &[u8; 32], port: u16) -> Option<Vec<u8>> {
    let tag = |w: &[u8], n: &[u8]| sha(&[w, id, n].concat())[..16].to_vec(); let n = b.strip_prefix(b"KLATSF01")?; if n.len() != 32 || n[16..] != tag(b"klats-find", &n[..16])[..] { return None; }
    Some([b"KLATSR01".to_vec(), tag(b"klats-here", &n[..16]), port.to_be_bytes().to_vec()].concat())
}
/// Лише домашня мережа й приватні мережі VPN: з відкритого інтернету не відповідаємо зовсім.
fn close(a: IpAddr) -> bool { match a { IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local() || a.octets()[0] == 100 && a.octets()[1] & 0xC0 == 64, IpAddr::V6(a) => a.to_ipv4_mapped().is_some_and(|a| close(IpAddr::V4(a))) || a.is_loopback() } }
/// Адреси цього комп'ютера для телефона: домашня мережа першою, VPN наприкінці.
pub fn homes() -> Vec<String> {
    let mut v: Vec<std::net::Ipv4Addr> = if_addrs::get_if_addrs().unwrap_or_default().into_iter().filter_map(|i| match i.ip() { IpAddr::V4(a) if close(a.into()) && !a.is_loopback() && !a.is_link_local() => Some(a), _ => None }).collect();
    v.sort_by_key(|a| (a.octets()[0] == 100, a.octets()[0] == 172, *a)); v.dedup(); v.truncate(8); v.iter().map(|a| a.to_string()).collect()
}
/// QR-код: ширина й темні клітинки.
pub fn qr(s: &str) -> Option<(usize, Vec<bool>)> { let q = qrcodegen::QrCode::encode_text(s, qrcodegen::QrCodeEcc::Medium).ok()?; let n = q.size(); Some((n as usize, (0..n).flat_map(|y| (0..n).map(move |x| (x, y))).map(|(x, y)| q.get_module(x, y)).collect())) }
pub fn enabled() -> bool { Settings::load().phone }

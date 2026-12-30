//! Телефон, який підтверджує завдання: справжній TLS, справжні підписи й спроби обману.
#![cfg(unix)]
use base64::{engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD as URL}, Engine};
use klats_core::{link::{self, Happened, Hub}, run::Via, store::{Place, Store}};
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING as ALG};
use rustls::{pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime}, client::danger::*, *};
use serde_json::{json, Value};
use std::{io::{Read, Write}, net::{TcpStream, UdpSocket}, sync::{Arc, Mutex}, time::{Duration, Instant}};

#[derive(Debug)] struct Pin(Vec<u8>, Arc<crypto::CryptoProvider>);
impl ServerCertVerifier for Pin {
    fn verify_server_cert(&self, c: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, Error> { if sha(c) == self.0 { Ok(ServerCertVerified::assertion()) } else { Err(Error::General("чужий комп'ютер".into())) } }
    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> { Err(Error::General("12".into())) }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> { crypto::verify_tls13_signature(m, c, d, &self.1.signature_verification_algorithms) }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { vec![SignatureScheme::ECDSA_NISTP256_SHA256] }
}
fn sha(b: &[u8]) -> Vec<u8> { ring::digest::digest(&ring::digest::SHA256, b).as_ref().to_vec() }
fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
struct Me { cert: Vec<u8>, key: Vec<u8>, sign: EcdsaKeyPair }
impl Me { fn new() -> Self { let k = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap(); let c = rcgen::CertificateParams::new(vec!["p".into()]).unwrap().self_signed(&k).unwrap(); let r = ring::rand::SystemRandom::new(); let d = EcdsaKeyPair::generate_pkcs8(&ALG, &r).unwrap(); Me { cert: c.der().to_vec(), key: k.serialize_der(), sign: EcdsaKeyPair::from_pkcs8(&ALG, d.as_ref(), &r).unwrap() } } }
struct Phone { s: StreamOwned<ClientConnection, TcpStream>, nonce: String, count: u64 }
impl Phone {
    #[allow(deprecated)]
    fn dial(port: u16, pin: &[u8], me: Option<&Me>) -> Self {
        let p = Arc::new(crypto::ring::default_provider()); let b = ClientConfig::builder_with_provider(p.clone()).with_safe_default_protocol_versions().unwrap().dangerous().with_custom_certificate_verifier(Arc::new(Pin(pin.into(), p)));
        let c = match me { Some(m) => b.with_client_auth_cert(vec![m.cert.clone().into()], PrivateKeyDer::Pkcs8(m.key.clone().into())).unwrap(), None => b.with_no_client_auth() };
        let t = TcpStream::connect(("127.0.0.1", port)).unwrap(); t.set_read_timeout(Some(Duration::from_secs(6))).unwrap(); Phone { s: StreamOwned::new(ClientConnection::new(Arc::new(c), ServerName::try_from("klats").unwrap()).unwrap(), t), nonce: String::new(), count: 0 }
    }
    fn send(&mut self, v: Value) -> bool { let s = v.to_string(); self.s.write_all(&(s.len() as u32).to_be_bytes()).and_then(|_| self.s.write_all(s.as_bytes())).and_then(|_| self.s.flush()).is_ok() }
    fn get(&mut self) -> Option<Value> { let mut n = [0; 4]; self.s.read_exact(&mut n).ok()?; let mut b = vec![0; u32::from_be_bytes(n) as usize]; self.s.read_exact(&mut b).ok()?; serde_json::from_slice(&b).ok() }
    fn until(&mut self, f: impl Fn(&Value) -> bool) -> Value { let t = Instant::now(); loop { let v = self.get().expect("з'єднання закрито"); if f(&v) { return v; } assert!(t.elapsed().as_secs() < 15, "не дочекалися, останнє: {v}"); } }
    fn hi(&mut self, v: Value) -> Value { self.send(v); let v = self.get().unwrap_or(Value::Null); self.nonce = v["nonce"].as_str().unwrap_or("").into(); v }
    fn act(&mut self, me: &EcdsaKeyPair, mut a: Value) -> Value { self.count += 1; if a["count"].is_null() { a["count"] = self.count.into(); } let act = a.to_string(); self.raw(me, &a["t"], &act) }
    fn raw(&mut self, me: &EcdsaKeyPair, t: &Value, act: &str) -> Value { let sig = me.sign(&ring::rand::SystemRandom::new(), format!("klats-act\n{}\n{act}", self.nonce).as_bytes()).unwrap(); self.send(json!({ "t": t, "act": act, "sig": B64.encode(sig.as_ref()) })); self.until(|v| v["t"] == "ack") }
}
fn field(u: &str, k: &str) -> String { u.split(['?', '&']).find_map(|x| x.strip_prefix(&format!("{k}="))).unwrap().into() }

#[test]
fn approves_only_what_was_seen() {
    let d = std::env::temp_dir().join(format!("kl-{}", klats_core::random().unwrap())); std::env::set_var("KLATS_CONFIG", d.join("cfg")); let st = Store::open(&d.join("Klats")).unwrap();
    let put = |id: &str, t: &str| { std::fs::write(st.dir(Place::Inbox).join(format!("{id}.toml")), t).unwrap(); std::thread::sleep(Duration::from_millis(400)); };
    put("a", "title='Перше'\n[[ask]]\nid='w'\n[[step]]\ntitle='x'\ncode='echo \"hi $KLATS_W\"; echo \"$KLATS_FILES\" >/dev/null'\n"); put("b", "title='Небезпечне'\n[[step]]\ncode='rm -rf /tmp/klats-nothing-here'\n[[step]]\nshell='manual'\nabout='сам'\n");
    let log = Arc::new(Mutex::new(vec![])); let l2 = log.clone(); let all: Arc<Mutex<Vec<link::Shared>>> = Default::default(); let a2 = all.clone();
    let hub = Hub::new(Some(st.clone()), Via::Console, Arc::new(|| {}), move |l| a2.lock().unwrap().push(l.clone()), move |e| l2.lock().unwrap().push(match e { Happened::Paired(n) => format!("пара {n}"), Happened::Ran(p, t) => format!("{p}: {t}"), Happened::Moved => "пішло".into() }));
    let a3 = all.clone(); std::thread::spawn(move || loop { std::thread::sleep(Duration::from_millis(20)); for l in a3.lock().unwrap().iter() { l.lock().unwrap().poll(); } });
    hub.start(0).unwrap(); let port = hub.port(); assert!(port > 0); let me = Me::new(); let evil = Me::new();
    let u = hub.invite().unwrap(); let (pin, code) = (URL.decode(field(&u, "f")).unwrap(), field(&u, "t")); assert!(link::qr(&u).is_some());
    let key = |m: &Me| B64.encode(m.sign.public_key().as_ref()); let hello = |m: &Me, c: &str| json!({ "pair": c, "name": "Pixel\n 4", "key": key(m) });

    // Чужий комп'ютер на тій самій адресі, телефон без сертифіката, незнайомий телефон, хибний код.
    assert!(!Phone::dial(port, &[0; 32], Some(&me)).send(json!({}))); { let mut p = Phone::dial(port, &pin, None); p.send(hello(&evil, &code)); assert!(p.get().is_none()); }
    assert_eq!(Phone::dial(port, &pin, Some(&evil)).hi(json!({ "hi": 1 }))["why"], "unknown"); assert_eq!(Phone::dial(port, &pin, Some(&evil)).hi(hello(&evil, "AAAA"))["why"], "code");
    let mut p = Phone::dial(port, &pin, Some(&me)); let v = p.hi(hello(&me, &code)); assert_eq!(v["t"], "hello", "{v}"); assert_eq!(v["app"], false); assert_eq!(link::phones()[0].name, "Pixel 4");
    // Той самий код удруге не діє, а п'ять хибних спроб гасять і новий.
    assert_eq!(Phone::dial(port, &pin, Some(&evil)).hi(hello(&evil, &code))["why"], "code"); let u2 = field(&hub.invite().unwrap(), "t"); for _ in 0..5 { Phone::dial(port, &pin, Some(&evil)).hi(hello(&evil, "BBBB")); } assert_eq!(Phone::dial(port, &pin, Some(&evil)).hi(hello(&evil, &u2))["why"], "code"); assert_eq!(link::phones().len(), 1);

    let v = p.until(|v| v["t"] == "tasks"); let ids: Vec<_> = v["tasks"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap().to_string()).collect(); assert!(ids.contains(&"a".into()) && ids.contains(&"b".into()));
    // Нову версію з GitHub знаходить вікно, телефон дізнається від нього.
    *hub.latest.lock().unwrap() = "9.9.9".into(); assert_eq!(p.until(|v| v["t"] == "new")["v"], "9.9.9");
    p.send(json!({ "t": "open", "id": "a" })); let t = p.until(|v| v["t"] == "task"); let seen = |t: &Value| hex(&sha(t["body"].as_str().unwrap().as_bytes())); let s = seen(&t);
    let run = json!({ "t": "run", "id": "a", "seen": s, "values": { "w": "світ" } });
    // Підпис чужим ключем, повтор лічильника, змінена після підпису дія, старий текст завдання.
    assert_eq!(p.act(&evil.sign, run.clone())["why"], "sign"); let mut old = run.clone(); old["count"] = 0.into(); assert_eq!(p.act(&me.sign, old)["why"], "sign");
    { let act = json!({ "t": "run", "id": "a", "seen": s, "count": 90 }).to_string(); let sig = me.sign.sign(&ring::rand::SystemRandom::new(), format!("klats-act\n{}\n{act}", p.nonce).as_bytes()).unwrap(); p.send(json!({ "t": "run", "act": act.replace("\"a\"", "\"b\""), "sig": B64.encode(sig.as_ref()) })); assert_eq!(p.until(|v| v["t"] == "ack")["why"], "sign"); }
    p.send(json!({ "t": "run", "id": "a" })); assert_eq!(p.until(|v| v["t"] == "ack")["ok"], false);
    let mut bad = run.clone(); bad["seen"] = "00".into(); assert_eq!(p.act(&me.sign, bad)["why"], "changed");
    let ok = p.act(&me.sign, run.clone()); assert_eq!(ok["ok"], true, "{ok}"); let done = p.until(|v| v["t"] == "task" && v["state"]["finished"] == true); assert_eq!(done["state"]["runs"][0]["out"].as_str().unwrap().trim(), "hi світ");
    assert!(std::fs::read_to_string(st.result("a")).unwrap().contains("hi світ")); assert!(std::fs::read_to_string(st.result("a")).unwrap().contains("phone, Pixel 4")); assert!(log.lock().unwrap().iter().any(|x| x == "Pixel 4: Перше"));
    // Небезпечне лише зі згодою після попередження.
    p.send(json!({ "t": "open", "id": "b" })); let t = p.until(|v| v["t"] == "task" && v["id"] == "b"); let s = seen(&t); assert!(t["body"].as_str().unwrap().contains("видаляє"));
    assert_eq!(p.act(&me.sign, json!({ "t": "run", "id": "b", "seen": s }))["why"], "risk"); assert_eq!(p.act(&me.sign, json!({ "t": "run", "id": "b", "seen": s, "step": 7 }))["why"], "step");
    // Claude замінив завдання, поки людина читала: старе підтвердження не діє.
    put("b", "title='Небезпечне'\n[[step]]\ncode='rm -rf /tmp/klats-other'\n"); assert_eq!(p.act(&me.sign, json!({ "t": "run", "id": "b", "seen": s, "sure": true }))["why"], "changed");
    let t = p.until(|v| { assert_ne!(v["t"], "gone", "заміна не має виглядати як зникнення"); v["t"] == "task" && v["body"].as_str().unwrap_or("").contains("klats-other") }); assert_eq!(p.act(&me.sign, json!({ "t": "run", "id": "b", "seen": seen(&t), "sure": true }))["ok"], true);
    p.until(|v| v["t"] == "task" && v["state"]["finished"] == true); p.send(json!({ "t": "decline", "id": "b" })); assert_eq!(p.until(|v| v["t"] == "ack")["why"], "started"); p.send(json!({ "t": "away", "id": "b" })); assert_eq!(p.until(|v| v["t"] == "ack")["ok"], true); std::thread::sleep(Duration::from_millis(400)); assert_eq!(st.scan(Place::Archive).len(), 1);
    // Вікно й телефон працюють з тим самим завданням.
    let e = st.scan(Place::Inbox).into_iter().find(|e| e.id == "a").unwrap(); assert!(Arc::ptr_eq(&hub.live(&e).unwrap().0, &hub.live(&e).unwrap().0)); assert_eq!(hub.near().len(), 1);

    // Пошук у мережі: відповідь лише тому, хто знає відбиток.
    let s = UdpSocket::bind("127.0.0.1:0").unwrap(); s.set_read_timeout(Some(Duration::from_millis(900))).unwrap(); let n = [7u8; 16]; let tag = |w: &[u8]| sha(&[w, &pin, &n].concat())[..16].to_vec(); let mut b = [0; 64];
    s.send_to(&[b"KLATSF01".to_vec(), n.to_vec(), vec![0; 16]].concat(), ("127.0.0.1", port)).unwrap(); assert!(s.recv_from(&mut b).is_err());
    s.send_to(&[b"KLATSF01".to_vec(), n.to_vec(), tag(b"klats-find")].concat(), ("127.0.0.1", port)).unwrap(); let k = s.recv_from(&mut b).unwrap().0; assert_eq!(b[..k], [b"KLATSR01".to_vec(), tag(b"klats-here"), port.to_be_bytes().to_vec()].concat()[..]);
    // Сміття, завелике повідомлення і натовп не заважають роботі.
    for _ in 0..20 { if let Ok(mut c) = TcpStream::connect(("127.0.0.1", port)) { let _ = c.write_all(b"GET / HTTP/1.1\r\n\r\n"); } } { let mut q = Phone::dial(port, &pin, Some(&me)); let _ = q.s.write_all(&[0x7f; 64]); let _ = q.s.flush(); assert!(q.get().is_none()); }
    p.send(json!({ "t": "ping" })); p.until(|v| v["t"] == "pong");
    // Повільні з'єднання не тримають місця вічно, а телефон з тієї самої адреси знову заходить.
    let slow: Vec<_> = (0..12).filter_map(|_| TcpStream::connect(("127.0.0.1", port)).ok()).collect(); let t = Instant::now(); while t.elapsed().as_secs() < 11 { for mut c in &slow { let _ = c.write_all(&[0x16]); } std::thread::sleep(Duration::from_millis(150)); } let mut q = Phone::dial(port, &pin, Some(&me)); assert_eq!(q.hi(json!({ "hi": 1 }))["t"], "hello"); drop(q); drop(slow);
    // Застосунок для телефона: без джерела відмова, з джерелом частини складаються в той самий файл, а завантаження одне на всіх.
    let app = |v: &Value| v["t"] == "app"; let no = |v: &Value| { assert_eq!(v["st"], "no", "{v}"); v["why"].as_str().unwrap().to_string() };
    p.send(json!({ "t": "app", "have": "0.0.1" })); assert_eq!(no(&p.until(app)), "net"); p.send(json!({ "t": "app", "at": 0 })); assert_eq!(no(&p.until(app)), "file");
    let apk: Vec<u8> = (0..150_000u32).map(|i| (i * 7 % 251) as u8).collect(); let (a2, times) = (apk.clone(), Arc::new(Mutex::new(0))); let t2 = times.clone();
    let _ = hub.bring.set(Box::new(move |step| { let n = { let mut g = t2.lock().unwrap(); *g += 1; *g }; if n == 1 { return Err("sign"); } if n == 2 { panic!("збій завантаження"); } step(0.5); std::thread::sleep(Duration::from_millis(1500)); Ok(link::Phoned { version: "9.9.9".into(), apk: a2.clone() }) }));
    p.send(json!({ "t": "app", "have": "0.0.1" })); assert_eq!(no(&p.until(|v| app(v) && v["st"] != "load")), "sign"); p.send(json!({ "t": "app", "have": "0.0.1" })); assert_eq!(no(&p.until(|v| app(v) && v["st"] != "load")), "file");
    let mut two = Phone::dial(port, &pin, Some(&me)); assert_eq!(two.hi(json!({ "hi": 1 }))["app"], true); p.send(json!({ "t": "app", "have": "0.0.1" })); two.send(json!({ "t": "app", "have": "9.9.8" })); assert_eq!(p.until(|v| app(v) && v["p"] == 50)["st"], "load");
    for q in [&mut p, &mut two] {
        let v = q.until(|v| app(v) && v["st"] != "load"); assert_eq!((v["st"].as_str(), v["v"].as_str(), v["size"].as_u64()), (Some("start"), Some("9.9.9"), Some(150_000)), "{v}"); let mut b = vec![];
        while b.len() < apk.len() { q.send(json!({ "t": "app", "at": b.len() })); let v = q.until(app); assert_eq!((v["st"].as_str(), v["at"].as_u64()), (Some("part"), Some(b.len() as u64))); b.extend(B64.decode(v["data"].as_str().unwrap()).unwrap()); }
        assert!(b == apk && v["sha"] == hex(&sha(&b))); for at in [json!(150_000), json!(u64::MAX)] { q.send(json!({ "t": "app", "at": at })); assert_eq!(no(&q.until(app)), "file"); }
    }
    assert_eq!(*times.lock().unwrap(), 3); for h in ["9.9.9", "10.0.0"] { p.send(json!({ "t": "app", "have": h })); assert_eq!(no(&p.until(app)), "latest"); } drop(two);
    // Прибраний телефон від'єднується одразу й більше не заходить.
    link::forget(&hex(&sha(&me.cert))).unwrap(); p.until(|v| v["t"] == "no"); std::thread::sleep(Duration::from_secs(1)); assert_eq!(Phone::dial(port, &pin, Some(&me)).hi(json!({ "hi": 1 }))["why"], "unknown");
    // Вимкнули й одразу ввімкнули: порт і пошук у мережі працюють далі.
    for _ in 0..3 { hub.stop(); hub.start(port).unwrap(); } std::thread::sleep(Duration::from_millis(1200)); assert_eq!(hub.port(), port); assert_eq!(Phone::dial(port, &pin, Some(&me)).hi(json!({ "hi": 1 }))["why"], "unknown");
    s.send_to(&[b"KLATSF01".to_vec(), n.to_vec(), tag(b"klats-find")].concat(), ("127.0.0.1", port)).unwrap(); assert_eq!(s.recv_from(&mut b).unwrap().0, 26);
    hub.stop(); std::thread::sleep(Duration::from_millis(900)); assert!(TcpStream::connect(("127.0.0.1", port)).is_err()); let _ = std::fs::remove_dir_all(d);
}

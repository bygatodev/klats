//! Пошук пристроїв із SSH поруч: лише на прохання людини, лише свої мережі, порти 22 і 8022 (Termux).
//! Нічого не надсилає: з'єднується, читає привітання SSH і закриває з'єднання.
use std::collections::BTreeSet;
use std::io::Read;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::{atomic::{AtomicUsize, Ordering::Relaxed}, Mutex};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct Hit { pub host: String, pub port: u16, /// Здогад, що це за пристрій.
    pub what: &'static str, /// Ім'я для входу, якщо його можна вгадати.
    pub user: &'static str }
const PORTS: [u16; 2] = [22, 8022];

/// Адреси мережі, у якій стоїть ip. Велику мережу звужуємо до 254 сусідів: повна йшла б хвилинами.
fn near(ip: Ipv4Addr, prefix: u8) -> Vec<Ipv4Addr> {
    if !ip.is_private() || prefix >= 31 { return vec![]; }
    let mask = u32::MAX << (32 - prefix.max(24)); let net = u32::from(ip) & mask;
    (net + 1..net + !mask).map(Ipv4Addr::from).filter(|a| *a != ip).collect()
}
fn guess(banner: &str, a: Ipv4Addr, port: u16) -> Option<Hit> {
    let b = banner.lines().find(|l| l.starts_with("SSH-"))?.to_lowercase(); let gate = a.octets()[3] == 1;
    let (what, user) = if b.contains("for_windows") { ("Комп'ютер із Windows", "") }
        else if port == 8022 { ("Схоже на телефон із Termux", "") }
        else if b.contains("dropbear") { ("Схоже на роутер або іншу малу систему", "root") }
        else if b.contains("raspbian") { ("Raspberry Pi", "") } else if b.contains("ubuntu") { ("Ubuntu або схожа система", "") } else if b.contains("debian") { ("Debian або схожа система", "") }
        else if gate { ("Схоже на роутер", "root") } else { ("Комп'ютер або NAS", "") };
    Some(Hit { host: a.to_string(), port, what, user })
}
fn knock(a: Ipv4Addr, port: u16) -> Option<Hit> { guess(&hello(SocketAddr::from((a, port)), 700)?, a, port) }
/// Привітання SSH пристрою, адресу якого вказала людина. Порожньо, якщо він мовчить.
pub(crate) fn banner(host: &str, port: u16) -> String { use std::net::ToSocketAddrs; (host, port).to_socket_addrs().into_iter().flatten().take(3).find_map(|a| hello(a, 4000)).unwrap_or_default() }
fn hello(a: SocketAddr, ms: u64) -> Option<String> {
    let mut s = TcpStream::connect_timeout(&a, Duration::from_millis(ms)).ok()?;
    s.set_read_timeout(Some(Duration::from_millis(1500))).ok()?;
    let (mut b, mut n) = ([0u8; 255], 0);
    while n < b.len() && !b[..n].contains(&b'\n') { match s.read(&mut b[n..]) { Ok(0) | Err(_) => break, Ok(k) => n += k } }
    Some(String::from_utf8_lossy(&b[..n]).into_owned())
}
/// Шукає й одразу віддає знайдене; step отримує частку від 0 до 1.
pub fn search(found: impl Fn(Hit) + Sync, step: impl Fn(f32) + Sync) {
    // Телефон по кабелю: adb веде його порт на цей комп'ютер.
    let mut all: BTreeSet<(Ipv4Addr, u16)> = [(Ipv4Addr::LOCALHOST, 8022)].into();
    let mine: Vec<(Ipv4Addr, u8)> = if_addrs::get_if_addrs().into_iter().flatten().filter_map(|i| match i.addr { if_addrs::IfAddr::V4(v) => Some((v.ip, u32::from(v.netmask).count_ones() as u8)), _ => None }).collect();
    for (ip, p) in &mine { for a in near(*ip, *p) { if !mine.iter().any(|m| m.0 == a) { for q in PORTS { all.insert((a, q)); } } } }
    let list = Mutex::new(all.iter().copied().collect::<Vec<_>>().into_iter()); let (n, done) = (all.len(), AtomicUsize::new(0));
    std::thread::scope(|s| for _ in 0..96.min(n) { s.spawn(|| loop {
        let Some((a, p)) = list.lock().unwrap().next() else { return };
        if let Some(h) = knock(a, p) { found(h); }
        step((done.fetch_add(1, Relaxed) + 1) as f32 / n as f32);
    }); });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nets_and_guesses() {
        let ip = Ipv4Addr::new(192, 168, 1, 7); let v = near(ip, 24); assert!(v.len() == 253 && !v.contains(&ip) && v[0] == Ipv4Addr::new(192, 168, 1, 1) && v[252] == Ipv4Addr::new(192, 168, 1, 254));
        assert_eq!((near(Ipv4Addr::new(10, 1, 2, 3), 8).len(), near(Ipv4Addr::new(192, 168, 1, 130), 28).len()), (253, 13));
        for (a, p) in [([100, 110, 2, 3], 32), ([8, 8, 8, 8], 24), ([10, 0, 0, 1], 31)] { assert!(near(a.into(), p).is_empty()); }
        let g = |b: &str, last, port| guess(b, Ipv4Addr::new(192, 168, 8, last), port);
        assert!(g("HTTP/1.1 400", 1, 22).is_none() && g("", 1, 22).is_none());
        assert_eq!(g("SSH-2.0-dropbear_2024.86\r\n", 1, 22).unwrap().user, "root"); assert!(g("SSH-2.0-OpenSSH_for_Windows_9.5", 5, 22).unwrap().what.contains("Windows"));
        assert!(g("SSH-2.0-OpenSSH_10.0", 9, 8022).unwrap().what.contains("Termux"));
    }
    #[test]
    fn reads_banner_and_never_hangs() {
        use std::io::Write; let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let p = l.local_addr().unwrap().port();
        std::thread::spawn(move || { let (mut a, _) = l.accept().unwrap(); a.write_all(b"SSH-2.0-Open").unwrap(); std::thread::sleep(Duration::from_millis(100)); a.write_all(b"SSH_9.6 Debian-1\r\n").unwrap(); let _mute = l.accept(); std::thread::sleep(Duration::from_secs(5)); });
        assert!(knock(Ipv4Addr::LOCALHOST, p).unwrap().what.contains("Debian"));
        let t = std::time::Instant::now(); assert!(knock(Ipv4Addr::LOCALHOST, p).is_none() && t.elapsed().as_secs() < 4);
    }
}

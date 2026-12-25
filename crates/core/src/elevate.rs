//! Права адміністратора. Клац запускає другу копію себе через UAC, pkexec чи sudo; код кроку передається каналом, а його відбиток стоїть у командному рядку.
use crate::{run::{local, Ctl, End, Ev, Job, Via}, Res};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{mpsc::{channel, Receiver, RecvTimeoutError}, Arc, Mutex};
use std::time::Duration;

pub fn elevated() -> bool {
    // Лише для проб: змушує йти через помічника навіть під адміністратором.
    if cfg!(debug_assertions) && std::env::var_os("KLATS_TEST_ASK").is_some() { return false; }
    #[cfg(windows)] { static E: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *E.get_or_init(|| unsafe { windows::Win32::UI::Shell::IsUserAnAdmin().as_bool() }) }
    #[cfg(unix)] unsafe { libc::geteuid() == 0 }
}
type Emit = Arc<dyn Fn(Ev) + Send + Sync>;
fn send(w: &mut impl Write, v: serde_json::Value) -> std::io::Result<()> { w.write_all(format!("{v}\n").as_bytes())?; w.flush() }

/// Бік вікна: надсилає крок помічнику й приймає вивід.
fn serve(mut r: impl BufRead + Send + 'static, mut w: impl Write, job: &str, rx: &Receiver<Ctl>, on: Emit) -> End {
    if w.write_all(format!("{job}\n").as_bytes()).and_then(|_| w.flush()).is_err() { return End::Failed("Помічник з правами адміністратора не відповів.".into()); }
    let (tx, done) = channel();
    std::thread::spawn(move || {
        let mut l = String::new();
        loop {
            l.clear();
            match r.read_line(&mut l) { Ok(n) if n > 0 => {} _ => break }
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&l) else { continue };
            if let Some(b) = v["o"].as_str().and_then(|s| B64.decode(s).ok()) { on(Ev::Out(b)); }
            if let Ok(e) = serde_json::from_value::<End>(v["end"].clone()) { let _ = tx.send(e); return; }
        }
        let _ = tx.send(End::Failed("Права адміністратора не надано або помічник закрився.".into()));
    });
    loop {
        if let Ok(e) = done.try_recv() { return e; }
        match rx.recv_timeout(Duration::from_millis(40)) {
            Ok(Ctl::Input(s)) => { let _ = send(&mut w, serde_json::json!({ "i": s })); }
            Ok(Ctl::Stop) => { let _ = send(&mut w, serde_json::json!({ "stop": true })); }
            Err(RecvTimeoutError::Disconnected) => std::thread::sleep(Duration::from_millis(40)),
            Err(_) => {}
        }
    }
}
/// Бік помічника. Виконує лише крок із тим самим відбитком, який схвалили у вікні прав.
fn helper(r: impl Read + Send + 'static, w: impl Write + Send + 'static, sum: &str) {
    let mut r = BufReader::new(r); let w = Arc::new(Mutex::new(w));
    let mut l = String::new();
    if r.read_line(&mut l).is_err() { return; }
    let l = l.trim_end_matches('\n');
    let e = if crate::hash(l.as_bytes()) != sum { End::Failed("Крок змінився дорогою, його не виконано.".into()) } else {
        match serde_json::from_str::<Job>(l) {
            Err(e) => End::Failed(e.to_string()),
            Ok(j) => {
                let (tx, rx) = channel();
                std::thread::spawn(move || {
                    let mut l = String::new();
                    // Вікно закрилося: крок зупиняється разом із ним.
                    loop { l.clear(); match r.read_line(&mut l) { Ok(n) if n > 0 => {} _ => { let _ = tx.send(Ctl::Stop); break; } } let Ok(v) = serde_json::from_str::<serde_json::Value>(&l) else { continue }; if let Some(s) = v["i"].as_str() { let _ = tx.send(Ctl::Input(s.into())); } else if v["stop"] == true { let _ = tx.send(Ctl::Stop); } }
                });
                let o = w.clone();
                local(&j, &rx, Arc::new(move |e| if let Ev::Out(b) = e { let _ = send(&mut *o.lock().unwrap(), serde_json::json!({ "o": B64.encode(b) })); }))
            }
        }
    };
    let _ = send(&mut *w.lock().unwrap(), serde_json::json!({ "end": e }));
}
/// Точка входу помічника: --helper <порт або -> <жетон> <відбиток>.
pub fn helper_main(a: &[String]) {
    let [port, token, sum] = a else { return };
    if port == "-" { helper(std::io::stdin(), std::io::stdout(), sum); return; }
    let Some(mut s) = port.parse::<u16>().ok().and_then(|p| std::net::TcpStream::connect(("127.0.0.1", p)).ok()) else { return };
    let _ = s.set_nodelay(true);
    if s.write_all(format!("{token}\n").as_bytes()).is_err() { return; }
    if let Ok(r) = s.try_clone() { helper(r, s, sum); }
}
pub fn ask(job: &Job, via: Via, rx: &Receiver<Ctl>, on: Arc<impl Fn(Ev) + Send + Sync + 'static>) -> End {
    let r = (|| -> Res<End> {
        let text = serde_json::to_string(job).map_err(|e| e.to_string())?;
        let sum = crate::hash(text.as_bytes());
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        platform(&exe, &text, &sum, via, rx, on)
    })();
    r.unwrap_or_else(End::Failed)
}
#[cfg(unix)]
fn platform(exe: &std::path::Path, text: &str, sum: &str, via: Via, rx: &Receiver<Ctl>, on: Emit) -> Res<End> {
    use std::process::{Command, Stdio};
    let tool = if via == Via::Window { "pkexec" } else { "sudo" };
    let p = crate::run::find(tool).ok_or_else(|| format!("Не знайдено {tool}. Запустіть цей крок у терміналі: klats run"))?;
    let mut c = Command::new(p).arg(exe).args(["--helper", "-", "-", sum]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let (i, o) = (c.stdin.take().ok_or("stdin")?, c.stdout.take().ok_or("stdout")?);
    let e = serve(BufReader::new(o), i, text, rx, on);
    let _ = c.wait();
    Ok(e)
}
#[cfg(windows)]
fn platform(exe: &std::path::Path, text: &str, sum: &str, _: Via, rx: &Receiver<Ctl>, on: Emit) -> Res<End> {
    use windows::{core::{w, HSTRING, PCWSTR}, Win32::{Foundation::*, System::{Com::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::SW_HIDE}}};
    let l = std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
    let port = l.local_addr().map_err(|e| e.to_string())?.port();
    l.set_nonblocking(true).map_err(|e| e.to_string())?;
    let token = crate::random()?;
    let (file, args) = (HSTRING::from(exe), HSTRING::from(format!("--helper {port} {token} {sum}")));
    let mut i = SHELLEXECUTEINFOW { cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS, lpVerb: w!("runas"), lpFile: PCWSTR(file.as_ptr()), lpParameters: PCWSTR(args.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        ShellExecuteExW(&mut i).map_err(|e| if e.code() == ERROR_CANCELLED.to_hresult() { "Права адміністратора не надано.".to_string() } else { format!("Windows не запустила помічника: {e}") })?;
    }
    let dead = || unsafe { WaitForSingleObject(i.hProcess, 0) == WAIT_OBJECT_0 };
    let t0 = std::time::Instant::now();
    let e = loop {
        match l.accept() {
            Ok((s, _)) => {
                s.set_nonblocking(false).map_err(|e| e.to_string())?; let _ = s.set_nodelay(true);
                let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
                let mut r = BufReader::new(s.try_clone().map_err(|e| e.to_string())?); let mut t = String::new();
                // Чужа програма на цьому порту жетона не знає.
                if (&mut r).take(100).read_line(&mut t).is_err() || t.trim() != token { continue; }
                let _ = s.set_read_timeout(None);
                break serve(r, s, text, rx, on);
            }
            Err(_) if dead() || t0.elapsed().as_secs() > 30 => break End::Failed("Помічник з правами адміністратора не запустився.".into()),
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    };
    unsafe { let _ = CloseHandle(i.hProcess); }
    Ok(e)
}
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::task::*;
    #[test]
    fn channel_both_ways() {
        let j = Job::new(&Step { shell: Shell::Bash, ..Default::default() }, "read a; echo \"[$a]\"; exit 2", vec![]); let text = serde_json::to_string(&j).unwrap();
        for (sum, want) in [(crate::hash(text.as_bytes()), End::Code(2)), ("0".repeat(64), End::Failed("Крок змінився дорогою, його не виконано.".into()))] {
            let (a, b) = std::os::unix::net::UnixStream::pair().unwrap(); let b2 = b.try_clone().unwrap();
            std::thread::spawn(move || helper(b2, b, &sum));
            let (tx, rx) = channel(); tx.send(Ctl::Input("так".into())).unwrap(); let out = Arc::new(Mutex::new(vec![])); let o = out.clone();
            let e = serve(BufReader::new(a.try_clone().unwrap()), a, &text, &rx, Arc::new(move |e| if let Ev::Out(b) = e { o.lock().unwrap().extend(b); }));
            assert_eq!(e, want); if e == End::Code(2) { assert_eq!(String::from_utf8(out.lock().unwrap().clone()).unwrap(), "[так]\n"); }
        }
    }
}

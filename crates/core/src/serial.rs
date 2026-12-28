//! Послідовний порт плати або роутера: показує, що пише пристрій, і надсилає відповіді людини.
use crate::{lang::tf, run::{Ctl, End, Ev, Job}, Res};
use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// Порт, на якому крок працює: COM5 або /dev/ttyUSB0.
pub fn fits(p: &str) -> bool { let u = p.to_uppercase(); u.strip_prefix("COM").is_some_and(|n| (1..=3).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_digit())) || p.strip_prefix("/dev/").is_some_and(|n| !n.is_empty() && !n.contains("..") && n.bytes().all(|c| c.is_ascii_alphanumeric() || b"/._-".contains(&c))) }
#[cfg(windows)]
fn open(port: &str, baud: u32) -> Res<std::fs::File> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows::Win32::{Devices::Communication::*, Foundation::HANDLE};
    let f = std::fs::OpenOptions::new().read(true).write(true).share_mode(0).open(format!(r"\\.\{}", port.to_uppercase())).map_err(|e| said(port, &e))?;
    let h = HANDLE(f.as_raw_handle() as *mut _);
    unsafe {
        let mut d = DCB { DCBlength: std::mem::size_of::<DCB>() as u32, ..Default::default() }; GetCommState(h, &mut d).map_err(|e| e.to_string())?;
        // 8N1 без керування потоком. DTR і RTS увімкнено разом: плати ESP від цього не перезапускаються в режим прошивання, а USB-плати бачать, що їх слухають.
        d.BaudRate = baud; d.ByteSize = 8; d.Parity = NOPARITY; d.StopBits = ONESTOPBIT; d._bitfield = 1 | 1 << 4 | 1 << 12;
        SetCommState(h, &d).map_err(|_| "Порт не приймає таку швидкість.".to_string())?;
        // Читання повертає те, що є, або порожньо за 60 мс: тоді один потік устигає й читати, і писати.
        SetCommTimeouts(h, &COMMTIMEOUTS { ReadIntervalTimeout: u32::MAX, ReadTotalTimeoutMultiplier: u32::MAX, ReadTotalTimeoutConstant: 60, WriteTotalTimeoutMultiplier: 0, WriteTotalTimeoutConstant: 2000 }).map_err(|e| e.to_string())?;
    }
    Ok(f)
}
#[cfg(unix)]
fn open(port: &str, baud: u32) -> Res<std::fs::File> {
    use std::os::{fd::AsRawFd, unix::fs::OpenOptionsExt};
    let f = std::fs::OpenOptions::new().read(true).write(true).custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK).open(port).map_err(|e| said(port, &e))?;
    let b = match baud { 1200 => libc::B1200, 2400 => libc::B2400, 4800 => libc::B4800, 9600 => libc::B9600, 19200 => libc::B19200, 38400 => libc::B38400, 57600 => libc::B57600, 115200 => libc::B115200, 230400 => libc::B230400, #[cfg(target_os = "linux")] 460800 => libc::B460800, #[cfg(target_os = "linux")] 500000 => libc::B500000, #[cfg(target_os = "linux")] 921600 => libc::B921600, #[cfg(target_os = "linux")] 1000000 => libc::B1000000, #[cfg(target_os = "linux")] 1500000 => libc::B1500000, #[cfg(target_os = "linux")] 2000000 => libc::B2000000, _ => return Err("Порт не приймає таку швидкість.".into()) };
    unsafe { let mut t: libc::termios = std::mem::zeroed(); if libc::tcgetattr(f.as_raw_fd(), &mut t) != 0 { return Err(format!("{port} не послідовний порт.")); } libc::cfmakeraw(&mut t); t.c_cflag |= libc::CLOCAL | libc::CREAD; t.c_cflag &= !(libc::CRTSCTS | libc::CSTOPB | libc::HUPCL); libc::cfsetspeed(&mut t, b); if libc::tcsetattr(f.as_raw_fd(), libc::TCSANOW, &t) != 0 { return Err("Порт не приймає таку швидкість.".into()); } }
    Ok(f)
}
fn said(port: &str, e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => format!("Порту {port} немає. Під'єднайте пристрій."),
        std::io::ErrorKind::PermissionDenied if cfg!(windows) => format!("Порт {port} зайнятий іншою програмою."),
        std::io::ErrorKind::PermissionDenied => format!("Немає доступу до {port}. Додайте себе до групи dialout: sudo usermod -aG dialout $USER, потім увійдіть у систему знову."),
        _ => format!("Порт {port} не відкрився: {e}"),
    }
}
fn send(f: &mut std::fs::File, s: &str) -> std::io::Result<()> {
    let b = format!("{s}\r\n").into_bytes(); let (mut i, t) = (0, Instant::now());
    while i < b.len() { match f.write(&b[i..]) { Ok(n) => i += n, Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && t.elapsed().as_secs() < 2 => std::thread::sleep(Duration::from_millis(5)), Err(e) => return Err(e) } } Ok(())
}
/// Слухає порт, доки людина не зупинить або не мине час: і те, й те звичайний кінець.
pub(crate) fn run(j: &Job, rx: &Receiver<Ctl>, on: &dyn Fn(Ev)) -> End {
    let baud = j.env.iter().find(|(k, _)| k == "KLATS_BAUD").and_then(|(_, v)| v.trim().parse().ok()).or(Some(j.baud).filter(|b| *b > 0)).unwrap_or(115_200);
    let mut f = match open(&j.host, baud) { Ok(f) => f, Err(e) => return End::Failed(e) };
    on(Ev::Out(tf("[{}, {} бод. Зупиніть, коли досить]\n", &[&j.host, &baud]).into_bytes()));
    let mut b = [0u8; 4096]; let t0 = Instant::now(); let gone = || End::Failed("Порт зник: пристрій від'єднано або він перезапустився.".into());
    let mut lines: std::collections::VecDeque<String> = j.code.lines().map(str::trim_end).filter(|l| !l.is_empty()).map(String::from).collect(); let mut last = Instant::now();
    loop {
        match f.read(&mut b) {
            Ok(0) => if cfg!(unix) { return gone(); },
            Ok(n) => { on(Ev::Out(b[..n].to_vec())); }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted) => std::thread::sleep(Duration::from_millis(15)),
            Err(_) => return gone(),
        }
        // Команди з коду йдуть із паузою: плата має встигнути відповісти.
        if last.elapsed().as_millis() > 400 { if let Some(l) = lines.pop_front() { on(Ev::Out(format!("» {l}\n").into_bytes())); if send(&mut f, &l).is_err() { return gone(); } last = Instant::now(); } }
        match rx.try_recv() {
            Ok(Ctl::Stop) => return End::Code(0),
            Ok(Ctl::Input(s)) => { on(Ev::Out(format!("» {s}\n").into_bytes())); if send(&mut f, &s).is_err() { return gone(); } }
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => {}
        }
        if j.timeout > 0 && t0.elapsed().as_secs() >= j.timeout { return End::Code(0); }
    }
}

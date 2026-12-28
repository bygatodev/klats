//! Вхід паролем із вікна, sudo на пристрої, копії з правами root, послідовний порт. Створює тимчасового користувача, тому лише на прохання: KLATS_TEST_ROOT=1 від root.
#![cfg(target_os = "linux")]
use klats_core::{device::{self, Device, Found}, live::{Live, St}, run::Via, store::Store, task::Task};
use std::io::{Read, Write};
use std::os::{fd::FromRawFd, unix::fs::{MetadataExt, PermissionsExt}};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
fn wait(l: &mut Live, secs: u64) { let t = Instant::now(); while l.running() || l.bringing().is_some() { l.poll(); assert!(t.elapsed().as_secs() < secs, "завис: {}", l.runs[0].text()); std::thread::sleep(Duration::from_millis(10)); } }
fn sh(s: &str) -> bool { Command::new("sh").args(["-c", s]).stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap().success() }

#[test]
fn serial_port() {
    let d = std::env::temp_dir().join(format!("kq-{}", klats_core::random().unwrap())); let st = Store::open(&d).unwrap();
    let (mut m, mut s) = (0, 0); let mut name = [0u8; 64]; let r = unsafe { extern "C" { fn openpty(a: *mut i32, b: *mut i32, c: *mut u8, d: *const u8, e: *const u8) -> i32; } openpty(&mut m, &mut s, name.as_mut_ptr(), std::ptr::null(), std::ptr::null()) }; assert_eq!(r, 0);
    let port = String::from_utf8(name.iter().take_while(|c| **c != 0).copied().collect()).unwrap(); let mut far = unsafe { std::fs::File::from_raw_fd(m) };
    // Плата: вітається, а на кожен рядок відповідає великими літерами.
    let mut w = far.try_clone().unwrap(); std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(300)); let _ = w.write_all("Привіт від плати\r\n".as_bytes()); });
    std::thread::spawn(move || { let mut b = [0u8; 256]; let mut l = vec![]; while let Ok(n) = far.read(&mut b) { for c in &b[..n] { if *c == b'\n' { let t = String::from_utf8_lossy(&l).trim().to_uppercase(); l.clear(); let _ = far.write_all(format!("OK {t}\r\n").as_bytes()); } else { l.push(*c); } } } });
    let mut l = Live::new(&st, Task::parse("s", "toml", format!("[[step]]\nshell='serial'\nhost='{port}'\nbaud=9600\ncode='at+ver'").as_bytes()).unwrap(), Via::Console, Arc::new(|| {}), false); l.run(0).unwrap();
    let see = |l: &mut Live, x: &str| { let t = Instant::now(); while !l.runs[0].text().contains(x) { l.poll(); assert!(t.elapsed().as_secs() < 5, "{x}: {}", l.runs[0].text()); std::thread::sleep(Duration::from_millis(10)); } };
    see(&mut l, "Привіт від плати"); see(&mut l, "OK AT+VER"); l.runs[0].input("led on"); see(&mut l, "OK LED ON"); l.stop(); wait(&mut l, 5); assert_eq!(l.runs[0].st, St::Ok);
    let mut l = Live::new(&st, Task::parse("t", "toml", format!("[[step]]\nshell='serial'\nhost='{port}'\ntimeout=1").as_bytes()).unwrap(), Via::Console, Arc::new(|| {}), false); l.run(0).unwrap(); wait(&mut l, 5); assert_eq!(l.runs[0].st, St::Ok);
    let mut l = Live::new(&st, Task::parse("u", "toml", b"[[step]]\nshell='serial'\nhost='/dev/ttyUSB97'").unwrap(), Via::Console, Arc::new(|| {}), false); l.run(0).unwrap(); wait(&mut l, 5); assert!(l.runs[0].why.contains("немає")); let _ = std::fs::remove_dir_all(d);
}

#[test]
fn sudo_and_copies() {
    if std::env::var_os("KLATS_TEST_ROOT").is_none() || unsafe { extern "C" { fn getuid() -> u32; } getuid() } != 0 { eprintln!("пропущено: потрібні KLATS_TEST_ROOT=1 і root"); return; }
    let u = "klatstest"; let _ = sh(&format!("userdel -r {u}; rm -f /etc/sudoers.d/{u}")); assert!(sh(&format!("useradd -m -s /bin/bash {u} && echo '{u}:па роль$1' | chpasswd && echo '{u} ALL=(ALL) ALL' > /etc/sudoers.d/{u} && chmod 440 /etc/sudoers.d/{u}")));
    struct End(Vec<std::process::Child>); impl Drop for End { fn drop(&mut self) { for c in &mut self.0 { let _ = c.kill(); let _ = c.wait(); } sh("pkill -u klatstest; sleep .3; userdel -r klatstest; rm -rf /etc/sudoers.d/klatstest /etc/klats-test"); } }
    let d = std::env::temp_dir().join(format!("kp-{}", klats_core::random().unwrap())); std::fs::create_dir_all(&d).unwrap(); std::env::set_var("KLATS_CONFIG", d.join("cfg")); let say = d.join("say"); std::fs::write(&say, "#!/bin/sh\nprintf '%s\\n' \"$KLATS_SAY\"\n").unwrap(); std::fs::set_permissions(&say, std::fs::Permissions::from_mode(0o755)).unwrap(); std::env::set_var("KLATS_TEST_SAY", &say);
    let _ = std::fs::create_dir_all("/run/sshd"); assert!(sh(&format!("ssh-keygen -q -t ed25519 -N '' -f {}/host", d.display()))); let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    std::fs::write(d.join("conf"), format!("Port {port}\nListenAddress 127.0.0.1\nHostKey {}/host\nPidFile none\nUsePAM no\nPasswordAuthentication yes\n", d.display())).unwrap();
    let _end = End(vec![Command::new("/usr/sbin/sshd").args(["-D", "-f"]).arg(d.join("conf")).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()]); std::thread::sleep(Duration::from_millis(600));
    let Found::Locked(v) = device::probe(Device { name: "ПК".into(), user: u.into(), host: "127.0.0.1".into(), port, ..Device::new().unwrap() }).unwrap() else { panic!() };
    assert!(device::login(&v, "не той").unwrap_err().contains("пароль")); device::login(&v, "па роль$1").unwrap(); let Found::Ready(v) = device::probe(v).unwrap() else { panic!() }; assert!(v.asks_sudo()); device::put(v).unwrap();
    let st = Store::open(&d.join("Klats")).unwrap(); let n = std::cell::Cell::new(0);
    let run = |more: &str, code: &str, pass: &str| { n.set(n.get() + 1); let mut l = Live::new(&st, Task::parse(&format!("t{}", n.get()), "toml", format!("[[ask]]\nid='x'\ndefault='зна $чення'\n[[step]]\ndevice='ПК'\nadmin=true\n{more}\ncode='''\n{code}\n'''").as_bytes()).unwrap(), Via::Console, Arc::new(|| {}), false); assert_eq!(l.locks(), [0]); l.keys[0].1 = pass.into(); l.run(0).unwrap(); wait(&mut l, 30); l };
    let l = run("", "id -u; echo \"$KLATS_X\"; echo 'па роль$1'; exit 3", "па роль$1"); assert_eq!((l.runs[0].st, l.runs[0].exit, l.runs[0].text().as_str()), (St::Failed, Some(3), "0\nзна $чення\n•••••\n"));
    let l = run("", "touch /etc/klats-bad", "ні"); assert!(l.runs[0].st == St::Error && l.runs[0].why.contains("sudo") && !std::path::Path::new("/etc/klats-bad").exists(), "{} {}", l.runs[0].why, l.runs[0].text());
    // Копія чужих файлів зберігає власника й права, повернення теж.
    std::fs::create_dir_all("/etc/klats-test/під тека").unwrap(); let f = "/etc/klats-test/під тека/а.conf"; std::fs::write(f, "добре").unwrap(); std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o600)).unwrap();
    let mut l = run("backup=['/etc/klats-test','/etc/klats-нема']", "echo зіпсовано > '/etc/klats-test/під тека/а.conf'; chmod 644 '/etc/klats-test/під тека/а.conf'; chown klatstest '/etc/klats-test/під тека/а.conf'", "па роль$1"); assert_eq!(l.runs[0].st, St::Ok, "{} {}", l.runs[0].why, l.runs[0].text());
    assert!(std::fs::read_to_string(f).unwrap().contains("зіпс") && l.runs[0].copy.is_some()); assert_eq!(l.restore(0).unwrap(), None); wait(&mut l, 20); assert!(l.trouble.is_none(), "{:?}", l.trouble); let m = std::fs::metadata(f).unwrap(); assert_eq!((std::fs::read_to_string(f).unwrap().as_str(), m.uid(), m.mode() & 0o777), ("добре", 0, 0o600)); assert!(l.runs[0].copy.is_none());
    let l = run("backup=['~/x']", "echo ні > /etc/klats-test/ні", "па роль$1"); assert!(l.runs[0].st == St::Error && !std::path::Path::new("/etc/klats-test/ні").exists());
    // «Зупинити» зупиняє й те, що працює від root.
    let mut l = Live::new(&st, Task::parse("stop", "toml", "[[step]]\ndevice='ПК'\nadmin=true\ncode='echo $$; sleep 987'".as_bytes()).unwrap(), Via::Console, Arc::new(|| {}), false); l.keys[0].1 = "па роль$1".into(); l.run(0).unwrap(); let t = Instant::now(); while l.runs[0].text().trim().is_empty() { assert!(t.elapsed().as_secs() < 10); std::thread::sleep(Duration::from_millis(20)); } assert!(sh("pgrep -fx 'sleep 987'")); l.stop(); wait(&mut l, 10); std::thread::sleep(Duration::from_millis(3000)); assert!(!sh("pgrep -fx 'sleep 987'"), "sleep живе");
    // sudo без пароля: рядок із паролем не стає командою.
    std::fs::write("/etc/sudoers.d/klatstest", "klatstest ALL=(ALL) NOPASSWD: ALL\n").unwrap(); let l = run("", "id -u", "touch /etc/klats-bad"); assert_eq!((l.runs[0].text().as_str(), std::path::Path::new("/etc/klats-bad").exists()), ("0\n", false)); let _ = std::fs::remove_dir_all(d);
}

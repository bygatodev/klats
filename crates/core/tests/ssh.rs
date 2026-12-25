//! Пристрої на справжньому sshd: піднімається тут же на випадковому порту. Без sshd перевірка пропускається.
#![cfg(unix)]
use klats_core::{device::{self, Device, Found}, live::{Live, St}, run::Via, store::Store, task::Task};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Server(Child, PathBuf);
impl Drop for Server { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); let _ = std::fs::remove_dir_all(&self.1); } }
fn serve(d: &Path, port: u16) -> Child {
    let c = d.join("sshd_config");
    std::fs::write(&c, format!("Port {port}\nListenAddress 127.0.0.1\nHostKey {0}/host\nAuthorizedKeysFile {0}/auth\nPidFile none\nStrictModes no\nUsePAM no\nPasswordAuthentication no\nKbdInteractiveAuthentication no\n", d.display())).unwrap();
    Command::new("/usr/sbin/sshd").args(["-D", "-e", "-f"]).arg(&c).stdout(Stdio::null()).stderr(std::fs::File::create(d.join("log")).unwrap()).spawn().unwrap()
}
fn host_key(d: &Path) { let _ = std::fs::remove_file(d.join("host")); assert!(Command::new("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-f"]).arg(d.join("host")).status().unwrap().success()); }
fn wait(l: &mut Live, secs: u64) { let t = Instant::now(); while l.running() { l.poll(); assert!(t.elapsed().as_secs() < secs, "завис: {}", l.runs[0].text()); std::thread::sleep(Duration::from_millis(10)); } }
fn alive(pid: &str) -> bool { std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| !s.contains(") Z")) }
fn dies(pid: &str) { let t = Instant::now(); while alive(pid) { assert!(t.elapsed().as_secs() < 6, "процес {pid} живий"); std::thread::sleep(Duration::from_millis(50)); } }

#[test]
fn over_ssh() {
    if !Path::new("/usr/sbin/sshd").exists() { eprintln!("немає sshd, пропущено"); return; }
    let d = std::env::temp_dir().join(format!("ks {}", klats_core::random().unwrap())); std::fs::create_dir_all(&d).unwrap();
    std::env::set_var("KLATS_CONFIG", d.join("налаштування 100%"));
    let _ = std::fs::create_dir_all("/run/sshd"); // Потрібна sshd, коли він працює від root.
    host_key(&d); std::fs::write(d.join("auth"), "").unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    // У теці з пробілом sshd налаштувань не прочитає, тому коротке посилання.
    let s = std::env::temp_dir().join(format!("ks-{port}")); std::os::unix::fs::symlink(&d, &s).unwrap(); let mut srv = Server(serve(&s, port), d.clone());
    let t = Instant::now(); while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() { assert!(t.elapsed().as_secs() < 10); std::thread::sleep(Duration::from_millis(50)); }
    let user = String::from_utf8(Command::new("id").arg("-un").output().unwrap().stdout).unwrap().trim().to_string();
    let base = Device { name: "Сервер".into(), user, host: "127.0.0.1".into(), port, ..Device::new().unwrap() };

    // Ключа ще не приймають: пристрій озвався, відбиток збігається з тим, що каже ssh-keygen.
    let Found::Locked(dev) = device::probe(base.clone()).unwrap() else { panic!("мав просити ключ") };
    let own = String::from_utf8(Command::new("ssh-keygen").arg("-lf").arg(d.join("host.pub")).output().unwrap().stdout).unwrap(); assert!(own.contains(&device::print(&dev.key)), "{own}");
    std::fs::write(d.join("auth"), device::public_key().unwrap() + "\n").unwrap();
    let Found::Ready(dev) = device::probe(dev).unwrap() else { panic!("мав прийняти ключ") };
    assert!(dev.shell == "bash" && !dev.system.is_empty(), "{dev:?}"); device::put(dev.clone()).unwrap();
    assert!(device::put(Device { id: "інший".into(), name: "сервер ".trim().into(), ..dev.clone() }).is_err());
    assert!(!device::list().to_string().contains("127.0.0.1"), "адреси Claude не бачить");

    let st = Store::open(&d.join("Klats")).unwrap(); let mut n = 0;
    let mut task = |code: &str, more: &str| { n += 1; Live::new(&st, Task::parse(&format!("t{n}"), "toml", format!("{more}\n[[step]]\ndevice='сервер'\ncode='''\n{code}\n'''").replace("@STEP", "").as_bytes()).unwrap(), Via::Console, Arc::new(|| {}), false) };
    for shell in ["bash", "sh"] {
        device::put(Device { shell: shell.into(), ..dev.clone() }).unwrap();
        let mut run = |code: &str| { let mut l = task(code, "[[ask]]\nid='x'\ndefault=\"a'б $HOME\"\n[[ask]]\nid='p'\nkind='secret'\noptional=true"); l.values[1] = "таємно".into(); let t = Instant::now(); l.run(0).unwrap(); wait(&mut l, 20); (l.runs[0].st, l.runs[0].exit, l.runs[0].text(), t.elapsed()) };
        let r = run("echo \"$KLATS_X\"; echo err >&2; echo \"$KLATS_P\"; printf кінець; exit 3"); assert_eq!((r.0, r.1, r.2.as_str()), (St::Failed, Some(3), "a'б $HOME\nerr\n•••••\nкінець"), "{shell}");
        // Команди не з'їдають решти коду, а незакрита лапка не чекає вічно.
        assert_eq!(run("cat; echo далі\ncat <<Z\n'док\nZ\n# кінець").2, "далі\n'док\n", "{shell}"); let r = run("echo \"незакрито"); assert!(r.0 == St::Failed && r.3.as_secs() < 5, "{shell} {r:?}"); assert_eq!(run("true").0, St::Ok);
        // Фоновий процес не тримає крок і живе далі.
        let r = run("sleep 25 >/dev/null 2>&1 & echo $!"); assert!(r.0 == St::Ok && r.3.as_secs() < 5, "{r:?}"); assert!(alive(r.2.trim())); unsafe { libc_kill(r.2.trim()) }
        let r = run("sleep 20 & echo ok"); assert!(r.0 == St::Ok && r.2 == "ok\n" && r.3.as_secs() < 6, "{r:?}");
        let t = Instant::now(); let r = run("i=0; while [ $i -lt 200 ]; do head -c 200000 /dev/zero | tr '\\0' 'x' | fold -w 99; i=$((i+1)); done; echo готово"); assert!(r.0 == St::Ok && r.2.ends_with("готово\n")); eprintln!("{shell}: 40 МБ за {:?}", t.elapsed());
        // «Зупинити» зупиняє й сам пристрій, з дочірніми процесами.
        let mut l = task("sleep 300 & echo $!; sleep 300", ""); l.run(0).unwrap(); let t = Instant::now(); while l.runs[0].text().trim().is_empty() { assert!(t.elapsed().as_secs() < 10); std::thread::sleep(Duration::from_millis(20)); }
        let pid = l.runs[0].text().trim().to_string(); assert!(alive(&pid)); l.stop(); wait(&mut l, 10); assert_eq!(l.runs[0].st, St::Stopped); dies(&pid);
        // Зв'язок обірвався посеред роботи.
        let mut l = task("echo $$; sleep 300", ""); l.run(0).unwrap(); let t = Instant::now(); while l.runs[0].text().trim().is_empty() { assert!(t.elapsed().as_secs() < 10); std::thread::sleep(Duration::from_millis(20)); }
        let pid = Command::new("pgrep").args(["-nx", "sleep"]).output().unwrap(); let pid = String::from_utf8(pid.stdout).unwrap().trim().to_string();
        for c in String::from_utf8(Command::new("pgrep").args(["-P", &srv.0.id().to_string()]).output().unwrap().stdout).unwrap().lines() { unsafe { libc_kill(c) } }
        wait(&mut l, 15); assert!(l.runs[0].st == St::Error && l.runs[0].why.contains("обірвався"), "{shell} {} {}", l.runs[0].why, l.runs[0].text()); dies(&pid);
    }
    device::put(dev.clone()).unwrap();
    let mut l = task("pwd", ""); l.task.steps[0].cwd = "/usr/lib".into(); l.run(0).unwrap(); wait(&mut l, 10); assert_eq!(l.runs[0].text(), "/usr/lib\n");
    let mut l = task("pwd", ""); l.task.steps[0].cwd = "/нема 'такої".into(); l.run(0).unwrap(); wait(&mut l, 10); assert_eq!((l.runs[0].st, l.runs[0].exit), (St::Failed, Some(1)), "{}", l.runs[0].text());
    let mut l = task(&"echo рядок >/dev/null\n".repeat(12_000), ""); l.run(0).unwrap(); wait(&mut l, 20); assert_eq!(l.runs[0].st, St::Ok, "великий код");
    let mut l = task("sleep 30", ""); l.task.steps[0].timeout = 1; l.run(0).unwrap(); wait(&mut l, 10); assert_eq!(l.runs[0].st, St::Timeout);
    // За тією самою адресою інший пристрій: код туди не йде.
    let _ = srv.0.kill(); let _ = srv.0.wait(); host_key(&d); srv.0 = serve(&s, port); std::thread::sleep(Duration::from_millis(400));
    let mark = d.join("прийшло"); let mut l = task(&format!("touch '{}'", mark.display()), ""); l.run(0).unwrap(); wait(&mut l, 15);
    assert!(l.runs[0].st == St::Error && l.runs[0].why.contains("інший ключ") && !mark.exists(), "{} {}", l.runs[0].why, l.runs[0].text()); assert!(device::probe(dev.clone()).is_err());
    let _ = srv.0.kill(); let _ = srv.0.wait(); assert!(device::probe(dev.clone()).unwrap_err().contains("вимкнено"));
    device::remove(&dev.id).unwrap(); assert!(task("true", "").run(0).unwrap_err().contains("немає у списку"));
    // Пошкоджений список не стирається мовчки.
    std::fs::write(d.join("налаштування 100%/devices.json"), "{").unwrap(); assert!(device::put(dev).is_err());
    let _ = std::fs::remove_file(s);
}
unsafe fn libc_kill(p: &str) { let _ = Command::new("kill").arg(p).status(); }

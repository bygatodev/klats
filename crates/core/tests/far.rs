//! Комп'ютер із Windows (PowerShell) і телефон по кабелю (adb) на замінниках: справжній sshd, pwsh замість powershell.exe, sh замість телефона.
#![cfg(unix)]
use klats_core::{device::{self, Device, Found}, live::{Live, St}, run::Via, store::Store, task::Task};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn tool(p: &Path, s: &str) { std::fs::write(p, s).unwrap(); std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap(); }
fn wait(l: &mut Live, secs: u64) { let t = Instant::now(); while l.running() { l.poll(); assert!(t.elapsed().as_secs() < secs, "завис: {}", l.runs[0].text()); std::thread::sleep(Duration::from_millis(10)); } }

#[test]
fn windows_and_phone() {
    let d = std::env::temp_dir().join(format!("kf-{}", klats_core::random().unwrap())); let bin = d.join("bin"); std::fs::create_dir_all(&bin).unwrap(); let home = d.join("дім"); std::fs::create_dir_all(&home).unwrap();
    std::env::set_var("KLATS_CONFIG", d.join("cfg")); let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()); std::env::set_var("PATH", &path);
    let st = Store::open(&d.join("Klats")).unwrap(); let n = std::cell::Cell::new(0);
    let task = |dev: &str, more: &str, code: &str| { n.set(n.get() + 1); Live::new(&st, Task::parse(&format!("t{}", n.get()), "toml", format!("[[ask]]\nid='x'\ndefault=\"a'б $HOME\"\n[[step]]\ndevice='{dev}'\n{more}\ncode='''\n{code}\n'''").as_bytes()).unwrap(), Via::Console, Arc::new(|| {}), false) };
    let bytes: Vec<u8> = (0..700_001u32).map(|i| (i * 7 % 256) as u8).collect();

    // Телефон: adb передає команду оболонці, як це робить справжній.
    tool(&bin.join("adb"), &format!("#!/bin/bash\nif [ \"$1\" = devices ]; then printf 'List of devices attached\\nSER1 device product:x model:Pixel_4\\nSER2 unauthorized\\n'; exit; fi\n[ \"$2\" = SER1 ] || {{ echo \"error: device '$2' not found\" >&2; exit 1; }}\nexport HOME='{}'; T=\"$HOME/tmp\"; mkdir -p \"$T\"\nif [ \"$3\" = push ]; then cp \"$4\" \"${{5/\\/data\\/local\\/tmp/$T}}\"; exit; fi\nif [ \"$3\" = pull ]; then cp \"${{4/\\/data\\/local\\/tmp/$T}}\" \"$5\"; exit; fi\nshift 4; cd /; C=\"${{*//\\/data\\/local\\/tmp/\\'$T\\'}}\"; [ -e \"$HOME/crlf\" ] || exec sh -c \"$C\"\nset -o pipefail; perl -e '$|=1; while(sysread(STDIN,$b,65536)){{ if($b=~s/\\x1a.*//s){{print $b; last}} $b=~s/\\r\\n/\\n/g; print $b }}' | sh -c \"$C\" | perl -pe 's/\\n/\\r\\n/'\n", home.display()));
    let v = klats_core::far::phones().unwrap(); assert!(v.len() == 2 && v[0].ready && !v[1].ready && v[0].model == "Pixel 4");
    let phone = Device { name: "Pixel 4".into(), user: "shell".into(), host: "SER1".into(), via: "adb".into(), ..Device::new().unwrap() };
    let Found::Ready(phone) = device::probe(phone).unwrap() else { panic!() }; device::put(phone.clone()).unwrap();
    assert!(device::probe(Device { host: "SER9".into(), ..phone.clone() }).unwrap_err().contains("Телефона немає")); assert!(device::put(Device { host: "a;b".into(), ..phone }).is_err());
    let mut l = task("pixel 4", "", "echo \"$KLATS_X\"; echo err >&2; exit 3"); l.run(0).unwrap(); wait(&mut l, 20); assert_eq!((l.runs[0].st, l.runs[0].exit, l.runs[0].text().as_str()), (St::Failed, Some(3), "a'б $HOME\nerr\n"));
    std::fs::create_dir_all(st.files("t2")).unwrap(); std::fs::write(st.files("t2").join("я 1.bin"), &bytes).unwrap();
    let mut l = task("pixel 4", "upload=[{from='я 1.bin',to='~/нова тека/'}]\ndownload=[{from=\"~/нова тека/б'к.bin\"},{from='~/нова тека/я 1.bin',to='sub/'}]", "cp \"$HOME/нова тека/я 1.bin\" \"$HOME/нова тека/б'к.bin\"");
    l.run(0).unwrap(); wait(&mut l, 20); assert_eq!(l.runs[0].st, St::Ok, "{} {}", l.runs[0].why, l.runs[0].text()); assert_eq!(std::fs::read(st.files("t2").join("б'к.bin")).unwrap(), bytes); assert_eq!(std::fs::read(st.files("t2").join("sub/я 1.bin")).unwrap(), bytes); assert!(l.runs[0].text().contains("700 КБ"));
    // Чужий файл на цьому комп'ютері не перезаписується, недописаний не лишається.
    let own = d.join("own.txt"); std::fs::write(&own, "моє").unwrap(); let mut l = task("pixel 4", &format!("download=[{{from='~/нова тека/я 1.bin',to='{}'}}]", own.display()), ""); l.run(0).unwrap(); wait(&mut l, 20); assert!(l.runs[0].st == St::Error && l.runs[0].why.contains("уже є") && std::fs::read_to_string(&own).unwrap() == "моє");
    let mut l = task("pixel 4", "download=[{from='/нема'}]", ""); l.run(0).unwrap(); wait(&mut l, 20); assert!(l.runs[0].st == St::Error && !st.files("t4").join("нема").exists() && !st.files("t4").join("нема.klats-part").exists(), "{}", l.runs[0].why);
    // adb у Windows псує все, що не текст, в обидва боки: файли й копії мають лишитися цілими, код завершення теж.
    std::fs::write(home.join("crlf"), "").unwrap(); let mut l = task("pixel 4", &format!("backup=['~/нова тека']\nupload=[{{from='{}',to='~/туди.bin'}}]\ndownload=[{{from='~/нова тека/я 1.bin'}}]", st.files("t2").join("я 1.bin").display()), "echo зіпсовано > \"$HOME/нова тека/б'к.bin\""); l.run(0).unwrap(); wait(&mut l, 20);
    assert_eq!(l.runs[0].st, St::Ok, "{} {}", l.runs[0].why, l.runs[0].text()); assert!(std::fs::read(st.files(&l.task.id).join("я 1.bin")).unwrap() == bytes && std::fs::read(home.join("туди.bin")).unwrap() == bytes);
    assert_eq!(l.restore(0).unwrap(), None); let t = Instant::now(); while l.bringing().is_some() { l.poll(); assert!(t.elapsed().as_secs() < 20); std::thread::sleep(Duration::from_millis(20)); } assert!(l.trouble.is_none(), "{:?}", l.trouble); assert!(std::fs::read(home.join("нова тека/б'к.bin")).unwrap() == bytes);
    let mut l = task("pixel 4", "download=[{from='/нема'}]", ""); l.run(0).unwrap(); wait(&mut l, 20); assert!(l.runs[0].st == St::Error && l.runs[0].why.contains("No such") && std::fs::read_dir(st.files(&l.task.id)).map_or(0, |d| d.count()) == 0, "{}", l.runs[0].why);
    std::fs::remove_file(home.join("crlf")).unwrap(); assert_eq!(std::fs::read_dir(home.join("tmp")).unwrap().count(), 0, "тимчасове на телефоні лишилося");

    let Some(ps) = ["pwsh"].iter().find_map(|p| klats_core::run::find(p)).filter(|_| Path::new("/usr/sbin/sshd").exists()) else { eprintln!("немає pwsh або sshd, Windows пропущено"); return };
    tool(&bin.join("powershell.exe"), &format!("#!/bin/sh\nexec '{}' \"$@\"\n", ps.display())); let _ = std::fs::create_dir_all("/run/sshd");
    assert!(Command::new("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-f"]).arg(d.join("host")).status().unwrap().success()); std::fs::write(d.join("auth"), "").unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port(); let c = d.join("sshd_config");
    std::fs::write(&c, format!("Port {port}\nListenAddress 127.0.0.1\nVersionAddendum for_Windows_9.5\nHostKey {0}/host\nAuthorizedKeysFile {0}/auth\nPidFile none\nStrictModes no\nUsePAM no\nPasswordAuthentication no\nKbdInteractiveAuthentication no\nSetEnv PATH={path} HOME={1} KLATS_CONFIG=x\n", d.display(), home.display())).unwrap();
    let mut srv = Command::new("/usr/sbin/sshd").args(["-D", "-e", "-f"]).arg(&c).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let t = Instant::now(); while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() { assert!(t.elapsed().as_secs() < 10); std::thread::sleep(Duration::from_millis(50)); }
    let user = String::from_utf8(Command::new("id").arg("-un").output().unwrap().stdout).unwrap().trim().to_string();
    let Found::Locked(w) = device::probe(Device { name: "ПК".into(), user, host: "127.0.0.1".into(), port, ..Device::new().unwrap() }).unwrap() else { panic!() };
    // Систему впізнано ще до входу: команда дозволу вже для Windows.
    assert!(w.sh() == "powershell" && device::invite(&w).unwrap().contains("administrators_authorized_keys")); std::fs::write(d.join("auth"), device::public_key().unwrap() + "\n").unwrap();
    let Found::Ready(w) = device::probe(w).unwrap() else { panic!() }; assert_eq!((w.sh(), w.system.as_str()), ("powershell", "Windows")); device::put(w).unwrap();
    let run = |more: &str, code: &str| { let mut l = task("пк", more, code); let t = Instant::now(); l.run(0).unwrap(); wait(&mut l, 60); (l.runs[0].st, l.runs[0].exit, l.runs[0].text(), t.elapsed().as_secs(), l.task.id.clone(), l.runs[0].why.clone()) };
    let r = run("", "\"$env:KLATS_X\"; Write-Host \"це 'ї' `\"x`\"\"; exit 5"); assert_eq!((r.0, r.1, r.2.as_str()), (St::Failed, Some(5), "a'б $HOME\nце 'ї' \"x\"\n"), "{r:?}");
    assert_eq!(run("", "'ok'").0, St::Ok); assert_eq!(run("", "throw 'бум'").0, St::Failed); assert_eq!(run("", "\"незакрито").0, St::Failed);
    let r = run("cwd='/usr/lib'", "(Get-Location).Path"); assert_eq!(r.2, "/usr/lib\n"); let r = run("cwd='/нема'", "'x'"); assert!(r.0 == St::Failed && !r.2.contains("\nx"), "{r:?}");
    let r = run("", &"$null = 'довгий рядок коду'\n".repeat(9000)); assert_eq!(r.0, St::Ok, "{r:?}");
    let r = run("", "1..20000 | % { \"рядок $_ xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\" }"); assert!(r.0 == St::Ok && r.2.ends_with("рядок 20000 xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n"));
    let r = run("timeout=6", "Start-Sleep 90"); assert!(r.0 == St::Timeout && r.3 < 12);
    // «Зупинити» і зниклий зв'язок зупиняють код і на тому боці.
    let mark = d.join("жив"); let mut l = task("пк", "", &format!("'go'; 1..60 | % {{ Set-Content '{}' $_; Start-Sleep -Milliseconds 300 }}", mark.display())); l.run(0).unwrap(); let t = Instant::now(); while !mark.exists() { assert!(t.elapsed().as_secs() < 20); std::thread::sleep(Duration::from_millis(50)); }
    l.stop(); wait(&mut l, 10); std::thread::sleep(Duration::from_millis(1500)); let a = std::fs::read(&mark).unwrap(); std::thread::sleep(Duration::from_millis(1200)); assert_eq!(a, std::fs::read(&mark).unwrap(), "код живе після зупинки");
    let src = d.join("файл з дому.bin"); std::fs::write(&src, &bytes).unwrap(); let r = run(&format!("upload=[{{from='{}',to='~/тека/'}}]\ndownload=[{{from='~/тека/копія.bin'}}]", src.display()), "Copy-Item (Join-Path $HOME 'тека/файл з дому.bin') (Join-Path $HOME 'тека/копія.bin')");
    assert_eq!(r.0, St::Ok, "{r:?}"); assert_eq!(std::fs::read(st.files(&r.4).join("копія.bin")).unwrap(), bytes);
    // Копія перед кроком і повернення: файл лишається на своєму місці, новий не зникає.
    let f = home.join("тека/ї.conf"); std::fs::write(&f, "добре").unwrap(); let mut l = task("ПК", "backup=['~/тека','~/немає']", "Set-Content -LiteralPath (Join-Path $HOME 'тека/ї.conf') 'зіпсовано'; Set-Content -LiteralPath (Join-Path $HOME 'тека/новий') 'x'"); l.run(0).unwrap(); wait(&mut l, 60);
    assert_eq!(l.runs[0].st, St::Ok, "{} {}", l.runs[0].why, l.runs[0].text()); assert!(std::fs::read_to_string(&f).unwrap().contains("зіпс")); assert_eq!(l.restore(0).unwrap(), None); let t = Instant::now(); while l.bringing().is_some() { l.poll(); assert!(t.elapsed().as_secs() < 30); std::thread::sleep(Duration::from_millis(20)); }
    assert!(l.trouble.is_none(), "{:?}", l.trouble); assert!(std::fs::read_to_string(&f).unwrap() == "добре" && home.join("тека/новий").exists() && std::fs::read(home.join("тека/копія.bin")).unwrap() == bytes);
    let r = run("backup=['відносний']", "'x'"); assert!(r.0 == St::Error && r.5.contains("повний шлях"), "{r:?}");
    let r = run("download=[{from='~/нема.txt'}]", ""); assert!(r.0 == St::Error && !st.files(&r.4).join("нема.txt").exists(), "{r:?}");
    let _ = srv.kill(); let _ = srv.wait(); let _ = std::fs::remove_dir_all(d);
}

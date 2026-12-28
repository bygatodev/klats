//! Спільна консоль: кілька кроків в одному процесі, тож змінні, функції й поточна тека зберігаються.
use crate::{run::{self, code, Ctl, End, Ev, Job, Temp, Tree}, task::Shell, Res};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{mpsc::{channel, Receiver, RecvTimeoutError}, Arc, Mutex};
use std::time::{Duration, Instant};

type Emit = Arc<dyn Fn(Ev) + Send + Sync>;
/// Куди зараз іде вивід і чи скінчився крок.
#[derive(Default)]
struct Sink { on: Option<Emit>, done: Option<i32>, eof: bool, tail: Vec<u8> }
struct Proc { child: Child, tree: Tree, stdin: Option<ChildStdin>, sink: Arc<Mutex<Sink>>, token: String, env: Vec<(String, String)>, dir: Temp, n: u32 }
impl Drop for Proc { fn drop(&mut self) { self.stdin = None; let t = Instant::now(); while t.elapsed() < Duration::from_millis(400) { if !matches!(self.child.try_wait(), Ok(None)) { return; } std::thread::sleep(Duration::from_millis(20)); } self.tree.kill(&mut self.child); } }
#[derive(Clone, Default)]
pub struct Session(Arc<Mutex<Option<Proc>>>);
pub fn fits(s: Shell) -> bool { matches!(s, Shell::Powershell | Shell::Pwsh | Shell::Bash | Shell::Sh) }

const PS: &str = "while($true){$KlatsL=[Console]::In.ReadLine();if($null -eq $KlatsL){break};$KlatsP=$KlatsL.Split([char]9);if($KlatsP.Count -lt 3 -or $KlatsP[0] -ne $env:KLATS_TOKEN){continue};$global:LASTEXITCODE=0;$KlatsK=$true;try{if($KlatsP[2]){Set-Location -LiteralPath $KlatsP[2] -ErrorAction Stop};. $KlatsP[1]|Out-Default;$KlatsK=$?}catch{$KlatsK=$false;Write-Host (($_|Out-String).Trim())};$KlatsR=if($LASTEXITCODE){$LASTEXITCODE}elseif($KlatsK){0}else{1};[Console]::Out.Write([string][char]30+$env:KLATS_TOKEN+' '+$KlatsR+[char]30);[Console]::Out.Flush()}";
const SH: &str = "T=\"$(printf '\\t')\"\nwhile IFS=\"$T\" read -r KLATS_T KLATS_S KLATS_D; do\n[ \"$KLATS_T\" = \"$KLATS_TOKEN\" ] || continue\nif [ -z \"$KLATS_D\" ] || cd \"$KLATS_D\"; then . \"$KLATS_S\"; KLATS_R=$?; else KLATS_R=1; fi\nprintf '\\036%s %s\\036' \"$KLATS_TOKEN\" \"$KLATS_R\"\ndone\n";

fn spawn(j: &Job) -> Res<Proc> {
    let exe = run::program(j.shell)?;
    let dir = Temp::new()?; let token = crate::random()?;
    let mut c = Command::new(exe); run::clean(&mut c);
    if matches!(j.shell, Shell::Powershell | Shell::Pwsh) { c.args(["-NoLogo", "-NoProfile", "-ExecutionPolicy", "Bypass", "-OutputFormat", "Text", "-Command", &format!("{}{PS}", run::PRELUDE)]); }
    else { let f = dir.0.join("loop.sh"); std::fs::write(&f, SH).map_err(|e| e.to_string())?; c.arg(f); }
    run::quiet(&mut c); c.envs(j.env.iter().map(|(k, v)| (k, v))).env("KLATS_TOKEN", &token);
    let d = if j.cwd.is_empty() { dirs::home_dir().filter(|d| d.is_dir()).unwrap_or_else(std::env::temp_dir) } else { PathBuf::from(&j.cwd) };
    if !d.is_dir() { return Err(format!("Немає теки {}", d.display())); }
    c.current_dir(d);
    let (mut pr, pw) = std::io::pipe().map_err(|e| e.to_string())?;
    c.stdin(Stdio::piped()).stdout(pw.try_clone().map_err(|e| e.to_string())?).stderr(pw);
    run::detach(&mut c);
    let mut child = c.spawn().map_err(|e| format!("Не вдалося запустити {}: {e}", j.shell.name()))?;
    drop(c);
    let tree = Tree::new(&child);
    let sink: Arc<Mutex<Sink>> = Default::default();
    let (s2, mark) = (sink.clone(), format!("\x1e{token} ").into_bytes());
    std::thread::spawn(move || {
        let mut b = vec![0u8; 16384];
        loop {
            let n = pr.read(&mut b).unwrap_or(0);
            let mut s = s2.lock().unwrap();
            if n == 0 { s.eof = true; let t = std::mem::take(&mut s.tail); if let (Some(on), false) = (&s.on, t.is_empty()) { on(Ev::Out(t)); } return; }
            s.tail.extend_from_slice(&b[..n]);
            // Мітка кінця кроку може прийти двома шматками, тому її початок лишається в запасі.
            if let Some(a) = s.tail.windows(mark.len()).position(|w| w == mark) {
                let rest = a + mark.len();
                if let Some(z) = s.tail[rest..].iter().position(|c| *c == 0x1e) {
                    let rc = String::from_utf8_lossy(&s.tail[rest..rest + z]).trim().parse().unwrap_or(1);
                    let out: Vec<u8> = s.tail.drain(..a).collect(); s.tail.drain(..mark.len() + z + 1);
                    if let (Some(on), false) = (&s.on, out.is_empty()) { on(Ev::Out(out)); }
                    s.done = Some(rc);
                }
            } else {
                let keep = s.tail.iter().rposition(|c| *c == 0x1e).filter(|i| mark.starts_with(&s.tail[*i..])).unwrap_or(s.tail.len());
                let out: Vec<u8> = s.tail.drain(..keep).collect();
                if let (Some(on), false) = (&s.on, out.is_empty()) { on(Ev::Out(out)); }
            }
        }
    });
    let stdin = child.stdin.take();
    Ok(Proc { child, tree, stdin, sink, token, env: j.env.clone(), dir, n: 0 })
}
impl Session {
    pub fn close(&self) { *self.0.lock().unwrap() = None; }
    /// Консоль жива, і наступний крок із такими значеннями піде саме в ній.
    pub fn alive(&self, env: &[(String, String)]) -> bool { self.0.lock().unwrap().as_mut().is_some_and(|p| p.env == env && matches!(p.child.try_wait(), Ok(None))) }
    pub fn step(&self, j: &Job, rx: &Receiver<Ctl>, on: Emit) -> End {
        let mut g = self.0.lock().unwrap();
        if g.as_mut().is_some_and(|p| p.env != j.env || !matches!(p.child.try_wait(), Ok(None))) { *g = None; }
        if g.is_none() { match spawn(j) { Ok(p) => *g = Some(p), Err(e) => return End::Failed(e) } }
        let p = g.as_mut().unwrap();
        p.n += 1;
        let ps = matches!(j.shell, Shell::Powershell | Shell::Pwsh);
        let f = p.dir.0.join(format!("step{}.{}", p.n, j.shell.ext()));
        let body = if ps { [b"\xef\xbb\xbf", j.code.replace('\n', "\r\n").as_bytes()].concat() } else { j.code.clone().into_bytes() };
        if let Err(e) = std::fs::write(&f, body) { return End::Failed(e.to_string()); }
        { let mut s = p.sink.lock().unwrap(); s.on = Some(on.clone()); s.done = None; }
        let nl = if cfg!(windows) { "\r\n" } else { "\n" };
        let (it, ir) = channel::<Vec<u8>>();
        let _ = it.send(format!("{}\t{}\t{}{nl}", p.token, f.display(), j.cwd).into_bytes());
        // Запис окремо, а канал повертається після кроку: процес живе далі.
        let mut pipe = p.stdin.take(); let (bt, back) = channel();
        std::thread::spawn(move || { while let Ok(b) = ir.recv() { let Some(w) = &mut pipe else { break }; if w.write_all(&b).and_then(|_| w.flush()).is_err() { break; } } let _ = bt.send(pipe); });
        let t0 = Instant::now();
        let mut over = false;
        let end = loop {
            match rx.recv_timeout(Duration::from_millis(30)) {
                Ok(Ctl::Stop) => { p.tree.kill(&mut p.child); over = true; break End::Stopped; }
                Ok(Ctl::Input(s)) => { let _ = it.send(format!("{s}{nl}").into_bytes()); }
                Err(RecvTimeoutError::Disconnected) => std::thread::sleep(Duration::from_millis(30)),
                Err(_) => {}
            }
            if let Some(rc) = p.sink.lock().unwrap().done.take() { break End::Code(rc); }
            if let Ok(Some(s)) = p.child.try_wait() {
                // exit у коді закриває консоль: наступний крок почнеться з нової.
                let t = Instant::now(); while !p.sink.lock().unwrap().eof && t.elapsed() < Duration::from_millis(1500) { std::thread::sleep(Duration::from_millis(20)); }
                over = true; break End::Code(p.sink.lock().unwrap().done.take().unwrap_or_else(|| code(s)));
            }
            if j.timeout > 0 && t0.elapsed().as_secs() >= j.timeout { p.tree.kill(&mut p.child); over = true; break End::Timeout; }
        };
        p.sink.lock().unwrap().on = None;
        drop(it);
        if !over { p.stdin = back.recv_timeout(Duration::from_secs(2)).ok().flatten(); over = p.stdin.is_none(); }
        if over { *g = None; }
        end
    }
}
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::task::Step;
    #[test]
    fn keeps_state() {
        for sh in [Shell::Bash, Shell::Sh, Shell::Pwsh] {
            if run::program(sh).is_err() { continue; }
            let ps = sh == Shell::Pwsh; let s = Session::default();
            let go = |code: &str, cwd: &str, input: Option<&str>, stop: bool| {
                let out = Arc::new(Mutex::new(crate::screen::Screen::default())); let o = out.clone(); let (tx, rx) = channel();
                if let Some(i) = input { tx.send(Ctl::Input(i.into())).unwrap(); }
                if stop { std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(700)); let _ = tx.send(Ctl::Stop); }); }
                let j = Job::new(&Step { shell: sh, cwd: cwd.into(), ..Default::default() }, code, vec![("KLATS_X".into(), "їж'ак".into())]);
                let e = s.step(&j, &rx, Arc::new(move |e| if let Ev::Out(b) = e { o.lock().unwrap().feed(&b); })); let t = out.lock().unwrap().text(); (e, t)
            };
            assert_eq!(go(if ps { "$a = 'раз'\nSet-Location /usr" } else { "a=раз\ncd /usr" }, "", None, false), (End::Code(0), "".into()), "{sh:?}");
            assert_eq!(go(if ps { "\"$a $PWD $env:KLATS_X\"" } else { "echo \"$a $PWD $KLATS_X\"" }, "", None, false), (End::Code(0), "раз /usr їж'ак\n".into()), "{sh:?}");
            assert_eq!(go(if ps { "(Get-Location).Path" } else { "printf \"$PWD\"" }, "/tmp", None, false).1.trim(), "/tmp");
            let r = go(if ps { "$b = Read-Host 'Хто'; \"<$b>\"" } else { "read -r b; echo \"<$b>\"" }, "", Some("Оля"), false); assert!(r.0 == End::Code(0) && r.1.ends_with("<Оля>\n"), "{r:?}");
            let r = go(if ps { "throw 'біда'" } else { "echo біда; false" }, "", None, false); assert!(r.0 == End::Code(1) && r.1.contains("біда"), "{sh:?} {r:?}");
            assert_eq!(go(if ps { "\"$a\"" } else { "echo $a" }, "", None, false).1, "раз\n");
            if ps { let r = go("Get-Process -Id $PID | Select-Object Id\nGet-Date | Select-Object Year\nif (", "", None, false); assert_eq!(r.0, End::Code(1)); let r = go("[pscustomobject]@{A=1;B=2}\n[pscustomobject]@{C=3}", "", None, false); assert!(r.0 == End::Code(0) && r.1.contains('1'), "{r:?}"); }
            assert_eq!(go("exit 7", "", None, false).0, End::Code(7));
            assert_eq!(go(if ps { "\"[$a]\"" } else { "echo \"[$a]\"" }, "", None, false).1, if ps { "[раз]\n" } else { "[]\n" });
            let t = Instant::now(); assert_eq!(go(if ps { "Start-Sleep 60" } else { "sleep 60" }, "", None, true).0, End::Stopped); assert!(t.elapsed().as_secs() < 6);
        }
    }
}

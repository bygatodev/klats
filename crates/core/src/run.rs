//! Запуск одного кроку. Код виконується саме той, що показано у вікні: він передається з пам'яті, а не з файлу завдання.
use crate::{lang::tr, task::{Shell, Step}, Res};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Job { pub shell: Shell, pub code: String, pub cwd: String, pub env: Vec<(String, String)>, pub host: String, pub key: String, #[serde(default)] pub port: u16, pub terminal: bool, pub timeout: u64, #[serde(default)] pub sudo: bool, #[serde(default)] pub here: bool, #[serde(default)] pub device: Option<crate::device::Device>, #[serde(default)] pub up: Vec<(PathBuf, String)>, /// Звідки, куди, і чи це тека завдання.
    #[serde(default)] pub down: Vec<(String, PathBuf, bool)>, #[serde(default)] pub baud: u32, /// На пристрої: від імені root, пароль лише в пам'яті.
    #[serde(skip)] pub root: bool, #[serde(skip)] pub pass: String }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum End { Code(i32), Stopped, Timeout, Failed(String) }
pub enum Ctl { Input(String), Stop }
pub enum Ev { Out(Vec<u8>), End(End), /// Передача файлу: скільки байтів уже пройшло і скільки всього (0: невідомо).
    Part(u64, u64) }
/// Як просити права адміністратора в Linux: вікном (pkexec) чи в терміналі (sudo).
#[derive(Clone, Copy, PartialEq)]
pub enum Via { Window, Console }

impl Job {
    pub fn new(s: &Step, code: &str, env: Vec<(String, String)>) -> Self { Job { shell: s.shell, code: code.replace("\r\n", "\n"), cwd: if s.shell == Shell::Ssh { s.cwd.trim().into() } else { expand(&s.cwd) }, env, host: s.host.clone(), key: expand(&s.key), port: s.port, terminal: s.terminal, timeout: s.timeout, sudo: false, here: false, device: None, up: vec![], down: vec![], baud: s.baud, root: false, pass: String::new() } }
}
/// ~ та %ЗМІННА% у шляхах.
pub fn expand(p: &str) -> String {
    let mut s = p.trim().to_string();
    if s == "~" || s.starts_with("~/") || s.starts_with("~\\") { if let Some(h) = dirs::home_dir() { s = format!("{}{}", h.display(), &s[1..]); } }
    let mut o = String::new(); let mut r = s.as_str();
    while let Some(a) = r.find('%') {
        let Some(b) = r[a + 1..].find('%') else { break };
        match std::env::var(&r[a + 1..a + 1 + b]) { Ok(v) if b > 0 => { o += &r[..a]; o += &v; r = &r[a + b + 2..]; } _ => { o += &r[..=a]; r = &r[a + 1..]; } }
    }
    o + r
}
/// Підготовка перед кроком (копія файлів). Помилка скасовує крок.
pub type Before = Box<dyn FnOnce(&Receiver<Ctl>) -> Result<String, End> + Send>;
pub fn start(mut job: Job, mut admin: bool, via: Via, before: Option<Before>, session: Option<crate::session::Session>, on: impl Fn(Ev) + Send + Sync + 'static) -> Sender<Ctl> {
    let (tx, rx) = channel();
    // Права на пристрої дає його власний sudo, а не цей комп'ютер.
    if job.device.is_some() && admin { job.root = true; admin = false; }
    job.here = via == Via::Console;
    // У вікні термінала Linux пароль питає сам sudo.
    if cfg!(unix) && admin && job.terminal && !crate::elevate::elevated() { job.sudo = true; admin = false; }
    std::thread::spawn(move || {
        let on = std::sync::Arc::new(on);
        if let Some(f) = before { match f(&rx) { Ok(s) => on(Ev::Out(s.into_bytes())), Err(e) => { on(Ev::End(e)); return; } } }
        let e = if let (Some(s), false) = (session, job.terminal) { if admin && !crate::elevate::elevated() { End::Failed("Крок адміністратора не може йти у спільній консолі. Запустіть Клац від імені адміністратора.".into()) } else { s.step(&job, &rx, on.clone()) } } else if admin && !crate::elevate::elevated() { crate::elevate::ask(&job, via, &rx, on.clone()) } else { local(&job, &rx, on.clone()) };
        on(Ev::End(e));
    });
    tx
}
/// Власна тека для скрипта. Для адміністратора в системному Temp, куди звичайні програми не можуть підмінити файл.
pub struct Temp(pub PathBuf);
impl Temp {
    pub fn new() -> Res<Self> {
        let base = if cfg!(windows) && crate::elevate::elevated() { PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("Temp") } else if cfg!(unix) && crate::elevate::elevated() { "/tmp".into() } else { std::env::temp_dir() };
        let d = base.join(format!("klats-{}", crate::random()?));
        #[allow(unused_mut)]
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)] { use std::os::unix::fs::DirBuilderExt; b.mode(0o700); }
        b.create(&d).map_err(|e| format!("Не вдалося створити тимчасову теку: {e}"))?;
        Ok(Self(d))
    }
}
/// Прибирає теки, що лишилися після аварійного закриття.
pub fn sweep() {
    // Адміністратор у Windows працює в системному Temp, тому дивимося в обидві теки.
    for e in [std::env::temp_dir(), system("Temp")].iter().take(if cfg!(windows) { 2 } else { 1 }).filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        let ours = n.strip_prefix("klats-").is_some_and(|x| x.len() == 32 && x.bytes().all(|c| c.is_ascii_hexdigit()));
        if ours && e.metadata().is_ok_and(|m| m.is_dir() && m.modified().is_ok_and(|t| t.elapsed().is_ok_and(|d| d.as_secs() > 86_400))) { let _ = std::fs::remove_dir_all(e.path()); }
    }
}
impl Drop for Temp { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

pub fn find(name: &str) -> Option<PathBuf> {
    let exts: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ""] } else { &[""] };
    std::env::split_paths(&std::env::var_os("PATH")?).filter(|d| d.is_absolute()).flat_map(|d| exts.iter().map(move |e| d.join(format!("{name}{e}")))).find(|p| p.is_file())
}
fn system(rel: &str) -> PathBuf { PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join(rel) }
pub fn program(s: Shell) -> Res<PathBuf> {
    let win = cfg!(windows);
    let miss = |what: &str| Err(format!("Не знайдено {what} на цьому комп'ютері."));
    if !s.here() { return miss(s.name()); }
    match s {
        Shell::Powershell => Ok(system("System32\\WindowsPowerShell\\v1.0\\powershell.exe")).and_then(|p: PathBuf| if p.is_file() { Ok(p) } else { miss("PowerShell") }),
        Shell::Cmd => Ok(system("System32\\cmd.exe")),
        Shell::Pwsh => find("pwsh").map_or_else(|| miss("PowerShell 7 (pwsh)"), Ok),
        // У Windows «bash» із PATH веде до WSL, тому шукаємо саме Git Bash.
        Shell::Bash if win => ["ProgramFiles", "ProgramW6432", "LOCALAPPDATA"].iter().filter_map(std::env::var_os).flat_map(|d| [PathBuf::from(&d).join("Git\\bin\\bash.exe"), PathBuf::from(&d).join("Programs\\Git\\bin\\bash.exe")]).find(|p| p.is_file()).map_or_else(|| miss("Git Bash"), Ok),
        Shell::Bash => find("bash").map_or_else(|| miss("bash"), Ok),
        Shell::Sh => Ok("/bin/sh".into()),
        // Python з Microsoft Store у теці WindowsApps часто лише заглушка, тому спершу py.
        Shell::Python if win => find("py").or_else(|| find("python")).map_or_else(|| miss("Python"), Ok),
        Shell::Python => find("python3").or_else(|| find("python")).map_or_else(|| miss("Python"), Ok),
        Shell::Wsl => Ok(system("System32\\wsl.exe")).and_then(|p: PathBuf| if p.is_file() { Ok(p) } else { miss("WSL") }),
        Shell::Ssh => find("ssh").map_or_else(|| miss("ssh"), Ok),
        Shell::Manual | Shell::Serial | Shell::Shot => Err("Цей крок виконують руками.".into()),
    }
}
pub(crate) fn quote(s: &str) -> String { format!("'{}'", s.replace('\'', "'\\''")) }
fn exports(j: &Job) -> String { j.env.iter().filter(|(k, _)| k != "KLATS_FILES").map(|(k, v)| format!("export {k}={}\n", quote(v))).collect() }
/// Дужки змушують bash прочитати весь код до запуску: команди всередині не з'їдять його залишок зі stdin.
fn remote(j: &Job) -> String { format!("{}{{\n{}\n}} </dev/null\n", exports(j), j.code) }

/// Власний Read-Host: звичайний без консолі ховає саме запитання.
pub(crate) const PRELUDE: &str = "try{$u=New-Object Text.UTF8Encoding $false;[Console]::OutputEncoding=$u;$OutputEncoding=$u}catch{};try{[Console]::InputEncoding=$u}catch{};try{$Host.UI.RawUI.BufferSize=New-Object Management.Automation.Host.Size(200,3000)}catch{};if($PSStyle){$PSStyle.OutputRendering='PlainText'};$ProgressPreference='SilentlyContinue';Remove-Variable u -ErrorAction SilentlyContinue;function global:Read-Host{param([Parameter(Position=0,ValueFromRemainingArguments=$true)]$Prompt,[switch]$AsSecureString,[switch]$MaskInput)if($Prompt){Write-Host (($Prompt -join ' ')+':')};$l=[Console]::In.ReadLine();if($AsSecureString){$s=New-Object Security.SecureString;foreach($c in ([string]$l).ToCharArray()){$s.AppendChar($c)};$s}else{$l}};";
pub(crate) const PS: &str = "$global:LASTEXITCODE=0;& $env:KLATS_SCRIPT;$k=$?;if($LASTEXITCODE){exit $LASTEXITCODE};if(!$k){exit 1};exit 0";
const PST: &str = "try{Start-Transcript -Path $env:KLATS_LOG|Out-Null}catch{};$rc=1;$global:LASTEXITCODE=0;try{& $env:KLATS_SCRIPT;$rc=if($LASTEXITCODE){$LASTEXITCODE}elseif($?){0}else{1}}catch{$_|Out-Host};try{Stop-Transcript|Out-Null}catch{};[void](Read-Host '@CLOSE');exit $rc";

/// Змінні для роботи без консолі: UTF-8, без кольорів і посторінкового перегляду.
pub(crate) fn quiet(c: &mut Command) {
    c.env("PYTHONUTF8", "1").env("PYTHONIOENCODING", "utf-8").env("PYTHONUNBUFFERED", "1").env("WSL_UTF8", "1").env("NO_COLOR", "1").env("PAGER", "cat").env("GIT_PAGER", "cat").env("SYSTEMD_PAGER", "cat");
    if cfg!(unix) { c.env("TERM", "dumb"); }
}
/// Службові змінні Клаца й Claude Desktop командам не потрібні: вони змінили б їхню поведінку.
pub(crate) fn clean(c: &mut Command) { for v in ["KLATS_HIDDEN", "KLATS_CONFIG", "KLATS_ROOT", "ELECTRON_RUN_AS_NODE"] { c.env_remove(v); } }
/// Без вікна у Windows; окрема група процесів у Linux.
pub(crate) fn detach(c: &mut Command) {
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    #[cfg(unix)] { use std::os::unix::process::CommandExt; c.process_group(0); }
}
/// Сторож у Linux: коли Клац зникає, канал закривається, і сторож зупиняє всю групу процесів кроку.
#[cfg(unix)]
pub fn guard_main(pid: i32) {
    unsafe { libc::setsid(); }
    let mut s = String::new(); let _ = std::io::stdin().read_to_string(&mut s);
    if s.is_empty() && pid > 1 { unsafe { libc::kill(-pid, libc::SIGTERM); } std::thread::sleep(Duration::from_secs(2)); unsafe { libc::kill(-pid, libc::SIGKILL); } }
}
/// Слово, яким обгортка на пристрої позначає початок і кінець коду. Випадкове, бо таке ім'я теки.
fn mark(t: &Path) -> String { format!("\u{1}{}:", t.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()) }
/// Команда і текст для її stdin.
fn command(j: &Job, t: &Path) -> Res<(Command, Option<String>)> {
    let exe = match &j.device { Some(d) => d.exe()?, None => program(j.shell)? };
    let file = t.join(format!("script.{}", j.shell.ext()));
    let body: Vec<u8> = match j.shell {
        // Windows PowerShell без BOM читає файл у старому кодуванні.
        Shell::Powershell | Shell::Pwsh => [b"\xef\xbb\xbf", j.code.replace('\n', "\r\n").as_bytes()].concat(),
        Shell::Cmd => format!("{}\r\n", j.code.replace('\n', "\r\n")).into_bytes(),
        _ => j.code.clone().into_bytes(),
    };
    let mut stdin = None;
    let mut c = Command::new(&exe); clean(&mut c);
    match j.shell {
        Shell::Powershell | Shell::Pwsh => { c.args(["-NoLogo", "-NoProfile", "-ExecutionPolicy", "Bypass"]); if !j.terminal { c.args(["-OutputFormat", "Text"]); } c.args(["-Command", &if j.terminal { PST.replace("@CLOSE", tr("Enter, щоб закрити")) } else { format!("{PRELUDE}{PS}") }]); }
        Shell::Cmd => {
            // Обгортка: UTF-8 у консолі, тиша замість повторення команд і точний код виходу.
            let f = t.join("run.cmd");
            std::fs::write(&f, "@echo off\r\nchcp 65001>nul\r\ncall \"%KLATS_SCRIPT%\"\r\nexit %ERRORLEVEL%\r\n").map_err(|e| e.to_string())?;
            c.env("KLATS_RUN", &f);
            #[cfg(windows)] { use std::os::windows::process::CommandExt; c.raw_arg("/d /s /c \"\"%KLATS_RUN%\"\""); }
        }
        Shell::Ssh => {
            let sh = j.device.as_ref().map_or("bash", |d| d.sh());
            let mut a: Vec<String> = if let Some(d) = &j.device { d.ready(t, j.terminal)? } else {
                let mut a: Vec<String> = vec![if j.terminal { "-t" } else { "-T" }.into()];
                for o in ["ConnectTimeout=15", "ServerAliveInterval=10", "ServerAliveCountMax=3"] { a.extend(["-o".into(), o.into()]); }
                if j.port > 0 { a.extend(["-p".into(), j.port.to_string()]); }
                if !j.key.is_empty() { a.extend(["-i".into(), j.key.clone(), "-o".into(), "IdentitiesOnly=yes".into()]); }
                if !j.terminal { a.extend(["-o".into(), "BatchMode=yes".into()]); }
                a.extend(["--".into(), j.host.clone()]); a
            };
            if sh == "powershell" { if j.terminal { a.push(crate::far::window(j)?); } else { let (c, t) = crate::far::boss(j, &mark(t)); a.push(c); stdin = Some(t); } }
            else if j.terminal { let cd = if j.cwd.is_empty() { String::new() } else if let Some(r) = j.cwd.strip_prefix("~/") { format!("cd \"$HOME\"/{} || exit 1\n", quote(r)) } else if j.cwd == "~" { String::new() } else { format!("cd {} || exit 1\n", quote(&j.cwd)) }; a.push(format!("{sh} -c {}", quote(&format!("{}{cd}{}", exports(j), j.code)))); }
            else if j.root { a.push(crate::device::lift(&format!("{sh} -s"))); stdin = Some(format!("{}\n{}", j.pass, crate::device::wrap(sh, &j.code, &exports(j), &j.cwd, &mark(t)))); }
            else { a.push(format!("{sh} -s")); stdin = Some(crate::device::wrap(sh, &j.code, &exports(j), &j.cwd, &mark(t))); }
            c.args(a);
        }
        Shell::Wsl => { if !j.host.is_empty() { c.args(["-d", &j.host]); } c.args(["-e", "bash", "-s"]); stdin = Some(remote(j)); }
        _ => { c.arg(&file); }
    }
    if !matches!(j.shell, Shell::Ssh | Shell::Wsl) { std::fs::write(&file, body).map_err(|e| format!("Не вдалося записати скрипт: {e}"))?; }
    c.env("KLATS_SCRIPT", &file).env("KLATS_LOG", t.join("log.txt"));
    if j.terminal { c.env("PYTHONUTF8", "1").env("WSL_UTF8", "1"); } else { quiet(&mut c); }
    c.envs(j.env.iter().map(|(k, v)| (k, v)));
    let d = if j.cwd.is_empty() || j.shell == Shell::Ssh { dirs::home_dir().filter(|d| d.is_dir()).unwrap_or_else(std::env::temp_dir) } else { PathBuf::from(&j.cwd) };
    if !d.is_dir() { return Err(format!("Немає теки {}", d.display())); }
    c.current_dir(d);
    Ok((c, stdin))
}
/// Тримає весь набір процесів кроку, щоб «Зупинити» спрацювало і для дочірніх.
pub(crate) struct Tree {
    #[cfg(windows)] job: windows::Win32::Foundation::HANDLE,
    #[cfg(unix)] pid: i32,
    #[cfg(unix)] guard: Option<std::process::Child>,
}
// Дескриптор завдання Windows можна закривати й зупиняти з будь-якого потоку.
#[cfg(windows)]
unsafe impl Send for Tree {}
impl Tree {
    pub(crate) fn new(c: &std::process::Child) -> Self {
        #[cfg(windows)]
        unsafe {
            use std::os::windows::io::AsRawHandle;
            use windows::Win32::{Foundation::HANDLE, System::JobObjects::*};
            let job = CreateJobObjectW(None, None).unwrap_or_default();
            limit(job, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE);
            let _ = AssignProcessToJobObject(job, HANDLE(c.as_raw_handle() as *mut _));
            Self { job }
        }
        #[cfg(unix)]
        {
            let exe = std::env::current_exe().ok().filter(|p| p.file_name().is_some_and(|n| n == "klats"));
            let guard = exe.and_then(|p| Command::new(p).args(["--guard", &c.id().to_string()]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok());
            Self { pid: c.id() as i32, guard }
        }
    }
    pub(crate) fn kill(&self, c: &mut std::process::Child) {
        #[cfg(windows)]
        unsafe { let _ = windows::Win32::System::JobObjects::TerminateJobObject(self.job, 1); }
        #[cfg(unix)]
        unsafe {
            libc::kill(-self.pid, libc::SIGTERM); libc::kill(self.pid, libc::SIGTERM);
            let t = Instant::now();
            while t.elapsed() < Duration::from_secs(2) && matches!(c.try_wait(), Ok(None)) { std::thread::sleep(Duration::from_millis(50)); }
            libc::kill(-self.pid, libc::SIGKILL);
        }
        let _ = c.kill(); let _ = c.wait();
    }
}
#[cfg(unix)]
impl Drop for Tree { fn drop(&mut self) { if let Some(mut g) = self.guard.take() { if let Some(mut i) = g.stdin.take() { let _ = i.write_all(b"ok"); } let _ = g.wait(); } } }
/// Поки крок іде, він закриється разом із Клацом, навіть після аварії. Після звичайного кінця межу знято: програми, які крок відкрив, живуть далі.
#[cfg(windows)]
unsafe fn limit(job: windows::Win32::Foundation::HANDLE, f: windows::Win32::System::JobObjects::JOB_OBJECT_LIMIT) {
    use windows::Win32::System::JobObjects::*;
    let mut i = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default(); i.BasicLimitInformation.LimitFlags = f;
    let _ = SetInformationJobObject(job, JobObjectExtendedLimitInformation, &i as *const _ as *const _, std::mem::size_of_val(&i) as u32);
}
#[cfg(windows)]
impl Drop for Tree { fn drop(&mut self) { unsafe { limit(self.job, Default::default()); let _ = windows::Win32::Foundation::CloseHandle(self.job); } } }

pub fn local(j: &Job, rx: &Receiver<Ctl>, on: std::sync::Arc<impl Fn(Ev) + Send + Sync + 'static>) -> End {
    if j.shell == Shell::Serial { return crate::serial::run(j, rx, &*on); }
    let Some(d) = j.device.as_ref().filter(|_| !j.up.is_empty() || !j.down.is_empty()) else { return body(j, rx, on) };
    for (a, b) in &j.up { if let Err(e) = crate::far::push(d, a, b, j.timeout, rx, &*on) { return e; } }
    let e = if j.code.trim().is_empty() { End::Code(0) } else { body(j, rx, on.clone()) };
    if e == End::Code(0) { for (a, b, ours) in &j.down { if let Err(e) = crate::far::pull(d, a, b, *ours, j.timeout, rx, &*on) { return e; } } }
    e
}
fn body(j: &Job, rx: &Receiver<Ctl>, on: std::sync::Arc<impl Fn(Ev) + Send + Sync + 'static>) -> End {
    let r = (|| -> Res<End> {
        let t = Temp::new()?;
        if j.terminal { return terminal(j, &t.0, rx, &*on); }
        let (mut c, text) = command(j, &t.0)?;
        // Один канал для виводу й помилок зберігає їхній справжній порядок.
        let (mut pr, pw) = std::io::pipe().map_err(|e| e.to_string())?;
        c.stdin(Stdio::piped()).stdout(pw.try_clone().map_err(|e| e.to_string())?).stderr(pw);
        detach(&mut c);
        let mut child = c.spawn().map_err(|e| format!("Не вдалося запустити {}: {e}", j.shell.name()))?;
        drop(c);
        let tree = Tree::new(&child);
        // Після кінця кроку фоновий процес може й далі писати в канал: тоді його вивід уже не наш.
        let open = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let (dt, done) = channel::<()>();
        let ssh = j.shell == Shell::Ssh;
        let marks = std::sync::Arc::new(std::sync::Mutex::new(crate::device::Marks::new(&mark(&t.0))));
        { let (on, open, marks) = (on.clone(), open.clone(), marks.clone()); std::thread::spawn(move || {
            let mut b = vec![0u8; 16384];
            while let Ok(n) = pr.read(&mut b) {
                if n == 0 { break; }
                let v = if ssh { marks.lock().unwrap().feed(&b[..n]) } else { b[..n].to_vec() };
                if !v.is_empty() && open.load(std::sync::atomic::Ordering::SeqCst) { on(Ev::Out(v)); }
            }
            let _ = dt.send(());
        }); }
        // Запис у stdin окремо: велика відповідь не має зупинити цикл нижче.
        let mut pipe = child.stdin.take();
        let (it, ir) = channel::<Vec<u8>>();
        // Канал до пристрою лишається відкритим: коли він закриється, пристрій зупинить роботу.
        let once = text.is_some() && !ssh; let mut it = Some(it); let mut past: Option<Instant> = None;
        if let (Some(s), Some(it)) = (text, &it) { let _ = it.send(s.into_bytes()); }
        std::thread::spawn(move || { while let Ok(b) = ir.recv() { let Some(p) = &mut pipe else { break }; if p.write_all(&b).and_then(|_| p.flush()).is_err() || once { break; } } drop(pipe); });
        let t0 = Instant::now();
        let mut gone = false;
        let end = loop {
            match rx.recv_timeout(Duration::from_millis(40)) {
                Ok(Ctl::Stop) => { tree.kill(&mut child); break End::Stopped; }
                Ok(Ctl::Input(_)) if ssh => {}
                Ok(Ctl::Input(s)) => if let Some(it) = &it { let _ = it.send(format!("{s}{}", if cfg!(windows) { "\r\n" } else { "\n" }).into_bytes()); }
                Err(RecvTimeoutError::Disconnected) if !gone => gone = true,
                Err(RecvTimeoutError::Disconnected) => std::thread::sleep(Duration::from_millis(40)),
                Err(_) => {}
            }
            // Код на пристрої закінчився. Програма, яку він лишив працювати, не тримає крок.
            if ssh && past.is_none() && marks.lock().unwrap().code.is_some() { past = Some(Instant::now()); it = None; }
            if past.is_some_and(|t| t.elapsed() > Duration::from_millis(1500)) { tree.kill(&mut child); break End::Code(0); }
            match child.try_wait() { Ok(Some(s)) => break End::Code(code(s)), Ok(None) => {} Err(e) => break End::Failed(e.to_string()) }
            if j.timeout > 0 && past.is_none() && t0.elapsed().as_secs() >= j.timeout { tree.kill(&mut child); break End::Timeout; }
        };
        let _ = done.recv_timeout(Duration::from_millis(1500));
        let end = if ssh {
            let mut m = marks.lock().unwrap(); let v = m.rest(); if !v.is_empty() { on(Ev::Out(v)); }
            match (end, m.code) {
                (End::Code(_), Some(c)) => End::Code(c),
                (End::Code(_), None) => { let s = String::from_utf8_lossy(&m.early).trim().to_string(); if !m.begun && !s.is_empty() { on(Ev::Out(format!("{s}\n").into_bytes())); }
                    End::Failed(if m.begun { "Зв'язок із пристроєм обірвався посеред роботи. Крок на ньому зупиняється сам, але перевірте, що встигло зробитися.".into() } else { crate::device::explain(&s).unwrap_or("Не вдалося почати роботу на пристрої.").into() }) }
                (e, _) => e,
            }
        } else { end };
        open.store(false, std::sync::atomic::Ordering::SeqCst);
        Ok(end)
    })();
    r.unwrap_or_else(End::Failed)
}
pub(crate) fn code(s: std::process::ExitStatus) -> i32 {
    #[cfg(unix)] { use std::os::unix::process::ExitStatusExt; if let Some(n) = s.signal() { return 128 + n; } }
    s.code().unwrap_or(-1)
}
/// Програма, що перемальовує екран: у звіт іде початок і останній кадр, а не всі підряд.
fn last_frame(b: Vec<u8>) -> Vec<u8> {
    const HOME: [&[u8]; 4] = [b"\x1b[H", b"\x1b[1;1H", b"\x1b[2J", b"\x1b[3J"];
    let at: Vec<usize> = (0..b.len()).filter(|i| b[*i] == 0x1b && HOME.iter().any(|h| b[*i..].starts_with(h))).collect();
    // Порожні проміжки: ESC[H ESC[2J поспіль це один кадр.
    let (Some(a), Some(z)) = (at.first(), at.last()) else { return b }; if a == z { return b; }
    let mut o = b[..*a].to_vec(); if !o.is_empty() && !o.ends_with(b"\n") { o.push(b'\n'); } o.extend(&b[*z..]); o
}
/// Прибирає шапку й кінець, які Start-Transcript додає навколо виводу.
#[cfg_attr(unix, allow(dead_code))]
fn transcript(b: &[u8]) -> Vec<u8> {
    let s = String::from_utf8_lossy(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b)).into_owned();
    let l: Vec<&str> = s.lines().collect();
    let star = |x: &&str| x.len() > 10 && x.bytes().all(|c| c == b'*');
    let (mut a, mut z) = (0, l.len());
    if l.first().is_some_and(star) { if let Some(i) = l[1..].iter().position(star) { a = i + 2; } }
    if z > a && star(&l[z - 1]) { if let Some(i) = l[a..z - 1].iter().rposition(star) { z = a + i; } }
    l[a..z].iter().map(|x| format!("{x}\n")).collect::<String>().into_bytes()
}
/// Вікно термінала Linux, яке виконає цей файл.
#[cfg(unix)]
fn console(f: &Path) -> Res<Command> {
    let list: &[(&str, &[&str])] = &[("gnome-terminal", &["--wait", "--"]), ("konsole", &["--nofork", "-e"]), ("xfce4-terminal", &["--disable-server", "-x"]), ("kitty", &[]), ("alacritty", &["-e"]), ("foot", &[]), ("x-terminal-emulator", &["-e"]), ("xterm", &["-e"])];
    let (p, a) = list.iter().find_map(|(n, a)| Some((find(n)?, a))).ok_or("Не знайдено програми термінала.")?;
    let mut w = Command::new(p); clean(&mut w); w.args(*a).arg("/bin/sh").arg(f).stdout(Stdio::null()).stderr(Stdio::null()).stdin(Stdio::null()); Ok(w)
}
/// Програма в окремому вікні, без запису виводу. Чекає, доки вікно закриється.
pub(crate) fn window(exe: PathBuf, args: Vec<String>, t: &Path) -> Res<()> {
    #[cfg(windows)] let mut w = { use std::os::windows::process::CommandExt; let _ = t; let mut w = Command::new(exe); clean(&mut w); w.args(args).creation_flags(0x10); w };
    #[cfg(unix)] let mut w = {
        let line = std::iter::once(exe.display().to_string()).chain(args).map(|a| quote(&a)).collect::<Vec<_>>().join(" "); let f = t.join("window.sh");
        std::fs::write(&f, format!("{line} && exit 0\nprintf '\\n[%s] ' '{}'; read _\n", tr("Enter, щоб закрити"))).map_err(|e| e.to_string())?; console(&f)?
    };
    w.status().map(|_| ()).map_err(|e| format!("Не вдалося відкрити консоль: {e}"))
}
/// Окреме вікно консолі. Вивід PowerShell і програм Linux записується, CMD ні.
fn terminal(j: &Job, t: &Path, rx: &Receiver<Ctl>, on: &(impl Fn(Ev) + ?Sized)) -> Res<End> {
    let (c, _) = command(j, t)?;
    let log = t.join("log.txt");
    #[cfg(windows)]
    let mut w = {
        use std::os::windows::process::CommandExt;
        // ssh запускаємо напряму: його код не можна безпечно вписати в .cmd.
        let mut w = if j.shell == Shell::Ssh { c } else {
            let line = match j.shell {
                Shell::Cmd => "call \"%KLATS_SCRIPT%\"".to_string(),
                Shell::Powershell | Shell::Pwsh => std::iter::once(c.get_program()).chain(c.get_args()).map(|a| format!("\"{}\"", a.to_string_lossy())).collect::<Vec<_>>().join(" "),
                _ => format!("\"{}\" \"%KLATS_SCRIPT%\"", c.get_program().to_string_lossy()),
            };
            let pause = if matches!(j.shell, Shell::Powershell | Shell::Pwsh) { "" } else { "echo.\r\npause\r\n" };
            let f = t.join("window.cmd");
            std::fs::write(&f, format!("@echo off\r\nchcp 65001>nul\r\n{line}\r\nset KLATS_RC=%ERRORLEVEL%\r\n{pause}exit %KLATS_RC%\r\n")).map_err(|e| e.to_string())?;
            let mut w = Command::new(system("System32\\cmd.exe")); clean(&mut w);
            // CON: справжня консоль нового вікна, хоч би що дісталося в спадок від Клаца.
            w.env("KLATS_WINDOW", &f).raw_arg("/d /s /c \"\"%KLATS_WINDOW%\" <con >con 2>&1\"");
            for (k, v) in c.get_envs() { if let Some(v) = v { w.env(k, v); } }
            if let Some(d) = c.get_current_dir() { w.current_dir(d); }
            w
        };
        w.creation_flags(0x10); // CREATE_NEW_CONSOLE
        w
    };
    #[cfg(unix)]
    let mut w = {
        use std::os::unix::process::CommandExt;
        let mut line = std::iter::once(c.get_program()).chain(c.get_args()).map(|a| quote(&a.to_string_lossy())).collect::<Vec<_>>().join(" ");
        if j.sudo { line = format!("sudo --preserve-env={} -- {line}", c.get_envs().filter(|(_, v)| v.is_some()).map(|(k, _)| k.to_string_lossy().into_owned()).collect::<Vec<_>>().join(",")); }
        let f = t.join("window.sh");
        let run = if find("script").is_some() { format!("script -qefc {} {}", quote(&line), quote(&log.to_string_lossy())) } else { line };
        // Термінал може відкрити вікно через свою службу й не передати змінних, тому вони записані у файлі.
        let env: String = c.get_envs().filter_map(|(k, v)| Some(format!("export {}={}\n", k.to_string_lossy(), quote(&v?.to_string_lossy())))).collect();
        let cd = c.get_current_dir().map(|d| format!("cd {}\n", quote(&d.to_string_lossy()))).unwrap_or_default();
        let close = format!("printf '\\n[%s] ' '{}'; read _\n", tr("Enter, щоб закрити"));
        std::fs::write(&f, format!("{env}{cd}{run}\nrc=$?\n{}echo $rc > {}\n", if j.here { "" } else { close.as_str() }, quote(&t.join("rc").to_string_lossy()))).map_err(|e| e.to_string())?;
        if j.here { let mut w = Command::new("/bin/sh"); w.arg(&f); w } else {
        let mut w = console(&f)?; w.process_group(0); w
        }
    };
    if !j.here { on(Ev::Out(tr("[крок виконується в окремому вікні]\n").into())); }
    let mut child = w.spawn().map_err(|e| format!("Не вдалося відкрити консоль: {e}"))?;
    let tree = Tree::new(&child);
    let t0 = Instant::now();
    let mut end = loop {
        match rx.recv_timeout(Duration::from_millis(80)) { Ok(Ctl::Stop) => { tree.kill(&mut child); break End::Stopped; } Err(RecvTimeoutError::Disconnected) => std::thread::sleep(Duration::from_millis(80)), _ => {} }
        match child.try_wait() { Ok(Some(s)) => break End::Code(code(s)), Ok(None) => {} Err(e) => break End::Failed(e.to_string()) }
        if j.timeout > 0 && t0.elapsed().as_secs() >= j.timeout { tree.kill(&mut child); break End::Timeout; }
    };
    if cfg!(unix) && matches!(end, End::Code(_)) { end = match std::fs::read_to_string(t.join("rc")).ok().and_then(|s| s.trim().parse().ok()) { Some(n) => End::Code(n), None => End::Failed("Вікно консолі закрили до кінця роботи.".into()) }; }
    match std::fs::read(&log) { Ok(b) => on(Ev::Out(last_frame(if cfg!(unix) { b.split_inclusive(|c| *c == b'\n').filter(|l| !l.starts_with(b"Script started on ") && !l.starts_with(b"Script done on ")).collect::<Vec<_>>().concat() } else { transcript(&b) }))), Err(_) => on(Ev::Out(tr("[вивід лишився у вікні консолі, його не записано]\n").into())) }
    Ok(end)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    fn go(shell: Shell, code: &str, input: Option<&str>, stop: Option<u64>, timeout: u64) -> (End, String) {
        let s = Arc::new(Mutex::new(crate::screen::Screen::default())); let (tx, rx) = channel(); let s2 = s.clone();
        let st = Step { shell, timeout, ..Default::default() };
        let c = start(Job::new(&st, code, vec![("KLATS_X".into(), "a'б $HOME".into())]), false, Via::Window, None, None, move |e| match e { Ev::Out(b) => s2.lock().unwrap().feed(&b), Ev::End(e) => { let _ = tx.send(e); } Ev::Part(..) => {} });
        if let Some(i) = input { c.send(Ctl::Input(i.into())).unwrap(); }
        if let Some(ms) = stop { std::thread::sleep(Duration::from_millis(ms)); c.send(Ctl::Stop).unwrap(); }
        let e = rx.recv_timeout(Duration::from_secs(20)).expect("end"); let t = s.lock().unwrap().text(); (e, t)
    }
    #[cfg(unix)]
    #[test]
    fn bash() {
        assert_eq!(go(Shell::Bash, "echo \"$KLATS_X\"; echo err >&2; echo кінець; exit 3", None, None, 0), (End::Code(3), "a'б $HOME\nerr\nкінець\n".into()));
        assert_eq!(go(Shell::Bash, "read -r a; echo \"<$a>\"", Some("так"), None, 0), (End::Code(0), "<так>\n".into()));
        let t = Instant::now(); assert_eq!(go(Shell::Bash, "sleep 60 & sleep 60", None, Some(300), 0).0, End::Stopped); assert!(t.elapsed().as_secs() < 5);
        assert_eq!(go(Shell::Bash, "sleep 30", None, None, 1).0, End::Timeout);
        // Фоновий процес із відкритим виводом не тримає крок.
        let t = Instant::now(); assert_eq!(go(Shell::Bash, "sleep 9 & echo ok", None, None, 0), (End::Code(0), "ok\n".into())); assert!(t.elapsed().as_secs() < 5);
        assert_eq!(go(Shell::Python, "import os\nprint(os.environ['KLATS_X'][:3])", None, None, 0), (End::Code(0), "a'б\n".into()));
        assert!(matches!(go(Shell::Cmd, "dir", None, None, 0).0, End::Failed(_)));
    }
    #[test]
    fn frames() {
        let f = |s: &str| String::from_utf8(last_frame(s.as_bytes().to_vec())).unwrap();
        assert_eq!(f("a\nb\n"), "a\nb\n"); assert_eq!(f("a\n\x1b[Hодин\n\x1b[Hдва\n\x1b[Hтри\nкінець\n"), "a\n\x1b[Hтри\nкінець\n"); assert_eq!(f("a\x1b[H\x1b[2Jb"), "a\n\x1b[2Jb");
    }
    #[test]
    fn transcript_frame() {
        let h = "\u{feff}**********************\r\nWindows PowerShell transcript start\r\nMachine: x\r\n**********************\r\n"; let e = "**********************\r\nWindows PowerShell transcript end\r\n**********************\r\n";
        let t = |s: String| String::from_utf8(transcript(s.as_bytes())).unwrap();
        assert_eq!(t(format!("{h}так\r\n***********\r\nні\r\n{e}")), "так\n***********\nні\n"); assert_eq!(t(format!("{h}{e}")), ""); assert_eq!(t(format!("{h}обрив")), "обрив\n"); assert_eq!(t("просто".into()), "просто\n");
    }
    #[cfg(unix)]
    #[test]
    fn remote_text() {
        let j = Job::new(&Step { shell: Shell::Ssh, host: "h".into(), ..Default::default() }, "cat; echo \"$KLATS_X\"\ncat <<Z\nдок\nZ\n# кінець", vec![("KLATS_X".into(), "a'b".into())]);
        let mut c = Command::new("bash").arg("-s").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap(); c.stdin.take().unwrap().write_all(remote(&j).as_bytes()).unwrap();
        assert_eq!(String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap(), "a'b\nдок\n");
    }
    #[cfg(unix)]
    #[test]
    fn pwsh() {
        if find("pwsh").is_none() { return; }
        assert_eq!(go(Shell::Pwsh, "param($a)\nWrite-Output 'Їжак'\n$env:KLATS_X\nexit 4", None, None, 0), (End::Code(4), "Їжак\na'б $HOME\n".into()));
        assert_eq!(go(Shell::Pwsh, "Get-Date | Out-Null", None, None, 0).0, End::Code(0));
        let r = go(Shell::Pwsh, "throw 'біда'\n'далі'", None, None, 0); assert!(r.0 == End::Code(1) && r.1.contains("біда") && !r.1.contains("далі\n"), "{r:?}");
        let r = go(Shell::Pwsh, "Get-Item /nope\n'далі'", None, None, 0); assert!(r.0 == End::Code(0) && r.1.contains("далі"), "{r:?}");
        assert_eq!(go(Shell::Pwsh, "if (", None, None, 0).0, End::Code(1));
        let r = go(Shell::Pwsh, "$a = Read-Host 'Хто'; \"<$a>\"", Some("Оля"), None, 0); assert_eq!(r.1, "Хто:\n<Оля>\n");
        let r = go(Shell::Pwsh, "$s = Read-Host -AsSecureString Пароль тут; $s.Length", Some("абвг"), None, 0); assert_eq!(r.1, "Пароль тут:\n4\n");
    }
    #[cfg(windows)]
    #[test]
    fn cmd() {
        // Wine 9 губить код exit /b після call і читає .cmd не в UTF-8.
        if std::env::var_os("KLATS_WINE").is_none() { assert_eq!(go(Shell::Cmd, "echo %KLATS_X%\necho Їжак\necho err 1>&2\nexit /b 3", None, None, 0), (End::Code(3), "a'б $HOME\nЇжак\nerr \n".into())); }
        assert_eq!(go(Shell::Cmd, "echo %KLATS_X%\necho err 1>&2\nexit 3", None, None, 0), (End::Code(3), "a'б $HOME\nerr \n".into()));
        assert_eq!(go(Shell::Cmd, "set /p A=\ncall echo [%%A%%]", Some("tak"), None, 0), (End::Code(0), "[tak]\n".into()));
        let t = Instant::now(); assert_eq!(go(Shell::Cmd, "ping -n 30 127.0.0.1 >nul", None, Some(1500), 0).0, End::Stopped); assert!(t.elapsed().as_secs() < 8);
        assert_eq!(go(Shell::Cmd, "ping -n 30 127.0.0.1 >nul", None, None, 1).0, End::Timeout);
        assert_eq!(go(Shell::Cmd, "ver >nul\nexit /b 0", None, None, 0).0, End::Code(0));
        let mut s = crate::screen::Screen::default(); s.feed(&[0x8f, 0xe0, 0xa8, b'\n']); assert_eq!(s.text().chars().count(), 4);
    }
}

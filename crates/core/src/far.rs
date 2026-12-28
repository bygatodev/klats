//! Пристрої, де немає звичайної оболонки Linux за SSH: Windows із PowerShell і телефони Android по кабелю через adb. Тут же передача файлів.
use crate::{device::Device, lang::tf, run::{find, quote, Ctl, End, Ev, Job, Temp, Tree}, store::config_dir, Res};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// Скрипт для PowerShell одним параметром: жодні лапки дорогою не зіпсуються, байдуже, CMD чи PowerShell на тому боці.
/// InputFormat None: інакше сам PowerShell вичитував би канал, у якому їде код або файл.
pub(crate) fn encoded(s: &str) -> String { format!("powershell.exe -NoLogo -NoProfile -NonInteractive -InputFormat None -OutputFormat Text -ExecutionPolicy Bypass -EncodedCommand {}", utf16(s)) }
/// Те саме для передачі файлів: помилка звичайним рядком, а не розміткою CLIXML.
fn plain(s: &str) -> String { encoded(&format!("try{{{s}}}catch{{[Console]::Error.WriteLine($_.Exception.Message);exit 1}}")) }
fn utf16(s: &str) -> String { STANDARD.encode(s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>()) }
/// Значення всередині скрипта PowerShell.
fn text(s: &str) -> String { format!("[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{}'))", STANDARD.encode(s)) }

/// Наглядач на комп'ютері з Windows. Перший рядок каналу: поля в Base64 (позначка, тека, параметри, код, змінні).
/// Запускає код окремим процесом, повідомляє код виходу, а коли канал закривається, зупиняє весь набір процесів.
const BOSS: &str = r#"$ErrorActionPreference='Stop';$ProgressPreference='SilentlyContinue';$u=New-Object Text.UTF8Encoding $false
try{[Console]::OutputEncoding=$u}catch{}
$n=[Console]::OpenStandardInput();$m=New-Object IO.MemoryStream;$b=New-Object byte[] 65536
while(($k=$n.Read($b,0,$b.Length)) -gt 0){$m.Write($b,0,$k);if($b[$k-1] -eq 10){break}}
$f=@($u.GetString($m.ToArray()).Trim().Split(' ')|%{$u.GetString([Convert]::FromBase64String($_.Substring(1)))})
$o=[Console]::OpenStandardOutput()
function W($s){$x=$u.GetBytes($s);$o.Write($x,0,$x.Length);$o.Flush()}
W ($f[0]+"+`n")
$h=[Environment]::GetFolderPath('UserProfile');$d=[Environment]::ExpandEnvironmentVariables($f[1])
if(!$d -or $d -eq '~'){$d=$h}elseif($d -match '^~[\\/]'){$d=Join-Path $h $d.Substring(2)}
$c=1;$t=Join-Path ([IO.Path]::GetTempPath()) ('klats-'+[Guid]::NewGuid().ToString('N'))
try{
for($i=4;$i+1 -lt $f.Count;$i+=2){[Environment]::SetEnvironmentVariable($f[$i],$f[$i+1])}
[void][IO.Directory]::CreateDirectory($t);$s=Join-Path $t 'script.ps1';[IO.File]::WriteAllText($s,$f[3],(New-Object Text.UTF8Encoding $true))
$env:KLATS_SCRIPT=$s
$i=New-Object Diagnostics.ProcessStartInfo;$i.FileName=[Diagnostics.Process]::GetCurrentProcess().MainModule.FileName;$i.Arguments=$f[2]
$i.UseShellExecute=$false;$i.RedirectStandardInput=$true;$i.WorkingDirectory=$d
$p=[Diagnostics.Process]::Start($i);$p.StandardInput.Close();$r=$n.ReadAsync($b,0,1)
while(!$p.WaitForExit(150)){if($r.IsCompleted){if($r.Result -gt 0){$r=$n.ReadAsync($b,0,1)}else{try{&taskkill.exe /PID $p.Id /T /F *>$null}catch{$p.Kill()};break}}}
$p.WaitForExit();$c=$p.ExitCode;Start-Sleep -Milliseconds 120
}catch{W ("$($_.Exception.Message)`n")}
try{[IO.Directory]::Delete($t,$true)}catch{}
W ("`n"+$f[0]+$c+"`n");[Environment]::Exit($c)"#;
/// Команда для SSH і рядок для її каналу.
pub(crate) fn boss(j: &Job, mark: &str) -> (String, String) {
    let mut v = vec![mark.to_string(), j.cwd.clone(), format!("-NoLogo -NoProfile -InputFormat None -OutputFormat Text -ExecutionPolicy Bypass -Command \"{}{}\"", crate::run::PRELUDE, crate::run::PS), j.code.replace('\n', "\r\n")];
    v.extend(j.env.iter().filter(|(k, _)| k != "KLATS_FILES").flat_map(|(k, x)| [k.clone(), x.clone()]));
    (encoded(BOSS), v.iter().map(|x| format!(".{}", STANDARD.encode(x))).collect::<Vec<_>>().join(" ") + "\n")
}
/// Крок в окремому вікні. Рядок команди у Windows обмежений, тому довгий код так не піде.
pub(crate) fn window(j: &Job) -> Res<String> {
    let mut s = String::new();
    for (k, v) in j.env.iter().filter(|(k, _)| k != "KLATS_FILES") { s += &format!("$env:{k}={}\n", text(v)); }
    if !j.cwd.is_empty() { s += &format!("cd -LiteralPath ([Environment]::ExpandEnvironmentVariables({}) -replace '^~',$HOME) -ErrorAction Stop\n", text(&j.cwd)); }
    let c = format!("powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -EncodedCommand {}", utf16(&(s + &j.code)));
    if c.len() > 8000 { return Err("Для окремого вікна на комп'ютері з Windows код задовгий. Приберіть terminal або скоротіть код.".into()); } Ok(c)
}
pub(crate) fn who() -> String { encoded(r#"$ProgressPreference='SilentlyContinue';$k=Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion' -ErrorAction SilentlyContinue;$n="$($k.ProductName)";if([int]"0$($k.CurrentBuild)" -ge 22000){$n=$n -replace 'Windows 10','Windows 11'}
'KLATS-PROBE';'sh=powershell';"name=$(if($n){"$n $($k.DisplayVersion)"}else{'Windows'})";'KLATS-END'"#) }
/// Дозволяє вхід ключем Клаца. Для адміністраторів Windows читає інший файл, і лише з обмеженим доступом.
pub(crate) fn invite(key: &str) -> String {
    format!(r#"$ErrorActionPreference='Stop'; $k='{key}'; $f=@("$env:USERPROFILE\.ssh\authorized_keys"); $a=[bool]((whoami /groups) -match 'S-1-5-32-544'); $s="$env:ProgramData\ssh\administrators_authorized_keys"; if($a){{$f+=$s}}; foreach($p in $f){{ [void][IO.Directory]::CreateDirectory((Split-Path $p)); $t=if(Test-Path $p){{[IO.File]::ReadAllText($p)}}else{{''}}; if(!$t.Contains($k)){{ if($t -and !$t.EndsWith("`n")){{$t+="`r`n"}}; [IO.File]::WriteAllText($p,$t+$k+"`r`n") }} }}; if($a){{ icacls $s /inheritance:r /grant '*S-1-5-32-544:F' /grant '*S-1-5-18:F' | Out-Null }}; 'OK'"#)
}
/// Як увімкнути SSH на комп'ютері з Windows: виконується на ньому в PowerShell від імені адміністратора.
pub const ENABLE: &str = "Add-WindowsCapability -Online -Name OpenSSH.Server~~~~0.0.1.0; Set-Service sshd -StartupType Automatic; Start-Service sshd";

// --- телефони по кабелю ---
#[derive(Clone, Debug, PartialEq)]
pub struct Phone { pub serial: String, pub model: String, /// Телефон дозволив налагодження цьому комп'ютеру.
    pub ready: bool }
pub fn adb() -> Option<PathBuf> {
    let n = if cfg!(windows) { "adb.exe" } else { "adb" };
    let v = |k: &str, r: &str| std::env::var_os(k).map(|d| PathBuf::from(d).join(r));
    find("adb").or_else(|| [Some(config_dir().join("platform-tools")), v("ANDROID_HOME", "platform-tools"), v("ANDROID_SDK_ROOT", "platform-tools"), v("LOCALAPPDATA", "Android/Sdk/platform-tools"), v("LOCALAPPDATA", "Microsoft/WinGet/Links"), v("HOME", "Android/Sdk/platform-tools")].into_iter().flatten().map(|d| d.join(n)).find(|p| p.is_file()))
}
pub(crate) const NO_ADB: &str = "Немає програми adb. Windows: winget install Google.PlatformTools. Linux: sudo apt install adb.";
/// Телефони, які бачить adb. None: самої програми немає.
pub fn phones() -> Option<Vec<Phone>> {
    let (_, o) = crate::device::talk(Command::new(adb()?).args(["devices", "-l"]), "", 15).ok()?; Some(phone_list(&o))
}
fn phone_list(o: &str) -> Vec<Phone> {
    o.lines().skip_while(|l| !l.starts_with("List of devices")).skip(1).filter_map(|l| {
        let mut w = l.split_whitespace(); let (s, st) = (w.next()?, w.next()?); if !["device", "unauthorized", "offline"].contains(&st) { return None; }
        let model = w.find_map(|x| x.strip_prefix("model:")).unwrap_or("Android").replace('_', " "); Some(Phone { serial: s.into(), model, ready: st == "device" })
    }).collect()
}

// --- файли ---
/// Повний шлях на пристрої для sh. Відносний рахуємо від домашньої теки, на телефоні від Download.
fn place(d: &Device, p: &str) -> String {
    if p == "~" { return "\"$HOME\"".into(); } if let Some(r) = p.strip_prefix("~/") { return format!("\"$HOME\"/{}", quote(r)); }
    if p.starts_with('/') { quote(p) } else if d.via == "adb" { quote(&format!("/sdcard/Download/{p}")) } else { format!("\"$HOME\"/{}", quote(p)) }
}
const WIN: &str = "$ErrorActionPreference='Stop';$ProgressPreference='SilentlyContinue';try{[Console]::OutputEncoding=New-Object Text.UTF8Encoding $false}catch{};$h=[Environment]::GetFolderPath('UserProfile');$f=[Environment]::ExpandEnvironmentVariables(@P);if($f -match '^~([\\\\/]|$)'){$f=$h+$f.Substring(1)}elseif(![IO.Path]::IsPathRooted($f)){$f=Join-Path $h $f};";
fn push_cmd(d: &Device, to: &str, name: &str, size: u64) -> String {
    if d.sh() == "powershell" { return plain(&format!("{}{}", WIN.replace("@P", &text(to)), format!("if((Test-Path -LiteralPath $f -PathType Container) -or $f -match '[\\\\/]$'){{$f=Join-Path $f ({})}};[void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($f));$t=\"$f.klats-part\";$o=[IO.File]::Create($t);[Console]::OpenStandardInput().CopyTo($o);$o.Close();if((New-Object IO.FileInfo $t).Length -ne {size}){{[IO.File]::Delete($t);exit 9}};Move-Item -Force -LiteralPath $t -Destination $f", text(name)))); }
    let slash = to.ends_with('/');
    let s = format!("f={}; if [ -d \"$f\" ] || [ {} = 1 ]; then f=\"${{f%/}}\"/{}; fi; mkdir -p \"$(dirname \"$f\")\" && cat > \"$f.klats-part\" || exit 1; [ \"$(wc -c < \"$f.klats-part\" | tr -d ' ')\" = {size} ] || {{ rm -f \"$f.klats-part\"; exit 9; }}; if [ -e \"$f\" ]; then cat \"$f.klats-part\" > \"$f\" && rm -f \"$f.klats-part\"; else mv \"$f.klats-part\" \"$f\"; fi", place(d, to), slash as u8, quote(name));
    format!("sh -c {}", quote(&s))
}
fn pull_cmd(d: &Device, from: &str) -> String {
    if d.sh() == "powershell" { return plain(&format!("{}$i=[IO.File]::OpenRead($f);$o=[Console]::OpenStandardOutput();$i.CopyTo($o);$o.Flush()", WIN.replace("@P", &text(from)))); }
    format!("sh -c {}", quote(&format!("cat {}", place(d, from))))
}
fn size(n: u64) -> String { if n < 10_000 { tf("{} Б", &[&n]) } else if n < 10_000_000 { tf("{} КБ", &[&(n / 1000)]) } else { tf("{} МБ", &[&(n / 1_000_000)]) } }
pub(crate) fn name_of(p: &str) -> String { p.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("").to_string() }
/// Дані через той самий захищений канал, що й команди. Нічого, крім звичайних cat, tar або PowerShell, на пристрої не потрібно.
struct Flow<'a> { d: &'a Device, cmd: String, first: Vec<u8>, input: Option<std::fs::File>, output: Option<&'a Path>, most: u64, secs: u64 }
/// adb у Windows вважає дані текстом: дописує й викидає \r, а на байті 26 обриває файл. Тому з телефоном файли в обидва боки йдуть у Base64. Код завершення самої команди зберігається.
fn stream(mut w: Flow, rx: &Receiver<Ctl>) -> Result<(), End> {
    if w.d.via == "adb" && w.input.is_some() { w.cmd = format!("base64 -d | {}", w.cmd); }
    let Some(to) = w.output.filter(|_| w.d.via == "adb") else { return flow(w, rx) };
    let fail = |e: String| End::Failed(e); let mut c = to.as_os_str().to_owned(); c.push(".b64"); let c = PathBuf::from(c);
    let cmd = format!("{{ {{ {{ {{ {}; echo $? >&3; }} | base64 >&4; }} 3>&1; }} | {{ read x; exit $x; }}; }} 4>&1", w.cmd); let most = w.most / 3 * 4 + w.most / 50;
    let r = flow(Flow { cmd, most, output: Some(&c), ..w }, rx).and_then(|_| unbase(&c, to).map_err(fail)); let _ = std::fs::remove_file(&c); r
}
fn unbase(from: &Path, to: &Path) -> Result<(), String> {
    use std::io::{Read, Write}; let e = |e: std::io::Error| e.to_string(); let bad = || "Файл дійшов не повністю.".to_string();
    let mut i = std::fs::File::open(from).map_err(e)?; let mut o = std::io::BufWriter::new(std::fs::File::create(to).map_err(e)?); let (mut b, mut v) = (vec![0; 1 << 18], vec![]);
    loop { let n = i.read(&mut b).map_err(e)?; v.extend(b[..n].iter().filter(|c| !c.is_ascii_whitespace())); let k = v.len() / 4 * 4; o.write_all(&STANDARD.decode(&v[..k]).map_err(|_| bad())?).map_err(e)?; v.drain(..k); if n == 0 { break; } }
    if !v.is_empty() { return Err(bad()); } o.flush().map_err(e)
}
fn flow(w: Flow, rx: &Receiver<Ctl>) -> Result<(), End> {
    let fail = |e: String| End::Failed(e); let t = Temp::new().map_err(fail)?; let d = w.d;
    let mut a = d.ready(&t.0, false).map_err(fail)?; a.push(w.cmd);
    let mut c = Command::new(d.exe().map_err(fail)?); crate::run::clean(&mut c); crate::run::detach(&mut c);
    // Без першого рядка файл іде напряму: так швидше.
    let (first, input) = (w.first, w.input); let pipe = !first.is_empty(); let base = d.via == "adb" && input.is_some();
    let inp = match &input { _ if pipe || base => Stdio::piped(), Some(f) => f.try_clone().map_err(|e| fail(e.to_string()))?.into(), None => Stdio::null() };
    let out = match w.output { Some(p) => std::fs::File::create(p).map_err(|e| fail(e.to_string()))?.into(), None => Stdio::null() };
    let mut p = c.args(a).stdin(inp).stdout(out).stderr(Stdio::piped()).spawn().map_err(|e| fail(e.to_string()))?; drop(c);
    if let Some(mut i) = p.stdin.take() { std::thread::spawn(move || { use std::io::Write; if i.write_all(&first).is_ok() { if let Some(mut f) = input { if base { let mut e = base64::write::EncoderWriter::new(std::io::BufWriter::with_capacity(1 << 16, i), &STANDARD); if std::io::copy(&mut f, &mut e).is_ok() { let _ = e.finish(); } } else { let _ = std::io::copy(&mut f, &mut i); } } } }); }
    let tree = Tree::new(&p); let mut r = p.stderr.take().unwrap(); let (tx, err) = std::sync::mpsc::channel();
    std::thread::spawn(move || { let mut b = vec![]; let _ = std::io::Read::read_to_end(&mut std::io::Read::take(&mut r, 65536), &mut b); let _ = tx.send(String::from_utf8_lossy(&b).into_owned()); });
    let t0 = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_millis(40)) { Ok(Ctl::Stop) => { tree.kill(&mut p); return Err(End::Stopped); } Err(RecvTimeoutError::Disconnected) => std::thread::sleep(Duration::from_millis(40)), _ => {} }
        if w.secs > 0 && t0.elapsed().as_secs() >= w.secs { tree.kill(&mut p); return Err(End::Timeout); }
        if w.most > 0 && w.output.and_then(|p| std::fs::metadata(p).ok()).is_some_and(|m| m.len() > w.most) { tree.kill(&mut p); return Err(fail("Копія перед кроком завелика: понад 1 ГБ. Крок не запущено.".into())); }
        match p.try_wait() { Ok(None) => {} Ok(Some(s)) if s.success() => return Ok(()), Err(e) => return Err(fail(e.to_string())), Ok(Some(s)) => {
            let e = err.recv_timeout(Duration::from_secs(1)).unwrap_or_default(); let e = e.trim();
            return Err(fail(if s.code() == Some(9) { "Файл дійшов не повністю.".into() } else if let Some(x) = crate::device::explain(e).filter(|_| s.code() == Some(255) || pipe) { x.into() } else if e.is_empty() { "Пристрій не зміг записати або прочитати файл.".into() } else { e.lines().take(4).collect::<Vec<_>>().join("\n") }));
        } }
    }
}
// --- копія перед кроком ---
const ZIP: &str = "Add-Type -AssemblyName System.IO.Compression,System.IO.Compression.FileSystem;";
fn list(v: &[String]) -> String { v.iter().map(|p| text(p)).collect::<Vec<_>>().join(",") }
/// Файли з пристрою в архів на цьому комп'ютері: копія переживе й сам пристрій. pass: пароль sudo, якщо крок іде від root.
pub(crate) fn save(d: &Device, paths: &[String], dir: &Path, pass: Option<&str>, secs: u64, rx: &Receiver<Ctl>) -> Result<(PathBuf, String), End> {
    let fail = End::Failed; let win = d.sh() == "powershell";
    let full = |p: &str| if win { p.starts_with(['~', '%']) || p.as_bytes().get(1) == Some(&b':') || p.starts_with("\\\\") } else { p.starts_with(['~', '/']) };
    if let Some(p) = paths.iter().find(|p| !full(p.trim())) { return Err(fail(format!("Для копії потрібен повний шлях: {p}"))); }
    if paths.iter().any(|p| { let p = p.trim(); p.trim_end_matches(['/', '\\', '~']).is_empty() || win && p.trim_end_matches(['/', '\\']).len() <= 2 }) { return Err(fail("Цілий диск у копію не беру.".into())); }
    let k = (0..).map(|i| dir.join(format!("{}{}", crate::store::now("%m%d-%H%M%S"), if i == 0 { String::new() } else { format!("-{i}") }))).find(|d| !d.exists()).unwrap(); std::fs::create_dir_all(&k).map_err(|e| fail(e.to_string()))?;
    let f = k.join(if win { "device.zip" } else { "device.tar" });
    let cmd = if win { plain(&format!("{}{ZIP}$t=[IO.Path]::GetTempFileName();try{{$z=[IO.Compression.ZipFile]::Open($t+'.zip','Create');foreach($p in @({})){{$f=[Environment]::ExpandEnvironmentVariables($p);if($f -match '^~([\\\\/]|$)'){{$f=$h+$f.Substring(1)}};if(!(Test-Path -LiteralPath $f)){{continue}};foreach($x in @(Get-ChildItem -LiteralPath $f -Recurse -File -Force)){{[void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($z,$x.FullName,$x.FullName)}}}};$z.Dispose();$i=[IO.File]::OpenRead($t+'.zip');$o=[Console]::OpenStandardOutput();$i.CopyTo($o);$o.Flush();$i.Close()}}finally{{Remove-Item -Force $t,($t+'.zip') -ErrorAction SilentlyContinue}}", WIN.replace("@P", "'~'"), list(paths))) }
        else { let s = format!("for f in {}; do if [ -e \"$f\" ] || [ -L \"$f\" ]; then set -- \"$@\" \"./${{f#/}}\"; fi; done; [ $# -gt 0 ] || exit 0; cd / && exec tar -cf - \"$@\"", paths.iter().map(|p| place(d, p.trim())).collect::<Vec<_>>().join(" ")); let s = format!("sh -c {}", quote(&s)); if pass.is_some() { crate::device::lift(&s) } else { s } };
    // Домашня тека користувача: під sudo $HOME був би вже інший.
    let cmd = if pass.is_some() && !win && paths.iter().any(|p| p.trim().starts_with('~')) { return Err(fail("Для копії від адміністратора вкажіть повний шлях, без ~.".into())); } else { cmd };
    let r = stream(Flow { d, cmd, first: pass.map(|p| format!("{p}\n").into_bytes()).unwrap_or_default(), input: None, output: Some(&f), most: 1 << 30, secs }, rx);
    if let Err(e) = r { let _ = std::fs::remove_dir_all(&k); return Err(match e { End::Failed(e) => fail(format!("Не вдалося зробити копію, крок не запущено. {e}")), e => e }); }
    let n = std::fs::metadata(&f).map_or(0, |m| m.len());
    crate::store::write(&k.join("device.json"), serde_json::json!({ "id": d.id, "name": d.name, "root": pass.is_some(), "paths": paths }).to_string().as_bytes()).map_err(fail)?;
    Ok((k, if n == 0 { tf("[на пристрої ще немає цих файлів, копіювати нічого]\n", &[]) } else { tf("[копію з пристрою збережено на цьому комп'ютері, {}]\n", &[&size(n)]) }))
}
/// Повертає файли на пристрій. Нові файли, яких у копії немає, не чіпає.
pub(crate) fn bring(k: &Path, pass: &str, rx: &Receiver<Ctl>) -> Result<(), End> {
    let fail = End::Failed; let v: serde_json::Value = std::fs::read(k.join("device.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or_else(|| fail("Копії вже немає.".into()))?;
    let id = v["id"].as_str().unwrap_or(""); let d = crate::device::load().map_err(fail)?.into_iter().find(|d| d.id == id).ok_or_else(|| fail(format!("Пристрою «{}» немає у списку. Додайте його: Налаштування, Пристрої.", v["name"].as_str().unwrap_or(""))))?;
    let win = d.sh() == "powershell"; let root = v["root"].as_bool().unwrap_or(false) && !win; let f = k.join(if win { "device.zip" } else { "device.tar" }); let n = std::fs::metadata(&f).map_or(0, |m| m.len()); if n == 0 { return Ok(()); }
    let cmd = if win { plain(&format!("{}{ZIP}$t=[IO.Path]::GetTempFileName();try{{$o=[IO.File]::Create($t);[Console]::OpenStandardInput().CopyTo($o);$o.Close();if((New-Object IO.FileInfo $t).Length -ne {n}){{exit 9}};$z=[IO.Compression.ZipFile]::OpenRead($t);foreach($e in $z.Entries){{[void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($e.FullName));$i=$e.Open();$w=New-Object IO.FileStream $e.FullName,'Create';$i.CopyTo($w);$w.Close();$i.Close()}};$z.Dispose()}}finally{{Remove-Item -Force $t -ErrorAction SilentlyContinue}}", WIN.replace("@P", "'~'"))) }
        else { let s = "sh -c 'cd / && exec tar -xpf -'"; if root { crate::device::lift(s) } else { s.into() } };
    let i = std::fs::File::open(&f).map_err(|e| fail(e.to_string()))?;
    stream(Flow { d: &d, cmd, first: if root { format!("{pass}\n").into_bytes() } else { vec![] }, input: Some(i), output: None, most: 0, secs: 600 }, rx)
}
pub(crate) fn push(d: &Device, from: &Path, to: &str, secs: u64, rx: &Receiver<Ctl>, on: &dyn Fn(Ev)) -> Result<(), End> {
    let f = std::fs::File::open(from).map_err(|e| End::Failed(format!("Не вдалося відкрити {}: {e}", from.display())))?; let m = f.metadata().map_err(|e| End::Failed(e.to_string()))?;
    if !m.is_file() { return Err(End::Failed(format!("{} не файл. Теку спершу запакуйте в архів.", from.display()))); }
    let n = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); let to = if !to.trim().is_empty() { to.trim() } else if d.via == "adb" { "/sdcard/Download/" } else { "~" };
    stream(Flow { d, cmd: push_cmd(d, to, &n, m.len()), first: vec![], input: Some(f), output: None, most: 0, secs }, rx)?;
    on(Ev::Out(tf("[надіслано {}, {}]\n", &[&n, &size(m.len())]).into_bytes())); Ok(())
}
/// Файл поза текою завдання не перезаписуємо: повернути його було б нічим.
pub(crate) fn pull(d: &Device, from: &str, to: &Path, ours: bool, secs: u64, rx: &Receiver<Ctl>, on: &dyn Fn(Ev)) -> Result<(), End> {
    let fail = |e: std::io::Error| End::Failed(format!("Не вдалося записати {}: {e}", to.display()));
    if !ours && to.exists() { return Err(End::Failed(format!("Файл {} уже є. Виберіть іншу назву.", to.display()))); }
    if let Some(p) = to.parent() { std::fs::create_dir_all(p).map_err(fail)?; }
    let mut t = to.as_os_str().to_owned(); t.push(".klats-part"); let t = PathBuf::from(t);
    let r = stream(Flow { d, cmd: pull_cmd(d, from), first: vec![], input: None, output: Some(&t), most: 0, secs }, rx).and_then(|_| std::fs::rename(&t, to).map_err(fail));
    if r.is_err() { let _ = std::fs::remove_file(&t); return r; }
    on(Ev::Out(tf("[отримано {}, {}]\n", &[&name_of(from), &size(std::fs::metadata(to).map_or(0, |m| m.len()))]).into_bytes())); Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn phones_and_limits() {
        let v = phone_list("* daemon started successfully\nList of devices attached\nSERIAL01 device product:flame model:Pixel_4 device:flame transport_id:1\nXYZ unauthorized usb:1-2\n\n");
        assert_eq!(v, [Phone { serial: "SERIAL01".into(), model: "Pixel 4".into(), ready: true }, Phone { serial: "XYZ".into(), model: "Android".into(), ready: false }]);
        // CMD на тому боці приймає рядок до 8191 символу, шлях у Windows буває до 260.
        assert!(encoded(BOSS).len() < 8000, "{}", encoded(BOSS).len()); assert!(encoded(&invite(&"x".repeat(110))).len() < 8000);
        let d = Device { shell: "powershell".into(), ..Default::default() }; let l = push_cmd(&d, &"ї".repeat(260), "файл.txt", 5).len(); assert!(l < 8000, "{l}");
        assert!(!crate::run::PRELUDE.contains('"') && !crate::run::PS.contains('"'), "лапки обірвали б параметр");
    }
}

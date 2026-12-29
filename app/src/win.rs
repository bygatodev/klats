//! Те, що вміє лише Windows: вікно, ярлики, реєстр, видалення.
use klats_core::lang::tr;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{atomic::{AtomicIsize, Ordering::SeqCst}, OnceLock};
use windows::core::{w, Interface, HSTRING, PCWSTR};
use windows::Win32::{Foundation::*, System::{Com::*, LibraryLoader::GetModuleHandleW}, UI::{Shell::*, WindowsAndMessaging::*}};
use winreg::{enums::*, RegKey};

const NO_WINDOW: u32 = 0x0800_0000;
fn wide(s: &str) -> HSTRING { HSTRING::from(s) }
static WND: AtomicIsize = AtomicIsize::new(0);
static ICON: AtomicIsize = AtomicIsize::new(0);
fn wnd() -> HWND { HWND(WND.load(SeqCst) as *mut _) }
pub fn set_window(h: isize) {
    WND.store(h, SeqCst);
    use windows::Win32::Graphics::Dwm::*;
    unsafe { let _ = DwmSetWindowAttribute(wnd(), DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as *const _, 4); }
}
/// Сховане вікно egui не малює, тому показуємо його напряму. Windows не дає програмі з фону стати наперед звичайним способом,
/// і вузьке вікно лишалося б за чужим розгорнутим: на мить робимо його «поверх усіх», це дозволено завжди.
pub fn show() {
    if WND.load(SeqCst) == 0 { return; }
    unsafe {
        let _ = ShowWindow(wnd(), SW_SHOW); if IsIconic(wnd()).as_bool() { let _ = ShowWindow(wnd(), SW_RESTORE); }
        let pinned = GetWindowLongPtrW(wnd(), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0; let f = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        if !pinned { let _ = SetWindowPos(wnd(), Some(HWND_TOPMOST), 0, 0, 0, 0, f); let _ = SetWindowPos(wnd(), Some(HWND_NOTOPMOST), 0, 0, 0, 0, f); }
        // Windows дає стати наперед лише тому, хто щойно мав подію від людини. Клац по сповіщенню дістається Провіднику, тож надсилаємо собі порожню подію миші.
        use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_MOUSE};
        if GetForegroundWindow() != wnd() { SendInput(&[INPUT { r#type: INPUT_MOUSE, ..Default::default() }], std::mem::size_of::<INPUT>() as i32); }
        let _ = SetForegroundWindow(wnd());
    }
}
/// Повертає вікно на екран, якщо його край вийшов за робочу частину.
pub fn keep_in() {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    unsafe {
        let (mut r, mut m) = (RECT::default(), MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() });
        if WND.load(SeqCst) == 0 || IsZoomed(wnd()).as_bool() || IsIconic(wnd()).as_bool() || GetWindowRect(wnd(), &mut r).is_err() || !GetMonitorInfoW(MonitorFromWindow(wnd(), MONITOR_DEFAULTTONEAREST), &mut m).as_bool() { return; }
        let w = m.rcWork; let (x, y) = (r.left.min(w.right - (r.right - r.left)).max(w.left), r.top.min(w.bottom - (r.bottom - r.top)).max(w.top));
        if (x, y) != (r.left, r.top) { let _ = SetWindowPos(wnd(), None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
    }
}
/// Знімає екран так, щоб Клаца на знімку не було, а на екрані він лишався. Старіша Windows цього не вміє: там вікно на мить ховається.
pub fn unseen<T>(f: impl FnOnce() -> T) -> T {
    use windows::Win32::Graphics::Dwm::DwmFlush; let wait = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
    unsafe {
        if WND.load(SeqCst) == 0 || !IsWindowVisible(wnd()).as_bool() { return f(); }
        if SetWindowDisplayAffinity(wnd(), WDA_EXCLUDEFROMCAPTURE).is_ok() { let _ = DwmFlush(); wait(120); let r = f(); let _ = SetWindowDisplayAffinity(wnd(), WDA_NONE); return r; }
        let _ = ShowWindow(wnd(), SW_HIDE); wait(450); let r = f(); show(); r
    }
}
pub fn hide() { unsafe { let _ = ShowWindow(wnd(), SW_HIDE); } }

// ---- значок біля годинника
const TRAY: u32 = WM_APP + 1;
type Act = Box<dyn Fn(&str) + Send + Sync>;
static ACT: OnceLock<Act> = OnceLock::new();
fn act(s: &str) { if let Some(f) = ACT.get() { f(s); } }
fn put(a: &mut [u16], s: &str) { let n = a.len() - 1; let v: Vec<u16> = s.encode_utf16().take(n).collect(); a[..v.len()].copy_from_slice(&v); a[v.len()] = 0; }
fn data(h: HWND) -> NOTIFYICONDATAW { NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, ..Default::default() } }
unsafe fn add(h: HWND) {
    let mut d = data(h); d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP; d.uCallbackMessage = TRAY; put(&mut d.szTip, tr("Клац"));
    d.hIcon = LoadIconW(GetModuleHandleW(None).ok().map(HINSTANCE::from), PCWSTR(1 as *const u16)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default();
    let _ = Shell_NotifyIconW(NIM_ADD, &d);
}
unsafe extern "system" fn proc(h: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    static AGAIN: OnceLock<u32> = OnceLock::new();
    let again = *AGAIN.get_or_init(|| RegisterWindowMessageW(w!("TaskbarCreated")));
    match m {
        TRAY => match b.0 as u32 & 0xffff {
            WM_LBUTTONUP => act("show"), NIN_BALLOONUSERCLICK => act("news"),
            WM_RBUTTONUP => if let Ok(p) = CreatePopupMenu() {
                for (i, t) in [(1, tr("Відкрити")), (2, tr("Вставити команду")), (0, ""), (3, tr("Вийти"))] { let _ = AppendMenuW(p, if i == 0 { MF_SEPARATOR } else { MF_STRING }, i, &wide(t)); }
                let mut c = POINT::default(); let _ = GetCursorPos(&mut c); let _ = SetForegroundWindow(h);
                let r = TrackPopupMenu(p, TPM_RETURNCMD | TPM_NONOTIFY, c.x, c.y, None, h, None); let _ = DestroyMenu(p);
                match r.0 { 1 => act("show"), 2 => act("paste"), 3 => act("quit"), _ => {} }
            },
            _ => {}
        },
        // Провідник перезапустився: значок треба додати знову.
        _ if m == again => add(h),
        _ => return DefWindowProcW(h, m, a, b),
    }
    LRESULT(0)
}
pub fn tray(f: Act) {
    if ACT.set(f).is_err() { return; }
    std::thread::spawn(|| unsafe {
        let i = GetModuleHandleW(None).map(HINSTANCE::from).unwrap_or_default();
        let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: i, lpszClassName: w!("klats-tray"), ..Default::default() };
        RegisterClassW(&c);
        let Ok(h) = CreateWindowExW(Default::default(), w!("klats-tray"), w!("klats"), WS_OVERLAPPED, 0, 0, 0, 0, None, None, Some(i), None) else { return };
        ICON.store(h.0 as isize, SeqCst); add(h);
        // Клац з правами адміністратора інакше не почує, що Провідник перезапустився, і значок зникне.
        let _ = ChangeWindowMessageFilterEx(h, RegisterWindowMessageW(w!("TaskbarCreated")), MSGFLT_ALLOW, None);
        let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
    });
}
pub fn untray() { let h = ICON.load(SeqCst); if h != 0 { unsafe { let _ = Shell_NotifyIconW(NIM_DELETE, &data(HWND(h as *mut _))); } } }
pub fn notify(title: &str, text: &str) {
    let h = ICON.load(SeqCst); if h == 0 { return; }
    let mut d = data(HWND(h as *mut _)); d.uFlags = NIF_INFO; d.dwInfoFlags = NIIF_USER | NIIF_RESPECT_QUIET_TIME; put(&mut d.szInfoTitle, title); put(&mut d.szInfo, if text.is_empty() { " " } else { text });
    unsafe { let _ = Shell_NotifyIconW(NIM_MODIFY, &d); }
}
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub fn autostart() -> bool { RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN).is_ok_and(|k| k.get_value::<String, _>("Klats").is_ok()) }
pub fn set_autostart(on: bool) -> Result<(), String> {
    let k = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN, KEY_SET_VALUE).map_err(|e| e.to_string())?;
    if on { k.set_value("Klats", &format!("\"{}\" --tray", std::env::current_exe().map_err(|e| e.to_string())?.display())).map_err(|e| e.to_string()) } else { let _ = k.delete_value("Klats"); Ok(()) }
}
pub fn message(text: &str, ask: bool) -> bool { unsafe { MessageBoxW(None, &wide(text), &wide(tr("Клац")), if ask { MB_YESNO | MB_ICONQUESTION } else { MB_OK | MB_ICONINFORMATION }) == IDYES } }
/// Виводить наперед вікно Claude Desktop, якщо воно відкрите.
pub fn claude_front() -> bool {
    use windows::Win32::System::Threading::*;
    unsafe extern "system" fn each(h: HWND, out: LPARAM) -> windows::core::BOOL {
        let mut pid = 0; GetWindowThreadProcessId(h, Some(&mut pid));
        if !IsWindowVisible(h).as_bool() || GetWindowTextLengthW(h) == 0 { return true.into(); }
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true.into() };
        let (mut b, mut n) = ([0u16; 1024], 1024u32); let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, windows::core::PWSTR(b.as_mut_ptr()), &mut n).is_ok(); let _ = CloseHandle(p);
        if ok && String::from_utf16_lossy(&b[..n as usize]).to_lowercase().ends_with("\\claude.exe") { *(out.0 as *mut isize) = h.0 as isize; return false.into(); }
        true.into()
    }
    let mut w = 0isize; unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut w as *mut isize as isize)); if w == 0 { return false; } let h = HWND(w as *mut _); if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); } SetForegroundWindow(h).as_bool() }
}
pub fn explore(p: &str) -> bool { unsafe { ShellExecuteW(None, w!("open"), &wide(p), None, None, SW_SHOWNORMAL).0 as isize > 32 } }

/// Дозволяє телефонам із домашньої мережі достукатися до Клаца. Правило лише для цієї програми й приватних адрес.
pub fn open_port() -> Result<(), String> {
    use std::os::windows::process::CommandExt; let me = exe(); let name = "Klats phone";
    let has = std::process::Command::new("netsh").args(["advfirewall", "firewall", "show", "rule", &format!("name={name}"), "verbose"]).creation_flags(0x0800_0000).output().is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&me.to_lowercase())); if has { return Ok(()); }
    let a = format!("advfirewall firewall add rule name=\"{name}\" dir=in action=allow program=\"{me}\" enable=yes profile=any remoteip=10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,100.64.0.0/10");
    let ok = unsafe { ShellExecuteW(None, w!("runas"), w!("netsh.exe"), &wide(&a), None, SW_HIDE).0 as isize > 32 }; if ok { Ok(()) } else { Err("Брандмауер Windows не дозволив з'єднання. Дозвольте Клац у його вікні або ввімкніть ще раз.".into()) }
}
// ---- встановлення
fn exe() -> String { std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default() }
fn hkcu() -> RegKey { RegKey::predef(HKEY_CURRENT_USER) }
const OWN: &str = r"Software\gato\Klats";
const UNKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Klats";
fn set_reg(path: &str, name: &str, v: &str) { if let Ok((k, _)) = hkcu().create_subkey(path) { let _ = k.set_value(name, &v); } }
pub fn installed() -> bool { hkcu().open_subkey(OWN).and_then(|k| k.get_value::<String, _>("Dir")).is_ok_and(|d| Path::new(&exe()).parent() == Some(Path::new(&d))) }
fn link(uk: bool) -> &'static str { if uk { "Клац.lnk" } else { "Klats.lnk" } }
fn start_menu(uk: bool) -> PathBuf { PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Start Menu\Programs").join(link(uk)) }
fn desktop(uk: bool) -> Option<PathBuf> { unsafe { let p = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); Some(PathBuf::from(s?).join(link(uk))) } }
fn shortcut(at: &Path, target: &str) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = (|| -> windows::core::Result<()> {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            l.SetPath(&wide(target))?; l.SetIconLocation(&wide(target), 0)?;
            l.cast::<IPersistFile>()?.Save(&wide(&at.display().to_string()), true)
        })();
    }
}
/// Прибирає програму зі старою назвою «Pult». true: на робочому столі був її ярлик.
fn drop_old() -> bool {
    let menu = start_menu(true).parent().map(Path::to_path_buf).unwrap_or_default(); let desk = desktop(true).and_then(|d| d.parent().map(Path::to_path_buf)); let mut had = false;
    for n in ["Pult.lnk", "Пульт.lnk"] { let _ = std::fs::remove_file(menu.join(n)); if let Some(d) = &desk { had |= std::fs::remove_file(d.join(n)).is_ok(); } }
    if let Ok(k) = hkcu().open_subkey_with_flags(RUN, KEY_READ | KEY_SET_VALUE) { if k.get_value::<String, _>("Pult").is_ok() { let _ = k.delete_value("Pult"); let _ = set_autostart(true); } }
    if let Ok(d) = hkcu().open_subkey(r"Software\gato\Pult").and_then(|k| k.get_value::<String, _>("Dir")) {
        if let Some(o) = klats_core::moved::old_config() { klats_core::moved::stop_old(&o); }
        // Файл звільняється за мить після виходу програми.
        let e = Path::new(&d).join("Pult.exe"); for _ in 0..20 { if !e.exists() || std::fs::remove_file(&e).is_ok() { break; } std::thread::sleep(std::time::Duration::from_millis(200)); }
        let _ = std::fs::remove_dir(&d);
    }
    for k in [r"Software\gato\Pult", r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Pult"] { let _ = hkcu().delete_subkey_all(k); }
    had
}
/// Викликає інсталятор: ярлики й запис для видалення.
pub fn register(desk: bool, fresh: bool) {
    let e = exe();
    let uk = !klats_core::lang::english();
    // Після зміни мови лишається один ярлик, а не два.
    let _ = std::fs::remove_file(start_menu(!uk)); let had = desktop(!uk).is_some_and(|d| std::fs::remove_file(d).is_ok()) | drop_old();
    shortcut(&start_menu(uk), &e);
    if let Some(d) = desktop(uk).filter(|_| fresh || had) { if desk || had { shortcut(&d, &e); } else { let _ = std::fs::remove_file(d); } }
    let dir = Path::new(&e).parent().map(|p| p.display().to_string()).unwrap_or_default();
    set_reg(OWN, "Dir", &dir);
    for (k, v) in [("DisplayName", tr("Клац")), ("DisplayVersion", env!("CARGO_PKG_VERSION")), ("Publisher", "gato"), ("DisplayIcon", &e), ("InstallLocation", &dir), ("UninstallString", &format!("\"{e}\" --uninstall"))] { set_reg(UNKEY, k, v); }
    if let Ok((k, _)) = hkcu().create_subkey(UNKEY) { let _ = k.set_value("NoModify", &1u32); let _ = k.set_value("NoRepair", &1u32); let _ = k.set_value("EstimatedSize", &((std::fs::metadata(&e).map_or(0, |m| m.len()) / 1024) as u32)); }
}
/// Прибирає ярлики, реєстр, дані й саму програму. Лише власні файли: теку видаляє, тільки якщо вона порожня.
pub fn uninstall(data: &Path) {
    let _ = set_autostart(false); let _ = klats_core::connect::off();
    let mine = installed();
    for p in [Some(start_menu(true)), Some(start_menu(false)), desktop(true), desktop(false)].into_iter().flatten() { let _ = std::fs::remove_file(p); }
    for k in [UNKEY, OWN] { let _ = hkcu().delete_subkey_all(k); }
    if let Some(o) = klats_core::moved::old_config() { let _ = std::fs::remove_dir_all(o); }
    let _ = std::fs::remove_dir_all(data);
    let e = exe();
    // Файл «lock» зайнятий цим процесом, і себе запущеним не видалити: це за мить зробить командний рядок.
    let safe = |d: &String| !d.contains(['%', '"', '&', '^']);
    let mut c = String::from("/d /c ping -n 3 127.0.0.1 >nul");
    let t = data.display().to_string();
    if safe(&t) { c += &format!(" & del /q \"{t}\\lock\" & rmdir \"{t}\""); }
    if let Some(d) = Path::new(&e).parent().map(|d| d.display().to_string()).filter(|d| mine && safe(d)) { c += &format!(" & del /q \"{e}\" & rmdir \"{d}\""); }
    {
        let _ = Command::new("cmd").raw_arg(c).current_dir(std::env::temp_dir()).creation_flags(NO_WINDOW).spawn();
    }
}

//! Знімок вікна або частини екрана, які вибрала людина. Сам Клац нічого не знімає й нікуди не надсилає: знімок спершу видно на екрані.
use klats_core::shot::Image;
#[cfg(windows)]
mod sys {
    use super::Image;
    use windows::Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS}, System::LibraryLoader::GetModuleHandleW, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};
    use windows::core::w;
    /// Видимі вікна інших програм, від верхнього до нижнього.
    pub fn windows() -> Vec<(isize, String)> {
        unsafe extern "system" fn each(h: HWND, out: LPARAM) -> windows::core::BOOL {
            let v = &mut *(out.0 as *mut Vec<(isize, String)>);
            let mut pid = 0; GetWindowThreadProcessId(h, Some(&mut pid)); let mut cloak = 0u32; let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloak as *mut _ as *mut _, 4);
            let mut r = RECT::default(); let _ = GetWindowRect(h, &mut r);
            if pid == std::process::id() || cloak != 0 || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || r.right - r.left < 60 || r.bottom - r.top < 40 || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 { return true.into(); }
            let mut b = [0u16; 256]; let n = GetWindowTextW(h, &mut b); let mut c = [0u16; 64]; let k = GetClassNameW(h, &mut c);
            if n > 0 && String::from_utf16_lossy(&c[..k as usize]) != "Progman" { v.push((h.0 as isize, String::from_utf16_lossy(&b[..n as usize]))); } true.into()
        }
        let mut v: Vec<(isize, String)> = vec![]; unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize)); } v
    }
    /// Малює в пам'ять і віддає пікселі. draw отримує полотно розміром w на h.
    unsafe fn paint(w: i32, h: i32, draw: impl FnOnce(HDC, HDC)) -> Option<Image> {
        if w <= 0 || h <= 0 || w > 20_000 || h > 20_000 { return None; }
        let s = GetDC(None); let m = CreateCompatibleDC(Some(s)); let mut p = std::ptr::null_mut();
        let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
        let b = CreateDIBSection(Some(m), &i, DIB_RGB_COLORS, &mut p, None, 0).ok(); let mut out = None;
        if let Some(b) = b { let old = SelectObject(m, b.into()); draw(m, s); let _ = GdiFlush();
            if !p.is_null() { let v = std::slice::from_raw_parts(p as *const u8, (w * h * 4) as usize); out = Some(Image { w: w as usize, h: h as usize, px: v.chunks_exact(4).flat_map(|c| [c[2], c[1], c[0], 255]).collect() }); }
            SelectObject(m, old); let _ = DeleteObject(b.into()); }
        let _ = DeleteDC(m); ReleaseDC(None, s); out
    }
    pub fn window(id: isize) -> Result<Image, String> {
        let h = HWND(id as *mut _); let bad = || "Вікно вже закрито або його не вдалося зняти.".to_string();
        unsafe {
            let (mut r, mut f) = (RECT::default(), RECT::default()); GetWindowRect(h, &mut r).map_err(|_| bad())?;
            // Без прозорої тіні навколо вікна.
            if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut f as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).is_err() { f = r; }
            let (w, t) = (r.right - r.left, r.bottom - r.top);
            // 2: разом із вмістом, який малює відеокарта (браузери, Electron).
            let i = [2, 0].into_iter().find_map(|f| paint(w, t, |m, _| { let _ = PrintWindow(h, m, PRINT_WINDOW_FLAGS(f)); }).filter(|i| !flat(i)));
            // Вікно не віддає вмісту: виводимо його наперед і знімаємо з екрана, а Клац на цю мить ховаємо.
            let i = match i { Some(i) => i, None => crate::win::unseen(|| { let _ = SetForegroundWindow(h); std::thread::sleep(std::time::Duration::from_millis(400)); paint(w, t, |m, s| { let _ = BitBlt(m, 0, 0, w, t, Some(s), r.left, r.top, SRCCOPY); }) }).ok_or_else(bad)? };
            let c = i.cut((f.left - r.left).max(0) as usize, (f.top - r.top).max(0) as usize, (f.right - f.left).max(0) as usize, (f.bottom - f.top).max(0) as usize); Ok(if c.empty() { i } else { c })
        }
    }
    /// Програма нічого не намалювала: суцільний колір.
    fn flat(i: &Image) -> bool { let a = &i.px[..4]; i.px.chunks_exact(4).step_by(97).all(|c| c == a) }
    /// with: разом із вікном Клаца.
    pub fn screen(with: bool) -> Result<Image, String> { if with { snap() } else { crate::win::unseen(snap) } }
    fn snap() -> Result<Image, String> { unsafe { let g = |i| GetSystemMetrics(i); let (x, y, w, h) = (g(SM_XVIRTUALSCREEN), g(SM_YVIRTUALSCREEN), g(SM_CXVIRTUALSCREEN), g(SM_CYVIRTUALSCREEN)); paint(w, h, |m, s| { let _ = BitBlt(m, 0, 0, w, h, Some(s), x, y, SRCCOPY); }).ok_or_else(|| "Не вдалося зняти екран.".into()) } }
    /// Завмерлий екран, на якому людина обводить потрібне.
    struct Pick { w: i32, h: i32, main: RECT, lit: HDC, dim: HDC, back: HDC, font: HFONT, hint: Vec<u16>, from: Option<POINT>, to: POINT, done: Option<Option<RECT>> }
    impl Pick {
        fn area(&self) -> RECT { let Some(a) = self.from else { return RECT::default() }; let b = self.to; RECT { left: a.x.min(b.x).max(0), top: a.y.min(b.y).max(0), right: a.x.max(b.x).min(self.w), bottom: a.y.max(b.y).min(self.h) } }
        unsafe fn draw(&self, d: HDC) {
            let (b, r) = (self.back, self.area()); let _ = BitBlt(b, 0, 0, self.w, self.h, Some(self.dim), 0, 0, SRCCOPY);
            let _ = SetBkMode(b, TRANSPARENT); SetTextColor(b, COLORREF(0x00F2_F2F2)); let old = SelectObject(b, self.font.into());
            let green = CreateSolidBrush(COLORREF(0x0092_CC2A)); let dark = CreateSolidBrush(COLORREF(0x001B_1918));
            let label = |t: &[u16], x: i32, y: i32, mid: bool| { let mut t = t.to_vec(); let mut z = RECT::default(); DrawTextW(b, &mut t, &mut z, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX); let (w, h) = (z.right + 28, z.bottom + 14); let x = if mid { x - w / 2 } else { x.min(self.w - w).max(0) };
                let mut q = RECT { left: x, top: y, right: x + w, bottom: y + h }; FillRect(b, &q, dark); FrameRect(b, &q, green); DrawTextW(b, &mut t, &mut q, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX); };
            if self.from.is_some() {
                let (w, h) = (r.right - r.left, r.bottom - r.top); let _ = BitBlt(b, r.left, r.top, w, h, Some(self.lit), r.left, r.top, SRCCOPY);
                for i in 1..3 { let q = RECT { left: r.left - i, top: r.top - i, right: r.right + i, bottom: r.bottom + i }; FrameRect(b, &q, green); }
                let t: Vec<u16> = format!("{w} × {h}").encode_utf16().collect(); label(&t, r.left, if r.bottom + 50 < self.h { r.bottom + 8 } else { (r.top - 46).max(0) }, false);
            } else { label(&self.hint, (self.main.left + self.main.right) / 2, self.main.top + 40, true); }
            SelectObject(b, old); let _ = DeleteObject(green.into()); let _ = DeleteObject(dark.into()); let _ = BitBlt(d, 0, 0, self.w, self.h, Some(b), 0, 0, SRCCOPY);
        }
    }
    unsafe extern "system" fn on_pick(h: HWND, m: u32, a: WPARAM, l: LPARAM) -> LRESULT {
        let p = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Pick; if p.is_null() { return DefWindowProcW(h, m, a, l); } let p = &mut *p;
        let at = || POINT { x: (l.0 & 0xFFFF) as i16 as i32, y: ((l.0 >> 16) & 0xFFFF) as i16 as i32 };
        match m {
            WM_PAINT => { let mut s = PAINTSTRUCT::default(); let d = BeginPaint(h, &mut s); p.draw(d); let _ = EndPaint(h, &s); }
            WM_ERASEBKGND => return LRESULT(1),
            WM_LBUTTONDOWN => { let _ = SetForegroundWindow(h); SetCapture(h); p.from = Some(at()); p.to = at(); let _ = InvalidateRect(Some(h), None, false); }
            WM_MOUSEMOVE => if p.from.is_some() { p.to = at(); let _ = InvalidateRect(Some(h), None, false); },
            // Випадкове натискання без обведення не рахуємо.
            WM_LBUTTONUP => if p.from.is_some() { p.to = at(); let r = p.area(); let _ = ReleaseCapture(); if r.right - r.left >= 8 && r.bottom - r.top >= 8 { p.done = Some(Some(r)); } else { p.from = None; let _ = InvalidateRect(Some(h), None, false); } },
            WM_RBUTTONUP | WM_CLOSE => p.done = Some(None),
            // Esc діє, навіть якщо Windows лишила клавіатуру іншому вікну.
            WM_KEYDOWN if a.0 == VK_ESCAPE.0 as usize => p.done = Some(None),
            WM_TIMER => if GetAsyncKeyState(VK_ESCAPE.0 as i32) != 0 { p.done = Some(None); },
            _ => return DefWindowProcW(h, m, a, l),
        } LRESULT(0)
    }
    /// Людина обводить частину екрана. None: передумала.
    pub fn area(hint: &str, with: bool) -> Result<Option<Image>, String> {
        let i = screen(with)?; let bad = || "Не вдалося зняти екран.".to_string();
        unsafe {
            let g = |i| GetSystemMetrics(i); let (x, y, w, h) = (g(SM_XVIRTUALSCREEN), g(SM_YVIRTUALSCREEN), i.w as i32, i.h as i32);
            let s = GetDC(None); let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
            let sheet = |k: u32| { let d = CreateCompatibleDC(Some(s)); let mut q = std::ptr::null_mut(); let b = CreateDIBSection(Some(d), &info, DIB_RGB_COLORS, &mut q, None, 0).ok().filter(|_| !q.is_null())?;
                if k > 0 { let v = std::slice::from_raw_parts_mut(q as *mut u8, i.px.len()); for (o, c) in v.chunks_exact_mut(4).zip(i.px.chunks_exact(4)) { for n in 0..3 { o[n] = (c[2 - n] as u32 * k / 100) as u8; } } }
                let old = SelectObject(d, b.into()); Some((d, b, old)) };
            let all = [sheet(100), sheet(45), sheet(0)]; let font = CreateFontW(-18, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
            let mut out = Err(bad());
            if let [Some(lit), Some(dim), Some(back)] = &all {
                let mut p = Pick { w, h, main: RECT { left: -x, top: -y, right: g(SM_CXSCREEN) - x, bottom: g(SM_CYSCREEN) - y }, lit: lit.0, dim: dim.0, back: back.0, font, hint: hint.encode_utf16().collect(), from: None, to: POINT::default(), done: None };
                let me: HINSTANCE = GetModuleHandleW(None).map_err(|e| e.to_string())?.into(); let class = w!("KlatsArea");
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(on_pick), hInstance: me, lpszClassName: class, hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(), ..Default::default() });
                if let Ok(v) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class, w!("Klats"), WS_POPUP, x, y, w, h, None, None, Some(me), None) {
                    SetWindowLongPtrW(v, GWLP_USERDATA, &mut p as *mut Pick as isize); GetAsyncKeyState(VK_ESCAPE.0 as i32); SetTimer(Some(v), 1, 40, None); let _ = ShowWindow(v, SW_SHOW); let _ = SetForegroundWindow(v);
                    let mut m = MSG::default(); let q = &raw const p.done; while (*q).is_none() && GetMessageW(&mut m, None, 0, 0).0 > 0 { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
                    let r = q.read().flatten(); SetWindowLongPtrW(v, GWLP_USERDATA, 0); let _ = KillTimer(Some(v), 1); let _ = DestroyWindow(v);
                    out = Ok(r.map(|r| i.cut(r.left as usize, r.top as usize, (r.right - r.left) as usize, (r.bottom - r.top) as usize)));
                }
            }
            for (d, b, old) in all.into_iter().flatten() { SelectObject(d, old); let _ = DeleteObject(b.into()); let _ = DeleteDC(d); } let _ = DeleteObject(font.into()); ReleaseDC(None, s); out
        }
    }
}
#[cfg(windows)]
pub use sys::*;
/// У Linux вікно вибирає сама система: так працює і Wayland, і X11.
#[cfg(unix)]
pub fn pick() -> Result<Image, String> {
    use zbus::{blocking::{Connection, MessageIterator, Proxy}, zvariant::{OwnedValue, Value}, MatchRule};
    use std::collections::HashMap;
    let no = |_: zbus::Error| "Ця система не вміє показати вибір вікна. Зробіть знімок своєю програмою, скопіюйте його й натисніть «З буфера обміну».".to_string();
    let c = Connection::session().map_err(no)?; let t = format!("klats{}", std::process::id());
    let me = c.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default(); let path = format!("/org/freedesktop/portal/desktop/request/{me}/{t}");
    let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal).interface("org.freedesktop.portal.Request").and_then(|b| b.member("Response")).and_then(|b| b.path(path.as_str())).map_err(no)?.build();
    let mut it = MessageIterator::for_match_rule(rule, &c, Some(4)).map_err(no)?;
    let p = Proxy::new(&c, "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Screenshot").map_err(no)?;
    let o: HashMap<&str, Value> = HashMap::from([("interactive", Value::from(true)), ("handle_token", Value::from(t.as_str()))]);
    let _: zbus::zvariant::OwnedObjectPath = p.call("Screenshot", &("", o)).map_err(no)?;
    let m = it.next().ok_or("Знімок не зроблено.")?.map_err(no)?; let (code, r): (u32, HashMap<String, OwnedValue>) = m.body().deserialize().map_err(no)?;
    if code != 0 { return Err("Знімок скасовано.".into()); }
    let u = r.get("uri").and_then(|v| <&str>::try_from(v).ok()).ok_or("Знімок не зроблено.")?; let f = unquote(u.strip_prefix("file://").unwrap_or(u));
    let i = read(&std::fs::read(&f).map_err(|e| e.to_string())?); let _ = std::fs::remove_file(&f); i
}
#[cfg(unix)]
fn unquote(s: &str) -> std::path::PathBuf { use std::os::unix::ffi::OsStringExt; let b = s.as_bytes(); let (mut o, mut i) = (vec![], 0); while i < b.len() { if b[i] == b'%' && i + 2 < b.len() { if let Ok(x) = u8::from_str_radix(&s[i + 1..i + 3], 16) { o.push(x); i += 3; continue; } } o.push(b[i]); i += 1; } std::ffi::OsString::from_vec(o).into() }
#[cfg(unix)]
fn read(b: &[u8]) -> Result<Image, String> {
    let mut d = png::Decoder::new(std::io::Cursor::new(b)); d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA); let mut r = d.read_info().map_err(|e| e.to_string())?;
    let mut v = vec![0; r.output_buffer_size().ok_or("Знімок завеликий.")?]; let i = r.next_frame(&mut v).map_err(|e| e.to_string())?; v.truncate(i.buffer_size());
    let px = match i.color_type { png::ColorType::Rgba => v, png::ColorType::GrayscaleAlpha => v.chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(), _ => return Err("Незнайомий вигляд знімка.".into()) }; Ok(Image { w: i.width as usize, h: i.height as usize, px })
}
/// Знімок, зроблений звичною програмою: Win+Shift+S або Print Screen.
pub fn clipboard() -> Option<Image> { let i = arboard::Clipboard::new().ok()?.get_image().ok()?; Some(Image { w: i.width, h: i.height, px: i.bytes.into_owned() }).filter(|i| !i.empty()) }
#[cfg(all(test, unix))]
mod tests { use super::*; #[test] fn paths_and_png() { assert_eq!(unquote("/tmp/%D0%B0%20b.png"), std::path::PathBuf::from("/tmp/а b.png")); let (_, b) = klats_core::shot::pack(&Image { w: 20, h: 10, px: [9u8, 8, 7, 255].repeat(200) }).unwrap(); let i = read(&b).unwrap(); assert_eq!((i.w, i.h, &i.px[..4]), (20, 10, &[9u8, 8, 7, 255][..])); } }

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod grab;
#[cfg(unix)]
mod cli;
#[cfg(unix)]
mod lin;
mod ui;
mod update;
#[cfg(windows)]
mod win;
use klats_core::{lang::{self, tf, tr}, store::{config_dir, Settings}};

fn main() {
    if klats_core::device::askpass() { return; }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--helper") { klats_core::elevate::helper_main(&args[1..]); return; }
    if args.first().is_some_and(|a| a == "--mcp") { klats_core::mcp::main(args.iter().any(|a| a == "--ext")); return; }
    if args.first().is_some_and(|a| a == "--mcp-one") { klats_core::mcp::one(); return; }
    #[cfg(unix)]
    if let [a, b] = args.as_slice() { if a == "--guard" { if let Ok(p) = b.parse() { klats_core::run::guard_main(p); } return; } }
    // Старий міст Пульта хотів відкрити своє вікно, а на його місці вже Клац. Якщо Клац працює, вікно не турбуємо.
    if klats_core::moved::from_old_bridge() { klats_core::mcp::launch(); return; }
    klats_core::moved::run();
    #[cfg(unix)] lin::drop_old();
    lang::set(&Settings::load().lang);
    let has = |a: &str| args.iter().any(|x| x == a);
    let dir = config_dir();
    let _ = std::fs::create_dir_all(&dir);
    if has("--quit") { let _ = std::fs::write(dir.join("quit"), ""); return; }
    #[cfg(windows)]
    {
        if has("--register") { win::register(has("--desktop"), has("--fresh")); return; }
        if has("--uninstall") { if win::message(tr("Видалити Клац? Тека з завданнями й результатами залишиться."), true) { let _ = std::fs::write(dir.join("quit"), ""); std::thread::sleep(std::time::Duration::from_millis(1500)); win::uninstall(&dir); } return; }
    }
    #[cfg(unix)]
    {
        let bare = std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none();
        if !args.is_empty() && !has("--tray") || bare { std::process::exit(cli::main(&args)); }
    }
    // Одна копія: друга лише показує вікно першої.
    let lock = std::fs::File::create(dir.join("lock"));
    if lock.as_ref().is_ok_and(|f| f.try_lock().is_err()) { let _ = std::fs::write(dir.join("show"), ""); return; }
    for f in ["show", "quit"] { let _ = std::fs::remove_file(dir.join(f)); }
    std::thread::spawn(klats_core::moved::retire);
    let set = Settings::load();
    // Запуск разом із системою: одразу біля годинника.
    let hidden = has("--tray") && set.tray;
    if hidden { std::env::set_var("KLATS_HIDDEN", "1"); }
    let icon = egui::IconData { rgba: include_bytes!("../../assets/icon64.rgba").to_vec(), width: 64, height: 64 };
    let mut v = egui::ViewportBuilder::default().with_title(tr("Клац")).with_inner_size([set.size[0] * set.zoom, set.size[1] * set.zoom]).with_min_inner_size([ui::MIN.x * set.zoom, ui::MIN.y * set.zoom]).with_decorations(false).with_icon(icon).with_app_id("gato.klats");
    if hidden { v = v.with_visible(false); }
    if set.on_top { v = v.with_always_on_top(); }
    let opt = eframe::NativeOptions { viewport: v, centered: true, renderer: eframe::Renderer::Glow, persist_window: false, ..Default::default() };
    let r = eframe::run_native("klats", opt, Box::new(move |cc| {
        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) { win::set_window(h.hwnd.get()); }
        }
        ui::VISIBLE.store(!hidden, std::sync::atomic::Ordering::SeqCst);
        Ok(Box::new(ui::App::new(cc, set)))
    }));
    #[cfg(windows)]
    if let Err(e) = &r { win::message(&tf("Вікно не відкрилося: {}. Оновіть драйвер відеокарти.", &[&e]), false); }
    #[cfg(unix)]
    if let Err(e) = &r { eprintln!("{}", tf("Вікно не відкрилося: {}\nБез вікна: klats help", &[&e])); }
    std::process::exit(r.is_err() as i32);
}

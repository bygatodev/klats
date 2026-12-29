//! Те, що потрібно лише в Linux: значок біля годинника, сповіщення з кнопкою, запуск разом із системою.
use klats_core::lang::tr;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{atomic::{AtomicBool, Ordering::SeqCst}, Arc, OnceLock};
use std::time::Duration;

/// Значок справді видно: лише тоді хрестик може ховати вікно. У GNOME без розширення його немає.
pub static TRAY: AtomicBool = AtomicBool::new(false);
type Act = Arc<dyn Fn(&str) + Send + Sync>;
struct Tray { act: Act }
impl ksni::Tray for Tray {
    fn id(&self) -> String { "gato.klats".into() }
    fn title(&self) -> String { tr("Клац").into() }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        // StatusNotifierItem чекає ARGB, а не RGBA.
        let d = include_bytes!("../../assets/icon64.rgba").chunks_exact(4).flat_map(|p| [p[3], p[0], p[1], p[2]]).collect();
        vec![ksni::Icon { width: 64, height: 64, data: d }]
    }
    fn tool_tip(&self) -> ksni::ToolTip { ksni::ToolTip { title: tr("Клац").into(), ..Default::default() } }
    fn activate(&mut self, _: i32, _: i32, _: Option<String>) { (self.act)("show"); }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        let m = |t: &'static str, a: &'static str| ksni::menu::StandardItem { label: tr(t).into(), activate: Box::new(move |s: &mut Self, _| (s.act)(a)), ..Default::default() }.into();
        vec![m("Відкрити", "show"), m("Вставити команду", "paste"), ksni::MenuItem::Separator, m("Вийти", "quit")]
    }
    fn tray_available(&self) { TRAY.store(true, SeqCst); }
    fn tray_unavailable(&self, _: ksni::Error) -> bool {
        // Панель зникла: сховане вікно більше нічим відкрити, тож показуємо його.
        TRAY.store(false, SeqCst); (self.act)("show"); true
    }
}
/// Під час входу в систему панель може з'явитися пізніше за Клац, тому пробуємо хвилину. late: значка так і немає.
pub fn tray(act: Act, late: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        use ksni::blocking::TrayMethods;
        for _ in 0..30 {
            if let Ok(h) = (Tray { act: act.clone() }).spawn() { TRAY.store(true, SeqCst); static KEEP: OnceLock<ksni::blocking::Handle<Tray>> = OnceLock::new(); let _ = KEEP.set(h); return; }
            std::thread::sleep(Duration::from_secs(2));
        }
        late();
    });
}
/// Клац по сповіщенню відкриває вікно, якщо система це вміє.
pub fn notify(title: &str, body: &str, id: String) {
    let Some(p) = klats_core::run::find("notify-send") else { return };
    static CLICK: OnceLock<bool> = OnceLock::new();
    let click = *CLICK.get_or_init(|| Command::new(&p).arg("--help").stdin(Stdio::null()).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("--action")));
    let (title, body) = (title.to_string(), body.to_string());
    std::thread::spawn(move || {
        let mut c = Command::new(p); c.args(["-a", tr("Клац"), "-i", "gato.klats"]);
        if click { c.args(["--action", &format!("default={}", tr("Відкрити"))]); }
        if let Ok(o) = c.args(["--", &title, &body]).stdin(Stdio::null()).stderr(Stdio::null()).output() { if click && String::from_utf8_lossy(&o.stdout).trim() == "default" { let _ = std::fs::write(klats_core::store::config_dir().join("show"), &id); } }
    });
}
fn auto() -> Option<PathBuf> { Some(std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?.join("autostart").join("gato.klats.desktop")) }
/// Автозапуск зі старою назвою програми.
pub fn drop_old() { if let Some(p) = auto().map(|p| p.with_file_name("gato.pult.desktop")).filter(|p| p.is_file()) { if set_autostart(true).is_ok() { let _ = std::fs::remove_file(p); } } }
pub fn autostart() -> bool { auto().is_some_and(|p| p.is_file()) }
pub fn set_autostart(on: bool) -> Result<(), String> {
    let p = auto().ok_or(tr("Не знайдено домашньої теки."))?;
    if !on { return match std::fs::remove_file(&p) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()), _ => Ok(()) }; }
    let e = std::env::current_exe().map_err(|e| e.to_string())?.display().to_string();
    // Правила лапок для Exec: сам шлях у лапках, а в ньому екрановано \ " ` $ і подвоєно %.
    let e: String = e.chars().flat_map(|c| match c { '"' | '`' | '$' => vec!['\\', '\\', c], '\\' => vec!['\\'; 4], '%' => vec!['%', '%'], c => vec![c] }).collect();
    klats_core::store::write(&p, format!("[Desktop Entry]\nType=Application\nName={}\nExec=\"{e}\" --tray\nIcon=gato.klats\nX-GNOME-Autostart-enabled=true\n", tr("Клац")).as_bytes())
}

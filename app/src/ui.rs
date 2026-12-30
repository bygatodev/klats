//! Вікно: зліва черга, справа завдання з кодом, кнопками й живим виводом.
use egui::*;
use klats_core::{compose, cable::{self, Gadget}, seek::{self, Hit}, device::{self, Device, Found}, far::{self, Phone}, ready, remind::{self, Every, Remind}, shot::{self, Image}, lang::{self, msg, tf, tr}, live::{Live, St, Wake}, run::Via, store::{config_dir, now, Cache, CODE_H, OUT_H, SIDE, Entry, Place, Room, Settings, Store}, task::{Ask, Kind, Shell, Step, Task}, want::Want};
use klats_ui::*;
use crate::update;
use klats_core::link::{Happened, Hub};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{atomic::{AtomicBool, AtomicU64, Ordering::SeqCst}, mpsc::{channel, Receiver, Sender}, Arc, Mutex, Weak};
use std::time::{Duration, Instant, SystemTime};

#[path = "more.rs"]
mod more;
const BAR: f32 = 36.0;
/// Черга мініатюрами; вужчий за NEAR список теж стає таким.
const RAIL: f32 = 52.0;
const NEAR: f32 = 120.0;
/// Дві літери назви: перші букви перших двох слів.
fn letters(s: &str) -> String {
    let w: Vec<&str> = s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    match w.as_slice() { [] => "?".into(), [a] => a.chars().take(2).collect::<String>(), [a, b, ..] => a.chars().take(1).chain(b.chars().take(1)).collect() }.to_uppercase()
}
/// М'яке світіння кольором стану. Нове завдання (at) кілька секунд дихає, далі лишається ледь помітним, доки завдання не відкрили.
fn glow(ui: &Ui, r: Rect, col: Color32, at: Option<Instant>) {
    let s = at.map_or(99.0, |t| t.elapsed().as_secs_f32()); let live = s < 6.0;
    let a = if live { ui.ctx().request_repaint_after(Duration::from_millis(40)); 12.0 + 16.0 * (1.0 - s / 6.0) * (0.5 - 0.5 * (s * std::f32::consts::TAU / 1.5).cos()) } else { 12.0 };
    ui.painter().rect_filled(r, 7.0, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a as u8));
    ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(0.0, 7.0), vec2(2.5, r.height() - 14.0)), 1.0, col);
    // Щойно прийшло: ще й обводка.
    if at.is_some() { ui.painter().rect_stroke(r, 7.0, Stroke::new(1.0_f32, col), StrokeKind::Inside); }
}
const CODE: Color32 = c(16, 17, 19);
const OUT: Color32 = c(205, 209, 214);
const PLACES: [(Place, &str); 3] = [(Place::Inbox, "Черга"), (Place::Library, "Збережені"), (Place::Archive, "Історія")];

pub fn word(s: St) -> &'static str { match s { St::New => tr("Не запускали"), St::Running => tr("Виконується"), St::Ok => tr("Готово"), St::Failed => tr("Помилка"), St::Stopped => tr("Зупинено"), St::Timeout => tr("Вичерпано час"), St::Error => tr("Не запустилося"), St::Skipped => tr("Пропущено") } }
fn color(s: St) -> Color32 { match s { St::New => OFF, St::Running => BLUE, St::Ok => GREEN, St::Skipped => DIM, St::Stopped | St::Timeout => GOLD, _ => RED } }
/// Колір завдання: нове біле, виконане зелене, виконане частково оранжеве, невиконане червоне, у роботі синє.
fn state(l: &Live) -> (&'static str, Color32) {
    let some = l.runs.iter().any(|r| r.st == St::Ok);
    match l.status() { "failed" | "error" | "timeout" | "stopped" if some => (tr("Виконано частково"), GOLD), "stopped" => (tr("Зупинено"), RED), "timeout" => (tr("Вичерпано час"), RED), "ok" => (tr("Готово"), GREEN), "running" => (tr("Виконується"), BLUE), "question" => (tr("Питання до Claude"), BLUE), "declined" => (tr("Відхилено"), GOLD), "not-run" => (tr("Чекає на вас"), LIGHT), "partial" => (tr("Виконано частково"), GOLD), _ => (tr("Помилка"), RED) }
}
/// Пояснення біля кнопки, а коли не вміщується, то під нею.
fn beside(ui: &mut Ui, s: &str) {
    let g = ui.painter().layout_no_wrap(s.into(), font(12.5), DIM); let left = ui.available_size_before_wrap().x;
    if g.size().x <= left { let (r, _) = ui.allocate_exact_size(vec2(g.size().x, 28.0), Sense::hover()); ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, DIM); return; }
    ui.end_row(); let g = ui.painter().layout(s.into(), font(12.5), DIM, ui.max_rect().width()); let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover()); ui.painter().galley(r.min, g, DIM);
}
fn ago(t: SystemTime) -> String { let s = t.elapsed().map_or(0, |d| d.as_secs()); match s { 0..=59 => tr("щойно").into(), 60..=3599 => tf("{} хв тому", &[&(s / 60)]), 3600..=86399 => tf("{} год тому", &[&(s / 3600)]), _ => tf("{} дн. тому", &[&(s / 86400)]) } }
fn brief(t: SystemTime) -> String { let s = t.elapsed().map_or(0, |d| d.as_secs()); match s { 0..=59 => String::new(), 60..=3599 => tf("{} хв", &[&(s / 60)]), 3600..=86399 => tf("{} год", &[&(s / 3600)]), _ => tf("{} дн.", &[&(s / 86400)]) } }
fn secs(s: f32) -> String { if s < 60.0 { tf("{} с", &[&format!("{s:.1}")]) } else { tf("{} хв {} с", &[&(s as u32 / 60), &(s as u32 % 60)]) } }

/// Вікно на екрані; у фокусі; закінчених запусків.
/// Менше за це вікно не стискається за будь-якого масштабу.
pub const MIN: Vec2 = vec2(420.0, 320.0);
pub static VISIBLE: AtomicBool = AtomicBool::new(true);
static FOCUS: AtomicBool = AtomicBool::new(true);
static NOTIFY: AtomicBool = AtomicBool::new(true);
static ENDS: AtomicU64 = AtomicU64::new(0);
#[derive(Default)]
struct Lists { v: [Vec<Entry>; 3], n: u64, show: bool, quit: bool, paste: bool, new: Option<String> }
/// Сповіщення лише тоді, коли людина не дивиться у вікно.
fn notify(title: &str, body: &str) { notify_of("", title, body) }
/// Завдання останнього сповіщення: клац по ньому відкриває саме це завдання.
static ABOUT: Mutex<String> = Mutex::new(String::new());
fn notify_of(id: &str, title: &str, body: &str) {
    if !NOTIFY.load(SeqCst) || VISIBLE.load(SeqCst) && FOCUS.load(SeqCst) { return; }
    *ABOUT.lock().unwrap() = id.into();
    #[cfg(windows)] crate::win::notify(title, body);
    #[cfg(not(windows))] crate::lin::notify(title, body, id.into());
}
fn reveal(_ctx: &Context) {
    VISIBLE.store(true, SeqCst);
    #[cfg(windows)] crate::win::show();
    #[cfg(not(windows))] { for c in [ViewportCommand::Visible(true), ViewportCommand::Minimized(false), ViewportCommand::Focus] { _ctx.send_viewport_cmd(c); } _ctx.request_repaint(); }
}
type Shared = Arc<Mutex<Live>>;
/// Рухає черги незалежно від вікна: воно може бути сховане.
/// Питає GitHub про нову версію. Знайдене бачать і вікно, і телефон.
fn seek_news(news: &Arc<Mutex<update::State>>, asked: &Mutex<Option<Instant>>, hub: &Arc<Hub>, wake: &Wake) {
    { let mut n = news.lock().unwrap(); if !update::enabled() || matches!(*n, update::State::Checking | update::State::Loading(_) | update::State::Loaded(_)) { return; } *n = update::State::Checking; }
    *asked.lock().unwrap() = Some(Instant::now()); let (n, wake, hub) = (news.clone(), wake.clone(), hub.clone());
    std::thread::spawn(move || { let s = match update::check() { Ok(None) => update::State::Latest, Ok(Some(i)) => { *hub.latest.lock().unwrap() = i.version.clone(); update::State::Ready(i) } Err(e) => update::State::Failed(e) }; *n.lock().unwrap() = s; wake(); });
}
/// Раз на добу, перший раз за хвилину після запуску. Окремо від вікна: сховане вікно не малюється й нічого б не перевірило.
fn daily(news: Arc<Mutex<update::State>>, asked: Arc<Mutex<Option<Instant>>>, hub: Arc<Hub>, wake: Wake) {
    std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(60)); loop { let due = asked.lock().unwrap().is_none_or(|t| t.elapsed().as_secs() > 86_400); if due && Settings::load().updates { seek_news(&news, &asked, &hub, &wake); } std::thread::sleep(Duration::from_secs(30)); } });
}
fn drive(all: Arc<Mutex<Vec<Weak<Mutex<Live>>>>>, ctx: Context) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(60));
        let v: Vec<Shared> = { let mut a = all.lock().unwrap(); a.retain(|w| w.strong_count() > 0); a.iter().filter_map(Weak::upgrade).collect() };
        for l in v {
            let mut l = l.lock().unwrap();
            if !l.poll() { if let Some(s) = l.waits() { notify_of(&l.task.id, tr("Схоже, програма чекає на відповідь"), &format!("{}: {s}", l.task.title)); ctx.request_repaint(); } continue; }
            if !l.running() {
                ENDS.fetch_add(1, SeqCst);
                let (s, _) = state(&l); notify_of(&l.task.id, &format!("{s}: {}", l.task.title), &l.runs.iter().zip(&l.task.steps).find(|(r, s)| r.st.bad() && !s.may_fail).map(|(_, s)| tf("Крок «{}»", &[&s.title])).unwrap_or_default());
            }
            ctx.request_repaint();
        }
    });
}
#[derive(PartialEq)]
enum View { Task, Compose, Settings, Devices, Show, Phones, Drop }
/// Вікно, яке людина показує Claude. Знімок видно тут до надсилання.
#[derive(Default)]
struct Cam { to: Option<(Spot, Option<usize>)>, #[cfg(windows)] list: Vec<(isize, String)>, pic: Option<(Image, String, TextureHandle)>, whole: Option<Image>, #[cfg(windows)] with: bool, pull: Option<Pos2>, note: String, busy: bool }
/// Пристрій, який додають або змінюють.
struct Form { d: Device, port: String, busy: bool, bad: Option<String>, /// Пристрій озвався й показав ключ: людина бачить відбиток.
    seen: bool, locked: bool, ready: bool, back: bool, pass: String }
enum Heard { Link(Happened), Wired(Result<(), String>), Near(String, bool), Pic(Result<(Image, String), String>), Cable(Vec<Gadget>), Phones(Option<Vec<Phone>>), Hit(Hit), Sought(f32), Probe(String, Result<Found, String>), Closed(String, Result<(), String>) }
#[derive(Default)]
struct Draft { title: String, text: String, shell: Option<Shell>, admin: bool, terminal: bool }
struct Open { live: Shared, past: HashMap<usize, bool>, back: Option<usize>, input: String, edit: Option<usize>, ask: Option<Option<usize>>, changed: Option<Instant>, at: Option<usize>, fold: HashMap<usize, bool>, was: bool, turn: Option<Instant>, typed: Option<Instant>, asks: bool, news: Vec<bool>, got: (Option<Instant>, bool), jump: Option<usize> }
impl Open { fn new(live: Live, changed: Option<Instant>) -> Self { Self::with(Arc::new(Mutex::new(live)), changed) }
    fn with(live: Shared, changed: Option<Instant>) -> Self { Self { jump: None, live, past: HashMap::new(), back: None, input: String::new(), edit: None, ask: None, changed, at: None, fold: HashMap::new(), was: false, turn: None, typed: None, asks: false, news: vec![], got: (None, false) } } }
type Spot = (u8, String);
enum Pick { Ask(Spot, usize, PathBuf), Root(PathBuf), Apk(PathBuf) }

pub struct App {
    set: Settings, store: Result<Store, String>, lists: Arc<Mutex<Lists>>, kick: Sender<()>, seen: u64, view: View, tab: usize, sel: Option<Spot>,
    open: HashMap<Spot, Open>, draft: Draft, msg: Option<(bool, String, Instant)>, picked: (Sender<Pick>, Receiver<Pick>), known: Option<Vec<String>>, closing: bool, erase: Option<Spot>, wake: Wake, peek: bool, all: Arc<Mutex<Vec<Weak<Mutex<Live>>>>>, ends: u64, quit: bool, find: String, aim: bool, guide: bool, prefill: HashMap<String, Vec<String>>, auto: bool, unseen: Vec<String>, came: HashMap<String, Instant>, marks: HashSet<String>, wipe: bool, zoomed: f32, grown: Option<Instant>, wheel: f32, room: Arc<Mutex<Option<Room>>>, room_at: Option<Instant>, clear: Option<bool>, asked: Option<SystemTime>,
    news: Arc<Mutex<update::State>>, asked_news: Arc<Mutex<Option<Instant>>>,
    hub: Arc<Hub>, code: Option<String>, wiring: bool, fall: more::Dropped, close: HashMap<String, bool>, last: HashMap<String, String>, asked_near: Option<Instant>, hunted: (String, Arc<Mutex<HashSet<String>>>),
    wired: Vec<Gadget>, hits: Vec<Hit>, sought: Option<f32>, cam: Cam, reminds: Vec<Remind>, phones: Option<Vec<Phone>>, devices: Vec<Device>, form: Option<Form>, told: HashMap<String, (bool, String)>, drop: Option<String>, heard: (Sender<Heard>, Receiver<Heard>),
}
fn watch(root: PathBuf, lists: Arc<Mutex<Lists>>, ctx: Context) -> Sender<()> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let st = Store { root }; let mut c: [Cache; 3] = Default::default(); let mut last = vec![]; let mut known: Option<Vec<(String, SystemTime)>> = None; let mut trimmed: Option<Instant> = None; let mut ticked: Option<Instant> = None;
        loop {
            if trimmed.is_none_or(|t| t.elapsed().as_secs() > 3600) { trimmed = Some(Instant::now()); st.trim(Settings::load().keep); }
            let v: [Vec<Entry>; 3] = std::array::from_fn(|i| st.scan_with(PLACES[i].0, &mut c[i]));
            let k: Vec<_> = v.iter().map(|v| v.iter().map(|e| (e.file.clone(), e.time)).collect::<Vec<_>>()).collect();
            let f = |n: &str| std::fs::remove_file(config_dir().join(n)).is_ok();
            let about = std::fs::read_to_string(config_dir().join("show")).unwrap_or_default(); let (show, quit) = (f("show"), f("quit"));
            // Нове або замінене завдання. Помилку у файлі одразу видно й Claude.
            let ids: Vec<(String, SystemTime)> = v[0].iter().map(|e| (e.id.clone(), e.time)).collect();
            if known.as_ref() != Some(&ids) {
                for e in v[0].iter().filter(|e| known.as_ref().is_none_or(|k| !k.contains(&(e.id.clone(), e.time)))) {
                    if let Err(m) = &e.task { let _ = klats_core::store::write(&st.result(&e.id), format!("# {}\n\n- task: {}\n- status: error\n- reason: {m}\n", e.id, e.id).as_bytes()); }
                    if known.is_some() { notify_of(&e.id, tr("Нове завдання від Claude"), e.task.as_ref().map_or(&e.id, |t| &t.title)); lists.lock().unwrap().new = Some(e.id.clone()); }
                }
                known = Some(ids);
            }
            if show || quit { reveal(&ctx); }
            if ticked.is_none_or(|t| t.elapsed().as_secs() >= 20) { ticked = Some(Instant::now()); remind::tick(&st); }
            if k != last || show || quit { let mut l = lists.lock().unwrap(); if k != last || l.n == 0 { l.v = v; l.n += 1; } l.show |= show; if !about.is_empty() { l.new = Some(about); } l.quit |= quit; drop(l); last = k; ctx.request_repaint(); }
            if let Err(std::sync::mpsc::RecvTimeoutError::Disconnected) = rx.recv_timeout(Duration::from_millis(600)) { return; }
        }
    });
    tx
}
pub fn explore(p: &std::path::Path) {
    #[cfg(windows)] { crate::win::explore(&p.display().to_string()); }
    #[cfg(not(windows))] { let p = p.to_path_buf(); std::thread::spawn(move || { let _ = std::process::Command::new("xdg-open").arg(p).status(); }); }
}
/// Код: небезпечні місця виділено, рядки-коментарі приглушено. Коментар визначаємо за мовою кроку, щоб не приглушити команду.
fn paint_code(s: &str, z: f32, shell: Shell) -> text::LayoutJob {
    let mut j = text::LayoutJob::default(); let sp = klats_core::risk::spans(s);
    let mut put = |r: std::ops::Range<usize>, col: Color32, bg: Color32| if !r.is_empty() { j.append(&s[r], 0.0, TextFormat { font_id: mono(z), color: col, background: bg, ..Default::default() }); };
    let mut at = 0;
    for l in s.split_inclusive('\n') {
        let end = at + l.len(); let t = l.trim_start().to_lowercase();
        let note = if shell == Shell::Cmd { t.starts_with("::") || t.starts_with("rem ") || t.starts_with("@rem ") } else { t.starts_with('#') && !t.starts_with("#>") };
        let col = if note { DIM } else { TEXT };
        let from = at; for r in sp.iter().filter(|r| r.start < end && r.end > from) { let (a, b) = (r.start.max(at), r.end.min(end)); put(at..a, col, Color32::TRANSPARENT); put(a..b, GOLD, Color32::from_rgb(58, 44, 20)); at = b; }
        put(at..end, col, Color32::TRANSPARENT); at = end;
    }
    j
}
fn code_box(ui: &mut Ui, id: impl std::hash::Hash + Copy, text: &mut dyn TextBuffer, z: f32, h: f32, line: Color32, shell: Shell) -> (f32, f32) {
    let mut lay = move |ui: &Ui, b: &dyn TextBuffer, w: f32| { let mut j = paint_code(b.as_str(), z, shell); j.wrap.max_width = w; ui.fonts_mut(|f| f.layout_job(j)) };
    (Frame::NONE.fill(CODE).corner_radius(8.0).stroke(Stroke::new(1.0_f32, line)).inner_margin(Margin::symmetric(9, 6)).show(ui, |ui| {
        ScrollArea::vertical().id_salt(id).max_height(h).auto_shrink([false, true]).show(ui, |ui| ui.add(TextEdit::multiline(text).id_salt((id, "t")).layouter(&mut lay).font(mono(z)).text_color(TEXT).frame(false).margin(Margin::ZERO).desired_rows(1).desired_width(f32::INFINITY)))
    }).inner).size()
}
/// Повна висота вмісту й та, що на екрані.
trait Size { fn size(&self) -> (f32, f32); }
impl<R> Size for scroll_area::ScrollAreaOutput<R> { fn size(&self) -> (f32, f32) { (self.content_size.y, self.inner_rect.height()) } }
/// Риска під полем: тягнеш, і поле вище чи нижче. З'являється, лише коли є що міняти. true: розмір треба зберегти.
fn stretch(ui: &mut Ui, id: &str, (all, seen): (f32, f32), h: &mut f32, usual: f32) -> bool {
    let id = ui.id().with(("grip", id));
    if all <= seen + 1.0 && seen <= usual + 1.0 && !ui.ctx().is_being_dragged(id) { return false; }
    let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    let (d, end, reset) = grip(ui, z, id, true, tr("Потягніть, щоб змінити висоту. Подвійний клац повертає звичну."));
    if reset { *h = usual; return true; }
    if let Some(d) = d {
        let from = ui.data_mut(|m| *m.get_temp_mut_or(id, seen)); *h = (from + d).clamp(60.0, 2000.0);
    } else { ui.data_mut(|m| m.remove::<f32>(id)); }
    end
}
/// Ctrl+клавіша. Стан Ctrl беремо з самої події: до кінця повільного кадру його вже могли відпустити.
fn chord(ctx: &Context, k: Key) -> bool { ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Key { key, pressed: true, repeat: false, modifiers, .. } if *key == k && modifiers.command))) }
/// Поле, що не губить курсора, коли вікно перебудовується.
fn input(ui: &mut Ui, s: &mut String, hint: &str, w: f32, secret: bool) -> Response { input_as(ui, s, hint, hint, w, secret) }
fn input_as(ui: &mut Ui, s: &mut String, id: &str, hint: &str, w: f32, secret: bool) -> Response {
    let (r, _) = ui.allocate_exact_size(vec2(w, 28.0), Sense::hover());
    ui.painter().rect_filled(r, 7.0, CODE);
    let q = ui.put(r, TextEdit::singleline(s).id_salt(("field", id)).password(secret).font(font(13.0)).text_color(TEXT).hint_text(RichText::new(hint).color(OFF)).margin(Margin::symmetric(9, 0)).vertical_align(Align::Center).min_size(r.size()).desired_width(r.width()).frame(false));
    ui.painter().rect_stroke(r, 7.0, Stroke::new(1.0_f32, if q.has_focus() { BLUE } else { EDGE }), StrokeKind::Inside);
    if secret { if let Some(mut st) = TextEdit::load_state(ui.ctx(), q.id) { st.clear_undoer(); st.store(ui.ctx(), q.id); } }
    q
}
/// Вивід програми: таблиці не переносяться, довгі рядки прокручуються вбік.
fn out_box(ui: &mut Ui, mut t: &str, h: f32) -> (f32, f32) {
    let f = Frame::NONE.inner_margin(Margin { left: 12, right: 4, top: 2, bottom: 2 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut lay = |ui: &Ui, b: &dyn TextBuffer, _: f32| ui.painter().layout_no_wrap(b.as_str().into(), mono(12.0), OUT);
        ScrollArea::both().id_salt("out").max_height(h).auto_shrink([false, true]).stick_to_bottom(true).show(ui, |ui| ui.add(TextEdit::multiline(&mut t).id_salt("out-t").layouter(&mut lay).frame(false).margin(Margin::ZERO).desired_rows(1).desired_width(f32::INFINITY))).size()
    });
    // Риска ліворуч замість рамки: рамка робила вивід схожим на поле для вводу.
    let r = f.response.rect; ui.painter().vline(r.left() + 3.0, r.shrink2(vec2(0.0, 3.0)).y_range(), Stroke::new(2.0_f32, EDGE)); f.inner
}
fn text(ui: &mut Ui, s: &str, f: FontId, col: Color32) { ui.add(Label::new(RichText::new(s).font(f).color(col)).wrap().selectable(true)); }

fn film_tex(ctx: &Context, i: &Image) -> TextureHandle { let v = i.fit(1400); ctx.load_texture("cam", ColorImage::from_rgba_unmultiplied([v.w, v.h], &v.px), TextureOptions::LINEAR) }
impl App {
    pub fn new(cc: &eframe::CreationContext, set: Settings) -> Self {
        // Claude Desktop інколи стирає свій файл налаштувань під час оновлення: повертаємо запис.
        if set.claude { std::thread::spawn(|| { let _ = klats_core::connect::keep(); }); }
        setup(&cc.egui_ctx); cc.egui_ctx.set_zoom_factor(set.zoom); std::thread::spawn(klats_core::run::sweep);
        let lists: Arc<Mutex<Lists>> = Default::default(); let ctx = cc.egui_ctx.clone();
        let store = Store::open(&set.root);
        NOTIFY.store(set.notify, SeqCst);
        {
            let (l, c) = (lists.clone(), ctx.clone());
            let act = move |a: &str| { { let mut l = l.lock().unwrap(); match a { "quit" => l.quit = true, "paste" => { l.show = true; l.paste = true; } "news" => { l.show = true; let id = ABOUT.lock().unwrap().clone(); if !id.is_empty() { l.new = Some(id); } } _ => l.show = true } }  reveal(&c); c.request_repaint(); };
            #[cfg(windows)] crate::win::tray(Box::new(act));
            #[cfg(not(windows))] { let act = Arc::new(act); let a = act.clone(); crate::lin::tray(act, move || if !VISIBLE.load(SeqCst) { a("show") }); }
        }
        let all: Arc<Mutex<Vec<Weak<Mutex<Live>>>>> = Default::default(); drive(all.clone(), ctx.clone());
        #[cfg(windows)] let auto = crate::win::autostart();
        #[cfg(not(windows))] let auto = crate::lin::autostart();
        let heard = channel(); let wake: Wake = { let c = ctx.clone(); Arc::new(move || c.request_repaint()) };
        let hub = { let (all, tx, w) = (all.clone(), Mutex::new(heard.0.clone()), wake.clone()); Hub::new(store.clone().ok(), Via::Window, wake, move |l| all.lock().unwrap().push(Arc::downgrade(l)), move |h| { let _ = tx.lock().unwrap().send(Heard::Link(h)); w(); }) };
        if update::enabled() { let _ = hub.bring.set(Box::new(|p| update::phone(p))); }
        let last = std::fs::read(config_dir().join("near.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut a = App { hub, code: None, wiring: false, fall: Default::default(), close: HashMap::new(), last, asked_near: None, hunted: Default::default(), news: Arc::new(Mutex::new(update::State::Idle)), asked_news: Default::default(), all, ends: 0, quit: false, find: String::new(), aim: false, guide: false, prefill: HashMap::new(), auto, unseen: vec![], came: HashMap::new(), marks: HashSet::new(), wipe: false, zoomed: 0.0, grown: None, wheel: 1.0, room: Default::default(), room_at: None, clear: None, asked: None, wired: vec![], hits: vec![], sought: None, cam: Cam::default(), reminds: remind::load(), phones: None, devices: vec![], form: None, told: HashMap::new(), drop: None, heard, kick: watch(set.root.clone(), lists.clone(), cc.egui_ctx.clone()), store, set, lists, seen: 0, view: View::Task, tab: 0, sel: None, open: HashMap::new(), draft: Draft::default(), msg: None, picked: channel(), known: None, closing: false, erase: None, peek: false, wake: Arc::new(move || ctx.request_repaint()) };
        if update::enabled() { daily(a.news.clone(), a.asked_news.clone(), a.hub.clone(), a.wake.clone()); }
        a.reload(); if a.set.phone { let r = a.hub.start(klats_core::link::PORT); a.check(r); }
        let v = env!("CARGO_PKG_VERSION"); if a.set.ver != v { if !a.set.ver.is_empty() { a.say(false, tf("Клац оновлено до версії {}.", &[&v])); } a.set.ver = v.into(); let r = a.set.save(); a.check(r); }
        a
    }
    fn say(&mut self, bad: bool, s: impl Into<String>) { self.msg = Some((bad, s.into(), Instant::now())); }
    fn check<T>(&mut self, r: Result<T, String>) -> Option<T> { match r { Ok(v) => Some(v), Err(e) => { self.say(true, msg(&e)); None } } }
    fn look(&self) { seek_news(&self.news, &self.asked_news, &self.hub, &self.wake); }
    /// Ставить нову версію: лише після натискання, і коли нічого не виконується.
    fn renew(&mut self) {
        let update::State::Ready(i) = self.news.lock().unwrap().clone() else { return };
        if cfg!(not(windows)) { explore(std::path::Path::new(update::PAGE)); return; }
        *self.news.lock().unwrap() = update::State::Loading(0.0); let (n, wake) = (self.news.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let r = update::fetch(&i, |p| { *n.lock().unwrap() = update::State::Loading(p); wake(); });
            *n.lock().unwrap() = match r { Ok(p) => update::State::Loaded(p), Err(e) => update::State::Failed(e) }; wake();
        });
    }
    fn updates(&mut self, ui: &mut Ui) {
        use update::State::*;
        text(ui, tr("Оновлення"), font(13.0), DIM);
        let s = self.news.lock().unwrap().clone();
        let (t, col) = match &s { Idle => (tf("Встановлено версію {}.", &[&env!("CARGO_PKG_VERSION")]), DIM), Checking => (tr("Перевіряю…").into(), BLUE), Latest => (tr("Це найновіша версія.").into(), GREEN), Ready(i) => (tf("Є версія {}.", &[&i.version]), GREEN), Loading(p) => (tf("Завантажую: {}%", &[&((p * 100.0) as u32)]), BLUE), Loaded(_) => (tr("Завантажено й перевірено.").into(), GREEN), Failed(e) => (tr(e).into(), RED) };
        text(ui, &t, font(13.0), col);
        if let Ready(i) = &s { for l in i.notes() { text(ui, &format!("• {l}"), font(12.5), TEXT); } }
        ui.horizontal_wrapped(|ui| match &s {
            Ready(_) => { if btn(ui, if cfg!(windows) { tr("Оновити") } else { tr("Відкрити сторінку") }, Look::Main, true) { self.renew(); } }
            Loaded(_) => { if self.busy() { text(ui, tr("Оновлення почнеться, коли закінчиться поточна команда."), font(12.5), DIM); } }
            Checking | Loading(_) => {}
            _ => { if btn(ui, tr("Перевірити"), Look::Ghost, true) { self.look(); } }
        });
    }
    fn busy(&self) -> bool { self.open.values().any(|o| o.live.lock().unwrap().running()) }
    fn add(&mut self, k: Spot, o: Open) { self.all.lock().unwrap().push(Arc::downgrade(&o.live)); self.open.insert(k, o); }
    fn select(&mut self, k: Spot) { if k.0 == 0 { self.tab = 0; if let Some(o) = self.open.get_mut(&k) { o.turn = Some(Instant::now()); } } self.unmark(); self.sel = Some(k); self.view = View::Task; self.erase = None; self.peek = false; }
    fn unmark(&mut self) { self.marks.clear(); self.wipe = false; }

    /// Приймає новий вміст теки. Те, що на екрані, саме не перемикається: інакше натиснути можна було б не на те завдання.
    fn sync(&mut self, ctx: &Context) {
        let (v, show, quit, paste, new) = { let mut l = self.lists.lock().unwrap(); let shown = l.show; let r = (if l.n != self.seen { Some(l.v[0].clone()) } else { None }, std::mem::take(&mut l.show), std::mem::take(&mut l.quit), std::mem::take(&mut l.paste), if shown || VISIBLE.load(SeqCst) && FOCUS.load(SeqCst) { l.new.take() } else { None }); self.seen = l.n; r };
        if show { ctx.send_viewport_cmd(ViewportCommand::Minimized(false)); ctx.send_viewport_cmd(ViewportCommand::Focus); }
        if paste { self.paste_clip(); }
        if quit { self.quit = true; ctx.send_viewport_cmd(ViewportCommand::Close); }
        let (Some(v), Ok(st)) = (v, self.store.clone()) else { return };
        let mut fresh = 0;
        for e in &v {
            let k = (0, e.id.clone());
            match &e.task {
                Ok(t) => {
                    let had = self.open.get(&k).map(|o| { let l = o.live.lock().unwrap(); (l.task.hash == t.hash, l.running()) });
                    let olds: Option<Vec<(Shell, String)>> = self.open.get(&k).map(|o| o.live.lock().unwrap().task.steps.iter().map(|s| (s.shell, s.code.clone())).collect());
                    if matches!(had, Some((true, _) | (_, true))) { continue; }
                    let Some((arc, _)) = self.hub.live(e) else { continue }; let mut g = arc.lock().unwrap(); let l = &mut *g;
                    if let Some(v) = self.prefill.remove(&e.id) { if v.len() == l.values.len() { for (a, b) in l.values.iter_mut().zip(v) { if !b.is_empty() { *a = b; } } } }
                    drop(g); let mut o = Open::with(arc, had.map(|_| Instant::now()));
                    if let Some(v) = olds { o.news = t.steps.iter().map(|s| !v.contains(&(s.shell, s.code.clone()))).collect(); }
                    self.open.insert(k, o);
                    if had.is_some() { fresh += 1; }
                }
                Err(_) => { self.open.remove(&k); }
            }
        }
        let ids: Vec<String> = v.iter().map(|e| e.id.clone()).collect();
        self.hub.keep(&ids);
        self.open.retain(|k, o| k.0 != 0 || o.live.lock().unwrap().running() || ids.contains(&k.1));
        let mut come: Vec<String> = vec![];
        if let Some(old) = &self.known { come = ids.iter().filter(|i| !old.contains(i)).cloned().collect(); fresh += come.len(); }
        self.unseen.retain(|i| ids.contains(i)); self.unseen.extend(come.iter().cloned());
        self.came.retain(|i, _| ids.contains(i)); for i in &come { self.came.insert(i.clone(), Instant::now()); }
        if !come.is_empty() && self.set.tidy {
            // Відкрите на екрані не чіпаємо.
            let done: Vec<&Entry> = v.iter().filter(|e| self.sel.as_ref() != Some(&(0, e.id.clone())) && self.open.get(&(0, e.id.clone())).is_some_and(|o| { let mut l = o.live.lock().unwrap(); let ok = l.finished() && !l.declined && !l.running(); if ok { l.save(); l.close(); } ok })).collect();
            for e in &done { let r = st.archive(&e.file); self.check(r); }
            if !done.is_empty() { let _ = self.kick.send(()); }
        }
        if self.known.is_some() && fresh > 0 && !ctx.input(|i| i.focused) { ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(UserAttentionType::Informational)); }
        self.known = Some(ids);
        if self.sel.as_ref().is_some_and(|k| k.0 == 0 && !v.iter().any(|e| e.id == k.1) && !self.open.contains_key(k)) { self.sel = None; }
        // Вікно відкрили зі сповіщення: одразу нове завдання.
        if let (Some(id), true) = (new, show) { let k = (0, id); if self.open.contains_key(&k) { if let Some(o) = self.open.get_mut(&k) { o.turn = Some(Instant::now()); } self.tab = 0; self.select(k); } }
        if self.sel.is_none() && self.tab == 0 {
            self.sel = v.first().map(|e| (0, e.id.clone()));
            // На місці зниклого завдання стало інше: секунду кнопки не натискаються.
            if let Some(o) = self.sel.as_ref().and_then(|k| self.open.get_mut(k)) { o.turn = Some(Instant::now() + Duration::from_millis(1000)); }
        }
    }
    fn entry(&self, k: &Spot) -> Option<Entry> { self.lists.lock().unwrap().v[k.0 as usize].iter().find(|e| e.id == k.1).cloned() }

    fn bar(&mut self, ui: &mut Ui) {
        #[cfg(windows)] let tray = self.set.tray;
        #[cfg(not(windows))] let tray = self.set.tray && crate::lin::TRAY.load(SeqCst);
        let (close, mut k) = title_bar_as(ui, BAR, if tray { tr("Сховати до годинника") } else { tr("Закрити") });
        if close { ui.ctx().send_viewport_cmd(ViewportCommand::Close); }
        let narrow = ui.max_rect().width() < 600.0;
        // У вузькому вікні над відкритим списком мають вміститися всі вкладки, зокрема «Історія».
        let tabs = narrow && self.peek;
        k.right(8.0);
        if icon(ui, k.right(28.0), Icon::Pin, if self.set.on_top { tr("Не тримати поверх вікон") } else { tr("Тримати поверх усіх вікон") }, if self.set.on_top { GREEN } else { DIM }, true) { self.set.on_top ^= true; ui.ctx().send_viewport_cmd(ViewportCommand::WindowLevel(if self.set.on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal })); let r = self.set.save(); self.check(r); }
        if icon(ui, k.right(28.0), Icon::Tune, tr("Налаштування"), if matches!(self.view, View::Settings | View::Devices) { GREEN } else { DIM }, true) { self.view = if matches!(self.view, View::Settings | View::Devices) { View::Task } else { View::Settings }; }
        if !narrow && icon(ui, k.right(28.0), Icon::Folder, tr("Відкрити теку обміну"), DIM, true) { explore(&self.set.root); }
        if !tabs && icon(ui, k.right(28.0), Icon::Plus, tr("Вставити команду з буфера (Ctrl+V)"), DIM, true) { self.paste_clip(); }
        if !tabs && icon(ui, k.right(28.0), Icon::Camera, tr("Показати Claude вікно"), if self.view == View::Show { GREEN } else { DIM }, true) { if self.view == View::Show { self.view = View::Task; } else { let to = self.sel.clone().filter(|k| k.0 == 0 && self.view == View::Task && self.open.contains_key(k)).map(|k| (k, None)); self.film(to); } }
        let on = if narrow { self.peek } else { self.set.list };
        if icon(ui, k.left(28.0), Icon::List, if on { tr("Сховати список") } else { tr("Показати список") }, DIM, true) { if narrow { self.peek ^= true; } else { self.set.list ^= true; let r = self.set.save(); self.check(r); } }
        k.left(4.0);
        let count = self.lists.lock().unwrap().v[0].len();
        for (i, (_, n)) in PLACES.iter().enumerate() {
            let n = tr(n);
            let s = if i == 0 && count > 0 { format!("{n} {count}") } else { n.to_string() };
            let w = ui.painter().layout_no_wrap(s.clone(), bold(12.5), TEXT).size().x + if narrow { 12.0 } else { 18.0 };
            if w > k.0.width() + 4.0 { break; }
            let r = k.left(w); let q = ui.interact(r, ui.id().with(("tab", i)), Sense::click());
            if q.hovered() { ui.painter().rect_filled(r, 7.0, RAISED); ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }
            line(ui, r, &s, bold(12.5), if narrow && i == 0 && !self.unseen.is_empty() { TEXT } else if self.tab == i { TEXT } else { DIM }, Align::Center);
            if self.tab == i { ui.painter().rect_filled(Rect::from_min_max(pos2(r.left() + 6.0, r.bottom() - 2.0), pos2(r.right() - 6.0, r.bottom())), 1.0, GREEN); }
            if q.clicked() {
                self.tab = i; if narrow { self.peek = true; } else if !self.set.list { self.set.list = true; }
                // Перше завдання вкладки одразу на екрані.
                self.sel = self.lists.lock().unwrap().v[i].first().map(|e| (i as u8, e.id.clone())); self.view = View::Task; self.erase = None; self.unmark();
            }
        }
        if let Some((0, i)) = &self.sel { if self.view == View::Task { self.unseen.retain(|u| u != i); } }
        if let (Some(id), false) = (self.unseen.last().cloned(), narrow) {
            k.left(8.0); let s = if self.unseen.len() > 1 { tf("Нових завдань: {}", &[&self.unseen.len()]) } else { tr("Нове завдання").into() };
            let w = ui.painter().layout_no_wrap(s.clone(), bold(12.0), TEXT).size().x + 20.0;
            if w < k.0.width() { let r = k.left(w); let r = r.shrink2(vec2(0.0, 2.0)); let q = ui.interact(r, ui.id().with("new"), Sense::click()).on_hover_text(tr("Показати")); ui.painter().rect_filled(r, 7.0, if q.hovered() { HOVER } else { SOFT }); line(ui, r, &s, bold(12.0), LIGHT, Align::Center); if q.hovered() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); } if q.clicked() { self.select((0, id)); } }
        }
        if matches!(*self.news.lock().unwrap(), update::State::Ready(_)) && !narrow { k.left(8.0); let s = tr("Є оновлення"); let w = ui.painter().layout_no_wrap(s.into(), bold(12.0), TEXT).size().x + 20.0; if w < k.0.width() { let r = k.left(w).shrink2(vec2(0.0, 2.0)); if button_z(ui, r, s, Look::Ghost, true, 12.0) { self.view = View::Settings; } } }
        if klats_core::elevate::elevated() { k.left(6.0); let r = k.0; let w = chip_at(ui, r, tr("адмін"), GOLD); ui.interact(r.with_max_x(r.left() + w), ui.id().with("adm"), Sense::hover()).on_hover_text(tr("Усі команди виконуються з правами адміністратора, навіть без позначки.")); }
    }
    /// Черга мініатюрами: дві літери назви, кольорова крапка стану, повна назва в підказці.
    fn rail(&mut self, ui: &mut Ui, r: Rect) {
        ui.painter().rect_filled(r, 0.0, PANEL);
        let list = self.lists.lock().unwrap().v[self.tab].clone(); let mut pick = None;
        let mut c = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(7.0, 7.0))).id_salt("rail")); c.spacing_mut().item_spacing.y = 6.0;
        ScrollArea::vertical().id_salt(("rail", self.tab)).auto_shrink([false, false]).scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).show_rows(&mut c, RAIL - 14.0, list.len(), |ui, rows| for e in &list[rows] {
            let key = (self.tab as u8, e.id.clone()); let name = e.task.as_ref().map_or(&e.id, |t| &t.title);
            let (z, q) = ui.allocate_exact_size(Vec2::splat(RAIL - 14.0), Sense::click());
            let on = self.view == View::Task && self.sel.as_ref() == Some(&key); let new = self.tab == 0 && self.unseen.contains(&e.id);
            ui.painter().rect_filled(z, 8.0, if on || q.hovered() { HOVER } else { RAISED });
            if on { ui.painter().rect_stroke(z, 8.0, Stroke::new(1.0_f32, EDGE), StrokeKind::Inside); }
            let (s, col) = match (&e.task, self.open.get(&key)) { (Err(_), _) => (tr("Помилка у файлі"), RED), (_, Some(o)) if self.tab == 0 => state(&o.live.lock().unwrap()), _ => ("", OFF) };
            let paint = self.tab == 0 && (new || col != LIGHT);
            if paint { glow(ui, z, col, self.came.get(&e.id).copied().filter(|_| new)); }
            line(ui, z, &letters(name), bold(13.0), if paint { col } else if on { TEXT } else { DIM }, Align::Center);
            if self.tab == 0 { let o = z.right_bottom() - vec2(6.0, 6.0); ui.painter().circle_filled(o, 5.0, PANEL); dot(ui, o, col); }
            if q.hovered() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }
            let q = q.on_hover_text(if s.is_empty() { format!("{name}\n{}", ago(e.time)) } else { format!("{name}\n{s}, {}", ago(e.time)) });
            if q.clicked() { pick = Some(key); }
        });
        if let Some(k) = pick { self.select(k); }
    }
    fn side(&mut self, ui: &mut Ui, r: Rect) {
        ui.painter().rect_filled(r, 0.0, PANEL);
        let mut k = Cut(r.shrink(6.0));
        let mut list = self.lists.lock().unwrap().v[self.tab].clone();
        if list.len() > 6 || !self.find.is_empty() || self.aim {
            let z = k.top(28.0); k.top(6.0);
            let mut c = ui.new_child(UiBuilder::new().max_rect(z).id_salt("find")); let q = input(&mut c, &mut self.find, tr("Пошук (Ctrl+F)"), z.width(), false);
            if std::mem::take(&mut self.aim) { q.request_focus(); }
            if q.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) { self.find.clear(); }
            let f = self.find.trim().to_lowercase();
            if self.tab == 2 { self.hunt(); } let deep = if self.tab == 2 { self.hunted.1.lock().unwrap().clone() } else { HashSet::new() };
            if !f.is_empty() { list.retain(|e| deep.contains(&e.id) || e.id.to_lowercase().contains(&f) || e.task.as_ref().is_ok_and(|t| t.title.to_lowercase().contains(&f) || t.about.to_lowercase().contains(&f) || t.steps.iter().any(|s| s.title.to_lowercase().contains(&f) || s.code.to_lowercase().contains(&f)))); if list.is_empty() { para(ui, k.0.min + vec2(6.0, 6.0), k.0.width() - 12.0, tr("Нічого не знайдено."), font(12.5), DIM); return; } }
        }
        if list.is_empty() { para(ui, k.0.min + vec2(6.0, 6.0), k.0.width() - 12.0, [tr("Нових завдань немає."), tr("Збережіть завдання значком закладки, щоб запускати його ще раз."), tr("Тут будуть завершені й відхилені завдання.")][self.tab], font(12.5), DIM); return; }
        if self.tab == 2 {
            // Виділення всієї історії: одна кнопка, дії з'являються праворуч.
            let z = k.top(28.0); k.top(6.0); let all = list.iter().all(|e| self.marks.contains(&e.id));
            let s = if all { tr("Зняти виділення").to_string() } else if self.find.trim().is_empty() { tf("Виділити всі ({})", &[&list.len()]) } else { tf("Виділити знайдені ({})", &[&list.len()]) };
            let key = !all && self.view == View::Task && ui.ctx().memory(|m| m.focused().is_none()) && chord(ui.ctx(), Key::A);
            if button_z(ui, z, &s, Look::Plain, true, 12.5) || key { self.wipe = false; if all { self.marks.clear(); } else { self.marks.extend(list.iter().map(|e| e.id.clone())); self.view = View::Task; self.peek = false; } }
        }
        let marking = self.tab == 2 && !self.marks.is_empty();
        let mut c = ui.new_child(UiBuilder::new().max_rect(k.0).id_salt("side")); let mut pick = None;
        c.spacing_mut().item_spacing.y = 2.0;
        ScrollArea::vertical().id_salt(("list", self.tab)).auto_shrink([false, false]).show_rows(&mut c, 30.0, list.len(), |ui, rows| for e in &list[rows] {
            let key = (self.tab as u8, e.id.clone());
            let (r, q) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
            let on = if marking { self.marks.contains(&e.id) } else { self.view == View::Task && self.sel.as_ref() == Some(&key) };
            if on || q.hovered() { ui.painter().rect_filled(r, 7.0, if on { SOFT } else { RAISED }); }
            if q.hovered() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }
            let (s, col) = match (&e.task, self.open.get(&key)) { (Err(_), _) => (tr("Помилка у файлі"), RED), (_, Some(o)) if self.tab == 0 => state(&o.live.lock().unwrap()), _ => ("", OFF) };
            let new = self.tab == 0 && self.unseen.contains(&e.id);
            if self.tab == 0 && (new || col != LIGHT) { glow(ui, r, col, self.came.get(&e.id).copied().filter(|_| new)); }
            let mut z = Cut(r.shrink2(vec2(8.0, 0.0)));
            if self.tab == 0 { dot(ui, z.left(8.0).center(), col); z.left(7.0); }
            if marking {
                let b = Rect::from_center_size(z.left(14.0).center(), Vec2::splat(14.0)); z.left(7.0);
                if on { ui.painter().rect_filled(b, 4.0, GREEN); ui.painter().line(vec![b.min + vec2(3.5, 7.5), b.min + vec2(6.0, 10.0), b.min + vec2(10.5, 4.5)], Stroke::new(1.8_f32, BG)); }
                else { ui.painter().rect_stroke(b, 4.0, Stroke::new(1.0_f32, OFF), StrokeKind::Inside); }
            }
            let t = brief(e.time); if !t.is_empty() { let w = line(ui, z.0, &t, font(11.0), OFF, Align::Max); z.right(w + 6.0); }
            let name = e.task.as_ref().map_or(&e.id, |t| &t.title);
            line(ui, z.0, name, if new { bold(13.0) } else { font(13.0) }, if self.tab == 0 && !new && !on && col == LIGHT { DIM } else { TEXT }, Align::Min);
            let q = q.on_hover_text(if s.is_empty() { format!("{name}\n{}", ago(e.time)) } else { format!("{name}\n{s}, {}", ago(e.time)) });
            if q.clicked() {
                if self.tab == 2 && (marking || ui.input(|i| i.modifiers.command)) { self.wipe = false; if !self.marks.remove(&e.id) { self.marks.insert(e.id.clone()); } self.view = View::Task; } else { pick = Some(key); }
            }
        });
        if !marking && ui.ctx().memory(|m| m.focused().is_none()) && self.view == View::Task {
            let d = ui.input(|i| i.key_pressed(Key::ArrowDown) as i32 - i.key_pressed(Key::ArrowUp) as i32);
            if d != 0 { let at = list.iter().position(|e| self.sel.as_ref() == Some(&(self.tab as u8, e.id.clone()))).map_or(0, |i| (i as i32 + d).clamp(0, list.len() as i32 - 1) as usize); pick = Some((self.tab as u8, list[at].id.clone())); }
        }
        if let Some(k) = pick { self.select(k); }
    }
    fn paste_clip(&mut self) { let t = arboard::Clipboard::new().and_then(|mut c| c.get_text()).unwrap_or_default(); self.paste(t); }
    fn paste(&mut self, t: String) { self.draft = Draft { text: t, ..Default::default() }; self.view = View::Compose; self.peek = false; }

    /// Починає показ вікна: to каже, до якого завдання й кроку піде знімок.
    fn film(&mut self, to: Option<(Spot, Option<usize>)>) { self.cam = Cam { to, ..Default::default() }; #[cfg(windows)] { self.cam.list = crate::grab::windows(); } self.view = View::Show; self.peek = false; }
    fn take(&mut self, f: impl FnOnce() -> Result<(Image, String), String> + Send + 'static) { self.cam.busy = true; let (tx, wake) = (self.heard.0.clone(), self.wake.clone()); std::thread::spawn(move || { let r = f().and_then(|(i, t)| if i.empty() { Err("Знімок порожній.".into()) } else { Ok((i, t)) }); let _ = tx.send(Heard::Pic(r));
            // Сховане вікно подій не опрацьовує, тому повертаємо його звідси.
            #[cfg(windows)] { VISIBLE.store(true, SeqCst); crate::win::show(); }
            wake(); }); }
    fn camera(&mut self, ui: &mut Ui) {
        // Ширину беремо до рядків із кнопками: у вузькому вікні вони її розтягують.
        let full = ui.available_width();
        text(ui, tr("Показати Claude вікно"), bold(16.0), TEXT);
        let name = self.cam.to.as_ref().and_then(|(k, _)| self.open.get(k)).map(|o| o.live.lock().unwrap().task.title.clone());
        if let Some(n) = &name { ui.horizontal_wrapped(|ui| { text(ui, &tf("До завдання «{}».", &[n]), font(12.5), BLUE); if self.cam.to.as_ref().is_some_and(|t| t.1.is_none()) && btn(ui, tr("Без завдання"), Look::Ghost, true) { self.cam.to = None; } }); }
        let clip = |s: &mut Self| match crate::grab::clipboard() { Some(i) => { let t = tr("Знімок із буфера обміну").to_string(); s.take(move || Ok((i, t))); } None => s.say(true, tr("У буфері немає знімка. Зробіть його (Win+Shift+S або Print Screen) і натисніть ще раз.")) };
        if self.cam.pic.is_none() {
            text(ui, tr("Claude отримає знімок лише після кнопки «Надіслати», а спершу ви побачите його тут."), font(12.5), DIM); ui.add_space(6.0);
            if self.cam.busy { text(ui, tr("Чекаю на знімок…"), font(13.0), BLUE); return; }
            #[cfg(windows)] {
                ui.horizontal_wrapped(|ui| {
                    if btn(ui, tr("Вибрати область"), Look::Main, true) { let with = self.cam.with; self.take(move || { crate::grab::area(tr("Обведіть потрібне мишею. Esc скасовує"), with).and_then(|i| i.map(|i| (i, tr("Частина екрана").to_string())).ok_or_else(String::new)) }); }
                    if btn(ui, tr("Увесь екран"), Look::Plain, true) { let with = self.cam.with; self.take(move || { crate::grab::screen(with).map(|i| (i, tr("Увесь екран").to_string())) }); }
                    if btn(ui, tr("З буфера обміну"), Look::Plain, true) { clip(self); }
                    if btn(ui, tr("Оновити список"), Look::Ghost, true) { self.cam.list = crate::grab::windows(); }
                });
                toggle(ui, (full - 16.0).min(560.0), tr("Клац теж у кадрі"), tr("Коли треба показати сам Клац"), &mut self.cam.with);
                ui.add_space(6.0); text(ui, tr("Або натисніть вікно, яке хочете показати:"), font(13.0), TEXT); let w = full;
                for (h, t) in self.cam.list.clone() { ui.push_id(h, |ui| {
                    let (r, q) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click()); ui.painter().rect_filled(r, 7.0, if q.hovered() { HOVER } else { PANEL }); if q.hovered() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }
                    line(ui, r.shrink2(vec2(10.0, 0.0)), &t, font(13.0), TEXT, Align::Min); if q.clicked() { let t = t.clone(); self.take(move || crate::grab::window(h).map(|i| (i, t))); }
                }); }
                if self.cam.list.is_empty() { text(ui, tr("Інших вікон немає. Згорнуті вікна спершу розгорніть."), font(12.5), DIM); }
            }
            #[cfg(unix)] ui.horizontal_wrapped(|ui| {
                if btn(ui, tr("Вибрати вікно"), Look::Main, true) { self.take(|| crate::grab::pick().map(|i| (i, tr("Знімок вікна").to_string()))); }
                if btn(ui, tr("З буфера обміну"), Look::Plain, true) { clip(self); }
            });
            ui.add_space(6.0); if btn(ui, tr("Скасувати"), Look::Ghost, true) { self.view = View::Task; } return;
        }
        let Some((i, t, tex)) = &self.cam.pic else { return }; let (i, t) = (i.clone(), t.clone());
        text(ui, &t, font(13.0), TEXT); text(ui, tr("Перевірте, що на знімку немає паролів та іншого зайвого."), font(12.5), GOLD);
        let z = tex.size_vec2(); let id = tex.id(); let k = (full / z.x).min((ui.ctx().content_rect().height() - 260.0).max(120.0) / z.y).min(1.0); 
        let q = ui.add(egui::Image::new((id, z * k)).corner_radius(6.0).sense(Sense::drag())); let r = q.rect; if q.hovered() || q.dragged() { ui.ctx().set_cursor_icon(CursorIcon::Crosshair); }
        // Обвести можна й на самому знімку: так зайве не потрапить до Claude.
        if q.drag_started() { self.cam.pull = ui.input(|i| i.pointer.press_origin()); }
        if let (Some(a), Some(b)) = (self.cam.pull, ui.input(|i| i.pointer.latest_pos())) {
            let s = Rect::from_two_pos(r.clamp(a), r.clamp(b)); let p = ui.painter_at(r);
            for d in [Rect::from_min_max(r.min, pos2(r.max.x, s.min.y)), Rect::from_min_max(pos2(r.min.x, s.max.y), r.max), Rect::from_min_max(pos2(r.min.x, s.min.y), pos2(s.min.x, s.max.y)), Rect::from_min_max(pos2(s.max.x, s.min.y), pos2(r.max.x, s.max.y))] { p.rect_filled(d, 0.0, Color32::from_black_alpha(140)); }
            p.rect_stroke(s, 0.0, Stroke::new(1.5_f32, GREEN), StrokeKind::Inside);
            if !q.dragged() { self.cam.pull = None; let f = i.w as f32 / r.width(); let g = i.h as f32 / r.height(); let c = i.cut(((s.min.x - r.min.x) * f) as usize, ((s.min.y - r.min.y) * g) as usize, (s.width() * f) as usize, (s.height() * g) as usize);
                if s.width() >= 6.0 && s.height() >= 6.0 && !c.empty() { let tex = film_tex(ui.ctx(), &c); self.cam.whole.get_or_insert(i); self.cam.pic = Some((c, t, tex)); ui.ctx().request_repaint(); return; } }
        }
        if self.cam.whole.is_none() { text(ui, tr("Потрібна лише частина? Обведіть її мишею на знімку."), font(12.5), DIM); }
        else if btn(ui, tr("Повернути весь знімок"), Look::Ghost, true) { if let Some(i) = self.cam.whole.take() { let tex = film_tex(ui.ctx(), &i); self.cam.pic = Some((i, t, tex)); } return; }
        ui.add_space(4.0); let w = full; input_as(ui, &mut self.cam.note, "camnote", tr("Що запитати? Можна лишити порожнім"), w, false); ui.add_space(4.0);
        let (mut send, mut again, mut off) = (false, false, false);
        ui.horizontal_wrapped(|ui| { send = btn(ui, tr("Надіслати Claude"), Look::Main, true); again = btn(ui, tr("Інший знімок"), Look::Plain, true); off = btn(ui, tr("Скасувати"), Look::Ghost, true); });
        if again { let to = self.cam.to.take(); self.film(to); } if off { self.cam = Cam::default(); self.view = View::Task; }
        if !send { return; } let Ok(st) = self.store.clone() else { return }; let cam = std::mem::take(&mut self.cam);
        let live = cam.to.as_ref().and_then(|(k, s)| Some((self.open.get(k)?.live.clone(), *s)));
        if let Some((l, step)) = live {
            let mut l = l.lock().unwrap(); let r = shot::add(&st, &l.task.id, &i); if let Err(e) = r { drop(l); self.say(true, msg(&e)); return; }
            let note = cam.note.trim().to_string(); let over = l.finished() || l.runs.iter().any(|r| r.st.bad());
            if let Some(s) = step { if !note.is_empty() { l.note = note; } l.mark(s, St::Ok); } else if over || l.running() { if !note.is_empty() { l.note = note; } l.save(); } else { l.note = if note.is_empty() { tr("Подивись на знімок вікна.").into() } else { note }; l.ask(); }
        } else { let r = shot::send(&st, &t, &cam.note, &i); if self.check(r).is_none() { return; } }
        self.view = View::Task; self.say(false, tr("Знімок надіслано. Якщо Claude мовчить, напишіть у чаті: подивись знімок у Клаці."));
    }
    fn compose(&mut self, ui: &mut Ui) {
        text(ui, tr("Нове завдання"), bold(16.0), TEXT);
        text(ui, tr("Вставте команди або всю відповідь Claude: з тексту буде взято лише блоки коду, кожен стане окремим кроком."), font(13.5), DIM);
        ui.add_space(8.0);
        let w = ui.available_width();
        input(ui, &mut self.draft.title, tr("Назва (необов'язково)"), w, false);
        ui.add_space(6.0);
        code_box(ui, "draft", &mut self.draft.text, 12.5, (ui.available_height() - 250.0).max(80.0), EDGE, self.draft.shell.unwrap_or(Shell::Bash));
        ui.add_space(6.0);
        let mut steps = compose::steps(&self.draft.text);
        if let (Some(k), [s]) = (self.draft.shell, steps.as_mut_slice()) { s.shell = k; }
        if let [s] = steps.as_slice() {
            let cur = s.shell;
            ui.horizontal_wrapped(|ui| for k in Shell::ALL.into_iter().filter(|k| k.here() && !matches!(k, Shell::Ssh | Shell::Manual | Shell::Sh | Shell::Serial | Shell::Shot)) { if btn(ui, tr(k.name()), if k == cur { Look::Plain } else { Look::Ghost }, true) { self.draft.shell = Some(k); } });
        } else if steps.len() > 1 { text(ui, &tf("Кроків: {}. {}", &[&steps.len(), &steps.iter().map(|s| tr(s.shell.name())).collect::<Vec<_>>().join(", ")]), font(13.0), DIM); }
        ui.add_space(4.0);
        for (l, s, v) in [(tr("Від імені адміністратора"), "", &mut self.draft.admin), (tr("В окремому вікні консолі"), "", &mut self.draft.terminal)] { let (r, _) = ui.allocate_exact_size(vec2(w.min(420.0), 32.0), Sense::hover()); switch(ui, r.translate(vec2(8.0, 0.0)), l, s, v); }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if btn(ui, tr("Додати до черги"), Look::Main, !steps.is_empty()) {
                let title = if self.draft.title.trim().is_empty() { steps[0].code.lines().find(|l| !l.trim().is_empty()).unwrap_or(tr("Команда")).trim().chars().take(60).collect() } else { self.draft.title.trim().to_string() };
                let n = steps.len();
                let steps: Vec<Step> = steps.into_iter().enumerate().map(|(i, s)| Step { title: if n == 1 { title.clone() } else { tf("Крок {}", &[&(i + 1)]) }, admin: self.draft.admin && !matches!(s.shell, Shell::Wsl), terminal: self.draft.terminal && !matches!(s.shell, Shell::Wsl), ..s }).collect();
                let t = Task { title, steps, ..Default::default() };
                if let Ok(st) = self.store.clone() { let r = st.put(Place::Inbox, &now("%m%d-%H%M-paste"), &t); if let Some(f) = self.check(r) { self.sel = Some((0, klats_core::task::id_of(&f))); self.tab = 0; self.view = View::Task; self.draft = Draft::default(); let _ = self.kick.send(()); } }
            }
            if btn(ui, tr("Скасувати"), Look::Ghost, true) { self.view = View::Task; }
        });
        ui.add_space(8.0); text(ui, tr("Або готове завдання: такі лише читають стан комп'ютера"), font(12.5), DIM); let mut pick = None;
        ui.horizontal_wrapped(|ui| for t in ready::list() { if btn(ui, &t.title, Look::Ghost, true) { pick = Some(t); } });
        if let (Some(t), Ok(st)) = (pick, self.store.clone()) { let r = st.put(Place::Inbox, &now("%m%d-%H%M-ready"), &t); if let Some(f) = self.check(r) { self.sel = Some((0, klats_core::task::id_of(&f))); self.tab = 0; self.view = View::Task; let _ = self.kick.send(()); } }
    }

    fn settings(&mut self, ui: &mut Ui) {
        text(ui, tr("Налаштування"), bold(16.0), TEXT); ui.add_space(8.0);
        let w = ui.available_width().min(620.0);
        text(ui, tr("Тека обміну"), font(13.0), DIM);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(w - 90.0, 28.0), Sense::hover()); // Без рамки: шлях змінює кнопка, писати тут не можна.
            line(ui, r, &self.set.root.display().to_string(), font(13.0), TEXT, Align::Min);
            if btn(ui, tr("Змінити"), Look::Ghost, !self.busy()) { let (tx, ctx) = (self.picked.0.clone(), ui.ctx().clone()); std::thread::spawn(move || { if let Some(d) = rfd::FileDialog::new().pick_folder() { let _ = tx.send(Pick::Root(d)); ctx.request_repaint(); } }); }
        });
        text(ui, tr("Саме цю теку треба підключити в чаті з Claude. Нічого важливого поруч тримати не варто: Claude матиме доступ до всього, що в ній лежить."), font(12.5), DIM);
        ui.add_space(6.0);
        ui.horizontal(|ui| { if btn(ui, tr("Фраза для чату"), Look::Plain, true) { self.phrase(ui.ctx()); } if btn(ui, tr("Відкрити теку"), Look::Ghost, true) { explore(&self.set.root); } });
        self.room(ui);
        ui.add_space(8.0);
        text(ui, tr("Прямий зв'язок із Claude"), font(13.0), DIM);
        ui.horizontal_wrapped(|ui| {
            if !self.set.claude { if btn(ui, tr("Підключити до Claude Desktop"), Look::Plain, true) { self.connect(); } }
            else if btn(ui, tr("Відключити від Claude Desktop"), Look::Ghost, true) { let ext = klats_core::connect::ext(); let r = klats_core::connect::off(); if self.check(r).is_some() { if ext { self.say(false, tr("Щоб прибрати Клац повністю, видаліть розширення Klats у налаштуваннях Claude.")); } self.asked = None; self.set.claude = false; self.guide = false; let r = self.set.save(); self.check(r); } }
            if self.set.claude && self.asked.is_none() && !self.guide && btn(ui, tr("Підключити знову"), Look::Ghost, true) { self.connect(); }
            if btn(ui, tr("Команда для Claude Code"), Look::Ghost, true) { if let Ok(p) = std::env::current_exe() { ui.ctx().copy_text(format!("claude mcp add --scope user klats -- \"{}\" --mcp", p.display())); self.say(false, tr("Команду скопійовано. Виконайте її в терміналі.")); } }
            if btn(ui, tr("Для інших програм"), Look::Ghost, true) { let r = klats_core::connect::config(); if let Some(t) = self.check(r) { ui.ctx().copy_text(t); self.say(false, tr("Налаштування MCP скопійовано. Вставте їх у файл налаштувань своєї програми.")); } }
        });
        self.steps(ui);
        text(ui, tr("Claude сам кластиме завдання в чергу й бачитиме результат. Запускаєте їх, як і раніше, лише ви."), font(12.5), DIM);
        ui.add_space(8.0);
        text(ui, tr("Інші пристрої"), font(13.0), DIM);
        ui.horizontal_wrapped(|ui| {
            if btn(ui, &if self.devices.is_empty() { tr("Додати пристрій").to_string() } else { tf("Пристрої ({})", &[&self.devices.len()]) }, Look::Plain, true) { self.view = View::Devices; }
            beside(ui, tr("Команди на NAS, інший комп'ютер або телефон"));
        });
        ui.add_space(4.0); ui.horizontal_wrapped(|ui| {
            if btn(ui, tr("Клац на телефоні"), Look::Plain, true) { self.view = View::Phones; }
            let n = self.hub.near().len(); beside(ui, &if !self.set.phone { tr("Підтверджувати завдання, коли ви не біля комп'ютера").to_string() } else if n > 0 { tf("На зв'язку: {}", &[&n]) } else { tr("Увімкнено, телефона зараз немає на зв'язку").into() });
        });
        ui.add_space(8.0);
        if update::enabled() { self.updates(ui); ui.add_space(8.0); }
        let mut save = false;
        let sw = |ui: &mut Ui, a: &str, b: &str, v: &mut bool| toggle(ui, w - 16.0, a, b, v);
        if sw(ui, tr("Сповіщення"), tr("Про нове завдання й кінець роботи, коли вікно не перед очима"), &mut self.set.notify) { NOTIFY.store(self.set.notify, SeqCst); save = true; }
        #[cfg(windows)] use crate::win as sys;
        #[cfg(not(windows))] use crate::lin as sys;
        #[cfg(windows)] let tray = true;
        #[cfg(not(windows))] let tray = sys::TRAY.load(SeqCst);
        if tray { save |= sw(ui, tr("Ховати до годинника"), tr("Хрестик ховає вікно, а не закриває Клац"), &mut self.set.tray); }
        else { text(ui, tr("Значка біля годинника ця система не показує, тому хрестик закриває Клац. У GNOME допоможе розширення AppIndicator."), font(12.5), DIM); }
        if sw(ui, if cfg!(windows) { tr("Запускати разом із Windows") } else { tr("Запускати разом із системою") }, tr("Одразу біля годинника"), &mut self.auto) { let r = sys::set_autostart(self.auto); if self.check(r).is_none() { self.auto = sys::autostart(); } }
        if update::enabled() { save |= sw(ui, tr("Перевіряти оновлення"), tr("Раз на добу питає GitHub про нову версію. Ставите її ви"), &mut self.set.updates); }
        save |= sw(ui, tr("Згортати код"), tr("Код без попереджень відкривається натисканням"), &mut self.set.fold);
        save |= sw(ui, tr("Прибирати виконане"), tr("Коли приходить нове завдання, успішно виконані йдуть в історію"), &mut self.set.tidy);
        ui.horizontal_wrapped(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(150.0, 28.0), Sense::hover()); line(ui, r, tr("Зберігати історію"), font(13.5), TEXT, Align::Min);
            for (d, s) in [(0, tr("Завжди")), (90, tr("90 днів")), (30, tr("30 днів"))] { if btn(ui, s, if self.set.keep == d { Look::Plain } else { Look::Ghost }, true) { self.set.keep = d; save = true; } }
        });
        if self.set.keep > 0 { text(ui, tr("Старіші завдання видаляються разом із результатами, вкладеннями й копіями файлів."), font(12.5), DIM); }
        if save { let r = self.set.save(); self.check(r); }
        ui.horizontal_wrapped(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(150.0, 28.0), Sense::hover()); line(ui, r, tr("Мова"), font(13.5), TEXT, Align::Min);
            for (c, s) in [("", tr("Мова системи")), ("uk", "\u{423}\u{43a}\u{440}\u{430}\u{457}\u{43d}\u{441}\u{44c}\u{43a}\u{430}"), ("en", "English")] { if btn(ui, s, if self.set.lang == c { Look::Plain } else { Look::Ghost }, true) { self.set.lang = c.into(); lang::set(c); let r = self.set.save(); self.check(r); } }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(150.0, 28.0), Sense::hover()); line(ui, r, &tf("Масштаб {}%", &[&format!("{:.0}", self.set.zoom * 100.0)]), font(13.5), TEXT, Align::Min);
            for (s, d) in [(tr("Менше"), -0.1), (tr("Більше"), 0.1)] { if btn(ui, s, Look::Ghost, true) { ui.ctx().set_zoom_factor(self.set.zoom + d); } }
        });
        ui.add_space(16.0);
        text(ui, &tf("Клавіші: Ctrl+Enter виконати, Ctrl+V вставити команду, Ctrl+F пошук, Ctrl+A виділити всю історію, Ctrl з «+», «-» або коліщатком змінює масштаб, Ctrl+0 повертає 100%, стрілки вгору й вниз гортають завдання, Esc назад.\n\nКлац {}, by gato", &[&env!("CARGO_PKG_VERSION")]), font(12.0), DIM);
        ui.add_space(8.0);
        if btn(ui, tr("Готово"), Look::Plain, true) { self.view = View::Task; }
    }
    /// Коли Claude відповів після натискання «Підключити».
    fn met(&self) -> bool { let t = std::fs::metadata(config_dir().join("claude-ext")).and_then(|m| m.modified()).ok(); self.asked.is_some_and(|a| t.is_some_and(|t| t >= a)) }
    /// Що лишилося зробити, щоб Claude побачив Клац.
    fn steps(&mut self, ui: &mut Ui) {
        if self.asked.is_some() {
            if self.met() { self.asked = None; self.guide = false; self.set.claude = true; let r = self.set.save(); self.check(r); std::thread::spawn(|| { let _ = klats_core::connect::keep(); }); self.say(false, tr("Готово: Claude на зв'язку.")); return; }
            text(ui, tr("У Claude відкрилося вікно розширення Klats. Натисніть там Install. Перезапускати нічого не треба, тут усе зміниться само."), font(12.5), GOLD);
            if btn(ui, tr("Вікна немає, підключити через перезапуск"), Look::Ghost, true) { self.asked = None; self.by_file(); }
            ui.ctx().request_repaint_after(Duration::from_millis(700));
        } else if self.guide { text(ui, tr("Підключено. Один раз повністю закрийте Claude Desktop через його значок біля годинника й відкрийте знову. Після оновлень Клаца цього вже не треба."), font(12.5), GOLD); }
    }
    /// Спершу розширення: Claude ставить його без перезапуску. Якщо система його не відкриває, запис у налаштуваннях.
    fn connect(&mut self) {
        self.view = View::Settings;
        match klats_core::connect::bundle() { Ok(Some(p)) => { self.asked = Some(SystemTime::now()); self.guide = false; explore(&p); } _ => self.by_file() }
    }
    fn by_file(&mut self) {
        let r = klats_core::connect::on();
        if self.check(r).is_some() { self.set.claude = true; self.guide = true; let r = self.set.save(); self.check(r); self.view = View::Settings; }
    }
    /// Перечитує список пристроїв і оновлює опис для Claude.
    fn reload(&mut self) { let r = device::load(); if let Some(v) = self.check(r) { self.devices = v; } if let Ok(s) = &self.store { let r = s.describe(); self.check(r); } }
    fn probe(&self, d: Device) { let (tx, wake) = (self.heard.0.clone(), self.wake.clone()); std::thread::spawn(move || { let id = d.id.clone(); let _ = tx.send(Heard::Probe(id, device::probe(d))); wake(); }); }
    fn add_device(&mut self, name: &str, back: bool) { let r = Device::new(); if let Some(d) = self.check(r) { self.form = Some(Form { d: Device { name: name.into(), ..d }, port: String::new(), busy: false, bad: None, seen: false, locked: false, ready: false, back, pass: String::new() }); self.view = View::Devices; } }
    fn keep_device(&mut self, d: Device) {
        let (n, back) = (d.name.clone(), self.form.as_ref().is_some_and(|f| f.back)); let r = device::put(d);
        match r { Ok(()) => { self.form = None; self.reload(); self.say(false, tf("Пристрій «{}» готовий.", &[&n])); if back { self.view = View::Task; } } Err(e) => if let Some(f) = &mut self.form { f.bad = Some(e); f.ready = false; } else { self.say(true, msg(&e)); } }
    }
    fn hear(&mut self, ctx: &Context) {
        while let Ok(h) = self.heard.1.try_recv() { match h {
            Heard::Pic(r) => { self.cam.busy = false; reveal(ctx); match r { Ok((i, t)) => { let tex = film_tex(ctx, &i); self.cam.pic = Some((i, t, tex)); self.cam.whole = None; self.view = View::Show; } Err(e) if e.is_empty() => {} Err(e) => self.say(true, msg(&e)) } }
            Heard::Link(h) => self.happened(h),
            Heard::Wired(r) => { self.wiring = false; if self.check(r).is_some() { self.say(false, tr("Клац відкрито на телефоні. Підтвердьте там з'єднання.")); } }
            Heard::Near(id, on) => self.met_device(id, on),
            Heard::Cable(v) => self.wired = v,
            Heard::Phones(v) => self.phones = v,
            Heard::Sought(p) => self.sought = Some(p),
            Heard::Hit(h) => { self.hits.push(h); let ip = |h: &Hit| (h.host.parse::<std::net::Ipv4Addr>().ok(), h.port); self.hits.sort_by_key(ip); }
            Heard::Closed(id, r) => if let Some(f) = self.form.as_mut().filter(|f| f.d.id == id) { if let Err(e) = r { f.busy = false; f.bad = Some(e); } else { let d = f.d.clone(); self.probe(d); } },
            Heard::Probe(id, r) => if let Some(f) = self.form.as_mut().filter(|f| f.d.id == id) {
                f.busy = false;
                match r {
                    Err(e) => { f.bad = Some(e); f.locked = false; f.ready = false; }
                    Ok(Found::Locked(d)) => { f.bad = if f.locked { Some("Пристрій не прийняв ключ Клаца.".into()) } else { None }; f.d = d; f.locked = true; f.seen = true; }
                    // Відбиток уже на екрані або пристрій знайомий: можна зберігати.
                    Ok(Found::Ready(d)) => if f.seen { self.keep_device(d); } else { f.d = d; f.seen = true; f.ready = true; f.bad = None; },
                }
            } else { let t = match r { Ok(Found::Ready(d)) => { let r = device::put(d); self.check(r); self.reload(); (false, tr("Зв'язок є.").to_string()) } Ok(Found::Locked(_)) => (true, tr("Пристрій не прийняв ключ Клаца.").to_string()), Err(e) => (true, msg(&e)) }; self.told.insert(id, t); },
        } }
    }
    fn seek(&mut self) {
        if self.sought.is_some_and(|p| p < 1.0) { return; }
        self.hits.clear(); self.sought = Some(0.0); let (tx, wake) = (self.heard.0.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let (tx, last) = (Mutex::new(tx), AtomicU64::new(0)); let say = |h| { let _ = tx.lock().unwrap().send(h); wake(); };
            let v = cable::list(); let phone = v.iter().any(|g| g.what.contains("Android")); say(Heard::Cable(v)); if phone || far::adb().is_some() { say(Heard::Phones(far::phones())); }
            // Поступ показуємо кроками по 2%, щоб не перемальовувати вікно сотні разів.
            seek::search(|h| say(Heard::Hit(h)), |p| { let k = (p * 50.0) as u64; if last.fetch_max(k, SeqCst) < k && p < 1.0 { say(Heard::Sought(p)); } });
            say(Heard::Sought(1.0));
        });
    }
    /// Знайдене в мережі: додає лише людина, далі йде звичайна перевірка відбитка й пароля.
    fn found(&mut self, ui: &mut Ui) {
        let Some(p) = self.sought else { return }; ui.add_space(6.0); let w = ui.available_width();
        if !self.wired.is_empty() || self.phones.as_ref().is_some_and(|v| !v.is_empty()) {
            text(ui, tr("Під'єднано кабелем"), font(13.0), DIM); let mut listen = None;
            // Телефон, який бачить adb, стоїть нижче зі своєю назвою: двічі його не показуємо.
            let seen = self.phones.as_ref().is_some_and(|v| !v.is_empty());
            for (i, g) in self.wired.iter().enumerate().filter(|(_, g)| !(seen && g.port.is_empty() && g.what.contains("Android"))) { ui.push_id(("wire", i), |ui| Frame::NONE.fill(PANEL).corner_radius(8.0).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.set_width(w - 20.0); let (r, _) = ui.allocate_exact_size(vec2(w - 20.0, 34.0), Sense::hover());
                line(ui, Rect::from_min_size(r.min, vec2(r.width(), 17.0)), &if g.port.is_empty() { tr(g.what).to_string() } else { format!("{}: {}", g.port, tr(g.what)) }, bold(13.0), TEXT, Align::Min);
                line(ui, Rect::from_min_size(r.min + vec2(0.0, 17.0), vec2(r.width() - if g.port.is_empty() { 0.0 } else { 100.0 }, 17.0)), &format!("{}  {}", g.name, g.id), font(12.0), DIM, Align::Min);
                if !g.port.is_empty() { let b = Rect::from_min_size(pos2(r.right() - 92.0, r.top() + 3.0), vec2(92.0, 28.0)); if button_z(ui, b, tr("Слухати"), Look::Plain, true, 13.0) { listen = Some(g.port.clone()); } }
            })); }
            if let (Some(p), Ok(st)) = (listen, self.store.clone()) {
                let t = Task { title: tf("Порт {}", &[&p]), about: tr("Показує, що пише пристрій. Відповідь можна набрати під виводом.").into(), asks: vec![Ask { id: "baud".into(), label: tr("Швидкість").into(), kind: Kind::Choice, default: "115200".into(), options: ["9600", "57600", "115200", "460800", "921600"].map(String::from).to_vec(), optional: false }], steps: vec![Step { title: tf("Порт {}", &[&p]), shell: Shell::Serial, host: p, ..Default::default() }], ..Default::default() };
                let r = st.put(Place::Inbox, &now("%m%d-%H%M-port"), &t); if let Some(f) = self.check(r) { self.sel = Some((0, klats_core::task::id_of(&f))); self.tab = 0; self.view = View::Task; let _ = self.kick.send(()); }
            }
            let mut pick = None;
            if let Some(v) = &self.phones { for p in v { ui.push_id(("phone", &p.serial), |ui| Frame::NONE.fill(PANEL).corner_radius(8.0).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| { ui.set_width(w - 20.0); ui.horizontal(|ui| {
                let known = self.devices.iter().find(|d| d.via == "adb" && d.host == p.serial);
                let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover()); let r = z.with_max_x(z.right() - 100.0); let add = Rect::from_min_size(pos2(z.right() - 92.0, z.top() + 3.0), vec2(92.0, 28.0));
                line(ui, Rect::from_min_size(r.min, vec2(r.width(), 17.0)), &p.model, bold(13.0), TEXT, Align::Min);
                line(ui, Rect::from_min_size(r.min + vec2(0.0, 17.0), vec2(r.width(), 17.0)), &known.map_or_else(|| if p.ready { tr("Телефон готовий, Termux не потрібен").to_string() } else { tr("Дозвольте налагодження USB на екрані телефона й пошукайте ще раз").into() }, |d| tf("Уже у списку: {}", &[&d.name])), font(12.0), if p.ready { DIM } else { GOLD }, Align::Min);
                if p.ready && known.is_none() && button_z(ui, add, tr("Додати"), Look::Plain, true, 13.0) { pick = Some(p.clone()); }
            }); })); } } else if self.wired.iter().any(|g| g.what.contains("Android")) { text(ui, tr("Щоб виконувати команди на телефоні по кабелю, поставте adb. Windows: winget install Google.PlatformTools. Linux: sudo apt install adb. На телефоні ввімкніть налагодження USB."), font(12.5), DIM); }
            if let Some(p) = pick { let r = Device::new(); if let Some(d) = self.check(r) { let mut name: String = p.model.chars().take(20).collect(); if self.devices.iter().any(|x| x.name.to_lowercase() == name.to_lowercase()) { name += &format!(" {}", self.devices.len() + 1); } self.say(false, tr("Перевіряю…")); self.probe(Device { name, host: p.serial, user: "shell".into(), via: "adb".into(), ..d }); } }
            if self.wired.iter().any(|g| !g.port.is_empty() || !g.what.contains("Android")) { text(ui, tr("Плати додавати не треба: Claude бачить цей список і може пропонувати команди, наприклад прошити плату."), font(12.5), DIM); } ui.add_space(6.0);
        }
        text(ui, &if p < 1.0 { tf("Шукаю в мережі: {}%", &[&((p * 100.0) as u32)]) } else if self.hits.is_empty() { tr("У мережі нікого не знайдено. На пристрої має бути ввімкнено SSH, і він має бути в тій самій мережі.").into() } else { tf("Знайдено в мережі: {}", &[&self.hits.len()]) }, font(13.0), if p < 1.0 { BLUE } else { DIM });
        let mut pick = None;
        for h in &self.hits { ui.push_id((&h.host, h.port), |ui| Frame::NONE.fill(PANEL).corner_radius(8.0).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| { ui.set_width(w - 20.0); ui.horizontal(|ui| {
            let known = self.devices.iter().find(|d| d.host == h.host && (if d.port == 0 { 22 } else { d.port }) == h.port);
            let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover()); let r = z.with_max_x(z.right() - 100.0); let add = Rect::from_min_size(pos2(z.right() - 92.0, z.top() + 3.0), vec2(92.0, 28.0));
            line(ui, Rect::from_min_size(r.min, vec2(r.width(), 17.0)), &if h.port == 22 { h.host.clone() } else { tf("{}, порт {}", &[&h.host, &h.port]) }, bold(13.0), TEXT, Align::Min);
            line(ui, Rect::from_min_size(r.min + vec2(0.0, 17.0), vec2(r.width(), 17.0)), &known.map_or_else(|| tr(h.what).to_string(), |d| tf("Уже у списку: {}", &[&d.name])), font(12.0), DIM, Align::Min);
            if known.is_none() && button_z(ui, add, tr("Додати"), Look::Plain, true, 13.0) { pick = Some(h.clone()); }
        }); })); }
        if let Some(h) = pick { self.add_device("", false); if let Some(f) = &mut self.form { f.d.host = h.host; f.d.user = h.user.into(); if h.port != 22 { f.port = h.port.to_string(); } } }
    }
    fn devices(&mut self, ui: &mut Ui) {
        if self.form.is_some() { self.form(ui); return; }
        text(ui, tr("Інші пристрої"), bold(16.0), TEXT);
        text(ui, tr("Комп'ютери, NAS, роутери й телефони, на яких Claude може пропонувати команди. Запускаєте їх тут, як завжди, лише ви. Claude бачить назву й систему пристрою, а адреси й ключа не бачить."), font(12.5), DIM);
        self.look_near(); ui.ctx().request_repaint_after(Duration::from_secs(5));
        ui.add_space(6.0); let w = ui.available_width();
        for d in self.devices.clone() { ui.push_id(&d.id, |ui| Frame::NONE.fill(PANEL).corner_radius(8.0).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.set_width(w - 20.0); text(ui, &d.name, bold(14.0), TEXT);
            text(ui, &[d.system.as_str(), &d.address()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  "), font(12.5), DIM);
            let busy = self.told.get(&d.id).is_some_and(|t| t.1.is_empty());
            if busy { text(ui, tr("Перевіряю…"), font(12.5), BLUE); } else if self.told.get(&d.id).is_none_or(|t| !t.0) { self.near_line(ui, &d.id); } else if let Some((bad, s)) = self.told.get(&d.id) { text(ui, s, font(12.5), if *bad { RED } else { GREEN }); }
            if self.drop.as_ref() == Some(&d.id) {
                text(ui, tr("Прибрати пристрій зі списку? Завдання для нього не запускатимуться."), font(12.5), GOLD);
                ui.horizontal(|ui| { if btn(ui, tr("Не прибирати"), Look::Plain, true) { self.drop = None; } if btn(ui, tr("Так, прибрати"), Look::Bad, true) { self.drop = None; let r = device::remove(&d.id); self.check(r); self.told.remove(&d.id); self.reload(); } });
            } else { ui.horizontal_wrapped(|ui| {
                if btn(ui, tr("Перевірити"), Look::Plain, !busy) { self.told.insert(d.id.clone(), (false, String::new())); self.probe(d.clone()); }
                if btn(ui, tr("Змінити"), Look::Ghost, !busy) { self.told.remove(&d.id); self.form = Some(Form { port: if d.port == 0 { String::new() } else { d.port.to_string() }, d: d.clone(), busy: false, bad: None, seen: !d.key.is_empty(), locked: false, ready: false, back: false, pass: String::new() }); }
                if btn(ui, tr("Прибрати"), Look::Ghost, !busy) { self.drop = Some(d.id.clone()); }
            }); }
        })); }
        ui.add_space(6.0);
        ui.horizontal(|ui| { if btn(ui, tr("Додати пристрій"), if self.devices.is_empty() { Look::Main } else { Look::Plain }, true) { self.add_device("", false); } if btn(ui, tr("Знайти пристрої"), Look::Plain, self.sought.is_none_or(|p| p >= 1.0)) { self.seek(); } if btn(ui, tr("Готово"), Look::Ghost, true) { self.view = View::Settings; } });
        self.found(ui);
    }
    fn form(&mut self, ui: &mut Ui) {
        let Some(mut f) = self.form.take() else { return }; let known = self.devices.iter().any(|d| d.id == f.d.id);
        text(ui, if known { tr("Змінити пристрій") } else { tr("Новий пристрій") }, bold(16.0), TEXT); ui.add_space(4.0);
        let w = ui.available_width().min(520.0); let (mut close, mut go, mut save, mut touched, mut enter) = (false, false, false, false, false);
        ui.add_enabled_ui(!f.busy, |ui| for (i, (l, h)) in [(tr("Назва"), tr("Наприклад, NAS")), (tr("Адреса"), tr("Наприклад, 192.168.1.20")), (tr("Користувач"), tr("Ім'я для входу на пристрій")), (tr("Порт"), "22")].into_iter().enumerate().take(if f.d.via == "adb" { 1 } else { 4 }) { ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(110.0, 28.0), Sense::hover()); line(ui, r, l, font(13.0), DIM, Align::Min);
            let v = match i { 0 => &mut f.d.name, 1 => &mut f.d.host, 2 => &mut f.d.user, _ => &mut f.port };
            let q = input_as(ui, v, ["dname", "dhost", "duser", "dport"][i], h, w - 116.0, false);
            // Повну адресу або команду ssh розкладаємо по полях.
            if i == 1 && q.lost_focus() { let (u, h, p) = device::parse(&f.d.host); f.d.host = h; if let Some(u) = u { f.d.user = u; } if let Some(p) = p { f.port = p.to_string(); } }
            if q.changed() && i > 0 { touched = true; }
            if q.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { go = true; }
        }); });
        // Інша адреса: попередня відповідь уже не про неї. Ключ знайомого пристрою лишається, щоб помітити підміну.
        if touched { f.locked = false; f.ready = false; f.bad = None; if !known { f.d.key.clear(); f.seen = false; } }
        if !f.seen { text(ui, tr("На пристрої має працювати SSH. Linux: sudo apt install openssh-server. NAS: увімкніть SSH у налаштуваннях. Android: під'єднайте кабелем і натисніть «Знайти пристрої», або в Termux виконайте pkg install openssh, потім sshd; порт 8022. Windows: виконайте на ньому в PowerShell від імені адміністратора команду з кнопки нижче. Ім'я користувача всюди покаже whoami, у Windows це частина після скісної риски."), font(12.5), DIM); }
        if let Some(b) = &f.bad { text(ui, &msg(b), font(12.5), RED); }
        if f.busy { text(ui, if f.locked { tr("Дозволяю вхід. Якщо відкрилося окреме вікно, введіть пароль там.") } else { tr("З'єднуюся…") }, font(12.5), BLUE); }
        if (f.locked || f.ready) && !f.busy {
            text(ui, tr("Пристрій озвався. Його відбиток:"), font(13.0), TEXT); text(ui, &device::print(&f.d.key), mono(12.0), LIGHT);
            text(ui, tr("У своїй домашній мережі цього досить. У чужій порівняйте його з відбитком на самому пристрої: ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub"), font(12.5), DIM);
        }
        if f.locked && !f.busy { text(ui, tr("Лишилося дозволити вхід. Введіть пароль пристрою один раз або виконайте на ньому команду, і Клац заходитиме своїм ключем."), font(13.0), TEXT); let q = input_as(ui, &mut f.pass, "dpass", tr("Пароль пристрою"), w, true); enter = q.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !f.pass.is_empty(); text(ui, tr("Клац використає його один раз і не збереже."), font(12.0), DIM); }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if f.busy { } else if f.ready { if btn(ui, tr("Це мій пристрій, додати"), Look::Main, true) { save = true; } }
            else if f.locked {
                if btn(ui, tr("Дозволити вхід"), Look::Main, !f.pass.is_empty()) || enter { f.busy = true; f.bad = None; let (d, p, tx, wake) = (f.d.clone(), std::mem::take(&mut f.pass), self.heard.0.clone(), self.wake.clone()); std::thread::spawn(move || { let r = device::login(&d, &p); let _ = tx.send(Heard::Closed(d.id, r)); wake(); }); }
                if btn(ui, tr("Пароль в окремому вікні"), Look::Ghost, true) { f.busy = true; f.bad = None; let (d, tx, wake) = (f.d.clone(), self.heard.0.clone(), self.wake.clone()); std::thread::spawn(move || { let r = device::unlock(&d); let _ = tx.send(Heard::Closed(d.id, r)); wake(); }); }
                if btn(ui, tr("Команда для пристрою"), Look::Plain, true) { let r = device::invite(&f.d); if let Some(t) = self.check(r) { ui.ctx().copy_text(t); self.say(false, tr("Команду скопійовано. Виконайте її на пристрої, потім натисніть «Перевірити ще раз».")); } }
                if btn(ui, tr("Перевірити ще раз"), Look::Ghost, true) { go = true; }
            } else {
                if btn(ui, tr("Перевірити"), Look::Main, true) { go = true; }
                if !f.seen && btn(ui, tr("Увімкнути SSH у Windows"), Look::Ghost, true) { ui.ctx().copy_text(far::ENABLE.into()); self.say(false, tr("Команду скопійовано. Виконайте її на тому комп'ютері в PowerShell від імені адміністратора.")); }
                if known && f.bad.as_ref().is_some_and(|b| b == device::CHANGED) && btn(ui, tr("Я перевстановив цей пристрій"), Look::Plain, true) { f.d.key.clear(); f.seen = false; go = true; }
            }
            if btn(ui, tr("Скасувати"), Look::Ghost, true) { close = true; if f.back { self.view = View::Task; } }
        });
        if go && !f.busy && !f.ready {
            f.d.name = f.d.name.trim().into(); f.d.user = f.d.user.trim().into(); let p = f.port.trim().parse::<u16>().ok().filter(|p| *p > 0);
            let r = if f.port.trim().is_empty() || p.is_some() { f.d.check() } else { Err("Порт: число від 1 до 65535.".to_string()) };
            let r = r.and_then(|_| if self.devices.iter().any(|x| x.id != f.d.id && x.name.to_lowercase() == f.d.name.to_lowercase()) { Err(format!("Пристрій «{}» уже є.", f.d.name)) } else { Ok(()) });
            f.d.port = p.unwrap_or(0); f.bad = r.err(); if f.bad.is_none() { f.busy = true; self.probe(f.d.clone()); }
        }
        if close { return; }
        let d = f.d.clone(); self.form = Some(f); if save { self.keep_device(d); }
    }
    fn phrase(&mut self, ctx: &Context) { ctx.copy_text(tf("Працюймо через Клац: підключи теку {} і прочитай у ній CLAUDE.md. Команди клади туди завданнями, результати читай звідти.", &[&self.set.root.display()])); self.say(false, tr("Фразу скопійовано. Вставте її в чат.")); }

    fn empty(&mut self, ui: &mut Ui, r: Rect) {
        let o = pos2(r.center().x, r.top() + r.height() * 0.26);
        logo(ui.painter(), Rect::from_center_size(o, Vec2::splat(56.0)));
        let w = 330.0_f32.min(r.width());
        line(ui, Rect::from_center_size(o + vec2(0.0, 50.0), vec2(w, 24.0)), if self.tab == 0 { tr("Черга порожня") } else { tr("Виберіть завдання") }, bold(16.0), TEXT, Align::Center);
        if self.tab != 0 { return; }
        // Одна головна дія й пояснення, де саме зараз зупинилося підключення.
        let last = std::fs::metadata(config_dir().join("claude-seen")).and_then(|m| m.modified()).ok();
        let (say, col) = if !self.set.claude { (tr("Підключіть Claude один раз, і його завдання з'являтимуться тут самі. Ви бачите код і запускаєте його кнопкою.").to_string(), DIM) }
            else if let Some(t) = last { (tf("Claude підключено, був на зв'язку {}. Попросіть його в чаті щось зробити через Клац.", &[&ago(t)]), DIM) }
            else { (tr("Claude ще не озивався. Повністю закрийте Claude Desktop через його значок біля годинника й відкрийте знову.").to_string(), GOLD) };
        para(ui, pos2(o.x - w / 2.0, o.y + 70.0), w, &say, font(13.0), col);
        ui.ctx().request_repaint_after(Duration::from_secs(2));
        let z = columns(Rect::from_min_size(pos2(o.x - w / 2.0, o.y + 128.0), vec2(w, 30.0)), 2, 8.0);
        let first = Rect::from_min_size(pos2(o.x - w / 2.0, o.y + 166.0), vec2(w, 30.0)); if button_z(ui, first, tr("Знайомство за хвилину"), if self.set.claude && last.is_some() { Look::Ghost } else { Look::Plain }, true, 12.5) { if let Ok(st) = self.store.clone() { let r = st.put(Place::Inbox, &now("%m%d-%H%M-first"), &ready::first()); if let Some(f) = self.check(r) { self.sel = Some((0, klats_core::task::id_of(&f))); self.view = View::Task; let _ = self.kick.send(()); } } }
        if self.set.claude && last.is_none() { if button_z(ui, z[0], tr("Полагодити зв'язок"), Look::Main, true, 12.5) { self.connect(); } }
        else if self.set.claude { if button_z(ui, z[0], tr("Приклад для чату"), Look::Main, true, 12.5) { ui.ctx().copy_text(tr("Через Клац покажи вільне місце на дисках").into()); self.say(false, tr("Приклад скопійовано. Вставте його в чат із Claude.")); } } else if button_z(ui, z[0], tr("Підключити Claude"), Look::Main, true, 12.5) { self.connect(); }
        if button_z(ui, z[1], tr("Вставити команду"), Look::Plain, true, 12.5) { self.paste_clip(); }
    }

    /// Дії з кількома виділеними завданнями історії.
    fn bulk(&mut self, ui: &mut Ui) {
        let v: Vec<Entry> = self.lists.lock().unwrap().v[2].iter().filter(|e| self.marks.contains(&e.id)).cloned().collect();
        if v.is_empty() { self.unmark(); return; }
        let Ok(st) = self.store.clone() else { return };
        text(ui, &tf("Виділено завдань: {}", &[&v.len()]), bold(16.0), TEXT);
        text(ui, tr("Клацніть завдання в списку, щоб додати його або прибрати."), font(12.5), DIM);
        ui.add_space(8.0);
        if self.wipe {
            text(ui, tr("Видалити їх разом із результатами, вкладеннями й копіями файлів? Повернути не вийде."), font(13.5), GOLD); ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if btn(ui, tr("Так, видалити"), Look::Bad, true) {
                    let bad = st.forget_all(&v, Place::Archive); for e in &v { self.open.remove(&(2, e.id.clone())); }
                    self.unmark(); self.sel = None; self.room_at = None; let _ = self.kick.send(());
                    match bad.first() { None => self.say(false, tf("Видалено завдань: {}", &[&v.len()])), Some(m) => self.say(true, tf("Не вдалося видалити: {}. {}", &[&bad.len(), &msg(m)])) }
                }
                if btn(ui, tr("Не видаляти"), Look::Plain, true) { self.wipe = false; }
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if btn(ui, tr("Копіювати підсумки"), Look::Main, true) {
                let t: Vec<String> = v.iter().map(|e| std::fs::read_to_string(st.result(&e.id)).unwrap_or_else(|_| format!("# {}\n\n- status: not-run\n", e.task.as_ref().map_or(&e.id, |t| &t.title)))).collect();
                ui.ctx().copy_text(t.join("\n\n---\n\n")); self.say(false, tr("Підсумки скопійовано. Їх можна вставити в чат або файл."));
            }
            if btn(ui, tr("Видалити"), Look::Plain, true) { self.wipe = true; }
            if btn(ui, tr("Зняти виділення"), Look::Ghost, true) { self.unmark(); }
        });
    }
    fn task(&mut self, ui: &mut Ui, k: Spot) {
        let Some(e) = self.entry(&k) else { text(ui, tr("Відкриваю…"), font(14.0), DIM); return };
        let Ok(st) = self.store.clone() else { return };
        let t = match &e.task { Ok(t) => t.clone(), Err(m) => {
            text(ui, &e.id, bold(16.0), TEXT); text(ui, &msg(m), mono(12.5), RED); ui.add_space(8.0);
            text(ui, tr("Claude побачить цю помилку в результатах і зможе виправити файл."), font(13.5), DIM); ui.add_space(8.0);
            if btn(ui, tr("Прибрати"), Look::Ghost, true) { let r = st.archive(&e.file); self.check(r); let _ = self.kick.send(()); }
            return;
        } };
        let place = PLACES[k.0 as usize].0; let live = place == Place::Inbox;
        if !self.open.contains_key(&k) || (!live && self.open[&k].live.lock().unwrap().task.hash != t.hash) { if live { let Some((a, _)) = self.hub.live(&e) else { return }; self.open.insert(k.clone(), Open::with(a, None)); } else { self.add(k.clone(), Open::new(Live::new(&st, t, Via::Window, self.wake.clone(), place != Place::Library), None)); } }
        let mut o = self.open.remove(&k).unwrap();
        self.show(ui, &k, &e, &st, place, &mut o);
        self.open.insert(k, o);
    }
    fn show(&mut self, ui: &mut Ui, k: &Spot, e: &Entry, st: &Store, place: Place, o: &mut Open) {
        let live = place == Place::Inbox;
        let arc = o.live.clone(); let mut guard = arc.lock().unwrap(); let l = &mut *guard; let (busy, n) = (l.running(), l.runs.len());
        if o.was != busy { o.was = busy; o.turn = Some(Instant::now()); }
        // Щойно змінений код не можна запустити тим самим рухом руки, а подвійний клац не натискає кнопку, що стала на місце попередньої.
        let hold = o.changed.is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) || o.turn.is_some_and(|t| t.elapsed() < Duration::from_millis(500));
        if hold { ui.ctx().request_repaint_after(Duration::from_millis(120)); }
        let touched = l.runs.iter().any(|r| !r.at.is_empty());
        let mut start: Option<Option<usize>> = None;
        let mut area = Cut(ui.max_rect());

        // Нижня смуга: головні кнопки завжди на одному місці.
        let ask = o.ask.filter(|_| live && !busy);
        let warn = ask.map(|w| { let mut v: Vec<String> = match w { Some(i) => l.risks(i), None => (0..n).filter(|i| l.finished() || !matches!(l.runs[*i].st, St::Ok | St::Skipped)).flat_map(|i| l.risks(i)).collect() }; v.dedup(); let mut on: Vec<&str> = l.task.steps.iter().enumerate().filter(|(i, _)| w.is_none_or(|w| w == *i)).map(|x| x.1.device.as_str()).filter(|d| !d.is_empty()).collect(); on.dedup(); let on = if on.is_empty() { String::new() } else { tf(" Виконається на: {}.", &[&on.join(", ")]) }; ui.painter().layout(tf("Перевірте код. Увага: {}.", &[&v.iter().map(|x| msg(x).trim_end_matches('.').to_string()).collect::<Vec<_>>().join("; ")]) + &on, font(13.0), GOLD, area.0.width() - 4.0) });
        let bottom = area.bottom(28.0 + warn.as_ref().map_or(0.0, |g| g.size().y + 8.0)); area.bottom(8.0);
        if let Some(g) = &warn { ui.painter().galley(bottom.min, g.clone(), GOLD); }
        let mut b = ui.new_child(UiBuilder::new().max_rect(bottom.with_min_y(bottom.bottom() - 28.0)).layout(Layout::right_to_left(Align::Center)).id_salt("bottom"));
        b.spacing_mut().item_spacing.x = 6.0;
        if let Some(w) = ask {
            // «Не виконувати» стоїть там, де щойно була «Виконати».
            if btn(&mut b, tr("Не виконувати"), Look::Plain, true) { o.ask = None; }
            if btn(&mut b, tr("Так, виконати"), Look::Bad, true) { start = Some(w); }
        } else if live && busy {
            if btn(&mut b, tr("Зупинити"), Look::Bad, !hold) { l.stop(); }
        } else if live {
            let fin = l.finished();
            // Далі ручний крок: його кнопки в самому кроці.
            let hand = l.task.steps.iter().all(|s| s.shell.by_hand()) || !fin && (0..n).find(|i| !matches!(l.runs[*i].st, St::Ok | St::Skipped) && !(l.runs[*i].st.bad() && l.task.steps[*i].may_fail)).is_none_or(|i| l.task.steps[i].shell.by_hand());
            let from = (0..n).find(|i| !matches!(l.runs[*i].st, St::Ok | St::Skipped) && !(l.runs[*i].st.bad() && l.task.steps[*i].may_fail)).unwrap_or(0);
            let run = if touched && (fin || n == 1) { tr("Ще раз").to_string() } else if touched { tf(if l.runs[from].st.bad() { "Повторити з кроку {}" } else { "Далі з кроку {}" }, &[&(from + 1)]) } else {
                // Де саме виконається, видно на самій кнопці.
                let mut on: Vec<&str> = l.task.steps.iter().filter(|s| !s.shell.by_hand()).map(|s| s.device.as_str()).collect(); on.dedup();
                match on.as_slice() { [d] if !d.is_empty() => tf("Виконати на «{}»", &[d]), _ if n > 1 => tr("Виконати все").into(), _ => tr("Виконати").into() }
            };
            let (mut go, mut end, mut no) = (false, false, false);
            if fin { end = btn(&mut b, tr("В історію"), Look::Main, !hold); if !hand { go = btn(&mut b, &run, Look::Plain, !hold); } }
            else { if !hand { go = btn(&mut b, &run, Look::Main, !hold); } if touched { end = btn(&mut b, tr("В історію"), Look::Plain, !hold); } else { no = btn(&mut b, tr("Відхилити"), Look::Ghost, !hold); } }
            if go || !hold && !hand && !fin && chord(b.ctx(), Key::Enter) { start = Some(None); }
            let talk = !l.note.trim().is_empty(); let send = talk && btn(&mut b, tr("Надіслати"), Look::Ghost, true);
            let w = b.available_width(); let q = input_as(&mut b, &mut l.note, "note", if w < 190.0 { tr("Написати Claude") } else { tr("Запитати або написати Claude") }, w, false);
            if send || talk && q.lost_focus() && b.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.command) { l.ask(); o.typed = None; o.got = (None, false); }
            if q.changed() { o.typed = Some(Instant::now()); }
            if (end || no) && Task::read(&e.file).is_ok_and(|t| t.hash != l.task.hash) { self.seen = u64::MAX; self.say(false, tr("Claude щойно оновив це завдання. Перегляньте його.")); }
            else if end || no { if no { l.decline(); } else { l.save(); l.close(); } o.typed = None; let r = st.archive(&e.file); if self.check(r).is_some() { self.sel = None; } let _ = self.kick.send(()); }
        } else {
            if btn(&mut b, if place == Place::Archive { tr("Повторити") } else { tr("До черги") }, Look::Main, true) { let r = st.copy(&e.file, Place::Inbox, place == Place::Library); if let Some(f) = self.check(r) { let id = klats_core::task::id_of(&f); if place == Place::Archive { self.prefill.insert(id.clone(), l.task.asks.iter().zip(&l.values).map(|(a, v)| if a.kind == Kind::Secret { String::new() } else { v.clone() }).collect()); } self.tab = 0; self.sel = Some((0, id)); let _ = self.kick.send(()); } }
            if self.erase.as_ref() == Some(k) { if btn(&mut b, tr("Не видаляти"), Look::Plain, true) { self.erase = None; } if btn(&mut b, tr("Так, видалити"), Look::Bad, true) { self.open.remove(k); let r = st.forget(e, place); self.check(r); self.room_at = None; self.sel = None; self.erase = None; let _ = self.kick.send(()); } }
        }

        // Назва, стан і дії із завданням.
        let mut h = Cut(area.top(26.0));
        if !live && icon(ui, h.right(28.0), Icon::Trash, tr("Видалити"), DIM, true) { self.erase = Some(k.clone()); }
        if place != Place::Library && icon(ui, h.right(28.0), Icon::Save, tr("Зберегти, щоб запускати ще раз"), DIM, true) { let r = st.copy(&e.file, Place::Library, false); if self.check(r).is_some() { self.say(false, tr("Копію збережено у «Збережені».")); } let _ = self.kick.send(()); }
        if (touched || l.declined) && icon(ui, h.right(28.0), Icon::Report, tr("Копіювати підсумок для чату"), DIM, true) { ui.ctx().copy_text(l.report(true)); self.say(false, tr("Підсумок скопійовано. Його можна вставити в чат.")); }
        if live || touched || l.declined { h.right(6.0); let (s, col) = state(l);
            let s = match l.runs.iter().position(|r| r.st == St::Running) { Some(i) if n > 1 => tf("Виконується, крок {} з {}", &[&(i + 1), &n]), _ if !live && l.status() == "not-run" => tr("Не запускали").into(), _ => s.into() };
            let w = line(ui, h.0, &s, font(12.5), col, Align::Max); h.right(w + 10.0); }
        line(ui, h.0, &l.task.title, bold(16.0), TEXT, Align::Min);
        let mut top = ui.new_child(UiBuilder::new().max_rect(area.0).id_salt("top")); top.spacing_mut().item_spacing.y = 3.0;
        if !l.task.about.is_empty() { text(&mut top, &l.task.about, font(12.5), DIM); }
        if let Some(i) = more::summary(&mut top, l, live, touched) { o.jump = Some(i); o.fold.insert(i, true); }
        if place == Place::Library {
            let cur = self.reminds.iter().find(|r| r.id == e.id).cloned(); let id = top.id().with(("at", &e.id)); let mut at: String = top.data(|m| m.get_temp(id)).unwrap_or_else(|| cur.as_ref().map_or("09:00".into(), |r| r.at())); let mut pick: Option<Option<Every>> = None;
            top.horizontal_wrapped(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(84.0, 28.0), Sense::hover()); line(ui, r, tr("Нагадувати"), font(13.0), DIM, Align::Min);
                for (v, s) in [(None, tr("Ні")), (Some(Every::Day), tr("Щодня")), (Some(Every::Week), tr("Щотижня")), (Some(Every::Month), tr("Щомісяця"))] { if btn(ui, s, if cur.as_ref().map(|r| r.every) == v { Look::Plain } else { Look::Ghost }, true) { pick = Some(v); } }
                let q = input_as(ui, &mut at, "at", "09:00", 64.0, false); if q.changed() { ui.data_mut(|m| m.insert_temp(id, at.clone())); } if q.lost_focus() && cur.as_ref().is_some_and(|r| r.at() != at) { pick = Some(cur.as_ref().map(|r| r.every)); }
            });
            if let Some(v) = pick { let r = remind::set(&e.id, v, &at); self.check(r); self.reminds = remind::load(); }
            if let Some(t) = self.reminds.iter().find(|r| r.id == e.id).and_then(|r| r.when()) { text(&mut top, &tf("Наступного разу {}. Завдання з'явиться в черзі, а запустите його ви.", &[&t.format("%d.%m, %H:%M")]), font(12.5), DIM); }
        }
        if l.task.session { text(&mut top, tr("Кроки йдуть в одній консолі: змінні й поточна тека зберігаються."), font(12.5), DIM); }
        if o.changed.is_some() { let v: Vec<String> = o.news.iter().enumerate().filter(|x| *x.1).map(|x| (x.0 + 1).to_string()).collect(); text(&mut top, &if n > 1 && !v.is_empty() && v.len() < n { tf("Claude оновив це завдання. Змінений код у кроках: {}.", &[&v.join(", ")]) } else { tr("Claude оновив це завдання. Перегляньте код ще раз.").into() }, font(12.5), GOLD); }
        // Чи дійшло до Claude. Перші дві секунди мовчимо, щоб напис не блимав.
        let wait = live && !busy && (touched || !l.question.is_empty());
        if wait && !o.got.1 { let t = o.got.0.get_or_insert_with(Instant::now).elapsed(); o.got.1 = l.seen(); if t.as_secs() < 90 { ui.ctx().request_repaint_after(Duration::from_millis(500)); } } else if !wait { o.got = (None, false); }
        let got = if o.got.1 { Some(true) } else if o.got.0.is_some_and(|t| t.elapsed().as_secs() < 2) { None } else { Some(false) };
        if live && !l.question.is_empty() { text(&mut top, &format!("{} {}", tf("Ви запитали: «{}».", &[&l.question]), match got { Some(true) => tr("Claude отримав питання, відповідь буде в чаті."), None => "", _ => tr("Claude зараз не чекає на це завдання: напишіть йому в чат, щоб він прочитав питання.") }), font(12.5), BLUE); }
        else if live && !busy && touched {
            let bad = (0..n).find(|i| l.runs[*i].st.bad() && !l.task.steps[*i].may_fail);
            if l.finished() { text(&mut top, match got { Some(true) => tr("Готово. Claude отримав результат."), None => tr("Готово"), _ => tr("Готово. Claude зараз не слухає, але побачить результат, щойно звернеться до Клаца.") }, font(12.5), GREEN); }
            else if let Some(i) = bad { let s = match l.runs[i].st { St::Stopped => "Крок {} зупинено. Його можна повторити або дописати нотатку для Claude.", St::Timeout => "Крок {} не вклався в час.", _ => "Крок {} не вдався." }; let t = format!("{} {}", if n > 1 { String::new() } else { tf(s, &[&(i + 1)]) }, if l.runs[i].st == St::Stopped || got.is_none() { "" } else if got == Some(true) { tr("Claude бачить чому й може надіслати виправлене завдання.") } else { tr("Claude зараз не слухає, але побачить помилку, щойно звернеться до Клаца.") }); if !t.trim().is_empty() { text(&mut top, t.trim(), font(12.5), GOLD); } }
        }
        let over = l.finished() || l.runs.iter().any(|r| r.st.bad()); let (may_give, may_save) = (live && !busy && got == Some(false) && (over || !l.question.is_empty()), touched && !busy && (!live || over)); let (mut give, mut paper) = (false, false);
        if may_give || may_save { top.horizontal_wrapped(|ui| { if may_give { give = btn(ui, tr("Передати Claude"), Look::Plain, true); } if may_save { paper = btn(ui, tr("Звіт у файл без паролів"), Look::Ghost, true); } }); }
        if paper { self.paper(l); }
        if give {
            let t = format!("{}\n\n{}", tf("Ось підсумок завдання {} із Клаца. Якщо там помилка, надішли виправлене завдання.", &[&l.task.id]), l.report(true)); top.ctx().copy_text(t);
            #[cfg(windows)] let there = crate::win::claude_front();
            #[cfg(not(windows))] let there = false;
            self.say(false, if there { tr("Скопійовано. Вставте в чат: Ctrl+V, потім Enter.") } else { tr("Скопійовано. Відкрийте чат із Claude і вставте: Ctrl+V.") });
        }
        area.0.min.y = top.min_rect().bottom().max(area.0.top()) + 5.0;

        let mut keep = false; let mut film = None;
        let mut c = ui.new_child(UiBuilder::new().max_rect(area.0).id_salt("steps"));
        ScrollArea::vertical().id_salt(("task", &k)).auto_shrink([false, false]).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 5.0);
            let card = || Frame::NONE.fill(PANEL).corner_radius(8.0).inner_margin(Margin::symmetric(9, 6));
            if !l.task.asks.is_empty() { card().show(ui, |ui| { ui.set_width(ui.available_width()); for (i, a) in l.task.asks.clone().iter().enumerate() { ui.push_id(("ask", i), |ui| self.asked(ui, k, i, a, &mut l.values[i], live && !busy)); } }); }
            // Пароль sudo живе в пам'яті, доки завдання відкрите: ні на диск, ні до Claude він не потрапляє.
            if live && !l.finished() || live && l.runs.iter().any(|r| r.copy.is_some()) { for i in l.locks() { let d = l.keys[i].0.clone(); card().show(ui, |ui| { ui.set_width(ui.available_width()); ui.push_id(("lock", i), |ui| {
                let a = Ask { id: d.clone(), label: tf("Пароль sudo: {}", &[&d]), kind: Kind::Secret, default: String::new(), options: vec![], optional: true }; self.asked(ui, k, usize::MAX, &a, &mut l.keys[i].1, !busy);
                text(ui, tr("Пароль користувача на цьому пристрої. Клац його не зберігає, Claude його не бачить."), font(11.5), DIM); }); }); } }
            for (i, f) in l.task.files.iter().enumerate() { card().show(ui, |ui| { ui.set_width(ui.available_width()); ui.push_id(("file", i), |ui| {
                let id = ui.id().with("open"); let mut open = ui.data(|m| m.get_temp(id)).unwrap_or(live && f.text.lines().count() <= 12); let (r, q) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
                if q.hovered() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); } if q.on_hover_text(if open { tr("Згорнути") } else { tr("Показати вміст") }).clicked() { open ^= true; ui.data_mut(|m| m.insert_temp(id, open)); }
                let w = line(ui, r, &f.name, bold(12.5), TEXT, Align::Min); line(ui, r.with_min_x(r.left() + w + 8.0), &tf("файл від Claude, рядків: {}", &[&f.text.lines().count()]), font(12.0), DIM, Align::Min);
                if open { let shown = klats_core::risk::reveal(&f.text); let mut t: &str = &shown; code_box(ui, "text", &mut t, 12.0, 260.0, SOFT, Shell::Sh); }
            }); }); }
            for i in 0..n { ui.push_id(i, |ui| {
                let s = l.task.steps[i].clone(); let hand = s.shell.by_hand(); let now = l.runs[i].st; let idle = live && !busy;
                // Код виконаного кроку згорнуто; решта завжди на виду, щоб його прочитали до запуску.
                let done = matches!(now, St::Ok | St::Skipped);
                // Згорнуто лише там, де людина й так знає, що буде: є опис, немає попереджень, код не змінювали. Короткий код видно завжди.
                let long = l.runs[i].code.lines().count() > 3; let calm = self.set.fold && long && !s.about.is_empty() && !s.admin && l.risks(i).is_empty() && !l.edited(i) && o.changed.is_none() && l.level(i) != klats_core::risk::Level::System;
                let open = o.fold.get(&i).copied().unwrap_or(!done && !calm);
                let f = card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let (r, q) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
                    if q.hovered() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }
                    if q.on_hover_text(if open { tr("Згорнути") } else { tr("Показати код") }).clicked() { o.fold.insert(i, !open); }
                    let mut z = Cut(r); let d = z.left(12.0).center(); z.left(6.0);
                    if now == St::Running { spinner(ui, d, 5.0); } else { dot(ui, d, color(now)); }
                    if !hand {
                        // Рідкісні дії зі словами в меню; на виду лише запуск ще не виконаного кроку.
                        let ed = o.edit == Some(i); let m = icon_q(ui, z.right(26.0), Icon::More, tr("Дії з кроком"), DIM, true);
                        Popup::menu(&m).id(ui.id().with("menu")).show(|ui| {
                            ui.set_width(230.0); ui.spacing_mut().item_spacing.y = 0.0;
                            if idle {
                                if done && item(ui, tr("Виконати цей крок ще раз"), Icon::Play) && !hold { o.fold.insert(i, true); start = Some(Some(i)); }
                                if n > 1 && !done && item(ui, tr("Пропустити крок"), Icon::Skip) { l.mark(i, St::Skipped); }
                                if item(ui, if ed { tr("Закінчити редагування") } else { tr("Змінити код") }, Icon::Edit) { o.edit = if ed { None } else { o.fold.insert(i, true); Some(i) }; }
                                if l.edited(i) && item(ui, tr("Повернути початковий код"), Icon::Undo) { l.runs[i].code = s.code.trim_matches('\n').into(); }
                            }
                            if item(ui, tr("Копіювати код"), Icon::Copy) { ui.ctx().copy_text(l.runs[i].code.clone()); self.say(false, tr("Код скопійовано.")); }
                            if now != St::New && now != St::Skipped && item(ui, tr("Копіювати вивід"), Icon::Report) { ui.ctx().copy_text(l.runs[i].text()); self.say(false, tr("Вивід скопійовано.")); }
                            if !l.runs[i].past.is_empty() { let on = o.past.get(&i).copied().unwrap_or(false); if item(ui, &if on { tr("Сховати попередні запуски").to_string() } else { tf("Попередні запуски: {}", &[&l.runs[i].past.len()]) }, Icon::Clock) { o.past.insert(i, !on); } }
                        });
                        if idle && ed && icon(ui, z.right(26.0), Icon::Edit, tr("Закінчити редагування"), GREEN, true) { o.edit = None; }
                        if idle && n > 1 && !done && icon(ui, z.right(26.0), Icon::Play, tr("Виконати лише цей крок"), GREEN, !hold) { if open { start = Some(Some(i)); } else { o.fold.insert(i, true); } }
                        z.right(4.0);
                    }
                    if now != St::New { let run = &l.runs[i]; let mut t = if now == St::Ok && !hand { String::new() } else { word(now).to_string() }; if let Some(c) = run.exit.filter(|c| *c != 0) { t += &format!("{}{}", if t.is_empty() { "" } else { ", " }, tf("код {}", &[&c])); } if !hand && now != St::Skipped { if !t.is_empty() { t += ", "; } t += &secs(run.elapsed()); } let w = line(ui, z.0, &t, font(12.0), color(now), Align::Max); z.right(w + 8.0); }
                    let chips: Vec<(&str, Color32)> = [(!s.device.is_empty(), s.device.as_str(), BLUE), (s.device.is_empty(), tr(s.shell.name()), DIM), (s.admin, tr("адмін"), GOLD), (s.terminal, tr("окреме вікно"), DIM), (n > 1 && !hand && !done && more::level_chip(l.level(i)).is_some(), more::level_chip(l.level(i)).map_or("", |c| c.0), more::hue(l.level(i))), (l.edited(i), tr("змінено вами"), BLUE), (o.changed.is_some() && n > 1 && o.news.get(i) == Some(&true), tr("оновлено"), GOLD)].into_iter().filter(|c| c.0).map(|c| (c.1, c.2)).collect();
                    let need: f32 = chips.iter().map(|c| ui.painter().layout_no_wrap(c.0.into(), font(11.0), DIM).size().x + 15.0).sum();
                    let w = line(ui, z.0.with_max_x((z.0.right() - need).max(z.0.left() + 80.0)), &if n > 1 { format!("{}. {}", i + 1, s.title) } else { s.title.clone() }, bold(13.0), TEXT, Align::Min);
                    z.left(w + 8.0);
                    for (t, c) in chips { let w = chip_at(ui, z.0, t, c); if w > 0.0 { z.left(w + 5.0); } }
                    if open || !done {
                        if !s.about.is_empty() { text(ui, &s.about, font(12.5), if hand { TEXT } else { DIM }); }
                        let port = if s.port > 0 { tf("порт {}", &[&s.port]) } else { String::new() };
                        let dev = self.devices.iter().find(|d| d.name.to_lowercase() == s.device.to_lowercase()).map(|d| d.address()).unwrap_or_default();
                        let place = [dev.as_str(), s.host.as_str(), port.as_str(), s.cwd.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("  ");
                        if !place.is_empty() { text(ui, &place, mono(11.5), DIM); }
                    }
                    if live && !done && !s.device.is_empty() && !self.devices.iter().any(|d| d.name.to_lowercase() == s.device.to_lowercase()) {
                        text(ui, &tf("Пристрою «{}» ще немає у списку.", &[&s.device]), font(12.5), GOLD);
                        if btn(ui, tr("Додати пристрій"), Look::Plain, idle) { self.add_device(&s.device, true); }
                    }
                    if !s.backup.is_empty() && !done { text(ui, &tf("Перед кроком буде зроблено копію: {}", &[&s.backup.join(", ")]), font(12.5), DIM); }
                    if !done {
                        let show = |v: &[klats_core::task::Copy], home: &str| v.iter().map(|c| format!("{} → {}", c.from, if c.to.is_empty() { home } else { &c.to })).collect::<Vec<_>>().join("\n");
                        if !s.upload.is_empty() { text(ui, tr("Надішле на пристрій. Файл із такою назвою там буде замінено:"), font(12.5), DIM); text(ui, &show(&s.upload, tr("домашня тека")), mono(11.5), LIGHT); }
                        if !s.download.is_empty() { text(ui, tr("Забере з пристрою на цей комп'ютер:"), font(12.5), DIM); text(ui, &show(&s.download, tr("тека завдання")), mono(11.5), LIGHT); }
                    }
                    let v = l.risks(i); if !v.is_empty() && !done { text(ui, &tf("Увага: {}", &[&v.iter().map(|x| msg(x).trim_end_matches('.').to_string()).collect::<Vec<_>>().join("; ")]), font(12.5), GOLD); }
                    if hand && idle && !done { ui.horizontal(|ui| { if s.shell == Shell::Shot { if btn(ui, tr("Зробити знімок"), Look::Main, true) { film = Some(i); } } else if btn(ui, tr("Зроблено"), Look::Main, true) { l.mark(i, St::Ok); } if btn(ui, tr("Пропустити"), Look::Ghost, true) { l.mark(i, St::Skipped); } }); }
                    if !hand && !open && !done { if btn(ui, &tf("Показати код, рядків: {}", &[&l.runs[i].code.lines().count()]), Look::Ghost, true) { o.fold.insert(i, true); } }
                    if !hand && open && !(l.runs[i].code.trim().is_empty() && o.edit != Some(i)) {
                        let run = &mut l.runs[i];
                        let z = if o.edit == Some(i) && idle { code_box(ui, "code", &mut run.code, 12.0, self.set.code_h.max(360.0), BLUE, s.shell) } else { let shown = klats_core::risk::reveal(&run.code); let mut t: &str = &shown; code_box(ui, "code", &mut t, 12.0, self.set.code_h, SOFT, s.shell) };
                        if o.edit != Some(i) || !idle { keep |= stretch(ui, "code", z, &mut self.set.code_h, CODE_H); }
                        let lines = run.code.lines().count(); if z.0 > z.1 + 1.0 { text(ui, &tf("Рядків: {}. Прокрутіть, щоб побачити весь код.", &[&lines]), font(11.5), DIM); }
                    }
                    more::trouble(ui, l, i);
                    let run = &mut l.runs[i]; if !run.st.bad() && !run.why.is_empty() { text(ui, &msg(&run.why), font(12.5), RED); }
                    if run.st == St::Running { if let Some(p) = run.part() { more::moving(ui, p, run.elapsed()); } }
                    let on = run.st == St::Running;
                    let asks = if on && live { run.asks(Duration::from_millis(700)) } else { None };
                    let (cut, mut t) = run.tail(48_000);
                    if on || !t.trim().is_empty() {
                        if cut { text(ui, tr("Показано кінець виводу. Повний текст є в теці results."), font(11.5), DIM); }
                        if t.trim().is_empty() { t = tr("Виводу ще немає…"); } else { t = t.trim_end(); }
                        if done && !open { out_box(ui, t, 130.0); } else { let z = out_box(ui, t, self.set.out_h); keep |= stretch(ui, "out", z, &mut self.set.out_h, OUT_H); }
                        if on && live && !s.terminal && !matches!(s.shell, Shell::Ssh | Shell::Wsl) {
                            let secret = asks == Some(Want::Secret);
                            if asks.is_some() { text(ui, if secret { tr("Схоже, програма просить пароль. Його не буде видно ні тут, ні в результаті.") } else { tr("Схоже, програма чекає на відповідь. Напишіть її тут:") }, font(12.5), BLUE); }
                            let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
                            let mut b = ui.new_child(UiBuilder::new().max_rect(z).layout(Layout::right_to_left(Align::Center)).id_salt("reply")); b.spacing_mut().item_spacing.x = 6.0;
                            let mut send = btn(&mut b, tr("Надіслати"), if asks.is_some() && !matches!(asks, Some(Want::YesNo(..))) { Look::Main } else { Look::Plain }, true);
                            if let Some(Want::YesNo(y, no)) = asks { if btn(&mut b, tr("Ні"), Look::Ghost, true) { o.input = no.into(); send = true; } if btn(&mut b, tr("Так"), Look::Ghost, true) { o.input = y.into(); send = true; } }
                            let w = b.available_width(); let q = input_as(&mut b, &mut o.input, "reply", if secret { tr("Пароль") } else if asks.is_some() { tr("Ваша відповідь") } else { tr("Відповідь, якщо програма щось питає") }, w, secret);
                            let enter = q.lost_focus() && b.input(|i| i.key_pressed(Key::Enter));
                            if asks.is_some() && !o.asks { q.scroll_to_me(None); if ui.ctx().memory(|m| m.focused().is_none()) { q.request_focus(); } }
                            o.asks = asks.is_some();
                            if send || enter { let t = std::mem::take(&mut o.input); if secret { l.runs[i].input_secret(&t); } else { l.runs[i].input(&t); } q.request_focus(); }
                        }
                    }
                    // Ручний крок часто просить повернути файли з копії: кнопка тут, а не кількома кроками вище.
                    if hand && idle && !done { if let Some(j) = (0..i).rev().find(|j| l.runs[*j].copy.is_some()) { if l.bringing().is_some() { text(ui, tr("Повертаю файли на пристрій…"), font(12.5), BLUE); ui.ctx().request_repaint_after(Duration::from_millis(400)); } else if btn(ui, &tf("Повернути файли з копії кроку {}", &[&(j + 1)]), Look::Ghost, true) { o.back = Some(j); o.jump = Some(j); } } }
                    if l.bringing() == Some(i) { text(ui, tr("Повертаю файли на пристрій…"), font(12.5), BLUE); ui.ctx().request_repaint_after(Duration::from_millis(400)); }
                    else if l.runs[i].copy.is_some() && !busy {
                        if o.back == Some(i) {
                            text(ui, tr("Повернути файли, якими вони були до кроку? Теперішні версії буде перезаписано."), font(12.5), GOLD);
                            ui.horizontal(|ui| { if btn(ui, tr("Не повертати"), Look::Plain, true) { o.back = None; } if btn(ui, tr("Так, повернути"), Look::Bad, true) { o.back = None; let r = l.restore(i); match self.check(r) { Some(Some(n)) => self.say(false, tf("Повернуто файлів: {}.", &[&n])), Some(None) => self.say(false, tr("Повертаю файли на пристрій…")), None => {} } } });
                        } else if btn(ui, &{ let n = l.runs[i].copy.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); if n.len() >= 9 && n.is_ascii() { tf("Повернути файли з копії {}", &[&format!("{}.{} {}:{}", &n[2..4], &n[..2], &n[5..7], &n[7..9])]) } else { tr("Повернути файли з копії").into() } }, Look::Ghost, true) { o.back = Some(i); }
                    }
                    if o.past.get(&i).copied().unwrap_or(false) { for (j, p) in l.runs[i].past.iter().enumerate() { ui.push_id(("past", j), |ui| {
                        text(ui, &format!("{}: {}{}, {}", p.at, word(p.st).to_lowercase(), p.exit.filter(|c| *c != 0).map(|c| format!(", {}", tf("код {}", &[&c]))).unwrap_or_default(), secs(p.secs)), font(12.0), color(p.st));
                        if !p.out.trim().is_empty() { out_box(ui, p.out.trim_end(), 110.0); }
                    }); } }
                }).response;
                // Під час «Виконати все» вікно йде за поточним кроком.
                if o.jump == Some(i) { o.jump = None; f.scroll_to_me(Some(Align::Min)); }
                if now == St::Running && o.at != Some(i) { o.at = Some(i); if i > 0 { f.scroll_to_me(Some(Align::Min)); } }
            }); }
            if !live && !l.note.is_empty() { card().show(ui, |ui| { ui.set_width(ui.available_width()); text(ui, tr("Ваша нотатка"), font(12.0), DIM); text(ui, &l.note, font(13.0), TEXT); }); }
        });
        if keep { let r = self.set.save(); self.check(r); }
        if let Some(i) = film { self.film(Some((k.clone(), Some(i)))); }
        if let Some(w) = start {
            // Перший дотик до небезпечного кроку лише питає.
            let risky = match w { Some(i) => !l.risks(i).is_empty(), None => (0..n).any(|i| (l.finished() || !matches!(l.runs[i].st, St::Ok | St::Skipped)) && !l.risks(i).is_empty()) };
            if risky && ask != Some(w) { o.ask = Some(w); if let Some(i) = w { o.fold.insert(i, true); } } else {
                o.ask = None; o.edit = None; o.changed = None; o.at = None; o.input.clear(); o.fold.clear();
                l.by.clear(); let r = match w { Some(i) => l.run(i), None => l.run_all() };
                if self.check(r).is_some() && !l.running() { self.say(false, tr("Наступний крок треба виконати руками. Він позначений «Вручну».")); }
            }
        }
        if let Some(t) = l.trouble.take() { self.say(true, msg(&t)); }
    }
    fn asked(&mut self, ui: &mut Ui, k: &Spot, i: usize, a: &Ask, v: &mut String, on: bool) {
        ui.add_enabled_ui(on, |ui| ui.horizontal_wrapped(|ui| {
            let (r, q) = ui.allocate_exact_size(vec2(150.0_f32.min(ui.available_width() * 0.4), 28.0), Sense::hover());
            let name = if a.label.is_empty() { &a.id } else { &a.label };
            line(ui, r, name, font(13.0), DIM, Align::Min); q.on_hover_text(name);
            match a.kind {
                Kind::Choice => for x in &a.options { if btn(ui, x, if x == v { Look::Plain } else { Look::Ghost }, on) { *v = x.clone(); } },
                Kind::File | Kind::Folder => {
                    let w = (ui.available_size_before_wrap().x - 90.0).max(100.0); input(ui, v, tr("Шлях"), w, false);
                    if btn(ui, tr("Вибрати"), Look::Ghost, on) { let (tx, ctx, k, dir) = (self.picked.0.clone(), ui.ctx().clone(), k.clone(), a.kind == Kind::Folder); std::thread::spawn(move || { let d = rfd::FileDialog::new(); if let Some(p) = if dir { d.pick_folder() } else { d.pick_file() } { let _ = tx.send(Pick::Ask(k, i, p)); ctx.request_repaint(); } }); }
                }
                _ => { let w = ui.available_size_before_wrap().x - 1.0; input(ui, v, if a.optional { tr("Можна лишити порожнім") } else { "" }, w, a.kind == Kind::Secret); }
            }
        }));
    }
}
impl Drop for App { fn drop(&mut self) { #[cfg(windows)] crate::win::untray(); } }
impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] { Rgba::from(BG).to_array() }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        FOCUS.store(ctx.input(|i| i.focused), SeqCst);
        // Поки крок ішов, файл могли замінити: перечитуємо чергу.
        let e = ENDS.load(SeqCst); if e != self.ends { self.ends = e; self.seen = u64::MAX; }
        for o in self.open.values_mut() {
            // Нотатка зберігається сама, навіть коли людина одразу перейшла в чат.
            if o.typed.is_some_and(|t| t.elapsed() > Duration::from_millis(700)) { o.typed = None; o.live.lock().unwrap().save(); }
            if o.typed.is_some() { ctx.request_repaint_after(Duration::from_millis(300)); }
        }
        self.scale(ctx); self.sync(ctx); self.hear(ctx);
        while let Ok(p) = self.picked.1.try_recv() { match p {
            Pick::Ask(k, i, p) => if let Some(o) = self.open.get_mut(&k) { if let Some(v) = o.live.lock().unwrap().values.get_mut(i) { *v = p.display().to_string(); } },
            Pick::Apk(p) => self.wire_phone(Some(p)),
            Pick::Root(d) => {
                let d = if d.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Klats")) { d } else { d.join("Klats") };
                match Store::open(&d) { Err(e) => self.say(true, msg(&e)), Ok(s) => { self.store = Ok(s); self.set.root = d.clone(); let r = self.set.save(); self.check(r); self.open.clear(); *self.hub.store.lock().unwrap() = self.store.clone().ok(); self.hub.keep(&[]); self.sel = None; self.known = None; self.seen = 0; self.lists = Default::default(); self.kick = watch(d, self.lists.clone(), ctx.clone()); } }
            }
        } }
        if self.busy() { ctx.request_repaint_after(Duration::from_millis(200)); }
        let got = if let update::State::Loaded(p) = &*self.news.lock().unwrap() { Some(p.clone()) } else { None };
        if let Some(p) = got.filter(|_| !self.busy()) {
            if update::launch(&p) { self.quit = true; ctx.send_viewport_cmd(ViewportCommand::Close); *self.news.lock().unwrap() = update::State::Idle; } else { *self.news.lock().unwrap() = update::State::Failed("Не вдалося запустити встановлення оновлення"); }
        }
        if ctx.input(|i| i.viewport().close_requested()) { let _ = self.set.save(); for o in self.open.values_mut() { if o.typed.take().is_some() { o.live.lock().unwrap().save(); } } }
        #[cfg(windows)] let tray = true;
        #[cfg(not(windows))] let tray = crate::lin::TRAY.load(SeqCst);
        if ctx.input(|i| i.viewport().close_requested()) && self.set.tray && tray && !self.quit {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose); VISIBLE.store(false, SeqCst);
            #[cfg(windows)] crate::win::hide();
            #[cfg(not(windows))] ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            if !self.set.told { self.set.told = true; let _ = self.set.save(); notify(tr("Клац працює далі"), tr("Він біля годинника. Вийти можна через меню значка.")); }
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.busy() { ctx.send_viewport_cmd(ViewportCommand::CancelClose); self.closing = true; }
        let drop: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if let (false, Ok(st)) = (drop.is_empty(), self.store.clone()) { let mut rest = vec![]; for f in drop { let known = f.extension().is_some_and(|x| klats_core::task::EXTS.iter().any(|k| x.eq_ignore_ascii_case(k))); match Task::read(&f).ok().filter(|_| known) { Some(_) => { let r = st.copy(&f, Place::Inbox, false); if let Some(f) = self.check(r) { self.tab = 0; self.select((0, klats_core::task::id_of(&f))); } } None => rest.push(f) } } let _ = self.kick.send(());
            if !rest.is_empty() { if self.view != View::Drop { self.fall = more::Dropped { to: self.sel.clone().filter(|k| k.0 == 0 && self.open.contains_key(k)), ..Default::default() }; } self.fall.files.extend(rest); self.view = View::Drop; self.peek = false; } }
        CentralPanel::default().frame(Frame::NONE.fill(BG)).show(ctx, |ui| {
            let full = ui.max_rect();
            if ctx.memory(|m| m.focused().is_none()) {
                let t = ctx.input(|i| i.events.iter().find_map(|e| if let Event::Paste(t) = e { Some(t.clone()) } else { None }));
                if let (Some(t), true) = (t, self.view == View::Task) { self.paste(t); }
                if chord(ctx, Key::F) { self.aim = true; if full.width() < 600.0 { self.peek = true; } else { self.set.list = true; } }
                if ctx.input(|i| i.key_pressed(Key::Escape)) { if self.view == View::Task { self.unmark(); } self.view = View::Task; self.peek = false; }
            }
            self.bar(ui);
            let mut k = Cut(full.shrink(1.0)); k.top(BAR - 1.0);
            let narrow = full.width() < 600.0; let mut split = None;
            if narrow && self.peek { self.side(ui, k.0); } else {
            if !narrow && self.set.list { let w = if self.set.side < NEAR { RAIL } else { self.set.side.min(full.width() - 360.0).max(NEAR) }; let r = k.left(w); if w == RAIL { self.rail(ui, r); } else { self.side(ui, r); } split = Some(r); }
            // У вузькому вікні черга не зникає, а стає мініатюрами. Повний список відкриває кнопка вгорі.
            if narrow { let r = k.left(RAIL); self.rail(ui, r); }
            let body = k.0.shrink2(vec2(12.0, 9.0));
            let mut b = ui.new_child(UiBuilder::new().max_rect(body).id_salt("body")); b.set_clip_rect(k.0);
            b.spacing_mut().item_spacing = vec2(6.0, 5.0);
            if let Err(e) = &self.store { text(&mut b, &msg(e), font(14.0), RED); if self.view != View::Settings { self.view = View::Settings; } }
            match self.view { View::Compose => self.compose(&mut b), View::Show => { ScrollArea::vertical().id_salt("cam").auto_shrink([false, false]).show(&mut b, |ui| self.camera(ui)); }, View::Phones => { ScrollArea::vertical().id_salt("ph").auto_shrink([false, false]).show(&mut b, |ui| self.phones(ui)); }, View::Drop => { ScrollArea::vertical().id_salt("drop").auto_shrink([false, false]).show(&mut b, |ui| self.dropped(ui)); }, View::Devices => { ScrollArea::vertical().id_salt("dev").auto_shrink([false, false]).show(&mut b, |ui| self.devices(ui)); }, View::Settings => { ScrollArea::vertical().id_salt("set").auto_shrink([false, false]).show(&mut b, |ui| self.settings(ui)); }, View::Task if self.tab == 2 && !self.marks.is_empty() => self.bulk(&mut b), View::Task => match self.sel.clone() { Some(s) => self.task(&mut b, s), None => self.empty(&mut b, body) } }
            }
            let body = k.0;
            if let Some((bad, s, t)) = &self.msg {
                if t.elapsed() < Duration::from_secs(if *bad { 9 } else { 3 }) {
                    let g = ui.painter().layout(s.clone(), font(13.5), TEXT, body.width() - 60.0); let sz = g.size() + vec2(32.0, 20.0);
                    let r = Rect::from_min_size(pos2(body.center().x - sz.x / 2.0, full.bottom() - sz.y - 20.0), sz);
                    let p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("msg"))); p.rect(r, 9.0, RAISED, Stroke::new(1.0_f32, if *bad { RED } else { EDGE }), StrokeKind::Inside); p.galley(r.min + vec2(16.0, 10.0), g, TEXT);
                    ctx.request_repaint_after(Duration::from_millis(300));
                } else { self.msg = None; }
            }
            if !ctx.input(|i| i.viewport().maximized.unwrap_or(false)) { self.set.size = full.size().into(); }
            if let Some(r) = split {
                let (d, end, reset) = grip(ui, Rect::from_x_y_ranges(r.right() - 3.0..=r.right() + 4.0, r.y_range()), Id::new("split"), false, "");
                let id = Id::new("split-from");
                if let Some(d) = d { let from = ui.data_mut(|m| *m.get_temp_mut_or(id, r.width())); self.set.side = (from + d).clamp(RAIL, (full.width() - 360.0).max(NEAR)); ctx.request_repaint(); } else { ui.data_mut(|m| m.remove::<f32>(id)); }
                if end && self.set.side < NEAR { self.set.side = RAIL; } if reset { self.set.side = SIDE; } if end || reset { let r = self.set.save(); self.check(r); }
            }
            edges(ui);
        });
        if self.closing {
            if !self.busy() { self.closing = false; ctx.send_viewport_cmd(ViewportCommand::Close); }
            Modal::new(Id::new("closing")).frame(Frame::NONE.fill(RAISED).corner_radius(12.0).stroke(Stroke::new(1.0_f32, EDGE)).inner_margin(22.0)).show(ctx, |ui| {
                ui.set_width(380.0); text(ui, tr("Команда ще виконується"), bold(16.0), TEXT); text(ui, tr("Якщо закрити Клац, її буде зупинено."), font(13.5), DIM); ui.add_space(8.0);
                ui.horizontal(|ui| { if btn(ui, tr("Зупинити й закрити"), Look::Bad, true) { for o in self.open.values_mut() { o.live.lock().unwrap().stop(); } } if btn(ui, tr("Не закривати"), Look::Main, true) { self.closing = false; self.quit = false; } });
            });
        }
    }
}

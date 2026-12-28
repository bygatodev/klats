//! Вікно встановлення Клаца, з Хорта. Один файл для всіх ПК. Ярлики й реєстр робить сама програма з ключем --register.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use egui::{pos2, vec2, Align2, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use klats_core::lang::tr;
use klats_ui::*;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

static EXE: &[u8] = include_bytes!(env!("KLATS_EXE_FILE"));
const SIZE: Vec2 = vec2(720.0, 448.0);
const SIDE: f32 = 264.0;
const WARN: egui::Color32 = c(255, 158, 120);
const FILE: &str = "Klats.exe";
const DIR: &str = "Klats";

enum Step { Choose, Work(Instant, Receiver<Result<(), String>>), Done, Failed(String) }
struct Setup { step: Step, dir: PathBuf, update: bool, desk: bool, picked: Option<Receiver<PathBuf>> }

fn installed() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let k = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(r"Software\gato\Klats").ok()?;
        return Some(PathBuf::from(k.get_value::<String, _>("Dir").ok()?)).filter(|d| d.join(FILE).is_file());
    }
    #[cfg(not(windows))]
    None
}
/// Стоїть програма зі старою назвою «Pult»: це оновлення, а не нове встановлення.
fn old() -> bool {
    #[cfg(windows)]
    { winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(r"Software\gato\Pult").is_ok() }
    #[cfg(not(windows))]
    { false }
}
fn install(dir: &Path, args: &[&str]) -> Result<(), String> {
    let exe = dir.join(FILE);
    // Запущену програму Windows не дає відкрити на запис.
    let busy = || exe.is_file() && std::fs::OpenOptions::new().write(true).open(&exe).is_err();
    if busy() {
        let _ = Command::new(&exe).arg("--quit").spawn();
        let end = Instant::now() + Duration::from_secs(10);
        while busy() && Instant::now() < end { std::thread::sleep(Duration::from_millis(200)); }
        if busy() { return Err(tr("Клац зараз працює. Закрийте його й спробуйте ще раз.").into()); }
    }
    let disk = |e: std::io::Error| format!("{}: {e}", tr("Не вдалося записати файли"));
    std::fs::create_dir_all(dir).map_err(disk)?;
    // Спершу поруч, потім заміна: обірване встановлення не зіпсує стару версію.
    let new = dir.join("new.tmp");
    let put = || -> std::io::Result<()> { let mut f = std::fs::File::create(&new)?; std::io::Write::write_all(&mut f, EXE)?; f.sync_all()?; drop(f); std::fs::rename(&new, &exe) };
    put().map_err(|e| { let _ = std::fs::remove_file(&new); disk(e) })?;
    if cfg!(windows) {
        let ok = Command::new(&exe).arg("--register").args(args).status().is_ok_and(|s| s.success());
        if !ok { return Err(tr("Програму записано, але Windows не дала її запустити. Перевірте антивірус.").into()); }
    }
    Ok(())
}

fn default_dir() -> PathBuf { installed().unwrap_or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Programs").join(DIR)) }
impl Setup {
    fn begin(&mut self, ctx: &egui::Context) {
        let mut a = vec![];
        if !self.update { a.push("--fresh"); if self.desk { a.push("--desktop"); } }
        let (tx, rx) = channel(); let (dir, ctx) = (self.dir.clone(), ctx.clone());
        std::thread::spawn(move || { let _ = tx.send(install(&dir, &a)); ctx.request_repaint(); });
        self.step = Step::Work(Instant::now(), rx);
    }
}
impl eframe::App for Setup {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(r) = &self.picked { match r.try_recv() {
            // Завжди власна підтека, щоб не змішатися з чужими файлами.
            Ok(d) => { self.dir = if d.file_name().is_some_and(|n| n.eq_ignore_ascii_case(DIR)) { d } else { d.join(DIR) }; self.picked = None; }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.picked = None, Err(_) => {}
        } }
        if let Step::Work(_, rx) = &self.step { match rx.try_recv() {
            Ok(Ok(())) => self.step = Step::Done, Ok(Err(e)) => self.step = Step::Failed(e),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.step = Step::Failed(tr("Встановлення перервалося.").into()),
            Err(_) => ctx.request_repaint_after(Duration::from_millis(16)),
        } }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(BG)).show(ctx, |ui| {
            let full = ui.max_rect(); let p: Painter = ui.painter().clone();
            if ui.interact(full, ui.id().with("drag"), Sense::drag()).drag_started() { ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag); }
            let side = Rect::from_min_size(full.min, vec2(SIDE, full.height())); p.rect_filled(side, 0.0, PANEL);
            logo(&p, Rect::from_center_size(side.center() - vec2(0.0, 62.0), Vec2::splat(128.0)));
            p.text(side.center() + vec2(0.0, 38.0), Align2::CENTER_CENTER, tr("Клац"), bold(30.0), TEXT);
            p.text(side.center() + vec2(0.0, 68.0), Align2::CENTER_CENTER, tr("Команди Claude, ваш клац"), font(13.5), DIM);
            p.text(pos2(side.center().x, side.bottom() - 20.0), Align2::CENTER_CENTER, concat!(env!("CARGO_PKG_VERSION"), ", by gato"), font(12.0), DIM);
            let (x, w) = (full.left() + SIDE + 30.0, full.width() - SIDE - 60.0);
            let at = |y: f32| -> Pos2 { pos2(x, full.top() + y) };
            let title = |s: &str| p.text(at(56.0), Align2::LEFT_CENTER, s, bold(22.0), TEXT);
            if !matches!(self.step, Step::Work(..)) {
                let r = Rect::from_min_size(pos2(full.right() - 44.0, full.top() + 8.0), vec2(34.0, 30.0)); let q = ui.interact(r, ui.id().with("close"), Sense::click());
                if q.hovered() { p.rect_filled(r, 6.0, SOFT); }
                for d in [1.0, -1.0] { p.line_segment([r.center() + vec2(-5.0, -5.0 * d), r.center() + vec2(5.0, 5.0 * d)], Stroke::new(1.6_f32, DIM)); }
                if q.clicked() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
            }
            let foot = Rect::from_min_size(pos2(x + w - 170.0, full.bottom() - 68.0), vec2(170.0, 42.0));
            let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter)); let mut go = false;
            match &self.step {
                Step::Choose => {
                    title(if self.update { tr("Оновлення") } else { tr("Встановлення") });
                    if self.update { para(ui, at(92.0), w, tr("Клац уже встановлено. Програма оновиться, а завдання й налаштування залишаться."), font(14.0), DIM); }
                    else {
                        para(ui, at(88.0), w, tr("Програма створить у «Документах» теку Klats. Туди Claude кладе завдання, а Клац записує результати."), font(14.0), DIM);
                        switch(ui, Rect::from_min_size(at(150.0), vec2(w, 46.0)), tr("Ярлик на робочому столі"), tr("У меню «Пуск» він буде в будь-якому разі"), &mut self.desk);
                        para(ui, at(214.0), w, tr("Права адміністратора не потрібні."), font(12.5), DIM);
                        p.text(at(269.0), Align2::LEFT_CENTER, tr("Тека"), font(12.5), DIM);
                        // Без рамки: шлях змінює кнопка, писати тут не можна.
                        let r = Rect::from_min_size(at(282.0), vec2(w - 104.0, 34.0));
                        line(ui, r, &self.dir.display().to_string(), font(12.5), TEXT, egui::Align::Min);
                        if button(ui, Rect::from_min_size(pos2(r.right() + 8.0, r.top()), vec2(96.0, 34.0)), tr("Змінити"), Look::Ghost) && self.picked.is_none() {
                            let (tx, rx) = channel(); let ctx = ctx.clone();
                            std::thread::spawn(move || { if let Some(d) = rfd::FileDialog::new().pick_folder() { let _ = tx.send(d); } drop(tx); ctx.request_repaint(); }); self.picked = Some(rx);
                        }
                    }
                    go = button(ui, foot, if self.update { tr("Оновити") } else { tr("Встановити") }, Look::Main) || enter;
                }
                Step::Work(t0, _) => {
                    title(tr("Встановлюю")); para(ui, at(92.0), w, tr("Кілька секунд."), font(14.0), DIM);
                    let bar = Rect::from_min_size(at(190.0), vec2(w, 8.0)); p.rect_filled(bar, 4.0, SOFT);
                    let e = (t0.elapsed().as_secs_f32() * 0.6 % 1.0) * w; p.rect_filled(bar.with_max_x(bar.left() + e.max(8.0)), 4.0, GREEN);
                }
                Step::Done => {
                    title(tr("Готово")); para(ui, at(92.0), w, if self.update { tr("Клац оновлено.") } else { tr("Клац встановлено. Запустіть його й натисніть «Підключити Claude»: завдання з'являтимуться в черзі самі.") }, font(14.0), DIM);
                    if button(ui, foot, tr("Запустити"), Look::Main) || enter { let _ = Command::new(self.dir.join(FILE)).current_dir(&self.dir).spawn(); ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                }
                Step::Failed(e) => { title(tr("Не вдалося встановити")); para(ui, at(92.0), w, e, font(14.0), WARN); go = button(ui, foot, tr("Спробувати ще"), Look::Main) || enter; }
            }
            if go { self.begin(ctx); }
            p.rect_stroke(full, 0.0, Stroke::new(1.0_f32, SOFT), StrokeKind::Inside);
        });
    }
}
fn main() {
    klats_core::lang::set(&klats_core::store::Settings::load().lang);
    let a: Vec<String> = std::env::args().skip(1).collect();
    // Без вікна: klats-setup.exe --silent [--fresh --desktop]
    if a.first().is_some_and(|x| x == "--silent") { let r = install(&default_dir(), &a[1..].iter().map(String::as_str).collect::<Vec<_>>()); std::process::exit(r.is_err() as i32); }
    // Оновлення з самого Клаца: без вікна. Якщо не вийшло, вікно покаже чому.
    let mut step = Step::Choose;
    if a.first().is_some_and(|x| x == "--update") {
        let dir = default_dir();
        match install(&dir, &[]) { Ok(()) => { let _ = Command::new(dir.join(FILE)).current_dir(&dir).spawn(); return; } Err(e) => step = Step::Failed(e) }
    }
    let icon = egui::IconData { rgba: include_bytes!("../../../assets/icon64.rgba").to_vec(), width: 64, height: 64 };
    let opt = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_title(tr("Встановлення Клаца")).with_inner_size(SIZE).with_resizable(false).with_maximize_button(false).with_decorations(false).with_icon(icon), centered: true, renderer: eframe::Renderer::Glow, ..Default::default() };
    let _ = eframe::run_native("klats-setup", opt, Box::new(|cc| { setup(&cc.egui_ctx); Ok(Box::new(Setup { step, update: installed().is_some() || old(), dir: default_dir(), desk: true, picked: None })) }));
}

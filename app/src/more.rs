//! Продовження вікна: телефон, перетягнуті файли, стан пристроїв, звіт, підсумок завдання.
use super::*;
use klats_core::{link::{self, Happened}, risk::Level};

/// Файли, які людина перетягнула у вікно.
#[derive(Default)]
pub(super) struct Dropped { pub files: Vec<PathBuf>, pub note: String, pub to: Option<Spot> }
fn size(n: u64) -> String { if n < 10_000 { tf("{} Б", &[&n]) } else if n < 10_000_000 { tf("{} КБ", &[&(n / 1000)]) } else { tf("{} МБ", &[&(n / 1_000_000)]) } }
pub(super) fn hue(l: Level) -> Color32 { match l { Level::Reads => GREEN, Level::Unknown => DIM, Level::Files => GOLD, Level::System => RED } }
/// Позначка, що робить крок або завдання. Невпізнаного не називаємо безпечним.
pub(super) fn level_chip(l: Level) -> Option<(&'static str, Color32, &'static str)> {
    let w = tr(l.word()); if w.is_empty() { return None; }
    Some((w, hue(l), match l { Level::Reads => tr("Клац упізнав кожну команду: усі вони лише показують стан."), Level::Files => tr("Створює, змінює або видаляє файли."), _ => tr("Змінює налаштування, програми або служби системи.") }))
}
/// Тонка смужка поступу.
fn thin(ui: &mut Ui, part: f32, col: Color32) { let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover()); ui.painter().rect_filled(r, 2.0, SOFT); if part > 0.0 { ui.painter().rect_filled(r.with_max_x(r.left() + (r.width() * part.min(1.0)).max(4.0)), 2.0, col); } }
/// Підсумок угорі завдання. Повертає крок, до якого людина хоче перейти.
pub(super) fn summary(ui: &mut Ui, l: &Live, live: bool, touched: bool) -> Option<usize> {
    let n = l.runs.len(); let (d, at) = l.progress(); let chip = level_chip(l.level_all()); let many = n > 1; if !many && chip.is_none() { return None; } let mut jump = None;
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover()); let mut z = Cut(r);
        if let Some((w, c, tip)) = chip { let k = chip_at(ui, z.0, w, c); ui.interact(z.0.with_max_x(z.0.left() + k), ui.id().with("level"), Sense::hover()).on_hover_text(tip); z.left(k + 8.0); }
        if !many { return; }
        // Крок, який чекає саме на людину: ручний або невдалий.
        let next = at.filter(|_| live && touched && !l.running());
        if let Some(i) = next { let s = tf("До кроку {}", &[&(i + 1)]); let w = ui.painter().layout_no_wrap(s.clone(), bold(12.5), TEXT).size().x + 20.0; let b = z.right(w); if button_z(ui, b, &s, Look::Ghost, true, 12.5) { jump = Some(i); } z.right(8.0); }
        let s = if !touched { tf("Кроків: {}", &[&n]) } else if let Some(i) = next { let what = if l.task.steps[i].shell.by_hand() { tr("чекає на вас") } else if l.runs[i].st.bad() { tr("не вдався") } else { tr("наступний") }; tf("Виконано {} з {}. Крок {} {}.", &[&d, &n, &(i + 1), &what]) } else { tf("Виконано {} з {}.", &[&d, &n]) };
        line(ui, z.0, &s, font(12.5), if next.is_some_and(|i| l.runs[i].st.bad()) { GOLD } else { DIM }, Align::Min);
    });
    if many && touched { thin(ui, d as f32 / n as f32, if at.is_some_and(|i| l.runs[i].st.bad()) { GOLD } else { GREEN }); ui.add_space(2.0); }
    jump
}
/// Файл у дорозі: скільки вже пройшло.
pub(super) fn moving(ui: &mut Ui, (a, b): (u64, u64), since: f32) {
    let speed = if since > 0.8 { a as f64 / since as f64 } else { 0.0 }; let rate = if speed > 0.0 { format!(", {}", tf("{} за секунду", &[&size(speed as u64)])) } else { String::new() };
    if b > 0 { let left = if speed > 0.0 && a < b { let s = ((b - a) as f64 / speed).ceil() as u64; format!(", {}", tf("лишилося {}", &[&secs(s as f32)])) } else { String::new() };
        text(ui, &format!("{}{rate}{left}", tf("Передано {} з {}, {}%", &[&size(a), &size(b), &(a * 100 / b)])), font(12.5), BLUE); thin(ui, a as f32 / b as f32, BLUE); }
    else { text(ui, &format!("{}{rate}", tf("Отримано {}", &[&size(a)])), font(12.5), BLUE); }
    ui.ctx().request_repaint_after(Duration::from_millis(150));
}
/// Що сталося, чи щось змінилося, що робити.
pub(super) fn trouble(ui: &mut Ui, l: &Live, i: usize) {
    let Some(h) = l.help(i) else { return }; let r = &l.runs[i];
    Frame::NONE.fill(Color32::from_rgb(46, 30, 31)).corner_radius(7.0).inner_margin(Margin::symmetric(9, 6)).show(ui, |ui| { ui.set_width(ui.available_width()); ui.spacing_mut().item_spacing.y = 2.0;
        text(ui, &h.what, bold(13.0), TEXT); let w = msg(&r.why); if !w.is_empty() && w != h.what { text(ui, &w, font(12.0), DIM); } text(ui, h.changed, font(12.5), DIM); text(ui, h.next, font(12.5), LIGHT); });
}
impl App {
    pub(super) fn happened(&mut self, h: Happened) {
        match h {
            Happened::Paired(n) => { self.say(false, tf("Телефон «{}» додано.", &[&n])); self.code = None; }
            Happened::Ran(p, t) => { notify(&tf("Запущено з телефона «{}»", &[&p]), &t); self.say(false, tf("«{}» запущено з телефона «{}».", &[&t, &p])); }
            Happened::Moved => { let _ = self.kick.send(()); }
        }
    }
    /// Вмикає або вимикає зв'язок із телефонами.
    pub(super) fn phone_link(&mut self, on: bool) {
        if !on { self.hub.stop(); self.code = None; self.set.phone = false; let r = self.set.save(); self.check(r); return; }
        #[cfg(windows)] if let Err(e) = crate::win::open_port() { self.say(true, msg(&e)); }
        let r = self.hub.start(link::PORT); if self.check(r).is_some() { self.set.phone = true; let r = self.set.save(); self.check(r); }
    }
    pub(super) fn phones(&mut self, ui: &mut Ui) {
        text(ui, tr("Клац на телефоні"), bold(16.0), TEXT);
        text(ui, tr("Коли ви не біля комп'ютера, завдання приходять на телефон. Там видно той самий код, а запуск підтверджує відбиток пальця або PIN-код телефона. Зв'язок прямий, без сторонніх серверів."), font(12.5), DIM); ui.add_space(6.0);
        let w = ui.available_width().min(620.0); let mut on = self.set.phone;
        if toggle(ui, w - 16.0, tr("Підтвердження з телефона"), tr("Відкриває порт лише для домашньої мережі та VPN"), &mut on) { self.phone_link(on); }
        if !self.set.phone { ui.add_space(6.0); if btn(ui, tr("Готово"), Look::Ghost, true) { self.view = View::Settings; } return; }
        let near = self.hub.near(); let list = link::phones();
        for p in &list { ui.push_id(&p.cert, |ui| Frame::NONE.fill(PANEL).corner_radius(8.0).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width()); let here = near.contains(&p.cert); let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover()); dot(ui, pos2(r.left() + 5.0, r.center().y), if here { GREEN } else { OFF });
            line(ui, r.with_min_x(r.left() + 18.0), &p.name, bold(14.0), TEXT, Align::Min); text(ui, &if here { tr("На зв'язку").to_string() } else if p.seen.is_empty() { tf("Додано {}", &[&p.added]) } else { tf("Немає зв'язку, востаннє {}", &[&p.seen]) }, font(12.5), DIM);
            if self.drop.as_ref() == Some(&p.cert) { text(ui, tr("Прибрати телефон? Він більше не побачить завдань і нічого не запустить."), font(12.5), GOLD); ui.horizontal(|ui| { if btn(ui, tr("Не прибирати"), Look::Plain, true) { self.drop = None; } if btn(ui, tr("Так, прибрати"), Look::Bad, true) { self.drop = None; let r = link::forget(&p.cert); self.check(r); } }); }
            else if btn(ui, tr("Прибрати"), Look::Ghost, true) { self.drop = Some(p.cert.clone()); }
        })); }
        ui.add_space(4.0); if self.code.is_some() && !self.hub.inviting() { self.code = None; }
        if let Some((n, q)) = self.code.as_ref().and_then(|u| link::qr(u)) {
            text(ui, tr("1. Встановіть на телефон Клац (klats.apk).\n2. Відкрийте його й натисніть «Сканувати код».\n3. Наведіть камеру на цей код."), font(13.0), TEXT); let z = 4.0_f32.min((w - 40.0) / n as f32).max(2.0).floor(); let side = z * (n as f32 + 8.0);
            let (r, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover()); ui.painter().rect_filled(r, 8.0, Color32::WHITE); for (i, _) in q.iter().enumerate().filter(|x| *x.1) { ui.painter().rect_filled(Rect::from_min_size(r.min + vec2((i % n) as f32 + 4.0, (i / n) as f32 + 4.0) * z, Vec2::splat(z)), 0.0, Color32::BLACK); }
            text(ui, tr("Код діє п'ять хвилин і лише для одного телефона. Нікому його не показуйте."), font(12.5), DIM); ui.ctx().request_repaint_after(Duration::from_secs(1));
            ui.horizontal_wrapped(|ui| { if btn(ui, tr("Копіювати адресу"), Look::Ghost, true) { if let Some(u) = &self.code { ui.ctx().copy_text(u.clone()); } self.say(false, tr("Адресу скопійовано. Її можна вставити в Клаці на телефоні.")); } if btn(ui, tr("Скасувати"), Look::Ghost, true) { self.hub.no_invite(); self.code = None; } });
        }
        ui.horizontal_wrapped(|ui| {
            if self.code.is_none() && btn(ui, tr("Додати телефон"), if list.is_empty() { Look::Main } else { Look::Plain }, true) { let r = self.hub.invite(); self.code = self.check(r); }
            if far::adb().is_some() && btn(ui, tr("Додати телефон на кабелі"), Look::Plain, !self.wiring) { self.wire_phone(None); }
            if far::adb().is_some() && btn(ui, tr("Поставити klats.apk по кабелю"), Look::Ghost, !self.wiring) { let (tx, ctx) = (self.picked.0.clone(), ui.ctx().clone()); std::thread::spawn(move || { if let Some(p) = rfd::FileDialog::new().add_filter("APK", &["apk"]).pick_file() { let _ = tx.send(Pick::Apk(p)); ctx.request_repaint(); } }); }
            if btn(ui, tr("Готово"), Look::Ghost, true) { self.hub.no_invite(); self.code = None; self.view = View::Settings; }
        });
        ui.add_space(6.0); text(ui, tr("Поза домом телефон дістанеться комп'ютера лише через VPN, наприклад Tailscale або WireGuard, увімкнений на обох. Відкривати порт на роутері не треба й не варто."), font(12.5), DIM);
    }
    /// По кабелю: ставить застосунок (якщо дали файл) і передає йому код пари.
    pub(super) fn wire_phone(&mut self, apk: Option<PathBuf>) {
        let r = self.hub.invite(); let Some(u) = self.check(r) else { return }; self.wiring = true; let (tx, wake) = (self.heard.0.clone(), self.wake.clone());
        std::thread::spawn(move || { let _ = tx.send(Heard::Wired(far::pair_app(&u, apk.as_deref()))); wake(); });
    }
    pub(super) fn dropped(&mut self, ui: &mut Ui) {
        text(ui, tr("Що зробити з файлами?"), bold(16.0), TEXT); let mut gone = None;
        for (i, f) in self.fall.files.iter().enumerate() { ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2((ui.available_width() - 34.0).max(80.0), 26.0), Sense::hover()); let n = f.file_name().unwrap_or_default().to_string_lossy(); let w = line(ui, r, &n, bold(13.0), TEXT, Align::Min); line(ui, r.with_min_x(r.left() + w + 8.0), &size(std::fs::metadata(f).map_or(0, |m| m.len())), font(12.0), DIM, Align::Min); let (z, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover()); if icon(ui, z, Icon::Trash, tr("Прибрати"), DIM, true) { gone = Some(i); } }); }
        if let Some(i) = gone { self.fall.files.remove(i); } if self.fall.files.is_empty() { self.view = View::Task; return; }
        let w = ui.available_width(); ui.add_space(4.0); input_as(ui, &mut self.fall.note, "fallnote", tr("Що зробити з ними? Можна лишити порожнім"), w, false); ui.add_space(4.0); let Ok(st) = self.store.clone() else { return };
        text(ui, tr("Claude отримає копії файлів, лише коли ви натиснете."), font(12.5), DIM);
        let to = self.fall.to.clone().and_then(|k| Some((k.clone(), self.open.get(&k)?.live.lock().unwrap().task.title.clone())));
        let (mut give, mut join, mut dev) = (false, false, None);
        ui.horizontal_wrapped(|ui| { give = btn(ui, tr("Передати Claude"), Look::Main, true); if let Some((_, t)) = &to { join = btn(ui, &tf("Додати до «{}»", &[&t.chars().take(28).collect::<String>()]), Look::Plain, true); } if btn(ui, tr("Скасувати"), Look::Ghost, true) { self.fall = Dropped::default(); self.view = View::Task; } });
        if !self.devices.is_empty() { ui.add_space(4.0); text(ui, tr("Або надіслати на пристрій. З'явиться завдання, запустите його ви:"), font(12.5), DIM); ui.horizontal_wrapped(|ui| for d in &self.devices { if btn(ui, &d.name, Look::Ghost, true) { dev = Some(d.clone()); } }); }
        if give { let r = shot::give(&st, &self.fall.files, &self.fall.note); if self.check(r).is_some() { self.fall = Dropped::default(); self.view = View::Task; self.say(false, tr("Файли готові для Claude. Якщо він мовчить, напишіть у чаті: подивись файли в Клаці.")); } }
        else if let (true, Some((k, _))) = (join, to) { let r = shot::copy_in(&st, &k.1, &self.fall.files); if let Some(v) = self.check(r) { if let Some(o) = self.open.get(&k) { let mut l = o.live.lock().unwrap(); l.note = format!("{}\n{}", self.fall.note.trim(), tf("Додано файли: {}", &[&v.join(", ")])).trim().into(); if l.running() || l.finished() { l.save(); } else { l.ask(); } } self.fall = Dropped::default(); self.select(k); self.say(false, tr("Файли додано до завдання.")); } }
        else if let Some(d) = dev {
            let to = if d.via == "adb" { "/sdcard/Download/" } else { "~/" }; let v: Vec<String> = self.fall.files.iter().map(|f| f.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
            let t = Task { title: tf("Файли на «{}»", &[&d.name]), about: v.join(", ").chars().take(200).collect(), steps: vec![Step { title: tf("Надіслати на «{}»", &[&d.name]), device: d.name.clone(), upload: self.fall.files.iter().map(|f| klats_core::task::Copy { from: f.display().to_string(), to: to.into() }).collect(), ..Default::default() }], ..Default::default() };
            let r = st.put(Place::Inbox, &now("%m%d-%H%M-files"), &t); if let Some(f) = self.check(r) { self.fall = Dropped::default(); self.tab = 0; self.sel = Some((0, klats_core::task::id_of(&f))); self.view = View::Task; let _ = self.kick.send(()); }
        }
    }
    /// Звіт одним файлом у «Завантаженнях»: без паролів, адрес і імен.
    pub(super) fn paper(&mut self, l: &Live) {
        let t = format!("{}\n\n---\n{}\n", klats_core::help::redact(&l.report(false)), tr("Клац прибрав паролі, адреси й імена, які впізнав. Перегляньте файл, перш ніж надсилати."));
        let d = dirs::download_dir().or_else(dirs::home_dir).unwrap_or_else(std::env::temp_dir); let f = (1..).map(|i| d.join(if i == 1 { format!("klats-{}.md", l.task.id) } else { format!("klats-{}-{i}.md", l.task.id) })).find(|f| !f.exists()).unwrap();
        let r = klats_core::store::write(&f, t.as_bytes()); if self.check(r).is_some() { explore(&f); self.say(false, tf("Звіт збережено: {}. Перегляньте його, перш ніж надсилати.", &[&f.display()])); }
    }
    /// Питає пристрої, чи вони на зв'язку: лише коли список на екрані, раз на пів хвилини.
    pub(super) fn look_near(&mut self) {
        if self.asked_near.is_some_and(|t| t.elapsed().as_secs() < 30) { return; } self.asked_near = Some(Instant::now()); let (v, tx, wake) = (self.devices.clone(), self.heard.0.clone(), self.wake.clone());
        std::thread::spawn(move || { let phones = if v.iter().any(|d| d.via == "adb") { far::phones().unwrap_or_default() } else { vec![] };
            for d in v { let (tx, wake) = (tx.clone(), wake.clone()); let wired = phones.iter().any(|p| p.serial == d.host && p.ready); std::thread::spawn(move || { let _ = tx.send(Heard::Near(d.id.clone(), if d.via == "adb" { wired } else { device::near(&d) })); wake(); }); } });
    }
    pub(super) fn near_line(&self, ui: &mut Ui, id: &str) {
        match self.close.get(id) { Some(true) => text(ui, tr("На зв'язку"), font(12.5), GREEN), Some(false) => { let s = self.last.get(id); text(ui, &s.map_or_else(|| tr("Немає зв'язку").to_string(), |t| tf("Немає зв'язку, востаннє {}", &[t])), font(12.5), GOLD) } None => text(ui, tr("Перевіряю зв'язок…"), font(12.5), DIM) }
    }
    pub(super) fn met_device(&mut self, id: String, on: bool) { self.close.insert(id.clone(), on); if on { let t = now("%d.%m.%Y %H:%M"); if self.last.get(&id) != Some(&t) { self.last.insert(id, t); let _ = klats_core::store::write(&config_dir().join("near.json"), serde_json::to_string(&self.last).unwrap_or_default().as_bytes()); } } }
    /// Шукає в текстах результатів історії, окремим потоком: їх може бути багато.
    pub(super) fn hunt(&mut self) {
        let f = self.find.trim().to_lowercase(); if self.hunted.0 == f { return; } self.hunted = (f.clone(), Default::default()); if f.chars().count() < 3 { return; }
        let (Ok(st), out, wake) = (self.store.clone(), self.hunted.1.clone(), self.wake.clone()) else { return }; std::thread::spawn(move || { for e in std::fs::read_dir(st.root.join("results")).into_iter().flatten().flatten() { let p = e.path(); if p.extension().is_none_or(|x| x != "md") { continue; } if std::fs::read_to_string(&p).is_ok_and(|t| t.to_lowercase().contains(&f)) { if let Some(n) = p.file_stem() { out.lock().unwrap().insert(n.to_string_lossy().into_owned()); } } } wake(); });
    }
}
/// Скільки місця займає тека Клаца й що в ній зайве.
impl App {
    /// Масштаб змінюють кнопки, клавіші й коліщатко з Ctrl: межі, запис і найменший розмір вікна для всіх одні.
    pub(super) fn scale(&mut self, ctx: &Context) {
        self.wheel *= ctx.input(|i| i.zoom_delta());
        let step = if self.wheel > 1.25 { 0.1 } else if self.wheel < 0.8 { -0.1 } else { 0.0 }; if step != 0.0 { self.wheel = 1.0; }
        let z = ((ctx.zoom_factor() + step) * 10.0).round().clamp(7.0, 20.0) / 10.0;
        if (z - ctx.zoom_factor()).abs() > 0.001 { ctx.set_zoom_factor(z); }
        if (z - self.set.zoom).abs() > 0.001 { self.set.zoom = z; let r = self.set.save(); self.check(r); }
        // На малому екрані найменший розмір не може бути більший за сам екран.
        let p = z * ctx.native_pixels_per_point().unwrap_or(1.0);
        if (p - self.zoomed).abs() > 0.001 && (ctx.pixels_per_point() - p).abs() < 0.001 { self.zoomed = p; let m = ctx.input(|i| i.viewport().monitor_size).map_or(MIN, |s| MIN.min(s * 0.9)); ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(m)); self.grown = Some(Instant::now()); ctx.request_repaint_after(Duration::from_millis(300)); }
        // Вікно виросло разом із масштабом: край не має вийти за екран.
        if self.grown.is_some_and(|t| t.elapsed() > Duration::from_millis(250)) { self.grown = None; #[cfg(windows)] crate::win::keep_in(); }
    }
    pub(super) fn room(&mut self, ui: &mut Ui) {
        let Ok(st) = self.store.clone() else { return };
        if self.room_at.is_none_or(|t| t.elapsed().as_secs() > 15) { self.room_at = Some(Instant::now()); let (o, s, w) = (self.room.clone(), st.clone(), self.wake.clone()); std::thread::spawn(move || { let r = s.room(); *o.lock().unwrap() = Some(r); w(); }); }
        let Some(r) = self.room.lock().unwrap().clone() else { return };
        ui.add_space(6.0); let mut t = tf("Зайнято {}. Завдань в історії: {}.", &[&size(r.all), &r.tasks]); if r.rest > 0 { t += " "; t += &tf("Залишки без завдань: {}.", &[&size(r.rest)]); } text(ui, &t, font(13.5), TEXT);
        text(ui, tr("Коли видаляєте завдання з історії, його результати й вкладення видаляються теж."), font(12.5), DIM);
        let Some(all) = self.clear else {
            if r.tasks > 0 || r.rest > 0 { ui.add_space(4.0); ui.horizontal_wrapped(|ui| { if r.tasks > 0 && btn(ui, tr("Очистити історію"), Look::Plain, true) { self.clear = Some(true); } if r.rest > 0 && btn(ui, tr("Прибрати залишки"), Look::Plain, true) { self.clear = Some(false); } }); } return;
        };
        ui.add_space(4.0); text(ui, &if all { tf("Видалити всю історію ({}) з результатами, вкладеннями й копіями файлів? Черга й збережені лишаться. Повернути не вийде.", &[&r.tasks]) } else { tf("Видалити результати й вкладення завдань, яких уже немає ({})? Повернути не вийде.", &[&size(r.rest)]) }, font(13.0), GOLD);
        ui.horizontal_wrapped(|ui| {
            if btn(ui, tr("Не видаляти"), Look::Plain, true) { self.clear = None; }
            if btn(ui, tr("Так, видалити"), Look::Bad, true) {
                self.clear = None; let mut bad = vec![];
                if all { self.open.retain(|k, _| k.0 != 2); if self.sel.as_ref().is_some_and(|k| k.0 == 2) { self.sel = None; } self.unmark(); bad = st.forget_all(&st.scan(Place::Archive), Place::Archive); } else { st.sweep(); }
                let now = st.room(); let freed = size(r.all.saturating_sub(now.all)); *self.room.lock().unwrap() = Some(now); let _ = self.kick.send(());
                match bad.first() { Some(m) => self.say(true, tf("Не вдалося видалити: {}. {}", &[&bad.len(), &msg(m)])), None if all => self.say(false, tf("Історію очищено, звільнено {}.", &[&freed])), None => self.say(false, tf("Залишки прибрано, звільнено {}.", &[&freed])) }
            }
        });
    }
}

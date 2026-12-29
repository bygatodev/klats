//! Елементи вікон у стилі Хорта: графіт, кути 8, перемикачі, власна рамка.
use egui::*;
use klats_core::lang::tr;
use std::sync::Arc;

pub const fn c(r: u8, g: u8, b: u8) -> Color32 { Color32::from_rgb(r, g, b) }
pub const BG: Color32 = c(23, 24, 26);
pub const PANEL: Color32 = c(33, 35, 38);
pub const RAISED: Color32 = c(41, 43, 47);
pub const SOFT: Color32 = c(51, 54, 59);
pub const HOVER: Color32 = c(74, 77, 84);
pub const EDGE: Color32 = c(107, 111, 119);
pub const TEXT: Color32 = c(243, 244, 245);
pub const DIM: Color32 = c(176, 180, 187);
pub const LIGHT: Color32 = c(233, 235, 237);
pub const BLUE: Color32 = c(90, 162, 245);
pub const GREEN: Color32 = c(37, 201, 139);
pub const RED: Color32 = c(255, 122, 133);
pub const GOLD: Color32 = c(245, 166, 91);
pub const OFF: Color32 = c(134, 138, 146);
pub const INK: Color32 = c(23, 24, 26);

pub fn font(z: f32) -> FontId { FontId::proportional(z) }
pub fn bold(z: f32) -> FontId { FontId::new(z, FontFamily::Name("b".into())) }
pub fn mono(z: f32) -> FontId { FontId::monospace(z) }
pub fn setup(ctx: &Context) {
    let mut f = FontDefinitions::empty();
    for (n, b) in [("r", &include_bytes!("../../../assets/ui-400.ttf")[..]), ("b", &include_bytes!("../../../assets/ui-600.ttf")[..])] {
        f.font_data.insert(n.into(), Arc::new(FontData::from_static(b)));
        f.families.insert(FontFamily::Name(n.into()), vec![n.into()]);
    }
    f.font_data.insert("m".into(), Arc::new(FontData::from_static(include_bytes!("../../../assets/mono.ttf"))));
    // Моноширинний шрифт іде запасним: у ньому є рамки, стрілки й позначки з виводу програм.
    for n in ["r", "b"] { f.families.insert(FontFamily::Name(n.into()), vec![n.into(), "m".into()]); }
    f.families.insert(FontFamily::Proportional, vec!["r".into(), "m".into()]);
    f.families.insert(FontFamily::Monospace, vec!["m".into(), "r".into()]);
    ctx.set_fonts(f);
    ctx.set_theme(Theme::Dark);
    ctx.style_mut(|s| { s.visuals.selection.bg_fill = c(47, 90, 150); s.visuals.selection.stroke.color = TEXT; s.visuals.window_fill = RAISED; s.visuals.extreme_bg_color = PANEL; s.interaction.selectable_labels = false; s.spacing.scroll.floating = true; s.spacing.menu_margin = Margin::same(6); s.visuals.menu_corner_radius = CornerRadius::same(10); s.visuals.window_stroke = Stroke::new(1.0_f32, EDGE); });
}
/// Відрізає від прямокутника смуги: так розкладено всі екрани.
#[derive(Clone, Copy)]
pub struct Cut(pub Rect);
impl Cut {
    pub fn top(&mut self, h: f32) -> Rect { let r = Rect::from_min_size(self.0.min, vec2(self.0.width(), h)); self.0.min.y += h; r }
    pub fn bottom(&mut self, h: f32) -> Rect { self.0.max.y -= h; Rect::from_min_max(pos2(self.0.min.x, self.0.max.y), pos2(self.0.max.x, self.0.max.y + h)) }
    pub fn left(&mut self, w: f32) -> Rect { let r = Rect::from_min_size(self.0.min, vec2(w, self.0.height())); self.0.min.x += w; r }
    pub fn right(&mut self, w: f32) -> Rect { self.0.max.x -= w; Rect::from_min_max(pos2(self.0.max.x, self.0.min.y), pos2(self.0.max.x + w, self.0.max.y)) }
}
pub fn columns(r: Rect, n: usize, gap: f32) -> Vec<Rect> {
    let w = (r.width() - gap * (n as f32 - 1.0)) / n as f32;
    (0..n).map(|i| Rect::from_min_size(r.min + vec2((w + gap) * i as f32, 0.0), vec2(w, r.height()))).collect()
}
/// Один рядок; що не вміщається, закінчується крапками. Повертає ширину.
pub fn line(ui: &Ui, r: Rect, s: &str, f: FontId, col: Color32, a: Align) -> f32 {
    let mut j = text::LayoutJob::simple_singleline(s.replace('\n', " "), f, col);
    j.wrap = text::TextWrapping::truncate_at_width(r.width().max(1.0));
    let g = ui.painter().layout_job(j);
    let x = match a { Align::Min => r.left(), Align::Center => r.center().x - g.size().x / 2.0, Align::Max => r.right() - g.size().x };
    let w = g.size().x;
    ui.painter().galley(pos2(x, r.center().y - g.size().y / 2.0), g, col);
    w
}
/// Абзац із перенесенням. Повертає висоту.
pub fn para(ui: &Ui, at: Pos2, w: f32, s: &str, f: FontId, col: Color32) -> f32 {
    let g = ui.painter().layout(s.into(), f, col, w);
    let h = g.size().y;
    ui.painter().galley(at, g, col);
    h
}
#[derive(Clone, Copy, PartialEq)]
pub enum Look { Main, Plain, Ghost, Bad }
fn focus(ui: &Ui, r: &Response) { if r.has_focus() { ui.painter().rect_stroke(r.rect.expand(2.0), 9.0, Stroke::new(1.5_f32, BLUE), StrokeKind::Outside); } }
pub fn button_z(ui: &Ui, r: Rect, s: &str, k: Look, on: bool, z: f32) -> bool {
    let id = ui.id().with((s, r.min.x as i32, r.min.y as i32));
    let q = ui.interact(r, id, if on { Sense::click() } else { Sense::hover() });
    paint(ui, &q, s, k, on, z)
}
fn paint(ui: &Ui, q: &Response, s: &str, k: Look, on: bool, z: f32) -> bool {
    let r = q.rect;
    let hot = on && q.hovered();
    let (fill, ink) = match k { Look::Main => (if hot { Color32::WHITE } else { LIGHT }, INK), Look::Plain => (if hot { HOVER } else { SOFT }, TEXT), Look::Ghost => (if hot { SOFT } else { Color32::TRANSPARENT }, TEXT), Look::Bad => (if hot { c(58, 40, 44) } else { Color32::TRANSPARENT }, RED) };
    let (fill, ink) = if on { (fill, ink) } else { (RAISED, EDGE) };
    ui.painter().rect(r, 8.0, fill, match k { Look::Ghost => Stroke::new(1.0_f32, EDGE), Look::Bad => Stroke::new(1.0_f32, RED), _ => Stroke::NONE }, StrokeKind::Inside);
    line(ui, r.shrink2(vec2(8.0, 0.0)), s, bold(z), ink, Align::Center);
    focus(ui, q);
    if hot { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }
    q.clicked()
}
pub fn button(ui: &Ui, r: Rect, s: &str, k: Look) -> bool { button_z(ui, r, s, k, true, 13.5) }

/// Перемикач на всю ширину w: довге пояснення переходить на другий рядок, а не обрізається.
pub fn toggle(ui: &mut Ui, w: f32, label: &str, sub: &str, on: &mut bool) -> bool {
    let h = if sub.is_empty() { 0.0 } else { ui.painter().layout(sub.into(), font(12.0), DIM, (w - 52.0).max(60.0)).size().y };
    let (r, _) = ui.allocate_exact_size(vec2(w, if sub.is_empty() { 28.0 } else { 24.0 + h }), Sense::hover()); switch(ui, r.translate(vec2(8.0, 0.0)), label, sub, on)
}
pub fn switch(ui: &Ui, r: Rect, label: &str, sub: &str, on: &mut bool) -> bool {
    let q = ui.interact(r, ui.id().with(("sw", label, r.min.x as i32)), Sense::click());
    if q.hovered() { ui.painter().rect_filled(r.expand2(vec2(8.0, 0.0)), 4.0, Color32::from_white_alpha(6)); ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }
    let mut k = Cut(r);
    let s = Rect::from_center_size(k.right(40.0).center(), vec2(36.0, 20.0));
    k.right(12.0);
    if sub.is_empty() { line(ui, k.0, label, font(13.5), TEXT, Align::Min); } else {
        let g = ui.painter().layout(sub.into(), font(12.0), DIM, k.0.width()); let top = k.0.center().y - (18.0 + g.size().y) / 2.0;
        line(ui, Rect::from_min_size(pos2(k.0.left(), top), vec2(k.0.width(), 18.0)), label, font(13.5), TEXT, Align::Min);
        ui.painter().galley(pos2(k.0.left(), top + 18.0), g, DIM);
    }
    ui.painter().rect_filled(s, 6.0, if *on { GREEN } else { OFF });
    let x = if *on { s.right() - 17.0 } else { s.left() + 3.0 };
    ui.painter().rect_filled(Rect::from_min_size(pos2(x, s.top() + 3.0), vec2(14.0, 14.0)), 4.0, INK);
    focus(ui, &q);
    if q.clicked() { *on ^= true; }
    q.clicked()
}

/// Поле вводу. secret: крапки замість тексту.
pub fn field(ui: &mut Ui, r: Rect, s: &mut String, hint: &str, secret: bool) -> Response {
    ui.painter().rect_filled(r, 8.0, PANEL);
    let q = ui.put(r, TextEdit::singleline(s).id_salt((hint, r.min.y as i32)).password(secret).font(font(14.0)).text_color(TEXT).hint_text(RichText::new(hint).color(OFF)).margin(Margin::symmetric(11, 0)).vertical_align(Align::Center).min_size(r.size()).desired_width(r.width()).frame(false));
    ui.painter().rect_stroke(r, 8.0, Stroke::new(1.0_f32, if q.has_focus() { BLUE } else { EDGE }), StrokeKind::Inside);
    // egui пам'ятає попередній вміст поля для Ctrl+Z. Для паролів цього не треба.
    if secret { let id = q.id; if let Some(mut st) = TextEdit::load_state(ui.ctx(), id) { st.clear_undoer(); st.store(ui.ctx(), id); } }
    q
}
/// Велике поле для запиту чи відповіді.
pub fn area(ui: &mut Ui, r: Rect, s: &mut String, hint: &str) -> Response {
    ui.painter().rect(r, 8.0, PANEL, Stroke::new(1.0_f32, EDGE), StrokeKind::Inside);
    let mut child = ui.new_child(UiBuilder::new().max_rect(r.shrink(8.0)));
    ScrollArea::vertical().id_salt(hint).max_height(r.height() - 16.0).auto_shrink([false, false]).show(&mut child, |ui| ui.add_sized([r.width() - 18.0, r.height() - 18.0], TextEdit::multiline(s).font(font(12.0)).text_color(TEXT).hint_text(RichText::new(hint).color(OFF)).frame(false))).inner
}
pub fn card(ui: &Ui, r: Rect) { ui.painter().rect_filled(r, 10.0, PANEL); }
pub fn dot(ui: &Ui, at: Pos2, col: Color32) { ui.painter().circle_filled(at, 4.0, col); }
/// Смуга заповнення диска.
pub fn bar(ui: &Ui, r: Rect, part: f32) {
    ui.painter().rect_filled(r, 2.0, SOFT);
    let p = part.clamp(0.0, 1.0);
    if p > 0.0 { ui.painter().rect_filled(r.with_max_x(r.left() + (r.width() * p).max(4.0)), 2.0, if p > 0.9 { RED } else if p > 0.75 { GOLD } else { GREEN }); }
}
/// Знак програми: зелена клавіша із запрошенням консолі.
pub fn logo(p: &Painter, r: Rect) {
    let s = r.width() / 100.0; let at = |x: f32, y: f32| r.min + vec2(x, y) * s;
    let key = |y: f32, h: f32, col: Color32| { p.rect_filled(Rect::from_min_size(at(17.0, y), vec2(66.0, h) * s), 15.0 * s, col); };
    p.rect_filled(r, 22.0 * s, SOFT); key(24.0, 60.0, c(20, 134, 92)); key(16.0, 58.0, GREEN);
    let ink = c(16, 35, 28); let st = Stroke::new(8.5 * s, ink);
    p.add(Shape::line(vec![at(34., 33.), at(47., 45.), at(34., 57.)], st)); p.line_segment([at(53., 58.), at(67., 58.)], st);
    for q in [at(34., 33.), at(47., 45.), at(34., 57.), at(53., 58.), at(67., 58.)] { p.circle_filled(q, 4.25 * s, ink); }
}
/// Смуга вгорі: кнопки вікна справа, решта вільна для програми. (хрестик, вільне місце)
pub fn title_bar(ui: &Ui, h: f32) -> (bool, Cut) { title_bar_as(ui, h, tr("Закрити")) }
pub fn title_bar_as(ui: &Ui, h: f32, close: &str) -> (bool, Cut) {
    let full = ui.max_rect();
    let bar = Rect::from_min_size(full.min, vec2(full.width(), h));
    let big = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    let q = ui.interact(bar, ui.id().with("drag"), Sense::click_and_drag());
    if q.double_clicked() { ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!big)); } else if q.drag_started_by(PointerButton::Primary) { ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag); }
    let mut k = Cut(bar.shrink2(vec2(5.0, 4.0)));
    if icon(ui, k.right(30.0), Icon::Close, close, DIM, true) { return (true, k); }
    if icon(ui, k.right(30.0), Icon::Max, if big { tr("Відновити розмір") } else { tr("Розгорнути") }, DIM, true) { ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!big)); }
    if icon(ui, k.right(30.0), Icon::Min, tr("Згорнути"), DIM, true) { ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true)); }
    ui.painter().rect_stroke(full, 0.0, Stroke::new(1.0_f32, SOFT), StrokeKind::Inside);
    (false, k)
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon { Close, Max, Min, Play, Copy, Edit, Skip, Plus, Folder, Tune, List, Save, Trash, Pin, Undo, Report, Clock, More, Camera }
/// Кнопка-значок із підказкою.
pub fn icon(ui: &Ui, r: Rect, i: Icon, tip: &str, col: Color32, on: bool) -> bool { icon_q(ui, r, i, tip, col, on).clicked() }
pub fn icon_q(ui: &Ui, r: Rect, i: Icon, tip: &str, col: Color32, on: bool) -> Response {
    let q = ui.interact(r, ui.id().with(("icon", i as u8, tip)), if on { Sense::click() } else { Sense::hover() }).on_hover_text(tip);
    let hot = on && q.hovered();
    if hot { ui.painter().rect_filled(Rect::from_center_size(r.center(), vec2(26.0, 26.0)), 6.0, HOVER); ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }
    focus(ui, &q);
    let col = if !on { EDGE } else if hot && col == DIM { TEXT } else { col };
    sign(ui.painter(), r.center(), i, col);
    q
}
fn sign(p: &Painter, o: Pos2, i: Icon, col: Color32) {
    let st = Stroke::new(1.5_f32, col);
    let l = |v: &[(f32, f32)]| { p.add(Shape::line(v.iter().map(|(x, y)| o + vec2(*x, *y)).collect(), st)); };
    let sq = |x: f32, y: f32, w: f32, h: f32| { p.rect_stroke(Rect::from_min_size(o + vec2(x, y), vec2(w, h)), 1.5, st, StrokeKind::Middle); };
    let tri = |x: f32| { p.add(Shape::convex_polygon(vec![o + vec2(x, -5.0), o + vec2(x + 8.5, 0.0), o + vec2(x, 5.0)], col, Stroke::new(1.0_f32, col))); };
    match i {
        Icon::Close => { l(&[(-4.5, -4.5), (4.5, 4.5)]); l(&[(-4.5, 4.5), (4.5, -4.5)]); }
        Icon::Max => sq(-4.5, -4.5, 9.0, 9.0),
        Icon::Min => l(&[(-4.5, 0.0), (4.5, 0.0)]),
        Icon::Play => tri(-3.5),
        Icon::Copy => { sq(-2.5, -2.5, 8.0, 8.0); l(&[(-5.5, 2.5), (-5.5, -5.5), (2.5, -5.5)]); }
        Icon::Edit => { l(&[(-5.5, 5.5), (-4.5, 1.8), (3.0, -5.7), (5.7, -3.0), (-1.8, 4.5), (-5.5, 5.5)]); }
        Icon::Skip => { tri(-5.5); l(&[(5.0, -5.0), (5.0, 5.0)]); }
        Icon::Plus => { l(&[(-5.5, 0.0), (5.5, 0.0)]); l(&[(0.0, -5.5), (0.0, 5.5)]); }
        Icon::Folder => l(&[(-6.5, 5.0), (-6.5, -4.5), (-2.0, -4.5), (0.0, -2.5), (6.5, -2.5), (6.5, 5.0), (-6.5, 5.0)]),
        Icon::Tune => for (y, x) in [(-4.0, 2.0), (0.5, -2.5), (5.0, 1.0)] { l(&[(-6.0, y), (6.0, y)]); p.circle_filled(o + vec2(x, y), 2.3, col); },
        Icon::List => for y in [-4.5, 0.0, 4.5] { l(&[(-2.5, y), (6.0, y)]); p.circle_filled(o + vec2(-5.5, y), 1.2, col); },
        Icon::Save => l(&[(-4.5, -6.0), (4.5, -6.0), (4.5, 6.0), (0.0, 2.5), (-4.5, 6.0), (-4.5, -6.0)]),
        Icon::Trash => { l(&[(-6.0, -4.0), (6.0, -4.0)]); l(&[(-2.0, -4.0), (-2.0, -6.0), (2.0, -6.0), (2.0, -4.0)]); l(&[(-4.5, -4.0), (-3.8, 6.0), (3.8, 6.0), (4.5, -4.0)]); }
        Icon::Pin => { l(&[(-3.0, -6.0), (3.0, -6.0)]); l(&[(-2.0, -6.0), (-2.0, -1.0), (-4.5, 1.5), (4.5, 1.5), (2.0, -1.0), (2.0, -6.0)]); l(&[(0.0, 1.5), (0.0, 6.5)]); }
        Icon::Undo => { l(&[(-2.0, -6.0), (-5.5, -2.5), (-2.0, 1.0)]); l(&[(-5.5, -2.5), (2.5, -2.5), (5.5, 0.5), (5.5, 2.5), (2.5, 5.5), (-3.0, 5.5)]); }
        Icon::Camera => { l(&[(-6.5, -3.5), (-3.0, -3.5), (-1.8, -5.5), (1.8, -5.5), (3.0, -3.5), (6.5, -3.5), (6.5, 5.0), (-6.5, 5.0), (-6.5, -3.5)]); p.circle_stroke(o + vec2(0.0, 0.6), 2.6, st); }
        Icon::Clock => { p.circle_stroke(o, 6.0, st); l(&[(0.0, -3.5), (0.0, 0.0), (2.8, 1.8)]); }
        Icon::More => for x in [-5.0, 0.0, 5.0] { p.circle_filled(o + vec2(x, 0.0), 1.6, col); },
        Icon::Report => { sq(-5.0, -6.0, 10.0, 12.0); for y in [-2.5, 0.0, 2.5] { l(&[(-2.5, y), (2.5, y)]); } }
    }
}
/// Рядок меню зі словами: значки без підписів не всім зрозумілі.
pub fn item(ui: &mut Ui, s: &str, i: Icon) -> bool {
    let (r, q) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    if q.hovered() { ui.painter().rect_filled(r, 6.0, HOVER); ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }
    focus(ui, &q);
    // Значок лише малюється, натискається весь рядок.
    sign(ui.painter(), r.min + vec2(15.0, 14.0), i, if q.hovered() { TEXT } else { DIM });
    line(ui, Rect::from_min_max(pos2(r.left() + 32.0, r.top()), pos2(r.right() - 8.0, r.bottom())), s, font(13.0), TEXT, Align::Min);
    let go = q.clicked(); if go { ui.close(); } go
}
/// Позначка в готовому рядку. Повертає зайняту ширину.
pub fn chip_at(ui: &Ui, r: Rect, s: &str, col: Color32) -> f32 {
    let g = ui.painter().layout_no_wrap(s.into(), font(11.0), col); let z = g.size() + vec2(10.0, 3.0);
    if z.x > r.width() { return 0.0; }
    let q = Rect::from_min_size(pos2(r.left(), r.center().y - z.y / 2.0), z);
    ui.painter().rect_filled(q, 5.0, SOFT); ui.painter().galley(q.min + vec2(5.0, 1.5), g, col);
    z.x
}
/// Межа, яку тягнуть мишкою. Повертає (зміщення від початку руху, відпущено, подвійний клац). up: межа ходить угору й вниз.
pub fn grip(ui: &Ui, z: Rect, id: Id, up: bool, tip: &str) -> (Option<f32>, bool, bool) {
    let q = ui.interact(z, id, Sense::click_and_drag());
    let hot = q.hovered() || q.dragged();
    if hot { ui.ctx().set_cursor_icon(if up { CursorIcon::ResizeVertical } else { CursorIcon::ResizeHorizontal }); }
    let o = z.center(); let col = if hot { BLUE } else { EDGE };
    if up { ui.painter().line_segment([o - vec2(14.0, 0.0), o + vec2(14.0, 0.0)], Stroke::new(2.0_f32, col)); }
    else if hot { ui.painter().vline(o.x, z.y_range(), Stroke::new(2.0_f32, col)); }
    let d = if q.dragged() { ui.input(|i| Some(i.pointer.interact_pos()? - i.pointer.press_origin()?)).map(|v| if up { v.y } else { v.x }) } else { None };
    let r = (d, q.drag_stopped(), q.double_clicked()); if !tip.is_empty() && !q.dragged() { q.on_hover_text(tip); } r
}
/// Краї вікна без системної рамки: за них змінюють розмір. Викликати останнім, щоб краї були поверх усього.
pub fn edges(ui: &Ui) {
    if ui.input(|i| i.viewport().maximized.unwrap_or(false)) { return; }
    use viewport::ResizeDirection as D;
    // Угорі край вужчий: там кнопки вікна.
    let (f, e, t) = (ui.max_rect(), 7.0, 4.0);
    let x = [f.left(), f.left() + e * 2.0, f.right() - e * 2.0, f.right()]; let y = [f.top(), f.top() + t * 2.0, f.bottom() - e * 2.0, f.bottom()];
    let r = |a, b, c, d| Rect::from_min_max(pos2(a, b), pos2(c, d));
    for (i, (z, d, c)) in [(r(x[1], y[0], x[2], y[0] + t), D::North, CursorIcon::ResizeVertical), (r(x[1], y[3] - e, x[2], y[3]), D::South, CursorIcon::ResizeVertical), (r(x[0], y[1], x[0] + e, y[2]), D::West, CursorIcon::ResizeHorizontal), (r(x[3] - e, y[1], x[3], y[2]), D::East, CursorIcon::ResizeHorizontal),
        (r(x[0], y[0], x[1], y[1]), D::NorthWest, CursorIcon::ResizeNwSe), (r(x[2], y[2], x[3], y[3]), D::SouthEast, CursorIcon::ResizeNwSe), (r(x[3] - e, y[0], x[3], y[1]), D::NorthEast, CursorIcon::ResizeNeSw), (r(x[0], y[2], x[1], y[3]), D::SouthWest, CursorIcon::ResizeNeSw)].into_iter().enumerate() {
        let q = ui.interact(z, ui.id().with(("edge", i)), Sense::drag());
        if q.hovered() { ui.ctx().set_cursor_icon(c); }
        if q.drag_started() { ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(d)); }
    }
}
/// Кнопка у звичайному потоці egui.
pub fn btn(ui: &mut Ui, s: &str, k: Look, on: bool) -> bool {
    let w = ui.painter().layout_no_wrap(s.into(), bold(12.5), TEXT).size().x + 22.0;
    let (_, q) = ui.allocate_exact_size(vec2(w, 28.0), if on { Sense::click() } else { Sense::hover() });
    paint(ui, &q, s, k, on, 12.5)
}
pub fn spinner(ui: &Ui, o: Pos2, q: f32) {
    let t = ui.input(|i| i.time) as f32 * 4.0;
    ui.painter().add(Shape::line((0..=20).map(|i| { let a = t + i as f32 * 0.22; o + vec2(a.cos(), a.sin()) * q }).collect(), Stroke::new(2.5_f32, GREEN)));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

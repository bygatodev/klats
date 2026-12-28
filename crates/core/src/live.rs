//! Завдання в роботі: стан кроків, запуск по черзі, запис підсумку для Claude.
use crate::{lang::{msg, tf}, risk, want::{want, Want}, run::{self, Ctl, End, Ev, Job, Via}, screen::{squeeze, Screen}, store::{machine_name, now, write, Store}, task::{Kind, Shell, Step, Task}, Res};
use serde::{Deserialize, Serialize};
use std::sync::{mpsc::Sender, Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum St { #[default] New, Running, Ok, Failed, Stopped, Timeout, Error, Skipped }
impl St {
    pub fn key(self) -> &'static str { match self { St::New => "not-run", St::Running => "running", St::Ok => "ok", St::Failed => "failed", St::Stopped => "stopped", St::Timeout => "timeout", St::Error => "error", St::Skipped => "skipped" } }
    pub fn bad(self) -> bool { matches!(self, St::Failed | St::Stopped | St::Timeout | St::Error) }
}
#[derive(Default)]
struct Shared { screen: Screen, end: Option<End>, part: Option<(u64, u64)> }
pub struct Run { pub code: String, pub st: St, pub exit: Option<i32>, pub why: String, pub secs: f32, pub at: String, shared: Arc<Mutex<Shared>>, pub past: Vec<Past>, pub copy: Option<std::path::PathBuf>, fresh_copy: Arc<Mutex<Option<std::path::PathBuf>>>, ctl: Option<Sender<Ctl>>, t0: Instant, cache: (u64, bool, String), quiet: (u64, Instant), said: u64, told: u64 }
/// Попередній запуск того самого кроку.
#[derive(Clone, Serialize, Deserialize)]
pub struct Past { pub at: String, pub st: St, pub exit: Option<i32>, pub secs: f32, pub out: String }
const PAST: usize = 10;
impl Run {
    fn new(s: &Step) -> Self { Run { code: s.code.trim_matches('\n').into(), st: St::New, exit: None, why: String::new(), secs: 0.0, at: String::new(), shared: Default::default(), past: vec![], copy: None, fresh_copy: Default::default(), ctl: None, t0: Instant::now(), cache: (u64::MAX, false, String::new()), quiet: (0, Instant::now()), said: u64::MAX, told: u64::MAX } }
    /// Відкладає завершений запуск до попередніх.
    fn shelve(&mut self) {
        if self.at.is_empty() { return; }
        self.past.insert(0, Past { at: std::mem::take(&mut self.at), st: self.st, exit: self.exit.take(), secs: self.secs, out: squeeze(&self.text(), 10_000).1 }); self.past.truncate(PAST);
        (self.st, self.secs, self.shared, self.cache.0) = (St::New, 0.0, Default::default(), u64::MAX); self.why.clear();
    }
    pub fn tail(&mut self, n: usize) -> (bool, &str) { let g = self.shared.lock().unwrap(); if g.screen.version != self.cache.0 { let (c, t) = g.screen.end(n); self.cache = (g.screen.version, c, t); } drop(g); (self.cache.1, &self.cache.2) }
    pub fn text(&self) -> String { self.shared.lock().unwrap().screen.text() }
    /// Програма затихла на чомусь схожому на запитання, і відповіді ще не було.
    pub fn asks(&mut self, after: Duration) -> Option<Want> {
        if self.st != St::Running { return None; }
        let v = self.shared.lock().unwrap().screen.version;
        if v != self.quiet.0 { self.quiet = (v, Instant::now()); }
        if self.said == v || self.quiet.1.elapsed() < after { return None; }
        want(self.tail(48_000).1)
    }
    /// Файл у дорозі: скільки пройшло і скільки всього.
    pub fn part(&self) -> Option<(u64, u64)> { self.shared.lock().unwrap().part.filter(|p| p.0 > 0 || p.1 > 0) }
    pub fn input_secret(&mut self, s: &str) { self.shared.lock().unwrap().screen.hide(s); self.input(s); }
    pub fn input(&mut self, s: &str) { self.said = self.shared.lock().unwrap().screen.version; if let Some(c) = &self.ctl { let _ = c.send(Ctl::Input(s.into())); } }
    pub fn stop(&self) { if let Some(c) = &self.ctl { let _ = c.send(Ctl::Stop); } }
    pub fn elapsed(&self) -> f32 { if self.st == St::Running { self.t0.elapsed().as_secs_f32() } else { self.secs } }
}
#[derive(Serialize, Deserialize)]
struct SavedRun { code: String, st: St, exit: Option<i32>, why: String, secs: f32, at: String, out: String, #[serde(default)] past: Vec<Past>, #[serde(default)] copy: Option<std::path::PathBuf> }
#[derive(Serialize, Deserialize)]
struct Saved { hash: String, note: String, #[serde(default)] question: String, #[serde(default)] stamp: String, declined: bool, #[serde(default)] by: String, #[serde(default)] values: Vec<String>, runs: Vec<SavedRun> }

pub type Wake = Arc<dyn Fn() + Send + Sync>;
pub struct Live { pub task: Task, pub values: Vec<String>, pub runs: Vec<Run>, pub note: String, /// Питання до Claude, надіслане замість запуску або після нього.
    pub question: String, pub stamp: String, pub declined: bool, /// Телефон, із якого запустили востаннє; порожньо, якщо з вікна.
    pub by: String, pub chain: bool, /// Паролі sudo для пристроїв: лише в пам'яті, доки завдання відкрите.
    pub keys: Vec<(String, String)>, bring: Option<(usize, std::sync::mpsc::Receiver<Result<(), End>>, Sender<Ctl>)>, via: Via, store: Store, wake: Wake, saved: Instant, pub trouble: Option<String>, sessions: Vec<(Shell, crate::session::Session)> }

impl Live {
    pub fn new(store: &Store, task: Task, via: Via, wake: Wake, load: bool) -> Self {
        let values = task.asks.iter().map(|a| if a.kind == Kind::Choice && a.default.is_empty() { a.options[0].clone() } else { a.default.clone() }).collect();
        let mut l = Live { runs: task.steps.iter().map(Run::new).collect(), values, note: String::new(), question: String::new(), stamp: String::new(), declined: false, by: String::new(), chain: false, keys: vec![], bring: None, via, store: store.clone(), wake, saved: Instant::now(), trouble: None, sessions: vec![], task };
        if let Some(s) = std::fs::read(store.state(&l.task.id)).ok().filter(|_| load).and_then(|b| serde_json::from_slice::<Saved>(&b).ok()).filter(|s| s.hash == l.task.hash && s.runs.len() == l.runs.len()) {
            l.note = s.note; l.question = s.question; l.stamp = s.stamp; l.declined = s.declined; l.by = s.by;
            if s.values.len() == l.values.len() { for (i, v) in s.values.into_iter().enumerate() { if l.task.asks[i].kind != Kind::Secret { l.values[i] = v; } } }
            for (r, s) in l.runs.iter_mut().zip(s.runs) {
                r.code = s.code; r.exit = s.exit; r.why = s.why; r.secs = s.secs; r.at = s.at; r.past = s.past;
                // Теку обміну могли перенести: шлях до копії рахуємо від теперішньої.
                r.copy = s.copy.map(|p| if p.exists() { p } else { p.file_name().map_or(p.clone(), |n| store.copies(&l.task.id).join(n)) }).filter(|p| p.exists());
                (r.st, r.why) = if s.st == St::Running { (St::Error, "Клац закрився під час виконання.".into()) } else { (s.st, std::mem::take(&mut r.why)) };
                r.shared.lock().unwrap().screen.add(&s.out);
            }
        }
        l.keys = l.task.steps.iter().filter(|s| s.admin && !s.device.is_empty()).map(|s| s.device.clone()).fold(vec![], |mut v: Vec<(String, String)>, d| { if !v.iter().any(|x| x.0 == d) { v.push((d, String::new())); } v });
        l
    }
    /// Пристрої, які можуть спитати пароль sudo.
    pub fn locks(&self) -> Vec<usize> { self.keys.iter().enumerate().filter(|(_, k)| crate::device::get(&k.0).is_ok_and(|d| d.asks_sudo())).map(|x| x.0).collect() }
    fn key(&self, d: &str) -> String { self.keys.iter().find(|k| k.0 == d).map(|k| k.1.clone()).unwrap_or_default() }
    pub fn bringing(&self) -> Option<usize> { self.bring.as_ref().map(|b| b.0) }
    pub fn running(&self) -> bool { self.runs.iter().any(|r| r.st == St::Running) }
    pub fn finished(&self) -> bool { self.declined || self.runs.iter().zip(&self.task.steps).all(|(r, s)| matches!(r.st, St::Ok | St::Skipped) || r.st.bad() && r.st != St::Stopped && s.may_fail) }
    pub fn status(&self) -> &'static str {
        if self.declined { return "declined"; }
        if self.running() { return "running"; }
        if !self.question.is_empty() { return "question"; }
        if self.finished() { return "ok"; }
        if let Some(r) = self.runs.iter().zip(&self.task.steps).find(|(r, s)| r.st.bad() && !s.may_fail) { return r.0.st.key(); }
        if self.runs.iter().all(|r| r.st == St::New) { "not-run" } else if self.runs.iter().any(|r| r.st == St::New) { "partial" } else { "ok" }
    }
    pub fn edited(&self, i: usize) -> bool { self.runs[i].code.trim_matches('\n') != self.task.steps[i].code.trim_matches('\n') }
    pub fn risks(&self, i: usize) -> Vec<String> { let d = &self.task.steps[i].danger; let mut v: Vec<String> = if d.is_empty() { vec![] } else { vec![d.clone()] }; v.extend(risk::find(&self.runs[i].code).into_iter().chain(self.task.files.iter().flat_map(|f| risk::find(&f.text))).map(String::from)); let mut o: Vec<String> = vec![]; for x in v { if !o.contains(&x) { o.push(x); } } o }
    pub fn level(&self, i: usize) -> risk::Level { risk::level(&self.task.steps[i], &self.runs[i].code) }
    /// Найсильніше, що робить завдання. Один невідомий крок уже не дає сказати «лише читає».
    pub fn level_all(&self) -> risk::Level { (0..self.runs.len()).filter(|i| !self.task.steps[*i].shell.by_hand()).map(|i| self.level(i)).fold(risk::Level::Reads, |a, b| if b > a { b } else { a }) }
    /// Пояснення до невдалого кроку.
    pub fn help(&self, i: usize) -> Option<crate::help::Help> { let r = &self.runs[i]; if !r.st.bad() { return None; } let (_, t) = self.runs[i].shared.lock().unwrap().screen.end(4000); crate::help::explain(r.st, r.exit, &r.why, &t, self.level(i), r.copy.is_some()) }
    /// Скільки кроків зроблено і який наступний потребує уваги.
    pub fn progress(&self) -> (usize, Option<usize>) { (self.runs.iter().filter(|r| matches!(r.st, St::Ok | St::Skipped)).count(), (0..self.runs.len()).find(|i| !matches!(self.runs[*i].st, St::Ok | St::Skipped) && !(self.runs[*i].st.bad() && self.task.steps[*i].may_fail))) }
    /// Незаповнені поля.
    pub fn missing(&self) -> Option<String> { self.task.asks.iter().zip(&self.values).find(|(a, v)| !a.optional && v.trim().is_empty()).map(|(a, _)| if a.label.is_empty() { a.id.clone() } else { a.label.clone() }) }
    pub fn run(&mut self, i: usize) -> Res<()> {
        if self.running() { return Err("Спершу дочекайтеся кінця поточного кроку.".into()); }
        if let Some(m) = self.missing() { return Err(format!("Заповніть поле «{m}».")); }
        let s = &self.task.steps[i];
        if s.shell.by_hand() { return Ok(()); }
        if self.bring.is_some() { return Err("Дочекайтеся, доки файли повернуться на пристрій.".into()); }
        // Для SSH в окремому вікні значення стоять у командному рядку, його видно іншим програмам.
        if s.shell == Shell::Ssh && s.terminal && self.task.asks.iter().any(|a| a.kind == Kind::Secret) { return Err("Паролі не можна безпечно передати у SSH в окремому вікні. Приберіть terminal або поле secret.".into()); }
        let device = if s.device.is_empty() { None } else { Some(crate::device::get(&s.device)?) };
        if s.admin && device.as_ref().is_some_and(|d| d.via == "adb") { return Err("На телефоні по кабелю прав адміністратора немає.".into()); }
        let files = self.store.files(&self.task.id); let _ = std::fs::create_dir_all(&files);
        for f in &self.task.files { let p = files.join(&f.name); if std::fs::read(&p).ok().as_deref() != Some(f.text.as_bytes()) { write(&p, f.text.as_bytes())?; } }
        let mut env: Vec<(String, String)> = self.task.asks.iter().zip(&self.values).map(|(a, v)| (a.var(), v.clone())).collect();
        env.push(("KLATS_FILES".into(), files.display().to_string()));
        // Завдання, збережені ще під старою назвою програми.
        // У спільній консолі набір змінних має бути однаковий для всіх кроків: інший набір означав би нову консоль без уже створених змінних.
        if self.task.session || self.runs[i].code.contains("PULT_") { let old: Vec<_> = env.iter().filter_map(|(k, v)| Some((format!("PULT_{}", k.strip_prefix("KLATS_")?), v.clone()))).collect(); env.extend(old); }
        let secrets = self.task.asks.iter().zip(&self.values).filter(|(a, _)| a.kind == Kind::Secret).map(|(_, v)| v.clone()).chain(self.keys.iter().map(|k| k.1.clone())).filter(|k| !k.is_empty()).collect();
        let sh = Arc::new(Mutex::new(Shared { screen: Screen::new(secrets), end: None, part: None }));
        let session = (self.task.session && crate::session::fits(s.shell) && !s.terminal).then(|| { if let Some(x) = self.sessions.iter().find(|x| x.0 == s.shell) { x.1.clone() } else { let x = crate::session::Session::default(); self.sessions.push((s.shell, x.clone())); x } });
        // Консоль почнеться заново (Клац закривали, крок зупинили, змінили поле), а попередні кроки щось у ній лишили: кажемо про це одразу.
        if session.as_ref().is_some_and(|x| !x.alive(&env)) && self.runs[..i].iter().zip(&self.task.steps).any(|(r, p)| r.st == St::Ok && p.shell == s.shell && !p.terminal) {
            sh.lock().unwrap().screen.add(&tf("[це нова консоль: змінних із попередніх кроків у ній немає; якщо вони потрібні, виконайте все з кроку 1]\n", &[]));
        }
        let copy = Arc::new(Mutex::new(None));
        let before: Option<run::Before> = if s.backup.is_empty() { None } else if let Some(v) = device.clone() {
            let (b, d, c, k, t) = (s.backup.clone(), self.store.copies(&self.task.id), copy.clone(), if s.admin && v.sh() != "powershell" { Some(self.key(&s.device)) } else { None }, s.timeout);
            Some(Box::new(move |rx| { let (d, t) = crate::far::save(&v, &b, &d, k.as_deref(), t, rx)?; *c.lock().unwrap() = Some(d); Ok(t) }))
        } else { let (b, d, c) = (s.backup.clone(), self.store.copies(&self.task.id), copy.clone()); Some(Box::new(move |_| { let (d, n) = crate::backup::make(&b, &d).map_err(End::Failed)?; *c.lock().unwrap() = Some(d); Ok(tf("[копію зроблено, файлів: {}]\n", &[&n])) })) };
        let key = self.key(&s.device); let r = &mut self.runs[i];
        r.shelve();
        r.fresh_copy = copy;
        (r.st, r.exit, r.why, r.secs, r.at, r.t0, r.shared, r.cache.0) = (St::Running, None, String::new(), 0.0, now("%Y-%m-%d %H:%M:%S"), Instant::now(), sh.clone(), u64::MAX);
        (r.quiet, r.said, r.told) = ((0, Instant::now()), u64::MAX, u64::MAX);
        let wake = self.wake.clone();
        let mut job = Job::new(s, &r.code, env); job.device = device; job.pass = key;
        let own = |p: &str| { let p = std::path::PathBuf::from(run::expand(p)); if p.is_absolute() { p } else { files.join(p) } };
        job.up = s.upload.iter().map(|c| (own(&c.from), c.to.clone())).collect();
        job.down = s.download.iter().map(|c| { let n = crate::far::name_of(&c.from); let p = if c.to.trim().is_empty() { files.join(&n) } else { let p = own(&c.to); if p.is_dir() || c.to.ends_with(['/', '\\']) { p.join(&n) } else { p } }; let ours = p.starts_with(&files) && !p.components().any(|x| x == std::path::Component::ParentDir); (c.from.trim().into(), p, ours) }).collect();
        r.ctl = Some(run::start(job, s.admin, self.via, before, session, move |e| {
            { let mut g = sh.lock().unwrap(); match e { Ev::Out(b) => { g.part = None; g.screen.feed(&b) } Ev::Part(a, b) => { if g.part == Some((a, b)) { return; } g.part = Some((a, b)); } Ev::End(e) => { g.screen.flush(); g.end = Some(e); } } }
            wake();
        }));
        self.declined = false; self.question.clear();
        self.save();
        Ok(())
    }
    /// Виконує все, що ще не вдалося, від першого такого кроку.
    pub fn run_all(&mut self) -> Res<()> {
        if self.finished() { self.close(); for r in &mut self.runs { r.shelve(); r.st = St::New; } }
        self.chain = true;
        let r = self.next(); if r.is_err() { self.chain = false; } r
    }
    fn next(&mut self) -> Res<()> {
        match (0..self.runs.len()).find(|i| !matches!(self.runs[*i].st, St::Ok | St::Skipped) && !(self.runs[*i].st.bad() && self.task.steps[*i].may_fail)) {
            Some(i) if !self.task.steps[i].shell.by_hand() => self.run(i),
            _ => { self.chain = false; Ok(()) }
        }
    }
    pub fn mark(&mut self, i: usize, st: St) { self.runs[i].st = st; self.runs[i].at = now("%Y-%m-%d %H:%M:%S"); self.save(); }
    /// Закриває спільні консолі: завдання завершено або почато спочатку.
    pub fn close(&mut self) { for (_, s) in self.sessions.drain(..) { std::thread::spawn(move || s.close()); } }
    /// Локальні файли повертає одразу, на пристрій везе у фоні: тоді None, а кінець повідомить poll.
    pub fn restore(&mut self, i: usize) -> Res<Option<u32>> {
        if let Some(k) = self.runs[i].copy.clone().filter(|k| k.join("device.json").is_file()) {
            if self.bring.is_some() || self.running() { return Err("Спершу дочекайтеся кінця поточного кроку.".into()); }
            let (p, wake) = (self.key(&self.task.steps[i].device), self.wake.clone()); let ((tx, rx), (ctl, cx)) = (std::sync::mpsc::channel(), std::sync::mpsc::channel());
            std::thread::spawn(move || { let _ = tx.send(crate::far::bring(&k, &p, &cx)); wake(); }); self.bring = Some((i, rx, ctl)); return Ok(None);
        }
        let n = crate::backup::restore(self.runs[i].copy.as_ref().ok_or("Копії немає.")?)?; let t = tf("[копію повернуто, файлів: {}]", &[&n]); self.runs[i].shared.lock().unwrap().screen.add(&t); self.runs[i].copy = None; self.save(); Ok(Some(n)) }
    /// Одноразово повідомляє, що крок чекає на відповідь: для сповіщення.
    pub fn waits(&mut self) -> Option<String> {
        let i = self.runs.iter().position(|r| r.st == St::Running)?; let s = &self.task.steps[i];
        if s.terminal || matches!(s.shell, Shell::Ssh | Shell::Wsl | Shell::Serial) { return None; }
        let r = &mut self.runs[i]; r.asks(Duration::from_secs(3))?; let v = r.quiet.0;
        if r.told == v { return None; } r.told = v; Some(s.title.clone())
    }
    pub fn stop(&mut self) { self.chain = false; for r in &self.runs { if r.st == St::Running { r.stop(); } } }
    /// Надсилає нотатку як питання: очікування Claude одразу закінчується.
    pub fn ask(&mut self) { let q = self.note.trim().to_string(); if q.is_empty() || self.running() { return; } self.question = q; self.note.clear(); self.save(); }
    /// Чи прочитав Claude саме цей підсумок.
    pub fn seen(&self) -> bool { !self.stamp.is_empty() && std::fs::read_to_string(self.store.seen(&self.task.id)).is_ok_and(|s| s.trim() == self.stamp) }
    pub fn decline(&mut self) { self.close(); self.declined = true; self.save(); }
    /// Забирає завершення кроків. true: щось змінилося.
    pub fn poll(&mut self) -> bool {
        if let Some(r) = self.bring.as_ref().and_then(|b| b.1.try_recv().ok()) {
            let i = self.bring.take().map(|b| b.0).unwrap_or(0);
            match r { Ok(()) => { let t = tf("[файли повернуто на пристрій]", &[]); self.runs[i].shared.lock().unwrap().screen.add(&t); self.runs[i].copy = None; self.save(); } Err(e) => self.trouble = Some(format!("Повернуто не все. {}", match e { End::Failed(e) => e, _ => String::new() })) }
            (self.wake)(); return false;
        }
        let Some(i) = self.runs.iter().position(|r| r.st == St::Running) else { return false };
        let end = self.runs[i].shared.lock().unwrap().end.take();
        let Some(end) = end else {
            // Проміжний підсумок, щоб Claude бачив хід довгої роботи.
            if self.saved.elapsed() > Duration::from_secs(5) { self.save(); }
            return false;
        };
        let ok = &self.task.steps[i].ok_codes;
        let r = &mut self.runs[i];
        r.secs = r.t0.elapsed().as_secs_f32(); r.ctl = None;
        if let Some(d) = r.fresh_copy.lock().unwrap().take() { r.copy.get_or_insert(d); }
        // Чорне вікно закрили хрестиком: Windows називає це кодом C000013A.
        let shut = self.task.steps[i].terminal && matches!(end, End::Code(-1073741510));
        (r.st, r.exit, r.why) = match end { End::Code(_) if shut => (St::Stopped, None, "Вікно закрили раніше, ніж команда завершилася. Перевірте, що вона встигла зробити.".into()), End::Code(c) => (if c == 0 || ok.contains(&c) { St::Ok } else { St::Failed }, Some(c), String::new()), End::Stopped => (St::Stopped, None, String::new()), End::Timeout => (St::Timeout, None, "Вичерпано час, відведений на крок.".into()), End::Failed(e) => (St::Error, None, e) };
        let go = self.chain && (r.st == St::Ok || r.st.bad() && r.st != St::Stopped && self.task.steps[i].may_fail);
        if !go { self.chain = false; }
        self.save();
        if go { if let Err(e) = self.next() { self.trouble = Some(e); self.chain = false; } }
        true
    }
    /// Підсумок, який читає Claude. short: для буфера обміну.
    pub fn report(&self, short: bool) -> String { self.report_logs(short).0 }
    fn report_logs(&self, short: bool) -> (String, Vec<(usize, String)>) {
        let (n, mut logs) = (if short { 6_000 } else { 12_000 }, vec![]);
        let mut o = format!("# {}\n\n- task: {}\n- status: {}\n- machine: {} ({})\n- updated: {}\n", self.task.title, self.task.id, self.status(), machine_name(), std::env::consts::OS, if self.stamp.is_empty() { now("%Y-%m-%d %H:%M:%S%.6f") } else { self.stamp.clone() });
        if crate::elevate::elevated() { o += "- rights: every step runs as administrator\n"; }
        if !self.by.is_empty() { o += &format!("- started from: the user's phone, {}\n", self.by); }
        for (a, v) in self.task.asks.iter().zip(&self.values) { o += &format!("- input {}: {}\n", a.id, if a.kind == Kind::Secret { if v.is_empty() { "(empty)" } else { "(hidden)" } } else { v }); }
        let v = crate::shot::of(&self.store, &self.task.id); if !v.is_empty() { o += &format!("- pictures from the user: {}\n", v.join(", ")); }
        if !self.question.is_empty() { o += &format!("\n## Question from the user\n\n{}\n", self.question); }
        if !self.note.trim().is_empty() { o += &format!("\n## Note from the user\n\n{}\n", self.note.trim()); }
        for (i, (s, r)) in self.task.steps.iter().zip(&self.runs).enumerate() {
            o += &format!("\n## Step {}: {}\n\n- shell: {}{}{}\n- status: {}", i + 1, s.title, s.shell.key(), if s.admin { ", admin" } else { "" }, if !s.device.is_empty() { format!(", on device {}", s.device) } else if s.host.is_empty() { String::new() } else { format!(", {}", s.host) }, r.st.key());
            if let Some(c) = r.exit { o += &format!(", exit code {c}"); }
            if r.st != St::New && !s.shell.by_hand() { o += &format!(", {:.1} s, started {}", r.elapsed(), r.at); }
            o.push('\n');
            if !r.past.is_empty() { o += &format!("- earlier runs: {}\n", r.past.iter().map(|p| format!("{}{}", p.st.key(), p.exit.map(|c| format!(" ({c})")).unwrap_or_default())).collect::<Vec<_>>().join(", ")); }
            if r.copy.is_some() { o += "- backup: made before the first run, the user can restore it in Klats\n"; }
            if !r.why.is_empty() { o += &format!("- reason: {}\n", msg(&r.why)); }
            if self.edited(i) { o += &format!("- the user edited the code before running:\n\n{}\n", fence(&r.code)); }
            let t = r.text();
            if !t.trim().is_empty() { let (cut, t2) = squeeze(&t, n); if cut { o += &format!("- full output: results/{}.{}.log\n", self.task.id, i + 1); logs.push((i, t)); } o += &format!("\n{}\n", fence(&t2)); }
        }
        (o, logs)
    }
    pub fn save(&mut self) {
        self.saved = Instant::now();
        // Той самий підсумок удруге (завдання пішло в історію) лишається з тим самим часом: інакше прочитане Claude знову ставало б непрочитаним.
        let same = !self.stamp.is_empty() && !self.running() && std::fs::read_to_string(self.store.result(&self.task.id)).is_ok_and(|o| o == self.report(false));
        if !same { self.stamp = now("%Y-%m-%d %H:%M:%S%.6f"); }
        let r = (|| -> Res<()> {
            let (text, logs) = self.report_logs(false);
            for (i, t) in logs { write(&self.store.root.join("results").join(format!("{}.{}.log", self.task.id, i + 1)), t.as_bytes())?; }
            let s = Saved { hash: self.task.hash.clone(), note: self.note.clone(), question: self.question.clone(), stamp: self.stamp.clone(), declined: self.declined, by: self.by.clone(), values: self.task.asks.iter().zip(&self.values).map(|(a, v)| if a.kind == Kind::Secret { String::new() } else { v.clone() }).collect(), runs: self.runs.iter().map(|r| SavedRun { code: r.code.clone(), st: r.st, exit: r.exit, why: r.why.clone(), secs: r.elapsed(), at: r.at.clone(), out: squeeze(&r.text(), 200_000).1, past: r.past.clone(), copy: r.copy.clone() }).collect() };
            write(&self.store.state(&self.task.id), &serde_json::to_vec(&s).map_err(|e| e.to_string())?)?;
            write(&self.store.result(&self.task.id), text.as_bytes())
        })();
        self.trouble = r.err();
    }
}
/// Огорожа, довша за будь-яку в тексті: вивід не може вдати із себе частину підсумку.
fn fence(s: &str) -> String {
    let len = |q: char| { let (mut n, mut k) = (3, 0); for c in s.chars() { if c == q { k += 1; n = n.max(k + 1); } else { k = 0; } } n };
    // PowerShell підкреслює помилки довгим рядком ~, тоді коротша огорожа з `.
    let f = if len('`') < len('~') { "`".repeat(len('`')) } else { "~".repeat(len('~')) };
    format!("{f}text\n{}\n{f}", s.trim_end()) }
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::store::Place;
    fn wait(l: &mut Live) { let t = Instant::now(); while l.running() && t.elapsed().as_secs() < 20 { l.poll(); std::thread::sleep(Duration::from_millis(10)); } }
    #[test]
    fn copies_and_past() {
        let d = std::env::temp_dir().join(format!("pt-{}", crate::random().unwrap())); let s = Store::open(&d).unwrap(); let f = d.join("cfg"); std::fs::write(&f, "перше").unwrap();
        let t = Task::parse("c", "toml", format!("[[step]]\nbackup=[\"{0}\"]\ncode='printf x >> \"{0}\"'\n[[step]]\nbackup=['{1}/нема/../../відн', 'rel']\ncode='echo ні'", f.display(), d.display()).as_bytes()).unwrap();
        let mut l = Live::new(&s, t, Via::Console, Arc::new(|| {}), true);
        for _ in 0..3 { l.run(0).unwrap(); wait(&mut l); }
        assert_eq!((std::fs::read_to_string(&f).unwrap().as_str(), l.runs[0].past.len(), l.runs[0].past[0].st), ("першеxxx", 2, St::Ok));
        assert_eq!(l.restore(0).unwrap(), Some(1)); assert_eq!(std::fs::read_to_string(&f).unwrap(), "перше"); assert!(l.restore(0).is_err());
        l.run(1).unwrap(); wait(&mut l); assert!(l.runs[1].st == St::Error && !l.runs[1].text().contains("ні"));
        l.runs[1].st = St::Skipped; l.run_all().unwrap(); wait(&mut l); assert!(l.runs[0].past.iter().all(|p| p.st == St::Ok)); let _ = std::fs::remove_dir_all(d);
    }
    /// Крок зі старою назвою змінної не має скидати спільну консоль.
    #[test]
    fn one_console() {
        let d = std::env::temp_dir().join(format!("pt-{}", crate::random().unwrap())); let s = Store::open(&d).unwrap();
        for (sh, a, b) in [("bash", "plan=120", "echo \"$plan ${PULT_FILES##*/}\""), ("pwsh", "$plan = New-Object System.Collections.ArrayList\n[void]$plan.Add(120)", "\"$plan $(Split-Path -Leaf $env:PULT_FILES)\"")] {
            if run::find(sh).is_none() { continue; }
            let t = Task::parse("o", "toml", format!("session = true\n[[step]]\nshell='{sh}'\ncode='''\n{a}\n'''\n[[step]]\nshell='{sh}'\ncode='''\n{b}\n'''").as_bytes()).unwrap();
            let mut l = Live::new(&s, t, Via::Console, Arc::new(|| {}), false); l.run_all().unwrap(); wait(&mut l);
            assert_eq!(l.runs[1].text().trim(), "120 o", "{sh}");
            l.close(); l.run(1).unwrap(); wait(&mut l); assert!(l.runs[1].text().contains("нова консоль"), "{sh}: {}", l.runs[1].text());
        }
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn whole_way() {
        let d = std::env::temp_dir().join(format!("pt-{}", crate::random().unwrap())); let s = Store::open(&d).unwrap();
        std::fs::write(d.join("inbox/a.toml"), "title='Проба'\n[[ask]]\nid='pin'\nkind='secret'\n[[step]]\ncode='echo один $KLATS_PIN; echo x > \"$KLATS_FILES/f\"'\n[[step]]\nmay_fail=true\ncode='exit 5'\n[[step]]\ncode='''echo ~~~~\nexit 9'''\n[[step]]\ncode='echo ніколи'").unwrap();
        std::fs::write(d.join("inbox/b.toml"), "step = 1").unwrap();
        std::thread::sleep(Duration::from_millis(350));
        let v = s.scan(Place::Inbox); assert_eq!(v.len(), 2); assert!(v.iter().any(|e| e.id == "b" && e.task.is_err()));
        let e = v.iter().find(|e| e.id == "a").unwrap(); let w: Wake = Arc::new(|| {});
        let mut l = Live::new(&s, e.task.clone().unwrap(), Via::Console, w.clone(), true);
        assert!(l.run_all().is_err()); l.values[0] = "таємно".into(); l.run_all().unwrap(); wait(&mut l);
        assert_eq!(l.runs.iter().map(|r| r.st).collect::<Vec<_>>(), [St::Ok, St::Failed, St::Failed, St::New]); assert_eq!(l.status(), "failed");
        l.note = " чому? ".into(); l.ask(); assert_eq!((l.status(), l.note.as_str()), ("question", "")); assert!(!l.seen()); std::fs::write(s.seen("a"), &l.stamp).unwrap(); assert!(l.seen()); l.question.clear();
        l.note = "дивно".into(); l.save(); assert!(!l.seen()); std::fs::write(s.seen("a"), &l.stamp).unwrap(); l.save(); assert!(l.seen(), "без змін лишається прочитаним");
        let r = std::fs::read_to_string(s.result("a")).unwrap(); assert!(r.contains("один •••••") && !r.contains("таємно") && r.contains("exit code 9") && r.contains("```text\n~~~~") && r.contains("дивно"), "{r}");
        assert!(!std::fs::read_to_string(s.state("a")).unwrap().contains("таємно") && s.files("a").join("f").exists());
        let mut l = Live::new(&s, e.task.clone().unwrap(), Via::Console, w, true); assert_eq!((l.status(), l.note.as_str()), ("failed", "дивно"));
        l.values[0] = "x".into(); l.runs[2].code = "true".into(); l.run_all().unwrap(); wait(&mut l); assert_eq!(l.status(), "ok"); assert!(l.report(false).contains("edited the code"));
        s.archive(&e.file).unwrap(); let a = s.scan(Place::Archive); std::thread::sleep(Duration::from_millis(350)); let a = if a.is_empty() { s.scan(Place::Archive) } else { a }; assert_eq!(a.len(), 1);
        let again = s.copy(&a[0].file, Place::Inbox, false).unwrap(); assert!(again.ends_with("a-2.toml"));
        s.forget(&a[0], Place::Archive).unwrap(); assert!(!s.result("a").exists()); let _ = std::fs::remove_dir_all(d);
    }
}

//! Робота без вікна, для серверів і SSH: klats list, show, run, watch.
use klats_core::{lang::{msg, tf, tr}, live::{Live, St}, run::Via, store::{Entry, Place, Settings, Store}, task::{Kind, Shell}};
use std::io::Write;
use std::sync::{atomic::{AtomicBool, Ordering::SeqCst}, Arc};
use std::time::Duration;

const HELP: &str = "Клац: черга команд від Claude

  klats              вікно (без графіки: список завдань)
  klats list         завдання в черзі
  klats show <id>    показати код
  klats run [<id>]   показати й виконати (без id: найновіше)
  klats watch        чекати нових завдань і питати про кожне
  klats devices      інші пристрої та зв'язок із ними
  klats path         тека обміну
  klats connect      підключити до Claude Desktop
  klats disconnect   відключити
Права адміністратора просить sudo. Ctrl+C зупиняє поточний крок.";
static INT: AtomicBool = AtomicBool::new(false);
extern "C" fn on_int(_: i32) { if INT.swap(true, SeqCst) { std::process::exit(130); } }

fn read() -> Option<String> { let mut s = String::new(); (std::io::stdin().read_line(&mut s).ok()? > 0).then(|| s.trim_end_matches(['\n', '\r']).to_string()) }
fn prompt(s: &str) -> Option<String> { print!("{s}"); let _ = std::io::stdout().flush(); read() }
fn secret(s: &str) -> Option<String> {
    let mut t: libc::termios = unsafe { std::mem::zeroed() };
    let tty = unsafe { libc::tcgetattr(0, &mut t) == 0 };
    if tty { let mut q = t; q.c_lflag &= !libc::ECHO; unsafe { libc::tcsetattr(0, libc::TCSANOW, &q); } }
    let r = prompt(s);
    if tty { unsafe { libc::tcsetattr(0, libc::TCSANOW, &t); } println!(); }
    r
}
/// Керівні символи в коді могли б сховати частину команди в терміналі.
fn plain(s: &str) -> String { s.chars().map(|c| if klats_core::risk::hidden(c) || c == '\r' { '␛' } else { c }).collect() }
fn show(e: &Entry) -> bool {
    match &e.task {
        Err(m) => { println!("{}: {}", e.id, plain(&msg(m))); false }
        Ok(t) => {
            println!("\n\x1b[1m{}\x1b[0m  ({})", plain(&t.title), e.id); if !t.about.is_empty() { println!("{}", plain(&t.about)); }
            for f in &t.files { println!("\n\x1b[1m{}\x1b[0m", plain(&f.name)); for l in plain(&f.text).lines() { println!("  \x1b[36m│\x1b[0m {l}"); } }
            for (i, s) in t.steps.iter().enumerate() {
                println!("\n\x1b[1m{}. {}\x1b[0m  [{}{}{}]", i + 1, plain(&s.title), s.shell.name(), if s.admin { tr(", адміністратор") } else { "" }, if !s.device.is_empty() { format!(", {}", plain(&klats_core::device::get(&s.device).map_or_else(|_| s.device.clone(), |d| format!("{} {}", d.name, d.address())))) } else if s.host.is_empty() { String::new() } else { format!(", {}", plain(&s.host)) });
                if !s.about.is_empty() { println!("{}", plain(&s.about)); }
                for (n, v) in [(tr("Надішле на пристрій. Файл із такою назвою там буде замінено:"), &s.upload), (tr("Забере з пристрою на цей комп'ютер:"), &s.download)] { if !v.is_empty() { println!("{n}"); for c in v { println!("  {} → {}", plain(&c.from), plain(&c.to)); } } }
                for l in plain(&s.code).trim_matches('\n').lines() { println!("  \x1b[36m│\x1b[0m {l}"); }
                for r in std::iter::once(s.danger.clone()).filter(|d| !d.is_empty()).chain(klats_core::risk::find(&s.code).into_iter().map(String::from)) { println!("  \x1b[33m{}\x1b[0m", plain(&tf("Увага: {}", &[&msg(&r)]))); }
            }
            println!(); true
        }
    }
}
fn finish(st: &Store, e: &Entry, l: &mut Live) {
    if let Some(n) = prompt(tr("Нотатка для Claude (Enter: без неї): ")).filter(|n| !n.trim().is_empty()) { l.note = n; l.save(); }
    println!("{}", tf("Підсумок: {}", &[&st.result(&e.id).display()]));
    if l.finished() { if let Err(m) = st.archive(&e.file) { println!("{}", msg(&m)); } }
}
fn go(st: &Store, e: &Entry) -> i32 {
    if !show(e) { return 1; }
    let mut l = Live::new(st, e.task.clone().unwrap(), Via::Console, Arc::new(|| {}), st.fresh(e));
    match prompt(tr("Виконати? [т]ак / [н]і, відхилити / Enter: залишити в черзі: ")).as_deref().map(str::trim) {
        Some("т" | "Т" | "так" | "y" | "yes") => {}
        Some("н" | "Н" | "ні" | "n" | "no") => { l.decline(); finish(st, e, &mut l); return 1; }
        _ => return 1,
    }
    for (i, a) in l.task.asks.clone().iter().enumerate() {
        let name = if a.label.is_empty() { &a.id } else { &a.label };
        let opt = if a.kind == Kind::Choice { format!(" ({})", a.options.join(", ")) } else { String::new() };
        let def = if l.values[i].is_empty() || a.kind == Kind::Secret { String::new() } else { format!(" [{}]", l.values[i]) };
        loop {
            let q = format!("{}{}{}: ", plain(name), plain(&opt), plain(&def));
            let Some(v) = (if a.kind == Kind::Secret { secret(&q) } else { prompt(&q) }) else { return 1 };
            if !v.is_empty() { if a.kind == Kind::Choice && !a.options.contains(&v) { continue; } l.values[i] = v; }
            if a.optional || !l.values[i].is_empty() { break; }
        }
    }
    for i in l.locks() { let q = tf("Пароль sudo: {}", &[&l.keys[i].0]) + ": "; let Some(v) = secret(&q) else { return 1 }; l.keys[i].1 = v; }
    unsafe { libc::signal(libc::SIGINT, on_int as *const () as libc::sighandler_t); }
    for i in 0..l.runs.len() {
        if matches!(l.runs[i].st, St::Ok | St::Skipped) { continue; }
        let s = l.task.steps[i].clone();
        println!("\n\x1b[1m── {}. {}\x1b[0m", i + 1, plain(&s.title));
        if s.shell == Shell::Shot { println!("{}\n{}", plain(&s.about), tr("Знімок вікна можна показати лише в програмі з вікном, крок пропущено.")); l.mark(i, St::Skipped); continue; }
        if s.shell == Shell::Manual {
            println!("{}", plain(&s.about));
            match prompt(tr("Зроблено? [т]ак / [п]ропустити: ")).as_deref().map(str::trim) { Some("т" | "Т" | "так" | "y") => l.mark(i, St::Ok), Some("п" | "П" | "s") => l.mark(i, St::Skipped), _ => break }
            continue;
        }
        INT.store(false, SeqCst);
        if let Err(m) = l.run(i) { println!("{}", msg(&m)); break; }
        let mut done = String::new();
        while l.running() {
            l.poll();
            if INT.swap(false, SeqCst) { println!("\n{}", tr("Зупиняю…")); l.stop(); }
            let t = l.runs[i].text();
            if t != done { if let Some(d) = t.strip_prefix(done.as_str()) { print!("{d}"); } else { print!("\r\x1b[K{}", t.rsplit('\n').find(|x| !x.is_empty()).unwrap_or("")); } let _ = std::io::stdout().flush(); done = t; }
            // Відповідь програмі; кроки з власним терміналом читають клавіатуру самі.
            let mut p = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
            if !s.terminal && !s.admin && unsafe { libc::poll(&mut p, 1, 40) } > 0 && p.revents & libc::POLLIN != 0 { match read() { Some(a) => l.runs[i].input(&a), None => std::thread::sleep(Duration::from_millis(40)) } } else { std::thread::sleep(Duration::from_millis(if s.terminal || s.admin { 40 } else { 1 })); }
        }
        let r = &l.runs[i];
        println!("\n\x1b[{}m── {}{} {:.1} s {}\x1b[0m", if r.st == St::Ok { 32 } else { 31 }, crate::ui::word(r.st), r.exit.map(|c| format!(", {},", tf("код {}", &[&c]))).unwrap_or_default(), r.secs, msg(&r.why));
        if r.st != St::Ok && (r.st == St::Stopped || !s.may_fail) { break; }
    }
    unsafe { libc::signal(libc::SIGINT, libc::SIG_DFL); }
    finish(st, e, &mut l);
    (l.status() != "ok") as i32
}
pub fn main(a: &[String]) -> i32 {
    let st = match Store::open(&Settings::load().root) { Ok(s) => s, Err(e) => { eprintln!("{}", msg(&e)); return 1; } };
    let list = || { std::thread::sleep(Duration::from_millis(320)); st.scan(Place::Inbox) };
    let find = |id: Option<&String>| -> Option<Entry> { let v = list(); match id { Some(i) => v.into_iter().find(|e| &e.id == i), None => v.into_iter().next() } };
    match a.first().map(String::as_str).unwrap_or("list") {
        "list" => { let v = list(); if v.is_empty() { println!("{}", tf("Черга порожня. Тека: {}", &[&st.root.display()])); } for e in v { println!("{:<28} {}", e.id, e.task.as_ref().map_or_else(|m| plain(&msg(m)), |t| plain(&t.title))); } 0 }
        "show" => find(a.get(1)).map_or_else(|| { println!("{}", tr("Такого завдання немає.")); 1 }, |e| !show(&e) as i32),
        "run" => find(a.get(1)).map_or_else(|| { println!("{}", tr("Завдання немає.")); 1 }, |e| go(&st, &e)),
        "connect" => match klats_core::connect::on() { Ok(_) => { println!("{}", tr("Підключено. Повністю перезапустіть Claude Desktop.")); 0 } Err(e) => { eprintln!("{}", msg(&e)); 1 } },
        "disconnect" => match klats_core::connect::off() { Ok(()) => 0, Err(e) => { eprintln!("{}", msg(&e)); 1 } },
        "devices" => match klats_core::device::load() {
            Err(e) => { eprintln!("{}", msg(&e)); 1 }
            Ok(v) => {
                if v.is_empty() { println!("{}", tr("Пристроїв немає. Їх додають у вікні: Налаштування, Пристрої.")); }
                for d in v { println!("{:<24} {:<30} {}", d.name, d.address(), match klats_core::device::probe(d.clone()) { Ok(klats_core::device::Found::Ready(d)) => d.system, Ok(_) => tr("Пристрій не прийняв ключ Клаца.").into(), Err(e) => msg(&e) }); } 0
            }
        },
        "path" => { println!("{}", st.root.display()); 0 }
        "watch" => {
            println!("{}", tf("Чекаю завдань у {}. Ctrl+C: вийти.", &[&st.root.join("inbox").display()]));
            let mut seen: Vec<String> = vec![];
            loop { for e in st.scan(Place::Inbox).into_iter().rev() { let k = e.task.as_ref().map_or_else(|_| format!("{:?}", e.time), |t| t.hash.clone()); if !seen.contains(&k) { seen.push(k); print!("\x07"); go(&st, &e); println!("\n{}", tr("Чекаю далі.")); } } std::thread::sleep(Duration::from_millis(700)); }
        }
        "--version" | "-V" => { println!("klats {}", env!("CARGO_PKG_VERSION")); 0 }
        "help" | "--help" | "-h" => { println!("{}", tr(HELP)); 0 }
        x => { eprintln!("{}\n\n{}", tf("Невідома команда {}", &[&x]), tr(HELP)); 2 }
    }
}

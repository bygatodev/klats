//! Пояснення для людини: що сталося, чи щось змінилося, що робити далі. І звіт, який можна показати чужим.
use crate::{lang::{msg, tf, tr}, live::St, risk::Level};
use regex_lite::Regex;
use std::sync::OnceLock;
pub struct Help { pub what: String, pub changed: &'static str, pub next: &'static str }
/// Ознаки в тексті помилки: що сталося і що робити. Перша, що підійшла, найточніша.
const SIGNS: &[(&str, &str)] = &[
    ("Пароль або ключ не підійшов.", "Перевірте пароль і повторіть крок."),
    ("Не вистачило прав.", "Попросіть Claude зробити крок від імені адміністратора або виберіть іншу теку."),
    ("Немає потрібної програми.", "Передайте помилку Claude: він запропонує, як її поставити або обійтися без неї."),
    ("Закінчилося місце на диску.", "Звільніть місце й повторіть крок."),
    ("Телефон не на зв'язку.", "Під'єднайте кабель, розблокуйте телефон і дозвольте налагодження USB."),
    ("Немає зв'язку.", "Перевірте мережу й те, чи ввімкнено пристрій, тоді повторіть крок."),
    ("Файл або теку не знайдено.", "Перевірте шлях або передайте помилку Claude."),
    ("Файл зайнятий іншою програмою.", "Закрийте програму, яка його тримає, і повторіть крок."),
    ("Файл дійшов не повністю, тому його не збережено.", "Повторіть крок. Якщо не допоможе, перевірте кабель або мережу."),
];
fn signs() -> &'static [(Regex, &'static str, &'static str)] { static R: OnceLock<Vec<(Regex, &str, &str)>> = OnceLock::new(); R.get_or_init(|| crate::want::SIGNS.iter().zip(SIGNS).map(|(r, (a, b))| (Regex::new(&format!("(?i){r}")).expect("sign"), *a, *b)).collect()) }
/// out: кінець виводу кроку. copy: перед кроком зроблено копію файлів.
pub fn explain(st: St, exit: Option<i32>, why: &str, out: &str, level: Level, copy: bool) -> Option<Help> {
    if !st.bad() { return None; }
    let tail: String = { let n = out.chars().count(); out.chars().skip(n.saturating_sub(3000)).collect() };
    let hit = signs().iter().find(|s| s.0.is_match(why)).or_else(|| signs().iter().find(|s| s.0.is_match(&tail)));
    let (what, next) = match st {
        St::Stopped => (if why.is_empty() { tr("Крок зупинено.").to_string() } else { msg(why) }, tr("Його можна повторити або дописати нотатку для Claude.")),
        St::Timeout => (tr("Крок не вклався у відведений час.").into(), tr("Повторіть його або попросіть Claude дати більше часу.")),
        _ => match hit { Some(h) => (tr(h.1).to_string(), tr(h.2)), None if !why.is_empty() => (msg(why), tr("Повторіть крок або передайте помилку Claude.")), None => (tf("Команда завершилася з кодом {}.", &[&exit.unwrap_or(1)]), tr("Передайте помилку Claude: він бачить вивід і може надіслати виправлене завдання.")) },
    };
    // Error означає, що код навіть не почався: збій був раніше.
    let changed = if copy { tr("Копія файлів є, їх можна повернути.") } else if st == St::Error && exit.is_none() && out.trim().is_empty() { tr("Команда не почалася, нічого не змінено.") } else if level == Level::Reads { tr("Крок лише читав, нічого не змінено.") } else { tr("Частина змін могла вже статися.") };
    Some(Help { what, changed, next })
}
/// Прибирає паролі, адреси, імена й довгі ключі. Усього не вгадати, тому людина переглядає звіт перед надсиланням.
pub fn redact(s: &str) -> String {
    static R: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    let r = R.get_or_init(|| [
        (r"(?s)-----BEGIN [^-]*KEY-----.*?(-----END [^-]*KEY-----|$)", "[key]"),
        (crate::want::SECRET, "$1[hidden]"),
        (r"(?i)\b(bearer|basic)\s+[A-Za-z0-9._~+/=-]{8,}", "$1 [hidden]"),
        (r"(?i)://[^\s/@:]+:[^\s/@]+@", "://[hidden]@"),
        (r"[\w.+-]+@[\w-]+(\.[\w-]+)+", "[email]"),
        (r"(?i)\b(?:[0-9a-f]{2}[:-]){5}[0-9a-f]{2}\b", "[mac]"),
        (r"(?i)\b(?:fe80|f[cd][0-9a-f]{2}|[23][0-9a-f]{3})(?::{1,2}[0-9a-f]{1,4}){1,7}(?:::)?", "[ip]"),
        (r"\b(?:\d{1,3}\.){3}\d{1,3}\b", "[ip]"),
        (r"(?i)([a-z]:\\users\\|/home/|/users/)[^\\/\s:]+", "$1[user]"),
        (r"\b\d{14,20}\b", "[number]"),
        (r"\b[A-Za-z0-9+/_-]{32,}={0,2}", "[long key]"),
    ].into_iter().map(|(a, b)| (Regex::new(a).expect("redact"), b)).collect());
    let mut o = r.iter().fold(s.to_string(), |t, (r, b)| r.replace_all(&t, *b).into_owned());
    for (n, m) in [(crate::store::machine_name(), "[computer]"), (dirs::home_dir().and_then(|h| h.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default(), "[user]")] { if n.chars().count() >= 4 && !["root", "user", "admin"].contains(&n.to_lowercase().as_str()) { o = o.replace(&n, m); } }
    o
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn says_what_and_what_next() {
        crate::lang::set("uk"); let e = |st, exit, why: &str, out: &str, lv, copy| explain(st, exit, why, out, lv, copy).unwrap();
        let h = e(St::Failed, Some(1), "", "cp: cannot create '/etc/x': Permission denied", Level::Files, false); assert!(h.what.contains("прав") && h.changed.contains("могла"));
        let h = e(St::Error, None, "Файл дійшов не повністю.", "", Level::Files, false); assert!(h.what.contains("не збережено") && h.changed.contains("не почалася") && h.next.contains("Повторіть"));
        assert!(e(St::Failed, Some(7), "", "щось", Level::Reads, false).what.contains('7')); assert!(e(St::Failed, Some(7), "", "x", Level::Reads, false).changed.contains("лише читав"));
        assert!(e(St::Timeout, None, "", "x", Level::System, true).changed.contains("Копія")); assert!(explain(St::Ok, Some(0), "", "", Level::Reads, false).is_none());
    }
    #[test]
    fn hides_private_things() {
        let s = "host 192.168.1.20 mac AA:bb:cc:dd:ee:ff v6 fe80::1c2:3ff mail a.b@site.com.ua\nPassword: qwerty12 token=abc\nWIFI_PSK=\"two words\"\nC:\\Users\\Оксана\\x /home/oksana/y\ncurl https://me:pw@site/x -H 'Authorization: Bearer abcdefghijkl'\nimei 356938035643809\nkey @KEY\n-----BEGIN PRIVATE KEY-----\nAAA\nBBB\n-----END PRIVATE KEY-----\n12:30:45 done 3.5 GB".replace("@KEY", &format!("sk_{}_{}", "live", "A1".repeat(18)));
        let r = redact(&s); for x in ["192.168", "bb:cc", "fe80", "site.com", "qwerty", "=abc", "two words", "Оксана", "oksana", "me:pw", "abcdefgh", "356938", "sk_live", "AAA"] { assert!(!r.contains(x), "{x} лишилося: {r}"); }
        assert!(r.contains("12:30:45 done 3.5 GB"), "{r}");
    }
}

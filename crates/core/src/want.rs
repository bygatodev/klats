//! Чи не чекає програма на відповідь. Напевно це знати не можна, тому вікно каже «схоже».
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Want { Text, Secret, /// Відповіді для «так» і «ні».
    YesNo(&'static str, &'static str) }
pub fn want(t: &str) -> Option<Want> {
    let l = t.trim_end().rsplit('\n').next().unwrap_or("").trim();
    if l.is_empty() { return None; }
    let low = l.to_lowercase();
    // Вивід затих посеред рядка або на двокрапці чи знаку питання: так пише наш Read-Host.
    if t.ends_with('\n') && !l.ends_with([':', '?', ']', ')']) { return None; }
    if ["(yes/no", "[yes/no", "yes/no)"].iter().any(|x| low.contains(x)) { return Some(Want::YesNo("yes", "no")); }
    if ["[y/n]", "(y/n)", "y/n?", "[y/n/", "(y/n/"].iter().any(|x| low.contains(x)) { return Some(Want::YesNo("y", "n")); }
    if ["[т/н]", "(т/н)"].iter().any(|x| low.contains(x)) { return Some(Want::YesNo("т", "н")); }
    if t.ends_with('\n') && l.ends_with([']', ')']) { return None; }
    if l.ends_with([':', '?', '>']) && ["password", "passphrase", "пароль"].iter().any(|x| low.contains(x)) { return Some(Want::Secret); }
    Some(Want::Text)
}
/// Ознаки в тексті помилок, за порядком SIGNS у help.rs.
pub(crate) const SIGNS: [&str; 9] = [
    r"sudo: .*(password|парол)|incorrect password|permission denied \(publickey",
    r"permission denied|access (is )?denied|unauthorizedaccess|operation not permitted|requires? (administrator|elevation|root)|доступ[іе]? (відмовлено|запрещен)|(відмовлено|отказано) в доступ",
    r"command not found|not recognized as|commandnotfoundexception|: not found|не розпізнано|не распознано|не знайдено .* на цьому комп'ютері",
    r"no space left|not enough space|disk full|недостатньо місця|недостаточно места",
    r"device '.*' not found|no devices/emulators|телефона немає|device offline|device unauthorized",
    r"could not resolve|name or service not known|network is unreachable|no route to host|connection (refused|timed out|reset|closed)|temporary failure in name|зв'язок|не відповідає",
    r"no such file|cannot find (the )?(path|file)|could not find|itemnotfound|не вдається знайти|не удается найти|не вдалося відкрити",
    r"being used by another process|resource busy|text file busy|використовується іншим процесом|используется другим процессом",
    r"дійшов не повністю",
];
/// Пароль чи ключ, записаний поруч зі своєю назвою.
pub(crate) const SECRET: &str = r#"(?i)\b([\w-]*(?:password|passwd|passphrase|pwd|secret|token|api[_-]?key|psk|wpa[_-]?key|пароль)[\w-]*["']?\s*[:=]\s*)("[^"\n]*"|'[^'\n]*'|\S+)"#;
#[cfg(test)]
mod tests {
    use super::{want, Want::*};
    #[test]
    fn prompts() {
        for (s, w) in [("Ваше ім'я:\n", Some(Text)), ("Name? ", Some(Text)), ("працюю\n", None), ("", None), ("\n", None), ("Do you want to continue? [Y/n] ", Some(YesNo("y", "n"))), ("Are you sure (yes/no/[fingerprint])? ", Some(YesNo("yes", "no"))), ("[sudo] password for a: ", Some(Secret)), ("Пароль:\n", Some(Secret)), ("готово (3)\n", None), ("Password changed\n", None), ("Продовжити? (т/н)\n", Some(YesNo("т", "н")))] { assert_eq!(want(s), w, "{s:?}"); }
    }
}

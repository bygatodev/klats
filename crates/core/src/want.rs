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
#[cfg(test)]
mod tests {
    use super::{want, Want::*};
    #[test]
    fn prompts() {
        for (s, w) in [("Ваше ім'я:\n", Some(Text)), ("Name? ", Some(Text)), ("працюю\n", None), ("", None), ("\n", None), ("Do you want to continue? [Y/n] ", Some(YesNo("y", "n"))), ("Are you sure (yes/no/[fingerprint])? ", Some(YesNo("yes", "no"))), ("[sudo] password for a: ", Some(Secret)), ("Пароль:\n", Some(Secret)), ("готово (3)\n", None), ("Password changed\n", None), ("Продовжити? (т/н)\n", Some(YesNo("т", "н")))] { assert_eq!(want(s), w, "{s:?}"); }
    }
}

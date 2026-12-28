//! Нагадування: у вибраний час збережене завдання саме лягає в чергу. Запускає його, як завжди, лише людина.
use crate::{store::{config_dir, write, Place, Store}, Res};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDateTime, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Every { Day, Week, Month }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Remind { pub id: String, pub every: Every, /// Наступний раз, за місцевим часом: 2026-12-28T09:00.
    pub next: String }
const F: &str = "%Y-%m-%dT%H:%M";
fn file() -> std::path::PathBuf { config_dir().join("remind.json") }
pub fn load() -> Vec<Remind> { std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn save(v: &[Remind]) -> Res<()> { write(&file(), &serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?) }
/// Після від'їзду чи вимкненого комп'ютера пропущені рази не накопичуються: лише один і далі за розкладом.
fn after(from: NaiveDateTime, every: Every, now: NaiveDateTime) -> NaiveDateTime {
    let mut t = from; let day = from.day();
    while t <= now { t = match every { Every::Day => t + Duration::days(1), Every::Week => t + Duration::days(7), Every::Month => { let (y, m) = if t.month() == 12 { (t.year() + 1, 1) } else { (t.year(), t.month() + 1) }; (1..=31).rev().filter(|d| *d <= day).find_map(|d| chrono::NaiveDate::from_ymd_opt(y, m, d)).unwrap_or(t.date()).and_time(t.time()) } }; }
    t
}
pub fn time(s: &str) -> Option<NaiveTime> { NaiveTime::parse_from_str(s.trim(), "%H:%M").ok() }
/// Перший раз сьогодні, якщо час ще не минув. День тижня й число беруться від сьогодні.
pub fn set(id: &str, every: Option<Every>, at: &str) -> Res<()> {
    let mut v = load(); v.retain(|r| r.id != id);
    if let Some(e) = every { let t = time(at).ok_or("Час нагадування: наприклад 09:00.")?; let now = Local::now().naive_local(); let n = now.date().and_time(t); let n = if n > now { n } else { after(n, e, now) }; v.push(Remind { id: id.into(), every: e, next: n.format(F).to_string() }); }
    save(&v)
}
/// Кладе в чергу все, чий час настав. Повертає, скільки поклав.
pub fn tick(st: &Store) -> usize { due(st, Local::now()) }
fn due(st: &Store, now: DateTime<Local>) -> usize {
    let mut v = load(); let now = now.naive_local(); let mut n = 0; let was = v.clone();
    v.retain_mut(|r| {
        let Ok(t) = NaiveDateTime::parse_from_str(&r.next, F) else { return false }; if t > now { return true; }
        let Some(e) = st.scan(Place::Library).into_iter().find(|e| e.id == r.id) else { return false };
        // Попереднє нагадування ще чекає в черзі: друге таке саме не потрібне.
        let hash = e.task.as_ref().map(|t| t.hash.clone()).unwrap_or_default();
        if !st.scan(Place::Inbox).iter().any(|x| x.task.as_ref().is_ok_and(|t| t.hash == hash) && !st.result(&x.id).exists()) && st.copy(&e.file, Place::Inbox, true).is_ok() { n += 1; }
        r.next = after(t, r.every, now).format(F).to_string(); true
    });
    if v != was { let _ = save(&v); } n
}
impl Remind { pub fn at(&self) -> String { self.next.get(11..).unwrap_or("09:00").into() } pub fn when(&self) -> Option<DateTime<Local>> { Local.from_local_datetime(&NaiveDateTime::parse_from_str(&self.next, F).ok()?).earliest() } }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn next_times() {
        let d = |s: &str| NaiveDateTime::parse_from_str(s, F).unwrap();
        for (a, e, n, w) in [("2026-12-28T09:00", Every::Day, "2026-12-28T08:59", "2026-12-28T09:00"), ("2026-12-28T09:00", Every::Day, "2026-12-31T09:00", "2027-01-01T09:00"), ("2026-12-28T09:00", Every::Week, "2026-12-28T09:00", "2027-01-04T09:00"), ("2026-01-31T09:00", Every::Month, "2026-02-01T00:00", "2026-02-28T09:00"), ("2026-12-15T09:00", Every::Month, "2026-12-20T00:00", "2027-01-15T09:00")] { assert_eq!(after(d(a), e, d(n)), d(w), "{a} {e:?}"); }
        assert!(time("9:00").is_some() && time("25:00").is_none() && time("ранок").is_none());
    }
}

//! Ядро Клаца: формат завдань, запуск команд, результати. Без вікон.
pub mod apk;
pub mod backup;
pub mod bundle;
pub mod cable;
pub mod compose;
pub mod connect;
pub mod device;
pub mod elevate;
pub mod far;
pub mod help;
pub mod lang;
pub mod link;
pub mod live;
pub mod moved;
pub mod mcp;
pub mod ready;
pub mod remind;
pub mod risk;
pub mod run;
pub mod screen;
pub mod seek;
pub mod serial;
pub mod session;
pub mod shot;
pub mod store;
pub mod task;
pub mod want;
pub type Res<T> = Result<T, String>;
pub fn hash(b: &[u8]) -> String { use sha2::Digest; sha2::Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect() }
pub fn random() -> Res<String> { let mut b = [0u8; 16]; getrandom::fill(&mut b).map_err(|e| format!("Немає випадкових чисел: {e}"))?; Ok(b.iter().map(|b| format!("{b:02x}")).collect()) }
/// Версія числами: 0.10.0 новіша за 0.9.9. Рівно три числа.
pub fn number(v: &str) -> Option<[u32; 3]> { let n: Vec<u32> = v.split('.').map(|x| x.parse().ok()).collect::<Option<_>>()?; n.try_into().ok() }

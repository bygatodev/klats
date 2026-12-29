//! Підписує Клац для Android на ПК автора, без Java й Android SDK. Оновлення для Windows підписує окрема програма «Підпис».
//! Таємний ключ живе в KeePass, на диску лише на час підпису. Це звичайний файл без пароля. Нікуди не надсилається.
mod apk;
use std::{fs, io::{self, BufRead, Write}, path::{Path, PathBuf}};

type Res<T> = Result<T, String>;
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(s: &str) -> Res<Vec<u8>> { if s.len() % 2 != 0 || !s.is_ascii() { return Err("файл ключа пошкоджено".into()); } (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).map_err(|_| "файл ключа пошкоджено".to_string())).collect() }
fn home() -> PathBuf { std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default().join("klats-key") }
fn ask(q: &str) -> String { print!("{q}"); let _ = io::stdout().flush(); let mut s = String::new(); let _ = io::stdin().lock().read_line(&mut s); s.trim().trim_matches('"').to_string() }
/// Підписує застосунок для Android. Першого разу створює для нього окремий ключ.
fn android(f: &Path) -> Res<()> {
    let k = home().join("klats-android.key"); let b = fs::read(f).map_err(|e| e.to_string())?;
    if !k.exists() {
        println!("Ключа для Android у теці {} немає.\n\nЯкщо ви вже підписували Клац для Android, закрийте це вікно й збережіть туди klats-android.key із KeePass: з іншим ключем телефони не приймуть оновлення.\n", home().display());
        if ask("Щоб створити НОВИЙ ключ, напишіть слово новий і натисніть Enter: ").to_lowercase() != "новий" { return Err("ключ не створено".into()); }
        let t = apk::new()?; apk::read(&t)?; fs::create_dir_all(home()).and_then(|_| fs::write(&k, t)).map_err(|e| e.to_string())?;
        println!("\nКлюч створено: {}\nТАЄМНИЙ. Прикріпіть його до запису в KeePass, збережіть базу, потім видаліть файл. У чат і на GitHub не кладіть.\n", k.display());
    }
    let (key, cert) = apk::read(&fs::read_to_string(&k).map_err(|e| e.to_string())?)?; let s = apk::sign(&b, &key, &cert)?; let out = f.with_file_name("klats.apk"); fs::write(&out, s).map_err(|e| e.to_string())?;
    println!("Готово: {}\nВідбиток ключа (не таємний, його можна показати Claude): {}\n\nПотім видаліть ключ із диска: він лишається в KeePass.", out.display(), apk::print(&cert)); Ok(())
}
fn main() {
    #[cfg(windows)]
    { #[link(name = "kernel32")] extern "system" { fn SetConsoleOutputCP(c: u32) -> i32; fn SetConsoleCP(c: u32) -> i32; } unsafe { SetConsoleOutputCP(65001); SetConsoleCP(65001); } }
    println!("Підпис Клаца для Android\n");
    let f = std::env::args().nth(1).unwrap_or_else(|| ask("Перетягніть сюди klats-unsigned.apk і натисніть Enter: ")); let r = if f.to_lowercase().ends_with(".apk") { android(Path::new(&f)) } else { Err("потрібен файл klats-unsigned.apk".into()) };
    if let Err(e) = &r { println!("\nНе вийшло: {e}"); }
    ask("\nEnter, щоб закрити ");
    std::process::exit(r.is_err() as i32);
}

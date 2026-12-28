//! Ключ оновлень Клаца. Працює лише на ПК автора: створює ключ і підписує випуск.
//! Таємний ключ живе в KeePass, на диску лише на час підпису. Це звичайний файл без пароля: хто його має, той може випускати оновлення. Нікуди не надсилається.
mod apk;
use ed25519_compact::{KeyPair, Noise, PublicKey, SecretKey, Seed};
use ring::{digest, rand::{SecureRandom, SystemRandom}};
use std::{fs, io::{self, BufRead, Write}, path::{Path, PathBuf}};

type Res<T> = Result<T, String>;
const MARK: &str = "klats-key 1";
/// Відкритий ключ, вшитий у програму. Порожній, доки ключа ще немає.
const PUBLIC: &str = include_str!("../../../assets/update.pub").trim_ascii();

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(s: &str) -> Res<Vec<u8>> { if s.len() % 2 != 0 || !s.is_ascii() { return Err("файл ключа пошкоджено".into()); } (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).map_err(|_| "файл ключа пошкоджено".to_string())).collect() }
fn rnd<const N: usize>() -> [u8; N] { let mut b = [0; N]; SystemRandom::new().fill(&mut b).expect("випадкові числа"); b }
/// Текст файлу ключа: таємне зерно й відкритий ключ.
fn write(seed: &[u8; 32], public: &PublicKey) -> String { format!("{MARK}\n{}\n{}\n", hex(seed), hex(public.as_ref())) }
fn read(text: &str) -> Res<SecretKey> {
    let l: Vec<&str> = text.lines().map(str::trim).collect();
    if l.len() < 3 || l[0] != MARK { return Err("це не ключ Клаца".into()); }
    let k = KeyPair::from_seed(Seed::from_slice(&unhex(l[1])?).map_err(|_| "файл ключа пошкоджено")?);
    if hex(k.pk.as_ref()) != l[2] { return Err("файл ключа пошкоджено".into()); }
    Ok(k.sk)
}
/// Підписує опис випуску, лише якщо інсталятор поруч справді той самий.
fn sign(body: &str, exe: &[u8], k: &SecretKey) -> Res<String> {
    let body = body.replace('\r', "");
    let get = |n: &str| body.lines().find_map(|l| l.strip_prefix(n)?.strip_prefix(' ')).map(str::to_string);
    if body.lines().next() != Some("klats-update 1") || !body.ends_with('\n') || body.contains("\nsig ") { return Err("klats-setup.txt пошкоджено".into()); }
    if get("size") != Some(exe.len().to_string()) || get("sha256") != Some(hex(digest::digest(&digest::SHA256, exe).as_ref())) { return Err("klats-setup.exe не той, що описано в klats-setup.txt. Завантажте обидва файли з одного випуску".into()); }
    Ok(format!("{body}sig {}\n", hex(k.sign(&body, Some(Noise::new(rnd()))).as_ref())))
}

fn home() -> PathBuf { std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default().join("klats-key") }
fn ask(q: &str) -> String { print!("{q}"); let _ = io::stdout().flush(); let mut s = String::new(); let _ = io::stdin().lock().read_line(&mut s); s.trim().trim_matches('"').to_string() }
fn create() -> Res<()> {
    let f = home().join("klats-update.key");
    if !PUBLIC.is_empty() { return Err(format!("ключ Клаца вже створено раніше. Збережіть klats-update.key із KeePass у теку {}", home().display())); }
    if f.exists() { return Err(format!("ключ уже є: {}\nНовий створювати не треба: з ним старі версії перестали б оновлюватись", f.display())); }
    let seed = rnd::<32>();
    let k = KeyPair::from_seed(Seed::new(seed));
    let text = write(&seed, &k.pk);
    read(&text)?;
    fs::create_dir_all(home()).and_then(|_| fs::write(&f, text)).and_then(|_| fs::write(home().join("update.pub"), hex(k.pk.as_ref()) + "\n")).map_err(|e| e.to_string())?;
    println!("\nГотово. Тека: {}\n\n  klats-update.key  ТАЄМНИЙ. Прикріпіть до запису в KeePass, збережіть базу, потім видаліть файл.\n                    Нікому не давайте, у чат і на GitHub не кладіть.\n  update.pub        відкритий, його можна показувати. Він іде в програму.\n\nВідкритий ключ (його надішліть Claude в чат):\n{}\n\nБез файлу ключа оновлень більше не випустити.", home().display(), hex(k.pk.as_ref()));
    Ok(())
}
fn release(exe: &Path) -> Res<()> {
    let body = fs::read_to_string(exe.with_file_name("klats-setup.txt")).map_err(|_| "поруч має лежати klats-setup.txt з того самого випуску")?;
    let bytes = fs::read(exe).map_err(|e| e.to_string())?;
    println!("Підписую:\n\n{body}");
    let key = fs::read_to_string(home().join("klats-update.key")).map_err(|_| format!("немає ключа. Збережіть klats-update.key із KeePass у теку {}", home().display()))?;
    let key = read(&key)?;
    if !PUBLIC.is_empty() && hex(key.public_key().as_ref()) != PUBLIC { return Err("це інший ключ: встановлені програми його не приймуть".into()); }
    let s = sign(&body, &bytes, &key)?;
    let out = exe.with_file_name("klats-setup.sig");
    fs::write(&out, s).map_err(|e| e.to_string())?;
    println!("\nГотово: {}\nДодайте цей файл до випуску на GitHub і натисніть Publish release. Потім видаліть ключ із диска: він лишається в KeePass.", out.display());
    Ok(())
}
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
    println!("Ключ оновлень Клаца\n");
    let r = match std::env::args().nth(1) {
        Some(f) if f.to_lowercase().ends_with(".apk") => android(Path::new(&f)),
        Some(f) => release(Path::new(&f)),
        None if !home().join("klats-update.key").exists() => create(),
        None => { let f = ask("Ключ уже є. Щоб підписати випуск, перетягніть сюди klats-setup.exe або klats-unsigned.apk і натисніть Enter: "); if f.to_lowercase().ends_with(".apk") { android(Path::new(&f)) } else { release(Path::new(&f)) } }
    };
    if let Err(e) = &r { println!("\nНе вийшло: {e}"); }
    ask("\nEnter, щоб закрити ");
    std::process::exit(r.is_err() as i32);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_file_reads_back() {
        let seed = rnd::<32>();
        let k = KeyPair::from_seed(Seed::new(seed));
        let t = write(&seed, &k.pk);
        assert!(read(&t).unwrap() == k.sk);
        assert!(read("щось").is_err() && read(&t.replace(&hex(&seed), &hex(&rnd::<32>()))).is_err());
    }
    #[test]
    fn signs_only_the_described_file() {
        let k = KeyPair::from_seed(Seed::new(rnd()));
        let body = format!("klats-update 1\nversion 0.9.1\nsize 3\nsha256 {}\nuk Нове\n", hex(digest::digest(&digest::SHA256, b"exe").as_ref()));
        let s = sign(&body, b"exe", &k.sk).unwrap();
        let sig = unhex(s.lines().last().unwrap().strip_prefix("sig ").unwrap()).unwrap();
        k.pk.verify(&body, &ed25519_compact::Signature::from_slice(&sig).unwrap()).unwrap();
        assert!(sign(&body, b"eve", &k.sk).is_err() && sign(&s, b"exe", &k.sk).is_err());
    }
}

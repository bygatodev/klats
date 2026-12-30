//! Перевірка підпису APK за схемою v2, та сама, що в програмі «Підпис». Підписувати Клац не вміє: ключ є лише в автора.
use crate::Res;
use ring::{digest::{digest, SHA256}, signature::{UnparsedPublicKey, ECDSA_P256_SHA256_ASN1}};

const ECDSA: u32 = 0x0201;
const V2: u32 = 0x7109_871a;
const MAGIC: &[u8] = b"APK Sig Block 42";
/// Початок SubjectPublicKeyInfo для P-256, далі 65 байтів самого ключа.
const SPKI: [u8; 26] = [0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00];
fn broken() -> String { "broken".into() }

/// Відбиток сертифіката: за ним видно, що застосунок від того самого автора.
pub fn print(cert: &[u8]) -> String { crate::hash(cert) }
fn at(b: &[u8], i: usize) -> Res<u32> { b.get(i..i.saturating_add(4)).map(|x| u32::from_le_bytes(x.try_into().unwrap())).ok_or_else(broken) }
fn two(b: &[u8], i: usize) -> Res<usize> { b.get(i..i.saturating_add(2)).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize).ok_or_else(broken) }
/// Де в архіві починаються зміст і кінцевий запис.
fn ends(apk: &[u8]) -> Res<(usize, usize)> {
    if !apk.starts_with(b"PK\x03\x04") { return Err("not an apk".into()); }
    let end = (0..=apk.len().saturating_sub(22)).rev().take(65_558).find(|i| apk[*i..].starts_with(b"PK\x05\x06") && two(apk, i + 20).is_ok_and(|n| i + 22 + n == apk.len())).ok_or_else(broken)?;
    let dir = at(apk, end + 16)? as usize; if dir.checked_add(at(apk, end + 12)? as usize) != Some(end) { return Err(broken()); } Ok((dir, end))
}
/// Відбиток трьох частин файлу шматками по мегабайту.
fn whole(parts: [&[u8]; 3]) -> Vec<u8> {
    let v: Vec<Vec<u8>> = parts.iter().flat_map(|p| p.chunks(1 << 20)).map(|c| { let mut d = ring::digest::Context::new(&SHA256); d.update(&[0xa5]); d.update(&(c.len() as u32).to_le_bytes()); d.update(c); d.finish().as_ref().to_vec() }).collect();
    digest(&SHA256, &[&[0x5a][..], &(v.len() as u32).to_le_bytes(), &v.concat()].concat()).as_ref().to_vec()
}
/// Частина з довжиною попереду.
fn cut<'a>(b: &mut &'a [u8]) -> Res<&'a [u8]> { let n = at(b, 0)? as usize; let r = b.get(4..).and_then(|x| x.get(..n)).ok_or_else(broken)?; *b = &b[4 + n..]; Ok(r) }
/// Перевіряє підпис v2 і повертає сертифікат. Приймає лише те, що робить `sign`: один автор, ECDSA P-256 і SHA-256.
pub fn verify(apk: &[u8]) -> Res<Vec<u8>> {
    let no = || "unsigned".to_string(); let bad = || "bad signature".to_string();
    let (dir, end) = ends(apk)?; if dir < 32 || &apk[dir - 16..dir] != MAGIC { return Err(no()); }
    let long = |i: usize| apk.get(i..i + 8).map(|x| u64::from_le_bytes(x.try_into().unwrap())); let size = long(dir - 24).ok_or_else(broken)?;
    let from = usize::try_from(size).ok().and_then(|s| dir.checked_sub(s.checked_add(8)?)).ok_or_else(broken)?; if long(from) != Some(size) || size < 24 { return Err(broken()); }
    let (mut b, mut value) = (&apk[from + 8..dir - 24], None);
    while !b.is_empty() { let n = b.get(..8).map(|x| u64::from_le_bytes(x.try_into().unwrap())).and_then(|n| usize::try_from(n).ok()).ok_or_else(broken)?; let p = b.get(8..).and_then(|x| x.get(..n)).filter(|p| p.len() >= 4).ok_or_else(broken)?; if at(p, 0)? == V2 && value.replace(&p[4..]).is_some() { return Err(bad()); } b = &b[8 + n..]; }
    let mut v = value.ok_or_else(no)?; let mut all = cut(&mut v)?; let mut one = cut(&mut all)?; if !v.is_empty() || !all.is_empty() { return Err(bad()); }
    let (data, mut sigs, spki) = (cut(&mut one)?, cut(&mut one)?, cut(&mut one)?); let mut sig = cut(&mut sigs)?; if !sigs.is_empty() || at(sig, 0)? != ECDSA { return Err(bad()); } sig = &sig[4..]; let sig = cut(&mut sig)?;
    let key = spki.strip_prefix(&SPKI[..]).filter(|k| k.len() == 65).ok_or_else(bad)?; UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, key).verify(data, sig).map_err(|_| bad())?;
    let mut d = data; let (mut sums, mut certs) = (cut(&mut d)?, cut(&mut d)?); let (mut sum, cert) = (cut(&mut sums)?, cut(&mut certs)?); if !sums.is_empty() || !certs.is_empty() || at(sum, 0)? != ECDSA { return Err(bad()); } sum = &sum[4..]; let sum = cut(&mut sum)?;
    if !cert.windows(65).any(|w| w == key) { return Err(bad()); }
    let mut tail = apk[end..].to_vec(); tail[16..20].copy_from_slice(&(from as u32).to_le_bytes()); if whole([&apk[..from], &apk[dir..end], &tail]) != sum { return Err(bad()); } Ok(cert.to_vec())
}
#[cfg(test)]
mod tests {
    use super::*;
    use ring::{rand::SystemRandom, signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING as ALG}};
    /// Закрита частина (PKCS8) і сертифікат, за яким Android упізнає автора.
    pub struct Pair { pub key: Vec<u8>, pub cert: Vec<u8> }
    impl Pair {
        /// `author`: ім'я в сертифікаті, його видно кожному, хто гляне на підпис.
        pub fn new(author: &str) -> Res<Self> {
            let e = |e: rcgen::Error| e.to_string(); let k = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).map_err(e)?; let mut a = rcgen::CertificateParams::new(vec![]).map_err(e)?;
            a.distinguished_name = rcgen::DistinguishedName::new(); a.distinguished_name.push(rcgen::DnType::CommonName, author); a.not_before = rcgen::date_time_ymd(2025, 1, 1); a.not_after = rcgen::date_time_ymd(2099, 1, 1);
            let c = a.self_signed(&k).map_err(e)?; let p = Self { key: k.serialize_der(), cert: c.der().to_vec() }; p.open()?; Ok(p)
        }
        /// Ключ справний і сертифікат саме від нього.
        pub fn open(&self) -> Res<EcdsaKeyPair> {
            let k = EcdsaKeyPair::from_pkcs8(&ALG, &self.key, &SystemRandom::new()).map_err(|_| "файл ключа пошкоджено")?;
            if !self.cert.windows(65).any(|w| w == k.public_key().as_ref()) { return Err("файл ключа пошкоджено".into()); } Ok(k)
        }
    }
    fn lp(v: &[&[u8]]) -> Vec<u8> { let n: usize = v.iter().map(|b| b.len()).sum(); let mut o = (n as u32).to_le_bytes().to_vec(); for b in v { o.extend_from_slice(b); } o }
    /// Чи можна це підписувати: справжній APK, на якому ще немає жодного підпису.
    pub fn unsigned(apk: &[u8]) -> Res<()> {
        let (dir, end) = ends(apk)?; let signed = || Err("Цей APK уже підписано. Потрібен непідписаний, із «unsigned» у назві.".to_string());
        if dir >= 16 && &apk[dir - 16..dir] == MAGIC { return signed(); }
        let (mut i, mut app) = (dir, false);
        while i < end {
            if apk.get(i..i + 4) != Some(b"PK\x01\x02") { return Err(broken()); } let n = two(apk, i + 28)?; let name = apk.get(i + 46..i + 46 + n).ok_or_else(broken)?.to_ascii_uppercase();
            // Стара схема v1: підпис лежить звичайним файлом усередині.
            if name.starts_with(b"META-INF/") && [&b".RSA"[..], b".DSA", b".EC"].iter().any(|e| name.ends_with(e)) { return signed(); }
            app |= name == b"ANDROIDMANIFEST.XML"; i += 46 + n + two(apk, i + 30)? + two(apk, i + 32)?;
        }
        if i != end { return Err(broken()); } if app { Ok(()) } else { Err("це не APK".into()) }
    }
    pub fn sign(apk: &[u8], p: &Pair) -> Res<Vec<u8>> {
        unsigned(apk)?; let (k, (dir, end)) = (p.open()?, ends(apk)?);
        let top = whole([&apk[..dir], &apk[dir..end], &apk[end..]]); let alg = ECDSA.to_le_bytes();
        let data = [lp(&[&lp(&[&alg, &lp(&[&top])])]), lp(&[&lp(&[&p.cert])]), lp(&[])].concat();
        let sig = k.sign(&SystemRandom::new(), &data).map_err(|_| "не вдалося підписати")?; let spki = [&SPKI[..], k.public_key().as_ref()].concat();
        let signer = lp(&[&lp(&[&data]), &lp(&[&lp(&[&alg, &lp(&[sig.as_ref()])])]), &lp(&[&spki])]); let value = lp(&[&signer]);
        let pair = [&(value.len() as u64 + 4).to_le_bytes()[..], &V2.to_le_bytes(), &value].concat(); let size = (pair.len() as u64 + 24).to_le_bytes();
        let block = [&size[..], &pair, &size, MAGIC].concat(); let mut tail = apk[end..].to_vec(); tail[16..20].copy_from_slice(&((dir + block.len()) as u32).to_le_bytes());
        let out = [&apk[..dir], &block, &apk[dir..end], &tail].concat();
        // Не віддаємо файла, якого самі не прийняли б.
        if verify(&out)? != p.cert { return Err("підпис не пройшов перевірки".into()); } Ok(out)
    }
    /// Найменший APK: один порожній файл.
    pub fn tiny(name: &str) -> Vec<u8> {
        let n = (name.len() as u16).to_le_bytes(); let mut z = b"PK\x03\x04".to_vec(); z.extend([0; 22]); z.extend(n); z.extend([0, 0]); z.extend(name.bytes()); let d = z.len() as u32;
        let mut c = b"PK\x01\x02".to_vec(); c.extend([0; 24]); c.extend(n); c.extend([0; 16]); c.extend(name.bytes()); let l = c.len() as u32; z.extend(c); z.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0"); z.extend(l.to_le_bytes()); z.extend(d.to_le_bytes()); z.extend([0, 0]); z
    }
    #[test]
    fn signs_once() {
        let (z, p) = (tiny("AndroidManifest.xml"), Pair::new("Proba").unwrap()); let s = sign(&z, &p).unwrap(); assert_eq!(verify(&s).unwrap(), p.cert); assert_eq!(print(&p.cert).len(), 64);
        assert!(sign(&s, &p).unwrap_err().contains("уже підписано") && sign(&tiny("META-INF/CERT.RSA"), &p).unwrap_err().contains("уже підписано")); assert!(verify(&z).unwrap_err().contains("unsigned"));
        assert!(sign(b"xxxx", &p).is_err() && sign(b"", &p).is_err() && sign(&z[..z.len() - 1], &p).is_err() && sign(&tiny("readme.txt"), &p).is_err());
        assert!(sign(&z, &Pair { key: p.key.clone(), cert: Pair::new("Proba").unwrap().cert }).is_err());
    }
    /// Жоден змінений байт і жоден обрізаний файл не проходять, і нічого не падає.
    #[test]
    fn no_byte_can_change() {
        let s = sign(&tiny("AndroidManifest.xml"), &Pair::new("Proba").unwrap()).unwrap(); for i in 0..s.len() { for x in [1, 0x80, 0xff] { let mut b = s.clone(); b[i] ^= x; assert!(verify(&b).is_err(), "байт {i}"); let _ = unsigned(&b); } assert!(verify(&s[..i]).is_err()); }
    }
}

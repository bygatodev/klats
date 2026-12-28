//! Підпис APK за схемою v2 (Android 7 і новіші): без Java й Android SDK.
use crate::{hex, unhex, Res};
use ring::{digest::{digest, SHA256}, rand::SystemRandom, signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING as ALG}};
const MARK: &str = "klats-android 1";
const ECDSA: u32 = 0x0201;
/// Новий ключ: закрита частина й сертифікат, за яким Android упізнає автора.
pub fn new() -> Res<String> {
    let e = |e: rcgen::Error| e.to_string(); let k = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).map_err(e)?; let mut a = rcgen::CertificateParams::new(vec![]).map_err(e)?;
    a.distinguished_name = rcgen::DistinguishedName::new(); a.distinguished_name.push(rcgen::DnType::CommonName, "gato"); a.not_before = rcgen::date_time_ymd(2025, 1, 1); a.not_after = rcgen::date_time_ymd(2099, 1, 1);
    let c = a.self_signed(&k).map_err(e)?; Ok(format!("{MARK}\n{}\n{}\n", hex(&k.serialize_der()), hex(c.der())))
}
pub fn read(t: &str) -> Res<(EcdsaKeyPair, Vec<u8>)> {
    let l: Vec<&str> = t.lines().map(str::trim).collect(); if l.len() < 3 || l[0] != MARK { return Err("це не ключ Android для Клаца".into()); }
    let (k, c) = (unhex(l[1])?, unhex(l[2])?); let k = EcdsaKeyPair::from_pkcs8(&ALG, &k, &SystemRandom::new()).map_err(|_| "файл ключа пошкоджено")?;
    if !c.windows(65).any(|w| w == k.public_key().as_ref()) { return Err("файл ключа пошкоджено".into()); } Ok((k, c))
}
/// Відбиток сертифіката: за ним видно, що оновлення від того самого автора.
pub fn print(c: &[u8]) -> String { hex(digest(&SHA256, c).as_ref()) }
fn lp(v: &[&[u8]]) -> Vec<u8> { let n: usize = v.iter().map(|b| b.len()).sum(); let mut o = (n as u32).to_le_bytes().to_vec(); for b in v { o.extend_from_slice(b); } o }
fn at(b: &[u8], i: usize) -> Res<u32> { b.get(i..i + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap())).ok_or_else(|| "APK пошкоджено".into()) }
pub fn sign(apk: &[u8], k: &EcdsaKeyPair, cert: &[u8]) -> Res<Vec<u8>> {
    if !apk.starts_with(b"PK\x03\x04") { return Err("це не APK".into()); }
    let end = (0..=apk.len().saturating_sub(22)).rev().take(65_558).find(|i| apk[*i..].starts_with(b"PK\x05\x06") && apk.get(i + 20..i + 22).is_some_and(|n| i + 22 + u16::from_le_bytes([n[0], n[1]]) as usize == apk.len())).ok_or("APK пошкоджено")?;
    let dir = at(apk, end + 16)? as usize; if dir + at(apk, end + 12)? as usize != end { return Err("APK пошкоджено".into()); }
    if dir >= 16 && &apk[dir - 16..dir] == b"APK Sig Block 42" { return Err("цей APK уже підписано. Потрібен klats-unsigned.apk".into()); }
    // Відбиток трьох частин файлу шматками по мегабайту.
    let parts: Vec<Vec<u8>> = [&apk[..dir], &apk[dir..end], &apk[end..]].iter().flat_map(|p| p.chunks(1 << 20)).map(|c| digest(&SHA256, &[&[0xa5][..], &(c.len() as u32).to_le_bytes(), c].concat()).as_ref().to_vec()).collect();
    let top = digest(&SHA256, &[&[0x5a][..], &(parts.len() as u32).to_le_bytes(), &parts.concat()].concat()); let alg = ECDSA.to_le_bytes();
    let data = [lp(&[&lp(&[&alg, &lp(&[top.as_ref()])])]), lp(&[&lp(&[cert])]), lp(&[])].concat();
    let sig = k.sign(&SystemRandom::new(), &data).map_err(|_| "не вдалося підписати")?;
    // Відкритий ключ P-256 у вигляді SubjectPublicKeyInfo.
    let spki = [&[0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00][..], k.public_key().as_ref()].concat();
    let signer = lp(&[&lp(&[&data]), &lp(&[&lp(&[&alg, &lp(&[sig.as_ref()])])]), &lp(&[&spki])]); let value = lp(&[&signer]);
    let pair = [&(value.len() as u64 + 4).to_le_bytes()[..], &0x7109_871a_u32.to_le_bytes(), &value].concat(); let size = (pair.len() as u64 + 24).to_le_bytes();
    let block = [&size[..], &pair, &size, b"APK Sig Block 42"].concat(); let mut tail = apk[end..].to_vec(); tail[16..20].copy_from_slice(&((dir + block.len()) as u32).to_le_bytes());
    Ok([&apk[..dir], &block, &apk[dir..end], &tail].concat())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signs_once() {
        let t = new().unwrap(); let (k, c) = read(&t).unwrap(); assert!(read("щось").is_err() && print(&c).len() == 64); assert!(read(&t.replace(t.lines().nth(2).unwrap(), "3000")).is_err());
        // Найменший ZIP: один порожній файл.
        let mut z = b"PK\x03\x04".to_vec(); z.extend([0; 22]); z.extend([1, 0, 0, 0]); z.push(b'a'); let d = z.len() as u32; let mut cd = b"PK\x01\x02".to_vec(); cd.extend([0; 24]); cd.extend([1, 0]); cd.extend([0; 16]); cd.push(b'a'); let n = cd.len() as u32; z.extend(cd); z.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0"); z.extend(n.to_le_bytes()); z.extend(d.to_le_bytes()); z.extend([0, 0]);
        let s = sign(&z, &k, &c).unwrap(); assert!(s.len() > z.len() && s.starts_with(&z[..d as usize])); assert!(sign(&s, &k, &c).unwrap_err().contains("уже підписано")); assert!(sign(b"xxxx", &k, &c).is_err() && sign(&z[..z.len() - 1], &k, &c).is_err());
    }
}

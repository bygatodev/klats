//! Збирає вивід консолі в текст: кодування, кольори ANSI, рядки поступу з \r, приховані паролі.
const HEAD: usize = 1 << 20;
const TAIL: usize = 4 << 20;
#[derive(Default)]
pub struct Screen { head: String, tail: String, cut: usize, part: Vec<u8>, pub secrets: Vec<String>, pub version: u64 }
impl Screen {
    pub fn new(secrets: Vec<String>) -> Self { let mut s: Vec<String> = secrets.into_iter().filter(|s| s.chars().count() >= 3).collect(); s.sort_by_key(|s| std::cmp::Reverse(s.len())); Self { secrets: s, ..Default::default() } }
    pub fn feed(&mut self, b: &[u8]) {
        self.version += 1;
        for l in b.split_inclusive(|c| *c == b'\n') {
            self.part.extend_from_slice(l);
            if l.ends_with(b"\n") || self.part.len() > 1 << 16 {
                let nl = self.part.ends_with(b"\n");
                let p = std::mem::take(&mut self.part);
                let mut s = self.line(&p); if nl { s.push('\n'); }
                self.push(&s);
            }
        }
    }
    pub fn add(&mut self, s: &str) { self.flush(); self.version += 1; if !self.tail.is_empty() && !self.tail.ends_with('\n') || self.tail.is_empty() && !self.head.is_empty() && !self.head.ends_with('\n') { self.push("\n"); } self.push(s); }
    pub fn flush(&mut self) { if !self.part.is_empty() { self.version += 1; let p = std::mem::take(&mut self.part); let s = self.line(&p); self.push(&s); } }
    fn push(&mut self, s: &str) {
        if self.tail.is_empty() && self.head.len() + s.len() <= HEAD { self.head += s; return; }
        self.tail += s;
        if self.tail.len() > TAIL * 2 { let k = bound(&self.tail, self.tail.len() - TAIL); self.cut += k; self.tail.drain(..k); }
    }
    fn line(&self, b: &[u8]) -> String { let mut s = clean(&decode(b)); for k in &self.secrets { if s.contains(k.as_str()) { s = s.replace(k.as_str(), "•••••"); } } s }
    /// Відповідь, яку не можна показувати, навіть коли програма її повторить.
    pub fn hide(&mut self, s: &str) { if s.chars().count() > 3 { self.secrets.push(s.into()); } }
    pub fn text(&self) -> String {
        let mut o = self.head.clone();
        if self.cut > 0 { o += &crate::lang::tf("\n[… пропущено {} КБ …]\n", &[&(self.cut / 1024)]); }
        o += &self.tail; if !self.part.is_empty() { o += &self.line(&self.part); } o
    }
    /// Кінець виводу для вікна.
    pub fn end(&self, n: usize) -> (bool, String) { let a = if self.tail.len() >= n { self.tail.clone() } else { format!("{}{}", self.head, self.tail) }; let k = bound(&a, a.len().saturating_sub(n)); let k = if k > 0 { a[k..].find('\n').map_or(k, |i| k + i + 1) } else { 0 }; let mut o = a[k..].to_string(); if !self.part.is_empty() { o += &self.line(&self.part); } (k > 0 || self.cut > 0, o) }
}
fn bound(s: &str, mut i: usize) -> usize { while i < s.len() && !s.is_char_boundary(i) { i += 1; } i }
/// Скорочує довгий текст, лишаючи початок і кінець.
pub fn squeeze(s: &str, n: usize) -> (bool, String) {
    if s.len() <= n * 2 { return (false, s.into()); }
    let (mut a, b) = (n, bound(s, s.len() - n)); while !s.is_char_boundary(a) { a -= 1; }
    (true, crate::lang::tf("{}\n[… пропущено {} КБ, повний текст у файлі .log …]\n{}", &[&&s[..a], &((b - a) / 1024), &&s[b..]]))
}
fn decode(b: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(b) { return s.into(); }
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Globalization::*;
        let n = MultiByteToWideChar(CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, None);
        if n > 0 { let mut w = vec![0u16; n as usize]; MultiByteToWideChar(CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, Some(&mut w)); return String::from_utf16_lossy(&w); }
    }
    String::from_utf8_lossy(b).into_owned()
}
fn clean(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut it = s.trim_end_matches(['\r', '\n']).chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\u{1b}' => match it.next() {
                Some('[') => { for c in it.by_ref() { if ('@'..='~').contains(&c) { break; } } }
                Some(']') => { while let Some(c) = it.next() { if c == '\u{7}' { break; } if c == '\u{1b}' { it.next(); break; } } }
                Some('(' | ')') => { it.next(); }
                _ => {}
            },
            '\r' => o.clear(),
            '\u{8}' => { o.pop(); }
            '\t' => o.push(c),
            '\u{feff}' => {}
            c if c.is_control() => {}
            c => o.push(c),
        }
    }
    o
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines() {
        let mut s = Screen::new(vec!["parol".into(), "ab".into()]);
        s.feed("\u{1b}[32mгаразд\u{1b}[0m\r\n10%\r50%\r100%\nпароль parol\nчек".as_bytes());
        assert_eq!(s.text(), "гаразд\n100%\nпароль •••••\nчек");
        let b = "ї".as_bytes(); let mut s = Screen::default(); s.feed(&b[..1]); s.feed(&b[1..]); s.feed(b"\n"); assert_eq!(s.text(), "ї\n");
        s.feed(b"x"); s.add("y"); assert_eq!(s.text(), "ї\nx\ny");
        let mut s = Screen::default(); for i in 0..900_000 { s.feed(format!("рядок {i}\n").as_bytes()); }
        assert!(s.text().len() < HEAD + TAIL * 2 + 100 && s.text().ends_with("899999\n")); let e = s.end(100); assert!(e.0 && e.1.starts_with("рядок"));
        assert!(squeeze(&"ї".repeat(100), 31).0);
    }
}

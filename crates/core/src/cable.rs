//! Що під'єднано кабелем: плати ESP, STM, Arduino, програматори, телефони й усе, що має послідовний порт.
//! Лише читає список USB із системи. Серійних номерів не показує.
use crate::lang::tr;

#[derive(Clone, Debug, PartialEq)]
pub struct Gadget { pub name: String, pub port: String, /// VID:PID, як їх пишуть у документації.
    pub id: String, pub what: &'static str }

/// Що це за пристрій. None: миша, клавіатура та інше, що Клацу не цікаве.
fn kind(vid: u16, pid: u16) -> Option<&'static str> {
    Some(match (vid, pid) {
        (0x303A, _) => "ESP32, власний USB",
        (0x10C4, 0xEA60..=0xEA71) => "Плата з мостом CP210x, часто ESP32",
        (0x1A86, 0x5512 | 0x5523 | 0x7522 | 0x7523 | 0x55D2..=0x55DF) => "Плата з мостом CH340, часто ESP або Arduino",
        (0x0403, 0x6001 | 0x6010 | 0x6011 | 0x6014 | 0x6015) => "Плата або перехідник FTDI",
        (0x067B, 0x2303 | 0x23A0..=0x23F3) => "Перехідник Prolific",
        (0x0483, 0xDF11) => "STM32 у режимі прошивання (DFU)",
        (0x0483, 0x3744 | 0x3748 | 0x374A..=0x3757) => "Програматор ST-Link",
        (0x0483, 0x5740) => "STM32, власний USB",
        (0x28E9, _) => "Плата GD32",
        (0x2341 | 0x2A03, _) => "Arduino",
        (0x2E8A, 0x0003 | 0x000F) => "Raspberry Pi Pico у режимі прошивання",
        (0x2E8A, _) => "Raspberry Pi Pico",
        (0x239A | 0x2886, _) => "Плата для розробки",
        (0x16C0, 0x0483 | 0x0478) => "Teensy",
        (0x1366, _) => "Програматор J-Link",
        (0x0D28, _) => "Програматор DAPLink",
        (0x05C6, 0x9008) => "Qualcomm у режимі прошивання (EDL)",
        (0x0E8D, 0x0003 | 0x2000 | 0x2001) => "MediaTek у режимі прошивання",
        (0x18D1, _) => "Телефон або планшет Android",
        (0x04E8, 0x6860..=0x6866) | (0x2717, 0xFF08..=0xFF88) | (0x22B8, 0x2E00..=0x2EFF) | (0x2A70, _) | (0x22D9, 0x2764..=0x276F) => "Телефон або планшет Android",
        (0x05AC, 0x1290..=0x12AF) => "iPhone або iPad",
        (0x1D6B, 0x0104) => "Роутер або плата з Linux",
        _ => return None,
    })
}
/// Windows називає пристрої без власного драйвера мовою системи. Такі назви знаємо напам'ять і показуємо мовою Клаца.
pub(crate) const GENERIC: [&[&str]; 2] = [&["устройство с последовательным интерфейсом", "последовательное устройство", "пристрій із послідовним", "послідовний пристрій", "usb serial device"], &["составное usb", "составное устройство", "складений", "usb composite device"]];
fn plain(name: &str) -> Option<&'static str> {
    let l = name.to_lowercase(); let i = GENERIC.iter().position(|g| g.iter().any(|x| l.starts_with(x)))?;
    Some(["Послідовний порт USB", "Складений пристрій USB"][i])
}
struct Raw { vid: u16, pid: u16, name: String, port: String, own: String }
/// Складений пристрій система показує кількома рядками: якщо є порт, рядки без порту зайві.
fn tidy(v: Vec<Raw>) -> Vec<Gadget> {
    let mut o: Vec<Gadget> = vec![];
    for r in &v {
        let what = match kind(r.vid, r.pid) { Some(k) => k, None if !r.port.is_empty() => "Пристрій із послідовним портом", None => continue };
        if r.port.is_empty() && v.iter().any(|x| (x.vid, x.pid) == (r.vid, r.pid) && !x.port.is_empty()) { continue; }
        // Назва, яку пристрій каже про себе сам, корисніша за загальну назву драйвера.
        let name = match plain(&r.name) { Some(p) => v.iter().find(|x| (x.vid, x.pid) == (r.vid, r.pid) && !x.own.is_empty()).map_or_else(|| tr(p).to_string(), |x| x.own.clone()), None => r.name.clone() };
        let g = Gadget { name, port: r.port.clone(), id: format!("{:04X}:{:04X}", r.vid, r.pid), what };
        if !o.iter().any(|x| x.id == g.id && x.port == g.port) { o.push(g); }
    }
    o.sort_by(|a, b| (a.port.is_empty(), a.port.len(), &a.port, &a.id).cmp(&(b.port.is_empty(), b.port.len(), &b.port, &b.id))); o
}
pub fn list() -> Vec<Gadget> { tidy(raw()) }
/// Рядки для Claude.
pub fn report() -> String { list().iter().map(|g| format!("- {}{} ({}, USB {})", if g.port.is_empty() { String::new() } else { format!("{}: ", g.port) }, tr(g.what), g.name, g.id)).collect::<Vec<_>>().join("\n") }
#[allow(dead_code)]
fn ids(s: &str) -> Option<(u16, u16)> { let u = s.to_uppercase(); let g = |k: &str| u.split(k).nth(1).and_then(|x| u16::from_str_radix(x.get(..4)?, 16).ok()); Some((g("VID_")?, g("PID_")?)) }

/// Рядок «product» із самого пристрою.
#[cfg(windows)]
fn own(id: &str) -> String {
    use windows::{core::HSTRING, Win32::Devices::{DeviceAndDriverInstallation::*, Properties::DEVPKEY_Device_BusReportedDeviceDesc}};
    let (mut n, mut t, mut b) = (0u32, Default::default(), [0u8; 512]); let mut len = b.len() as u32;
    unsafe {
        if CM_Locate_DevNodeW(&mut n, &HSTRING::from(id), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS || CM_Get_DevNode_PropertyW(n, &DEVPKEY_Device_BusReportedDeviceDesc, &mut t, Some(b.as_mut_ptr()), &mut len, 0) != CR_SUCCESS { return String::new(); }
    }
    String::from_utf16_lossy(&b[..(len as usize).min(b.len())].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).trim_matches(['\0', ' ']).to_string()
}
#[cfg(windows)]
fn raw() -> Vec<Raw> {
    use windows::{core::HSTRING, Win32::Devices::DeviceAndDriverInstallation::*};
    use winreg::{enums::*, RegKey};
    let root = RegKey::predef(HKEY_LOCAL_MACHINE); let mut v = vec![];
    // Мости FTDI мають власну гілку.
    for e in ["USB", "FTDIBUS"] {
        let (f, flags) = (HSTRING::from(e), CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT);
        let mut n = 0u32; if unsafe { CM_Get_Device_ID_List_SizeW(&mut n, &f, flags) } != CR_SUCCESS || n < 2 { continue; }
        // Запас: поки питаємо, могли під'єднати ще щось.
        let mut b = vec![0u16; n as usize + 2048]; if unsafe { CM_Get_Device_ID_ListW(&f, &mut b, flags) } != CR_SUCCESS { continue; }
        for id in b.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy) {
            let Some((vid, pid)) = ids(&id) else { continue };
            let Ok(k) = root.open_subkey_with_flags(format!(r"SYSTEM\CurrentControlSet\Enum\{id}"), KEY_READ) else { continue };
            let s = |n: &str| k.get_value::<String, _>(n).unwrap_or_default();
            // DeviceDesc має вигляд «@oem5.inf,%name%;Справжня назва».
            let name = { let f = s("FriendlyName"); if f.is_empty() { s("DeviceDesc") } else { f } }; let name = name.rsplit(';').next().unwrap_or("").trim().to_string();
            let port = k.open_subkey("Device Parameters").and_then(|p| p.get_value::<String, _>("PortName")).unwrap_or_default();
            v.push(Raw { vid, pid, name: name.strip_suffix(&format!(" ({port})")).unwrap_or(&name).into(), port: if port.starts_with("COM") { port } else { String::new() }, own: if id.contains("&MI_") { String::new() } else { own(&id) } });
        }
    }
    v
}
#[cfg(not(windows))]
fn raw() -> Vec<Raw> { scan(std::path::Path::new("/sys")) }
#[cfg(not(windows))]
fn scan(sys: &std::path::Path) -> Vec<Raw> {
    let read = |p: std::path::PathBuf| std::fs::read_to_string(p).map(|s| s.trim().to_string()).unwrap_or_default();
    let usb = |d: &std::path::Path| Some((u16::from_str_radix(&read(d.join("idVendor")), 16).ok()?, u16::from_str_radix(&read(d.join("idProduct")), 16).ok()?, { let p = read(d.join("product")); if p.is_empty() { read(d.join("manufacturer")) } else { p } }));
    let mut v = vec![];
    for e in std::fs::read_dir(sys.join("class/tty")).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned(); if !n.starts_with("ttyUSB") && !n.starts_with("ttyACM") { continue; }
        let Ok(d) = std::fs::canonicalize(e.path().join("device")) else { continue };
        if let Some((vid, pid, name)) = d.ancestors().find_map(usb) { v.push(Raw { vid, pid, name, port: format!("/dev/{n}"), own: String::new() }); }
    }
    for e in std::fs::read_dir(sys.join("bus/usb/devices")).into_iter().flatten().flatten() { if let Some((vid, pid, name)) = usb(&e.path()) { v.push(Raw { vid, pid, name, port: String::new(), own: String::new() }); } }
    v
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_and_merged() {
        assert_eq!(ids(r"USB\VID_303A&PID_1001&MI_00\6&1a2b&0&0000"), Some((0x303A, 0x1001))); assert_eq!(ids(r"FTDIBUS\VID_0403+PID_6001+A50285BIA\0000"), Some((0x0403, 0x6001))); assert_eq!(ids(r"USB\ROOT_HUB30\4&1"), None);
        let r = |vid, pid, name: &str, port: &str| Raw { vid, pid, name: name.into(), port: port.into(), own: String::new() };
        let v = tidy(vec![r(0x303A, 0x1001, "USB Composite Device", ""), r(0x303A, 0x1001, "USB Serial Device", "COM12"), r(0x046D, 0xC52B, "Mouse", ""), r(0x0483, 0x3748, "STM32 STLink", ""), r(0x1A86, 0x7523, "USB-SERIAL CH340", "COM5"), r(0x1234, 0x5678, "Щось", "COM7")]);
        assert_eq!(v.iter().map(|g| (g.port.as_str(), g.id.as_str())).collect::<Vec<_>>(), [("COM5", "1A86:7523"), ("COM7", "1234:5678"), ("COM12", "303A:1001"), ("", "0483:3748")]);
        assert!(v[3].what.contains("ST-Link") && v[1].what.contains("послідовним"));
        let v = tidy(vec![Raw { own: "USB Gadget".into(), ..r(0x1D6B, 0x0104, "Составное USB устройство", "") }, r(0x1D6B, 0x0104, "Устройство с последовательным интерфейсом USB", "COM15"), r(0x1234, 1, "USB Serial Device", "COM16")]);
        assert_eq!((v.len(), v[0].name.as_str(), v[0].what), (2, "USB Gadget", "Роутер або плата з Linux")); assert!(v[1].name == tr("Послідовний порт USB"));
    }
    #[cfg(unix)]
    #[test]
    fn reads_sysfs() {
        let d = std::env::temp_dir().join(format!("pk-{}", crate::random().unwrap())); let u = d.join("devices/usb1/1-2"); let t = u.join("1-2:1.0/ttyUSB0/tty/ttyUSB0");
        std::fs::create_dir_all(&t).unwrap(); for (f, s) in [("idVendor", "10c4\n"), ("idProduct", "ea60\n"), ("product", "CP2102 USB to UART\n")] { std::fs::write(u.join(f), s).unwrap(); }
        let ln = |a: &std::path::Path, b: std::path::PathBuf| { std::fs::create_dir_all(b.parent().unwrap()).unwrap(); std::os::unix::fs::symlink(a, b).unwrap(); };
        ln(&u.join("1-2:1.0/ttyUSB0"), t.join("device")); ln(&t, d.join("class/tty/ttyUSB0")); ln(&u, d.join("bus/usb/devices/1-2"));
        let v = tidy(scan(&d)); assert_eq!((v.len(), v[0].port.as_str(), v[0].name.as_str()), (1, "/dev/ttyUSB0", "CP2102 USB to UART")); let _ = std::fs::remove_dir_all(d);
    }
}

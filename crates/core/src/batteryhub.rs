//! BatteryHub (v3.1) device batteries, read from Smooth's tray icons.
//!
//! BatteryHub Taskbar (`batteryhub-taskbar.exe`) draws one notification-area icon per device when
//! it cannot host its strip on Explorer's taskbar — which is the usual case while Smooth replaces
//! the taskbar. Each icon's tooltip is `"{name}: {level}%"` with an optional state in parentheses
//! (`charging`, `full`, `asleep`, …), matching `tip_of` in BatteryHub's `src/bin/taskbar.rs`.
//!
//! Identification: `pin_key` stem `batteryhub-taskbar` (or older `batteryhub`), or the window
//! class `BatteryHub.Taskbar.Main`. Widget-space tips (`BatteryHub widget N/M`) and the empty
//! placeholder tip are ignored.

use std::fmt;

/// Kind of wireless device, aligned with BatteryHub's `DeviceKind` glyphs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Phone,
    Mouse,
    Headphones,
    Keyboard,
    Gamepad,
    Microphone,
    Speaker,
    Other,
}

impl Kind {
    /// Segoe Fluent / MDL2 glyph (same code points BatteryHub uses).
    pub fn glyph(self) -> char {
        match self {
            Kind::Phone => '\u{E8EA}',
            Kind::Mouse => '\u{E962}',
            Kind::Headphones => '\u{E7F6}',
            Kind::Keyboard => '\u{E765}',
            Kind::Gamepad => '\u{E7FC}',
            Kind::Microphone => '\u{E720}',
            Kind::Speaker => '\u{E7F5}',
            Kind::Other => '\u{E83F}',
        }
    }
}

/// One connected device as shown on the bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub percent: u8,
    pub kind: Kind,
    pub charging: bool,
    pub full: bool,
    pub asleep: bool,
    /// Raw tray tooltip, for the hover bubble.
    pub tip: String,
}

impl Device {
    /// One line for a hover tip: `"Phone: 80% (charging)"`.
    pub fn line(&self) -> String {
        let mut s = format!("{}: {}%", self.name, self.percent);
        if self.asleep {
            s.push_str(" (asleep)");
        } else if self.full {
            s.push_str(" (full)");
        } else if self.charging {
            s.push_str(" (charging)");
        }
        s
    }
}

impl fmt::Display for Device {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.line())
    }
}

/// Enough of a tray icon to recognise BatteryHub and parse its tip.
#[derive(Clone, Copy, Debug)]
pub struct TrayHint<'a> {
    pub pin_key: &'a str,
    pub tip: &'a str,
    pub hidden: bool,
}

/// Whether this tray icon belongs to BatteryHub Taskbar.
pub fn is_batteryhub(pin_key: &str) -> bool {
    let key = pin_key.to_ascii_lowercase();
    key.starts_with("app:batteryhub-taskbar:") || key.starts_with("app:batteryhub:") || key.starts_with("class:batteryhub.taskbar.main:")
}

/// Devices from BatteryHub tray icons, in tray order. Skips hidden icons and non-device tips.
pub fn devices_from_tray<'a, I>(icons: I) -> Vec<Device>
where
    I: IntoIterator<Item = TrayHint<'a>>,
{
    icons.into_iter().filter(|i| !i.hidden && is_batteryhub(i.pin_key)).filter_map(|i| parse_tip(i.tip)).collect()
}

/// Parse a BatteryHub device tooltip into a [`Device`].
///
/// Accepts `Name: 80%`, `Name: 80% (charging)`, full-width `%`, and a trailing state in any
/// language (looks for known English tokens and common charging markers). Returns `None` for
/// placeholder / widget tips and tips without a battery percent.
pub fn parse_tip(tip: &str) -> Option<Device> {
    let tip = tip.trim();
    if tip.is_empty() || is_placeholder(tip) {
        return None;
    }
    let (name, rest) = tip.split_once(':')?;
    let name = name.trim();
    if name.is_empty() || name.eq_ignore_ascii_case("batteryhub") {
        return None;
    }
    let rest = rest.trim();
    let (percent, after) = take_percent(rest)?;
    let after = after.trim();
    // Full Unicode lowercasing: BatteryHub localises "(charging)" / "(full)" / …
    let lower = after.to_lowercase();
    let charging = looks_charging(&lower);
    let full = looks_full(&lower);
    let asleep = looks_asleep(&lower);
    Some(Device { name: name.to_owned(), percent, kind: kind_of(name), charging: charging && !full, full, asleep, tip: tip.to_owned() })
}

fn is_placeholder(tip: &str) -> bool {
    let t = tip.trim();
    let lower = t.to_ascii_lowercase();
    lower.starts_with("batteryhub widget") || lower.starts_with("batteryhub: no devices") || lower == "batteryhub"
}

/// First `0..=100` percent in `s`, and the text after the `%` sign.
fn take_percent(s: &str) -> Option<(u8, &str)> {
    // Prefer a digit run immediately before `%` / `％`.
    for (at, sign) in s.match_indices(['%', '％']) {
        let before = s[..at].trim_end();
        let start = before.rfind(|c: char| !c.is_ascii_digit()).map(|i| i + 1).unwrap_or(0);
        let digits = &before[start..];
        if digits.is_empty() {
            continue;
        }
        let n: u32 = digits.parse().ok()?;
        if n > 100 {
            continue;
        }
        return Some((n as u8, &s[at + sign.len()..]));
    }
    None
}

fn looks_charging(lower: &str) -> bool {
    lower.contains("charging")
        || lower.contains('⚡')
        || lower.contains("зарядк") // Russian: зарядка / заряжается
        || lower.contains("auflad")
        || lower.contains("charge")
}

fn looks_full(lower: &str) -> bool {
    lower.contains("full") || lower.contains("полностью") || lower.contains("geladen")
}

fn looks_asleep(lower: &str) -> bool {
    lower.contains("asleep") || lower.contains("sleep") || lower.contains("сон") || lower.contains("schla")
}

/// Guess the device kind from its display name (BatteryHub tips do not carry the kind).
pub fn kind_of(name: &str) -> Kind {
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    // Headphones before phone: "headphones" contains "phone".
    if has(&["headset", "headphone", "earbuds", "earbud", "airpods", "buds", "arctis", "cloud ii", "cloud 2", "наушник", "гарнитур"]) {
        Kind::Headphones
    } else if has(&["iphone", "pixel", "galaxy", "android", "телефон", "смартфон"]) || word(&n, "phone") {
        Kind::Phone
    } else if has(&["mouse", "deathadder", "viper", "basilisk", "orochi", "g502", "g305", "g703", "g pro", "g-pro", "pro x superlight", "пульсар", "мышь", "мышка"]) {
        Kind::Mouse
    } else if has(&["keyboard", "keychron", "blackwidow", "apex", "g915", "клавиатур"]) {
        Kind::Keyboard
    } else if has(&["controller", "gamepad", "dualsense", "dualshock", "xbox", "геймпад", "контроллер", "джойстик"]) {
        Kind::Gamepad
    } else if has(&["microphone", "микрофон"]) || word(&n, "mic") {
        Kind::Microphone
    } else if has(&["speaker", "колонк"]) {
        Kind::Speaker
    } else {
        Kind::Other
    }
}

/// Whole-word match so "headphones" is not a "phone".
fn word(hay: &str, needle: &str) -> bool {
    hay.split(|c: char| !c.is_alphanumeric()).any(|p| p == needle)
}

/// Hover text listing every device, one per line.
pub fn tip_lines(devices: &[Device]) -> String {
    devices.iter().map(Device::line).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_keys_of_batteryhub() {
        assert!(is_batteryhub("app:batteryhub-taskbar:42"));
        assert!(is_batteryhub("app:BatteryHub-Taskbar:1"));
        assert!(is_batteryhub("app:batteryhub:7"));
        assert!(is_batteryhub("class:BatteryHub.Taskbar.Main:9"));
        assert!(!is_batteryhub("app:discord:1"));
        assert!(!is_batteryhub("guid:7820ae73"));
    }

    #[test]
    fn tip_name_and_percent() {
        let d = parse_tip("Phone: 80%").unwrap();
        assert_eq!((d.name.as_str(), d.percent, d.kind, d.charging), ("Phone", 80, Kind::Phone, false));
        let m = parse_tip("G Pro X Superlight: 90%").unwrap();
        assert_eq!((m.percent, m.kind), (90, Kind::Mouse));
    }

    #[test]
    fn tip_charging_full_asleep() {
        let c = parse_tip("Arctis Nova: 42% (charging)").unwrap();
        assert!(c.charging && !c.full && !c.asleep && c.kind == Kind::Headphones);
        let f = parse_tip("Keychron K2: 100% (full)").unwrap();
        assert!(f.full && !f.charging && f.percent == 100);
        let a = parse_tip("DualSense: 55% (asleep)").unwrap();
        assert!(a.asleep && a.kind == Kind::Gamepad);
    }

    #[test]
    fn tip_russian_charging_and_kinds() {
        let d = parse_tip("Телефон: 63% (зарядка)").unwrap();
        assert!(d.charging && d.kind == Kind::Phone && d.percent == 63);
        let m = parse_tip("Мышь Logitech: 12%").unwrap();
        assert_eq!(m.kind, Kind::Mouse);
    }

    #[test]
    fn tip_fullwidth_percent_and_spaces() {
        assert_eq!(parse_tip("Pixel 8:  7％ ").unwrap().percent, 7);
        assert_eq!(parse_tip("Pad: 100%").unwrap().percent, 100);
    }

    #[test]
    fn tip_rejects_placeholders_and_junk() {
        assert!(parse_tip("").is_none());
        assert!(parse_tip("BatteryHub: no devices found").is_none());
        assert!(parse_tip("BatteryHub widget 1/8").is_none());
        assert!(parse_tip("BatteryHub").is_none());
        assert!(parse_tip("Just a tip").is_none());
        // No percent at all.
        assert!(parse_tip("Mouse: Low").is_none());
        assert!(parse_tip("Mouse: ?").is_none());
        // Out of range.
        assert!(parse_tip("X: 101%").is_none());
    }

    #[test]
    fn devices_from_tray_filters_and_keeps_order() {
        let icons = [
            TrayHint { pin_key: "app:discord:1", tip: "Discord", hidden: false },
            TrayHint { pin_key: "app:batteryhub-taskbar:10", tip: "Phone: 80%", hidden: false },
            TrayHint { pin_key: "app:batteryhub-taskbar:11", tip: "Mouse: 90%", hidden: false },
            TrayHint { pin_key: "app:batteryhub-taskbar:12", tip: "Headset: 10%", hidden: true },
            TrayHint { pin_key: "app:batteryhub-taskbar:13", tip: "BatteryHub widget 2/8", hidden: false },
            TrayHint { pin_key: "app:batteryhub-taskbar:14", tip: "BatteryHub: no devices found", hidden: false },
        ];
        let d = devices_from_tray(icons);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].percent, 80);
        assert_eq!(d[1].name, "Mouse");
        assert_eq!(tip_lines(&d), "Phone: 80%\nMouse: 90%");
    }

    #[test]
    fn kind_heuristics_cover_common_names() {
        assert_eq!(kind_of("iPhone 15"), Kind::Phone);
        assert_eq!(kind_of("Razer DeathAdder V3"), Kind::Mouse);
        assert_eq!(kind_of("Sony WH-1000XM5 Headphones"), Kind::Headphones);
        assert_eq!(kind_of("Keychron Q1"), Kind::Keyboard);
        assert_eq!(kind_of("Xbox Wireless Controller"), Kind::Gamepad);
        assert_eq!(kind_of("HyperX QuadCast Mic"), Kind::Microphone);
        assert_eq!(kind_of("JBL Flip Speaker"), Kind::Speaker);
        assert_eq!(kind_of("Mystery Device"), Kind::Other);
    }

    #[test]
    fn glyphs_match_batteryhub() {
        assert_eq!(Kind::Mouse.glyph(), '\u{E962}');
        assert_eq!(Kind::Phone.glyph(), '\u{E8EA}');
        assert_eq!(Kind::Headphones.glyph(), '\u{E7F6}');
        assert_eq!(Kind::Keyboard.glyph(), '\u{E765}');
        assert_eq!(Kind::Gamepad.glyph(), '\u{E7FC}');
    }
}

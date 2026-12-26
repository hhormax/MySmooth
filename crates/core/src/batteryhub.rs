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
//!
//! Device kind resolution (highest priority first):
//! 1. BatteryHub's persisted `Known` status lines under
//!    `HKCU\Software\BatteryHub\Taskbar\Known` (plus rename aliases from `Names`) — field 4 is the
//!    `DeviceKind` discriminant BatteryHub itself uses for icons.
//! 2. Name heuristics covering common phone / mouse / headset brands and models.

use std::collections::HashMap;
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

/// One row from BatteryHub's `Known` registry cache (and optional rename).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownEntry {
    pub key: String,
    /// Display name, reported name, and any rename aliases — all match the tray tip name.
    pub names: Vec<String>,
    pub kind: Kind,
}

/// Unit separator BatteryHub uses in `dashboard::encode_status` / `decode_status`.
const KNOWN_SEP: char = '\u{1F}';

/// Whether this tray icon belongs to BatteryHub Taskbar.
pub fn is_batteryhub(pin_key: &str) -> bool {
    let key = pin_key.to_ascii_lowercase();
    key.starts_with("app:batteryhub-taskbar:") || key.starts_with("app:batteryhub:") || key.starts_with("class:batteryhub.taskbar.main:")
}

/// Devices from BatteryHub tray icons, in tray order. Skips hidden icons and non-device tips.
///
/// When `known` maps a tip name (case-insensitive) to a [`Kind`], that kind wins over name
/// heuristics — matching BatteryHub's own stored device type.
pub fn devices_from_tray<'a, I>(icons: I, known: &HashMap<String, Kind>) -> Vec<Device>
where
    I: IntoIterator<Item = TrayHint<'a>>,
{
    icons.into_iter().filter(|i| !i.hidden && is_batteryhub(i.pin_key)).filter_map(|i| parse_tip(i.tip, known)).collect()
}

/// Parse a BatteryHub device tooltip into a [`Device`].
///
/// Accepts `Name: 80%`, `Name: 80% (charging)`, full-width `%`, and a trailing state in any
/// language (looks for known English tokens and common charging markers). Returns `None` for
/// placeholder / widget tips and tips without a battery percent.
pub fn parse_tip(tip: &str, known: &HashMap<String, Kind>) -> Option<Device> {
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
    Some(Device { name: name.to_owned(), percent, kind: resolve_kind(name, known), charging: charging && !full, full, asleep, tip: tip.to_owned() })
}

/// BatteryHub `DeviceKind` discriminant → Smooth [`Kind`].
///
/// Numbers match BatteryHub's `#[derive]` order / `encode_status` field 4 (`Other=0` … `Speaker=8`).
/// `Reading` (9) and unknown codes return `None`.
pub fn kind_from_code(code: u8) -> Option<Kind> {
    match code {
        0 => Some(Kind::Other),
        1 => Some(Kind::Mouse),
        2 | 7 => Some(Kind::Headphones), // Headset | Earbuds
        3 => Some(Kind::Keyboard),
        4 => Some(Kind::Gamepad),
        5 => Some(Kind::Phone),
        6 => Some(Kind::Microphone),
        8 => Some(Kind::Speaker),
        _ => None,
    }
}

/// Decode one `Known` status line (`dashboard::encode_status`).
///
/// Layout: `key␟name␟reported␟via␟kind␟percent␟…` (at least 14 fields).
pub fn parse_known_line(device_key: &str, line: &str) -> Option<KnownEntry> {
    let f: Vec<&str> = line.split(KNOWN_SEP).collect();
    if f.len() < 14 || f[0].is_empty() {
        return None;
    }
    let kind = kind_from_code(f[4].parse().ok()?)?;
    let mut names = Vec::new();
    for raw in [f[1], f[2]] {
        let n = raw.trim();
        if !n.is_empty() && !names.iter().any(|e: &String| e.eq_ignore_ascii_case(n)) {
            names.push(n.to_owned());
        }
    }
    // Prefer the registry value name when the line's key is missing/odd, but keep line key first.
    let key = if f[0].is_empty() { device_key.to_owned() } else { f[0].to_owned() };
    if names.is_empty() {
        // Fall back to the device key only when it looks human-readable (not `bt:…` / `hid:…`).
        let k = key.trim();
        if !k.is_empty() && !k.contains(':') {
            names.push(k.to_owned());
        }
    }
    (!names.is_empty()).then_some(KnownEntry { key, names, kind })
}

/// Build a case-insensitive tip-name → kind map from Known lines and optional renames.
///
/// `renames` is `device_key → custom display name` from `HKCU\…\Names`.
pub fn kind_map_from_known(entries: impl IntoIterator<Item = KnownEntry>, renames: impl IntoIterator<Item = (String, String)>) -> HashMap<String, Kind> {
    let entries: Vec<KnownEntry> = entries.into_iter().collect();
    let mut by_key: HashMap<String, Kind> = HashMap::new();
    let mut out: HashMap<String, Kind> = HashMap::new();
    for e in &entries {
        by_key.insert(e.key.to_ascii_lowercase(), e.kind);
        for name in &e.names {
            out.insert(name.to_lowercase(), e.kind);
        }
    }
    for (key, name) in renames {
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        if let Some(&kind) = by_key.get(&key.to_ascii_lowercase()) {
            out.insert(name.to_lowercase(), kind);
        }
    }
    out
}

/// Resolve kind: Known map first, then name heuristics.
pub fn resolve_kind(name: &str, known: &HashMap<String, Kind>) -> Kind {
    known.get(&name.to_lowercase()).copied().unwrap_or_else(|| kind_of(name))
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

/// Guess the device kind from its display name when BatteryHub's Known map has no entry.
pub fn kind_of(name: &str) -> Kind {
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));

    // Headphones before phone: "headphones" contains "phone".
    if has(&["headset", "headphone", "earbuds", "earbud", "airpods", "buds", "arctis", "cloud ii", "cloud 2", "wh-", "wf-", "sony linkbuds", "momentum", "quietcomfort", "наушник", "гарнитур"])
    {
        return Kind::Headphones;
    }
    if has(&[
        "iphone",
        "ipad",
        "pixel",
        "galaxy",
        "samsung",
        "android",
        "xiaomi",
        "redmi",
        "poco",
        "oneplus",
        "realme",
        "honor",
        "nothing phone",
        "oppo",
        "vivo",
        "huawei",
        "motorola",
        "moto ",
        "nokia",
        "sony xperia",
        "телефон",
        "смартфон",
    ]) || word(&n, "phone")
    {
        return Kind::Phone;
    }
    // Mic/speaker before brand lists: "HyperX QuadCast Mic" must not become a mouse.
    if has(&["microphone", "микрофон"]) || word(&n, "mic") {
        return Kind::Microphone;
    }
    if has(&["speaker", "колонк"]) {
        return Kind::Speaker;
    }
    if has(&[
        "mouse",
        "mice",
        "trackball",
        "deathadder",
        "viper",
        "basilisk",
        "orochi",
        "naga",
        "g502",
        "g305",
        "g703",
        "g pro",
        "g-pro",
        "pro x superlight",
        "superlight",
        "logitech",
        "mx master",
        "mx anywhere",
        "razer",
        "pulsar",
        "lamzu",
        "vgn",
        "vxe",
        "atk ",
        "attack shark",
        "ajazz",
        "mchose",
        "zaopin",
        "zowie",
        "steelseries",
        "aerox",
        "glorious",
        "pulsefire",
        "corsair",
        "scimitar",
        "harpoon",
        "mamba",
        "dagger",
        "rog chakram",
        "rog gladius",
        "keychron m",
        "ninjutso",
        "waizowl",
        "vaxee",
        "пульсар",
        "мышь",
        "мышка",
    ]) {
        return Kind::Mouse;
    }
    if has(&["keyboard", "keychron", "blackwidow", "huntsman", "apex", "g915", "g813", "aula", "yunzii", "nuphy", "клавиатур"]) {
        return Kind::Keyboard;
    }
    if has(&["controller", "gamepad", "dualsense", "dualshock", "xbox", "gamepad", "gamesir", "8bitdo", "геймпад", "контроллер", "джойстик"]) {
        return Kind::Gamepad;
    }
    Kind::Other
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

    fn empty() -> HashMap<String, Kind> {
        HashMap::new()
    }

    fn known_line(key: &str, name: &str, reported: &str, kind: u8, percent: i32) -> String {
        // Minimal 14-field encode_status layout.
        [key, name, reported, "bt", &kind.to_string(), &percent.to_string(), "", "", "0", "0", "0", "1", "0", ""].join(&KNOWN_SEP.to_string())
    }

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
        let d = parse_tip("Phone: 80%", &empty()).unwrap();
        assert_eq!((d.name.as_str(), d.percent, d.kind, d.charging), ("Phone", 80, Kind::Phone, false));
        let m = parse_tip("G Pro X Superlight: 90%", &empty()).unwrap();
        assert_eq!((m.percent, m.kind), (90, Kind::Mouse));
    }

    #[test]
    fn tip_charging_full_asleep() {
        let c = parse_tip("Arctis Nova: 42% (charging)", &empty()).unwrap();
        assert!(c.charging && !c.full && !c.asleep && c.kind == Kind::Headphones);
        let f = parse_tip("Keychron K2: 100% (full)", &empty()).unwrap();
        assert!(f.full && !f.charging && f.percent == 100);
        let a = parse_tip("DualSense: 55% (asleep)", &empty()).unwrap();
        assert!(a.asleep && a.kind == Kind::Gamepad);
    }

    #[test]
    fn tip_russian_charging_and_kinds() {
        let d = parse_tip("Телефон: 63% (зарядка)", &empty()).unwrap();
        assert!(d.charging && d.kind == Kind::Phone && d.percent == 63);
        let m = parse_tip("Мышь Logitech: 12%", &empty()).unwrap();
        assert_eq!(m.kind, Kind::Mouse);
    }

    #[test]
    fn tip_fullwidth_percent_and_spaces() {
        assert_eq!(parse_tip("Pixel 8:  7％ ", &empty()).unwrap().percent, 7);
        assert_eq!(parse_tip("Pad: 100%", &empty()).unwrap().percent, 100);
    }

    #[test]
    fn tip_rejects_placeholders_and_junk() {
        assert!(parse_tip("", &empty()).is_none());
        assert!(parse_tip("BatteryHub: no devices found", &empty()).is_none());
        assert!(parse_tip("BatteryHub widget 1/8", &empty()).is_none());
        assert!(parse_tip("BatteryHub", &empty()).is_none());
        assert!(parse_tip("Just a tip", &empty()).is_none());
        // No percent at all.
        assert!(parse_tip("Mouse: Low", &empty()).is_none());
        assert!(parse_tip("Mouse: ?", &empty()).is_none());
        // Out of range.
        assert!(parse_tip("X: 101%", &empty()).is_none());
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
        let d = devices_from_tray(icons, &empty());
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].percent, 80);
        assert_eq!(d[1].name, "Mouse");
        assert_eq!(tip_lines(&d), "Phone: 80%\nMouse: 90%");
    }

    #[test]
    fn kind_heuristics_cover_common_names() {
        assert_eq!(kind_of("iPhone 15"), Kind::Phone);
        assert_eq!(kind_of("Redmi Note 13"), Kind::Phone);
        assert_eq!(kind_of("POCO F5"), Kind::Phone);
        assert_eq!(kind_of("Xiaomi 14"), Kind::Phone);
        assert_eq!(kind_of("Galaxy S24"), Kind::Phone);
        assert_eq!(kind_of("OnePlus 12"), Kind::Phone);
        assert_eq!(kind_of("Nothing Phone (2)"), Kind::Phone);
        assert_eq!(kind_of("Razer DeathAdder V3"), Kind::Mouse);
        assert_eq!(kind_of("Attack Shark R1"), Kind::Mouse);
        assert_eq!(kind_of("VGN Dragonfly F1"), Kind::Mouse);
        assert_eq!(kind_of("Ajazz AJ159"), Kind::Mouse);
        assert_eq!(kind_of("Lamzu Atlantis"), Kind::Mouse);
        assert_eq!(kind_of("MX Master 3S"), Kind::Mouse);
        assert_eq!(kind_of("Sony WH-1000XM5 Headphones"), Kind::Headphones);
        assert_eq!(kind_of("Keychron Q1"), Kind::Keyboard);
        assert_eq!(kind_of("Xbox Wireless Controller"), Kind::Gamepad);
        assert_eq!(kind_of("HyperX QuadCast Mic"), Kind::Microphone);
        assert_eq!(kind_of("JBL Flip Speaker"), Kind::Speaker);
        assert_eq!(kind_of("Mystery Device"), Kind::Other);
    }

    #[test]
    fn known_line_kind_beats_name_heuristics() {
        // Brand-only tip names that heuristics cannot classify.
        let phone = parse_known_line("bt:phone", &known_line("bt:phone", "2211133C", "2211133C", 5, 80)).unwrap();
        let mouse = parse_known_line("hid:mouse", &known_line("hid:mouse", "G Pro X Superlight 2", "G Pro X Superlight 2", 1, 90)).unwrap();
        let map = kind_map_from_known([phone, mouse], []);
        let d = parse_tip("2211133C: 80%", &map).unwrap();
        assert_eq!(d.kind, Kind::Phone);
        // Known Mouse wins even if heuristics would also say Mouse.
        assert_eq!(parse_tip("G Pro X Superlight 2: 90%", &map).unwrap().kind, Kind::Mouse);
    }

    #[test]
    fn known_renames_alias_the_kind() {
        let e = parse_known_line("bt:1", &known_line("bt:1", "Pixel 8", "Pixel 8", 5, 50)).unwrap();
        let map = kind_map_from_known([e], [("bt:1".into(), "My phone".into())]);
        assert_eq!(resolve_kind("My phone", &map), Kind::Phone);
        assert_eq!(resolve_kind("Pixel 8", &map), Kind::Phone);
    }

    #[test]
    fn known_codes_match_batteryhub_device_kind() {
        assert_eq!(kind_from_code(1), Some(Kind::Mouse));
        assert_eq!(kind_from_code(2), Some(Kind::Headphones));
        assert_eq!(kind_from_code(5), Some(Kind::Phone));
        assert_eq!(kind_from_code(7), Some(Kind::Headphones));
        assert_eq!(kind_from_code(9), None); // Reading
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

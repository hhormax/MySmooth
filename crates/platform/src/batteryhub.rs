//! Read BatteryHub Taskbar's persisted device kinds from the registry.
//!
//! BatteryHub stores the last status of every device it has seen under
//! `HKCU\Software\BatteryHub\Taskbar\Known` (REG_SZ status lines from
//! `dashboard::encode_status`). Optional renames live in `…\Names`. Smooth uses
//! those kinds so tray tips with brand/model names still get the right glyph.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::System::Registry::HKEY_CURRENT_USER;

use crate::util::reg_sz_values;
use smooth_core::batteryhub::{kind_map_from_known, parse_known_line, Kind};

const KNOWN: &str = r"Software\BatteryHub\Taskbar\Known";
const NAMES: &str = r"Software\BatteryHub\Taskbar\Names";
/// Registry is tiny; refresh a few times a second so renames / new devices show up quickly
/// without hitting the registry on every bar layout pass.
const TTL: Duration = Duration::from_millis(1500);

struct Cache {
    at: Instant,
    map: HashMap<String, Kind>,
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

/// Tip-name (lowercased) → [`Kind`], from BatteryHub's Known + Names. Cached lightly.
pub fn known_kinds() -> HashMap<String, Kind> {
    if let Ok(guard) = CACHE.lock() {
        if let Some(c) = guard.as_ref() {
            if c.at.elapsed() < TTL {
                return c.map.clone();
            }
        }
    }
    let map = load_known_kinds();
    if let Ok(mut guard) = CACHE.lock() {
        *guard = Some(Cache { at: Instant::now(), map: map.clone() });
    }
    map
}

fn load_known_kinds() -> HashMap<String, Kind> {
    let entries = reg_sz_values(HKEY_CURRENT_USER, KNOWN).into_iter().filter_map(|(key, line)| parse_known_line(&key, &line));
    let renames = reg_sz_values(HKEY_CURRENT_USER, NAMES);
    kind_map_from_known(entries, renames)
}

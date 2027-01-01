//! Whose media session the pill follows: Windows' current, among apps the user allows.

/// True when this app is unchecked in settings.
pub fn is_ignored(app: &str, ignored: &[String]) -> bool {
    let app = app.trim();
    !app.is_empty() && ignored.iter().any(|a| a == app)
}

/// Live sessions minus ignored apps (order preserved).
pub fn filter(apps: &[String], ignored: &[String]) -> Vec<String> {
    apps.iter().filter(|a| !a.trim().is_empty() && !is_ignored(a, ignored)).cloned().collect()
}

/// Whose session to watch among already-filtered `apps`.
///
/// - Windows' `current` if still present.
/// - Else the first app that is playing (by AUMID in `playing`).
/// - Else none — a paused leftover must not take over after the user hid the current app.
pub fn choose<'a>(apps: &'a [String], playing: &[String], current: &str) -> Option<&'a str> {
    if apps.is_empty() {
        return None;
    }
    if let Some(a) = apps.iter().find(|a| *a == current) {
        return Some(a.as_str());
    }
    if let Some(a) = apps.iter().find(|a| playing.iter().any(|p| p == *a)) {
        return Some(a.as_str());
    }
    None
}

/// Merge live sessions with remembered apps, unique and sorted for the settings list.
pub fn list_apps(live: &[String], remembered: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let push = |out: &mut Vec<String>, app: &str| {
        let app = app.trim();
        if app.is_empty() || out.iter().any(|a| a == app) {
            return;
        }
        out.push(app.to_string());
    };
    for a in live {
        push(&mut out, a);
    }
    for a in remembered {
        push(&mut out, a);
    }
    out.sort();
    out
}

/// Remember an app the user saw (or toggled), capped.
pub fn remember(list: &mut Vec<String>, app: &str, cap: usize) {
    let app = app.trim();
    if app.is_empty() {
        return;
    }
    list.retain(|a| a != app);
    list.insert(0, app.to_string());
    if list.len() > cap {
        list.truncate(cap);
    }
}

/// Drop a stale entry from both the known and ignored lists.
pub fn forget(known: &mut Vec<String>, ignored: &mut Vec<String>, app: &str) {
    let app = app.trim();
    if app.is_empty() {
        return;
    }
    known.retain(|a| a != app);
    ignored.retain(|a| a != app);
}

/// Toggle whether an app may appear in the pill. Returns the new "shown" state.
pub fn set_shown(ignored: &mut Vec<String>, known: &mut Vec<String>, app: &str, shown: bool, cap: usize) {
    let app = app.trim();
    if app.is_empty() {
        return;
    }
    remember(known, app, cap);
    if shown {
        ignored.retain(|a| a != app);
    } else if !ignored.iter().any(|a| a == app) {
        ignored.push(app.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignored_matches_exact_aumid() {
        let ignored = ["chrome.exe".into(), "Telegram.exe".into()];
        assert!(is_ignored("chrome.exe", &ignored));
        assert!(!is_ignored("Spotify.exe", &ignored));
        assert!(!is_ignored("", &ignored));
        assert!(!is_ignored("  ", &ignored));
    }

    #[test]
    fn filter_drops_ignored_keeps_order() {
        let apps = ["chrome.exe".into(), "Spotify.exe".into(), "Telegram.exe".into()];
        let ignored = ["chrome.exe".into()];
        assert_eq!(filter(&apps, &ignored), ["Spotify.exe", "Telegram.exe"]);
        assert!(filter(&apps, &["chrome.exe".into(), "Spotify.exe".into(), "Telegram.exe".into()]).is_empty());
    }

    #[test]
    fn choose_keeps_windows_current_when_allowed() {
        let apps = ["chrome.exe".into(), "Spotify.exe".into()];
        assert_eq!(choose(&apps, &["Spotify.exe".into()], "chrome.exe"), Some("chrome.exe"));
    }

    #[test]
    fn choose_falls_back_to_a_playing_allowed_app() {
        let apps = ["Spotify.exe".into(), "AIMP.exe".into()];
        let playing = ["AIMP.exe".into()];
        assert_eq!(choose(&apps, &playing, "chrome.exe"), Some("AIMP.exe"));
        assert_eq!(choose(&apps, &playing, ""), Some("AIMP.exe"));
    }

    #[test]
    fn choose_shows_nothing_when_only_paused_allowed_and_current_is_gone() {
        let apps = ["Spotify.exe".into()];
        assert_eq!(choose(&apps, &[], "chrome.exe"), None);
        assert_eq!(choose(&[], &["chrome.exe".into()], "chrome.exe"), None);
    }

    #[test]
    fn list_merges_live_and_remembered() {
        let live = ["chrome.exe".into()];
        let remembered = ["Spotify.exe".into(), "AIMP.exe".into(), "chrome.exe".into()];
        let all = list_apps(&live, &remembered);
        assert_eq!(all, ["AIMP.exe", "Spotify.exe", "chrome.exe"]);
    }

    #[test]
    fn remember_moves_to_front_and_caps() {
        let mut v = vec![];
        remember(&mut v, "a", 2);
        remember(&mut v, "b", 2);
        remember(&mut v, "c", 2);
        assert_eq!(v, ["c", "b"]);
        remember(&mut v, "b", 2);
        assert_eq!(v, ["b", "c"]);
    }

    #[test]
    fn set_shown_toggles_ignore_and_remembers() {
        let mut ignored = vec![];
        let mut known = vec![];
        set_shown(&mut ignored, &mut known, "chrome.exe", false, 20);
        assert_eq!(ignored, ["chrome.exe"]);
        assert_eq!(known, ["chrome.exe"]);
        set_shown(&mut ignored, &mut known, "chrome.exe", true, 20);
        assert!(ignored.is_empty());
        assert_eq!(known, ["chrome.exe"]);
    }

    #[test]
    fn forget_drops_known_and_ignored() {
        let mut known = vec!["chrome.exe".into(), "Spotify.exe".into()];
        let mut ignored = vec!["chrome.exe".into()];
        forget(&mut known, &mut ignored, "chrome.exe");
        assert_eq!(known, ["Spotify.exe"]);
        assert!(ignored.is_empty());
    }
}

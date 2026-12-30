//! Whose media session the pill follows: Windows' current, or a chosen app.

/// Empty means automatic: whatever Windows says is current.
pub fn automatic(preferred: &str) -> bool {
    preferred.trim().is_empty()
}

/// Whose session to watch.
///
/// - Non-empty `preferred` that is still among `apps` wins.
/// - Otherwise: Windows' `current` if still present, else the first app, else `current`.
pub fn choose<'a>(apps: &'a [String], preferred: &str, current: &'a str) -> &'a str {
    if apps.is_empty() {
        return current;
    }
    if !automatic(preferred) {
        if let Some(a) = apps.iter().find(|a| *a == preferred) {
            return a;
        }
    }
    if apps.iter().any(|a| a == current) {
        return current;
    }
    &apps[0]
}

/// Merge live sessions with remembered apps, preferred first among remembered, unique.
pub fn menu_apps(live: &[String], remembered: &[String], preferred: &str) -> Vec<String> {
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
    if !automatic(preferred) {
        push(&mut out, preferred);
    }
    for a in remembered {
        push(&mut out, a);
    }
    out.sort();
    out
}

/// Remember an app the user picked (or saw), capped.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_is_empty_or_whitespace() {
        assert!(automatic(""));
        assert!(automatic("  "));
        assert!(!automatic("Spotify.exe"));
    }

    #[test]
    fn preferred_wins_while_present() {
        let apps = ["chrome.exe".into(), "Spotify.exe".into()];
        assert_eq!(choose(&apps, "Spotify.exe", "chrome.exe"), "Spotify.exe");
        assert_eq!(choose(&apps, "chrome.exe", "Spotify.exe"), "chrome.exe");
    }

    #[test]
    fn preferred_falls_back_to_windows_current() {
        let apps = ["chrome.exe".into(), "firefox.exe".into()];
        assert_eq!(choose(&apps, "Spotify.exe", "firefox.exe"), "firefox.exe");
        assert_eq!(choose(&apps, "Spotify.exe", "missing"), "chrome.exe");
    }

    #[test]
    fn empty_list_keeps_current() {
        assert_eq!(choose(&[], "Spotify.exe", "chrome.exe"), "chrome.exe");
        assert_eq!(choose(&[], "", ""), "");
    }

    #[test]
    fn without_preference_keeps_windows_current() {
        let apps = ["chrome.exe".into(), "Spotify.exe".into()];
        assert_eq!(choose(&apps, "", "Spotify.exe"), "Spotify.exe");
        assert_eq!(choose(&apps, "", "missing"), "chrome.exe");
    }

    #[test]
    fn menu_lists_live_preferred_and_remembered() {
        let live = ["chrome.exe".into()];
        let remembered = ["Spotify.exe".into(), "AIMP.exe".into()];
        let all = menu_apps(&live, &remembered, "Yandex.Music");
        assert!(all.contains(&"chrome.exe".into()));
        assert!(all.contains(&"Spotify.exe".into()));
        assert!(all.contains(&"AIMP.exe".into()));
        assert!(all.contains(&"Yandex.Music".into()));
        assert_eq!(all.iter().filter(|a| *a == "chrome.exe").count(), 1);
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
}

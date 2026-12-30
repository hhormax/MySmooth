//! Which media session the pill should follow: music first, or a chosen app.

/// How strongly a session counts as music. Known apps outrank Windows' playback type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Other = 0,
    /// `MediaPlaybackType::Music`, but not a browser or video player.
    Typed = 1,
    /// Recognized music app by name.
    Known = 2,
}

/// One session that can be shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub app: String,
    pub playing: bool,
    pub kind: Kind,
}

impl Candidate {
    pub fn music(&self) -> bool {
        self.kind != Kind::Other
    }
}

/// Empty means automatic: prefer music players over browsers and video.
pub fn automatic(preferred: &str) -> bool {
    preferred.trim().is_empty()
}

fn fold_case(s: &str) -> String {
    s.to_lowercase()
}

fn leaf(app: &str) -> String {
    let s = fold_case(app);
    s.rsplit(['\\', '/', '!']).next().unwrap_or(&s).to_string()
}

/// Browsers (incl. Chromium hosts that claim every tab is “music”).
pub fn is_browser(app: &str) -> bool {
    let s = fold_case(app);
    let leaf = leaf(app);
    // Firefox's classic AUMID is a hex id without "firefox" in it.
    if s.contains("308046b0af4a39cb") {
        return true;
    }
    const NEEDLES: &[&str] = &[
        "chrome",
        "msedge",
        "microsoftedge",
        "firefox",
        "opera",
        "brave",
        "vivaldi",
        "chromium",
        "browser.yandex",
        "yandexbrowser",
        "yandex.browser",
        "yandexbrowserprivate",
        "microsoft.microsoftedge",
        "googlechrome",
        "iexplore",
        "waterfox",
        "librewolf",
        "floorp",
        "thorium",
        "ungoogled",
        "arc.exe",
    ];
    NEEDLES.iter().any(|n| leaf.contains(n) || s.contains(n))
        // "Yandex" alone is ambiguous (Music vs Browser).
        || leaf.contains("браузер")
        || (leaf.contains("yandex") && leaf.contains("browser"))
}

/// Generic video players — never treat their playback type as music.
pub fn is_video_player(app: &str) -> bool {
    let s = fold_case(app);
    let leaf = leaf(app);
    const NEEDLES: &[&str] = &[
        "vlc",
        "mpv",
        "movies.and.tv",
        "zunevideo",
        "microsoft.zunevideo",
        "video.ui",
        "netflix",
        "primevideo",
        "disney",
        "hbomax",
        "potplayer",
        "mpc-hc",
        "mpc-be",
        "kodi",
        "plex.exe",
        "jellyfin",
        "quicktime",
        "realplayer",
        "gomplayer",
        "kmplayer",
    ];
    NEEDLES.iter().any(|n| leaf.contains(n) || s.contains(n))
}

/// Known music apps by the names Windows puts on their media sessions (AUMID / exe).
/// Browsers and generic video hosts are deliberately left out.
pub fn looks_like_music(app: &str) -> bool {
    if is_browser(app) || is_video_player(app) {
        return false;
    }
    let s = fold_case(app);
    let leaf = leaf(app);
    const NEEDLES: &[&str] = &[
        "spotify",
        "yandex.music",
        "yandexmusic",
        "music.yandex",
        "aimp",
        "foobar2000",
        "foobar",
        "musicbee",
        "wmplayer",
        "zunemusic", // Groove Music; not ZuneVideo
        "applemusic",
        "itunes",
        "amazonmusic",
        "deezer",
        "tidal",
        "soundcloud",
        "winamp",
        "vk_music",
        "vkmusic",
        "com.vk.music",
        "youtubemusic",
        "youtube.music",
        "mediamonkey",
        "quodlibet",
        "clementine",
        "strawberry",
        "rhythmbox",
        "dopamine",
        "jukebox",
        "elisa",
        "nuclear",
        "plexamp",
        "resonace",
        "music.app",
        "naver.vibe",
        "geniemusic",
        "melon",
        "bugs",
        "anghami",
        "pandora",
        "iheart",
        "audible",
        "pocketcasts",
        "overcast",
        "castro",
        "spotifyab",
    ];
    if NEEDLES.iter().any(|n| leaf.contains(n) || s.contains(n)) {
        return true;
    }
    // Desktop shells often localize the exe (e.g. «Яндекс Музыка.exe»).
    leaf.contains("music") || leaf.contains("музык") || s.contains("музык")
}

/// Combine the app name with Windows' playback type. Browsers/video never get Typed.
pub fn classify(app: &str, playback_is_music: bool) -> Kind {
    if looks_like_music(app) {
        Kind::Known
    } else if playback_is_music && !is_browser(app) && !is_video_player(app) {
        Kind::Typed
    } else {
        Kind::Other
    }
}

/// Whose session to watch.
///
/// - Non-empty `preferred` that is still among the candidates wins.
/// - Otherwise: playing Known → any Known → playing Typed → any Typed →
///   Windows `current` if present → any playing → first → `current`.
pub fn choose<'a>(candidates: &'a [Candidate], preferred: &str, current: &str) -> &'a str {
    if candidates.is_empty() {
        return current;
    }
    if !automatic(preferred) {
        if let Some(c) = candidates.iter().find(|c| c.app == preferred) {
            return &c.app;
        }
    }
    let pick = |kind: Kind, need_playing: bool| {
        candidates.iter().find(|c| c.kind == kind && (!need_playing || c.playing)).map(|c| c.app.as_str())
    };
    if let Some(a) = pick(Kind::Known, true) {
        return a;
    }
    if let Some(a) = pick(Kind::Known, false) {
        return a;
    }
    if let Some(a) = pick(Kind::Typed, true) {
        return a;
    }
    if let Some(a) = pick(Kind::Typed, false) {
        return a;
    }
    if candidates.iter().any(|c| c.app == current) {
        return current;
    }
    if let Some(c) = candidates.iter().find(|c| c.playing) {
        return &c.app;
    }
    &candidates[0].app
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(app: &str, playing: bool, kind: Kind) -> Candidate {
        Candidate { app: app.into(), playing, kind }
    }

    #[test]
    fn known_players_count_as_music() {
        for a in [
            "Spotify.exe",
            "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify",
            "Yandex.Music",
            "ru.yandex.desktop.music",
            "Яндекс Музыка.exe",
            "яНДЕКС мУЗЫКА.EXE",
            "AIMP.exe",
            "foobar2000.exe",
            "MusicBee.exe",
            "wmplayer.exe",
            "AppleMusic.exe",
            "iTunes.exe",
            "Deezer.exe",
            "TIDAL.exe",
            "SoundCloud.exe",
            "winamp.exe",
            "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic",
            "com.vk.music",
            "YouTubeMusic",
            "Some Local Music Player.exe",
        ] {
            assert!(looks_like_music(a), "{a}");
            assert_eq!(classify(a, false), Kind::Known, "{a}");
        }
    }

    #[test]
    fn browsers_and_video_are_never_music_by_type() {
        for a in [
            "chrome.exe",
            "Google Chrome",
            "msedge.exe",
            "Microsoft.MicrosoftEdge_8wekyb3d8bbwe!MicrosoftEdge",
            "firefox.exe",
            "308046B0AF4A39CB",
            "opera.exe",
            "brave.exe",
            "vivaldi.exe",
            "chromium.exe",
            "browser.yandex",
            "YandexBrowser.exe",
            "Яндекс Браузер.exe",
            "vlc.exe",
            "mpv.exe",
            "Movies.and.TV",
            "Microsoft.ZuneVideo_8wekyb3d8bbwe!Microsoft.ZuneVideo",
        ] {
            assert!(!looks_like_music(a), "{a}");
            assert_eq!(classify(a, true), Kind::Other, "{a} must ignore PlaybackType::Music");
        }
    }

    #[test]
    fn zune_music_not_zune_video() {
        assert!(looks_like_music("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"));
        assert!(!looks_like_music("Microsoft.ZuneVideo_8wekyb3d8bbwe!Microsoft.ZuneVideo"));
        assert!(!looks_like_music("Microsoft.Zune_8wekyb3d8bbwe!Something"));
    }

    #[test]
    fn typed_music_only_for_unknown_non_browser_apps() {
        assert_eq!(classify("MysteryPlayer.exe", true), Kind::Typed);
        assert_eq!(classify("MysteryPlayer.exe", false), Kind::Other);
        assert_eq!(classify("chrome.exe", true), Kind::Other);
    }

    #[test]
    fn known_music_outranks_typed_music() {
        let all = [
            c("chrome.exe", true, Kind::Other),
            c("UnknownPlayer.exe", true, Kind::Typed),
            c("Spotify.exe", false, Kind::Known),
        ];
        assert_eq!(choose(&all, "", "chrome.exe"), "Spotify.exe");
        let playing_typed_and_known = [
            c("UnknownPlayer.exe", true, Kind::Typed),
            c("AIMP.exe", true, Kind::Known),
        ];
        assert_eq!(choose(&playing_typed_and_known, "", "UnknownPlayer.exe"), "AIMP.exe");
    }

    #[test]
    fn typed_music_beats_browser_when_no_known_app() {
        let all = [c("chrome.exe", true, Kind::Other), c("RadioThing.exe", false, Kind::Typed)];
        assert_eq!(choose(&all, "", "chrome.exe"), "RadioThing.exe");
    }

    #[test]
    fn browser_claiming_music_type_loses_to_real_player() {
        // Chromium reports Music for YouTube; still Other after classify.
        assert_eq!(classify("chrome.exe", true), Kind::Other);
        let all = [c("chrome.exe", true, Kind::Other), c("Яндекс Музыка.exe", true, Kind::Known)];
        assert_eq!(choose(&all, "", "chrome.exe"), "Яндекс Музыка.exe");
    }

    #[test]
    fn automatic_prefers_playing_music_over_browser() {
        let all = [c("chrome.exe", true, Kind::Other), c("Spotify.exe", true, Kind::Known)];
        assert_eq!(choose(&all, "", "chrome.exe"), "Spotify.exe");
    }

    #[test]
    fn automatic_prefers_paused_music_over_playing_browser() {
        let all = [c("chrome.exe", true, Kind::Other), c("Yandex.Music", false, Kind::Known)];
        assert_eq!(choose(&all, "", "chrome.exe"), "Yandex.Music");
    }

    #[test]
    fn without_music_keeps_windows_current() {
        let all = [c("chrome.exe", true, Kind::Other), c("firefox.exe", false, Kind::Other)];
        assert_eq!(choose(&all, "", "firefox.exe"), "firefox.exe");
        assert_eq!(choose(&all, "", "missing"), "chrome.exe");
    }

    #[test]
    fn preferred_app_wins_while_present() {
        let all = [c("Spotify.exe", true, Kind::Known), c("chrome.exe", true, Kind::Other), c("AIMP.exe", false, Kind::Known)];
        assert_eq!(choose(&all, "AIMP.exe", "Spotify.exe"), "AIMP.exe");
        assert_eq!(choose(&all, "chrome.exe", "Spotify.exe"), "chrome.exe");
    }

    #[test]
    fn preferred_falls_back_to_automatic_when_gone() {
        let all = [c("chrome.exe", true, Kind::Other), c("Spotify.exe", false, Kind::Known)];
        assert_eq!(choose(&all, "AIMP.exe", "chrome.exe"), "Spotify.exe");
        let only_browser = [c("chrome.exe", true, Kind::Other)];
        assert_eq!(choose(&only_browser, "AIMP.exe", "chrome.exe"), "chrome.exe");
    }

    #[test]
    fn empty_list_keeps_current() {
        assert_eq!(choose(&[], "Spotify.exe", "chrome.exe"), "chrome.exe");
        assert_eq!(choose(&[], "", ""), "");
    }

    #[test]
    fn whitespace_preferred_is_automatic() {
        assert!(automatic(""));
        assert!(automatic("  "));
        assert!(!automatic("Spotify.exe"));
    }
}

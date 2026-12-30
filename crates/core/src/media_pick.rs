//! Which media session the pill should follow: music first, or a chosen app.

/// One session that can be shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub app: String,
    pub playing: bool,
    /// Music by name, or by what Windows said about the session.
    pub music: bool,
}

/// Empty means automatic: prefer music players over browsers and video.
pub fn automatic(preferred: &str) -> bool {
    preferred.trim().is_empty()
}

/// Known music apps by the names Windows puts on their media sessions (AUMID / exe).
/// Browsers and generic video hosts are deliberately left out.
pub fn looks_like_music(app: &str) -> bool {
    let s = app.to_ascii_lowercase();
    // Strip path; keep the last segment for `C:\…\Spotify.exe`.
    let leaf = s.rsplit(['\\', '/', '!']).next().unwrap_or(&s);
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
        "microsoft.zune", // Groove / Movies & TV music branding; Groove Music AUMID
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
        "audible", // audiobooks still “audio first”
        "pocketcasts",
        "overcast",
        "castro",
        "spotifyab",
    ];
    NEEDLES.iter().any(|n| leaf.contains(n) || s.contains(n))
}

/// Whose session to watch.
///
/// - Non-empty `preferred` that is still among the candidates wins.
/// - Otherwise: playing music → any music → Windows `current` if present → any playing → first → `current`.
pub fn choose<'a>(candidates: &'a [Candidate], preferred: &str, current: &str) -> &'a str {
    if candidates.is_empty() {
        return current;
    }
    if !automatic(preferred) {
        if let Some(c) = candidates.iter().find(|c| c.app == preferred) {
            return &c.app;
        }
    }
    let music = |c: &&Candidate| c.music;
    if let Some(c) = candidates.iter().filter(music).find(|c| c.playing) {
        return &c.app;
    }
    if let Some(c) = candidates.iter().find(music) {
        return &c.app;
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

    fn c(app: &str, playing: bool, music: bool) -> Candidate {
        Candidate { app: app.into(), playing, music }
    }

    #[test]
    fn known_players_count_as_music() {
        for a in [
            "Spotify.exe",
            "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify",
            "Yandex.Music",
            "ru.yandex.desktop.music",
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
        ] {
            assert!(looks_like_music(a), "{a}");
        }
        for a in ["chrome.exe", "msedge.exe", "firefox.exe", "Movies.and.TV", "vlc.exe", "mpv.exe"] {
            assert!(!looks_like_music(a), "{a}");
        }
        assert!(!looks_like_music("Google Chrome"));
        assert!(!looks_like_music("Microsoft.MicrosoftEdge_8wekyb3d8bbwe!MicrosoftEdge"));
    }

    #[test]
    fn automatic_prefers_playing_music_over_browser() {
        let all = [c("chrome.exe", true, false), c("Spotify.exe", true, true)];
        assert_eq!(choose(&all, "", "chrome.exe"), "Spotify.exe");
        assert_eq!(choose(&all, "", "Spotify.exe"), "Spotify.exe");
    }

    #[test]
    fn automatic_prefers_paused_music_over_playing_browser() {
        let all = [c("chrome.exe", true, false), c("Yandex.Music", false, true)];
        assert_eq!(choose(&all, "", "chrome.exe"), "Yandex.Music");
    }

    #[test]
    fn without_music_keeps_windows_current() {
        let all = [c("chrome.exe", true, false), c("firefox.exe", false, false)];
        assert_eq!(choose(&all, "", "firefox.exe"), "firefox.exe");
        assert_eq!(choose(&all, "", "missing"), "chrome.exe");
    }

    #[test]
    fn preferred_app_wins_while_present() {
        let all = [c("Spotify.exe", true, true), c("chrome.exe", true, false), c("AIMP.exe", false, true)];
        assert_eq!(choose(&all, "AIMP.exe", "Spotify.exe"), "AIMP.exe");
        assert_eq!(choose(&all, "chrome.exe", "Spotify.exe"), "chrome.exe");
    }

    #[test]
    fn preferred_falls_back_to_automatic_when_gone() {
        let all = [c("chrome.exe", true, false), c("Spotify.exe", false, true)];
        assert_eq!(choose(&all, "AIMP.exe", "chrome.exe"), "Spotify.exe");
        let only_browser = [c("chrome.exe", true, false)];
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

//! What is playing: in music tabs (`music.js`) and in other apps. Windows knows the song of each app that shows up in its
//! own sound menu, and passes play, pause and skip on to it. Nothing is sent anywhere.
use serde_json::Value;

/// Sites that are for music. `music.js` runs only there.
const SITES: [&str; 13] = ["soundcloud.com", "open.spotify.com", "music.youtube.com", "music.apple.com", "tidal.com", "deezer.com", "music.amazon.com", "music.amazon.co.uk", "music.amazon.de", "pandora.com", "bandcamp.com", "qobuz.com", "mixcloud.com"];

/// Music apps: part of the name Windows has for them, and what we call them.
const APPS: [(&str, &str); 17] = [
    ("spotify", "Spotify"), ("soundcloud", "SoundCloud"), ("applemusic", "Apple Music"), ("itunes", "iTunes"), ("tidal", "TIDAL"), ("deezer", "Deezer"),
    ("amazonmusic", "Amazon Music"), ("amazon music", "Amazon Music"), ("youtubemusic", "YouTube Music"), ("youtube-music", "YouTube Music"), ("youtube music", "YouTube Music"),
    ("musicbee", "MusicBee"), ("foobar", "foobar2000"), ("winamp", "Winamp"), ("aimp", "AIMP"), ("qobuz", "Qobuz"), ("zunemusic", "Media Player"),
];

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Song {
    /// "tab:12" or "app:<the name Windows has for it>".
    pub src: String,
    pub name: String,
    pub title: String,
    pub artist: String,
    pub art: String,
    pub on: bool,
    pub next: bool,
    pub prev: bool,
}

pub fn site(url: &str) -> bool {
    let host = url.strip_prefix("https://").and_then(|u| u.split(['/', '?', '#']).next()).unwrap_or("").to_lowercase();
    SITES.iter().any(|s| host == *s || host.strip_suffix(s).is_some_and(|h| h.ends_with('.')))
}

pub fn script(url_ok: bool) -> &'static str {
    if url_ok { concat!("if(/(^|\\.)(soundcloud|tidal|deezer|pandora|bandcamp|qobuz|mixcloud)\\.com$|^(open\\.spotify|music\\.(youtube|apple|amazon))\\./.test(location.hostname)){", include_str!("music.js"), "}") } else { "" }
}

/// The name to show, and if it is a music app we know.
pub fn app_name(id: &str) -> (String, bool) {
    let low = id.to_lowercase();
    if let Some((_, n)) = APPS.iter().find(|(k, _)| low.contains(k)) {
        return (n.to_string(), true);
    }
    // "C:\...\player.exe", "Company.App_8wekyb!App": the part that says something.
    let s = id.rsplit(['\\', '/']).next().unwrap_or(id).split(['!', '_']).next().unwrap_or(id);
    let s = s.strip_suffix(".exe").or(s.strip_suffix(".EXE")).unwrap_or(s);
    let s = if s.eq_ignore_ascii_case("msedgewebview2") { "Another app" } else { s };
    (s.chars().take(40).collect(), false)
}

/// From a tab's own message. None: nothing to show.
pub fn from_page(id: u32, m: &Value) -> Option<Song> {
    let s = |k: &str| m[k].as_str().unwrap_or("").trim().chars().take(200).collect::<String>();
    let art = m["art"].as_str().filter(|a| a.starts_with("https://") && a.len() < 1000).unwrap_or("").to_string();
    (m["off"].is_null() && !s("title").is_empty())
        .then(|| Song { src: format!("tab:{id}"), name: String::new(), title: s("title"), artist: s("artist"), art, on: m["on"] == true, next: m["next"] == true, prev: m["prev"] == true })
}

/// The list for the toolbar: tabs first, then apps. `ours`: the titles of our own tabs. Windows also lists what plays in them.
pub fn list(tabs: Vec<Song>, apps: &[Song], ours: &[String], yes: &[String], no: &[String]) -> Value {
    let own = |s: &Song| s.title.len() > 2 && ours.iter().any(|t| t.contains(&s.title)) || tabs.iter().any(|t| t.title == s.title);
    let mut out: Vec<Value> = Vec::new();
    for s in tabs.iter().chain(apps.iter().filter(|s| !own(s))) {
        let id = s.src.strip_prefix("app:");
        let music = id.is_none_or(|id| yes.iter().any(|x| x == id) || app_name(id).1 && !no.iter().any(|x| x == id));
        out.push(serde_json::json!({ "src": s.src, "name": s.name, "title": s.title, "artist": s.artist, "art": s.art, "on": s.on, "next": s.next, "prev": s.prev, "music": music }));
    }
    out.into()
}

/// Pauses music while a website plays with sound. Fed once a second.
#[derive(Default)]
pub struct Auto {
    loud: u32,
    quiet: u32,
    /// What we paused, and for how long.
    held: Vec<(String, u32)>,
    /// What played the last time, and for how many seconds.
    on: Vec<(String, u32)>,
}

impl Auto {
    /// `site`: a page that is not for music makes sound. `songs`: (which, plays now). What to do: (which, "pause" or "play").
    pub fn step(&mut self, site: bool, songs: &[(String, bool)]) -> Vec<(String, &'static str)> {
        let mut todo = Vec::new();
        (self.loud, self.quiet) = if site { (self.loud + 1, 0) } else { (0, self.quiet + 1) };
        let was = std::mem::take(&mut self.on);
        for (s, _) in songs.iter().filter(|s| s.1) {
            let n = was.iter().find(|w| w.0 == *s).map_or(0, |w| w.1);
            self.on.push((s.clone(), n + 1));
        }
        for h in &mut self.held {
            h.1 += 1;
        }
        // Pressed play while the video runs: leave it to the user. The first seconds are our own pause on its way.
        self.held.retain(|h| h.1 < 4 || !self.on.iter().any(|o| o.0 == h.0));
        // Not for a ping: only when it lasts.
        if self.loud == 2 {
            for (s, _) in &self.on {
                if !self.held.iter().any(|h| h.0 == *s) {
                    self.held.push((s.clone(), 0));
                    todo.push((s.clone(), "pause"));
                }
            }
        }
        if self.quiet == 2 {
            for (s, _) in std::mem::take(&mut self.held) {
                if songs.iter().any(|x| x.0 == s && !x.1) {
                    todo.push((s, "play"));
                }
            }
        }
        // One song at a time: a new one stops the one that already played.
        if self.held.is_empty() && todo.is_empty() {
            if let Some((new, _)) = self.on.iter().find(|o| o.1 == 2) {
                todo.extend(self.on.iter().filter(|o| o.0 != *new && o.1 > 2).map(|o| (o.0.clone(), "pause")));
            }
        }
        todo
    }
}

#[cfg(windows)]
pub use imp::spawn;

#[cfg(windows)]
mod imp {
    use super::*;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc::Receiver, Arc};
    use std::time::Duration;
    use windows::Media::Control::*;
    use windows::Storage::Streams::DataReader;

    /// Looks every second while `on`. `tell` gets the list when it changed; `todo` is (app, what).
    pub fn spawn(on: Arc<AtomicBool>, todo: Receiver<(String, String)>, tell: impl Fn(Vec<Song>) -> bool + Send + 'static) {
        std::thread::spawn(move || {
            let mut man = None;
            let mut last: Vec<Song> = Vec::new();
            // The cover of the song each app had last: reading it is the slow part.
            let mut covers: HashMap<String, (String, String)> = HashMap::new();
            loop {
                let job = match todo.recv_timeout(Duration::from_millis(1000)) {
                    Ok(j) => Some(j),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                    Err(_) => return,
                };
                let mut now = Vec::new();
                if on.load(Ordering::Relaxed) {
                    if man.is_none() {
                        man = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|o| o.join()).ok();
                    }
                    if let Some(m) = &man {
                        if let Some((id, what)) = &job {
                            press(m, id, what);
                            std::thread::sleep(Duration::from_millis(200));
                        }
                        now = look(m, &mut covers);
                    }
                }
                if now != last {
                    last = now.clone();
                    if !tell(now) {
                        return;
                    }
                }
            }
        });
    }

    fn all(m: &GlobalSystemMediaTransportControlsSessionManager) -> Vec<(String, GlobalSystemMediaTransportControlsSession)> {
        m.GetSessions().map(|l| l.into_iter().filter_map(|s| Some((s.SourceAppUserModelId().ok()?.to_string(), s))).collect()).unwrap_or_default()
    }

    fn press(m: &GlobalSystemMediaTransportControlsSessionManager, id: &str, what: &str) {
        for (_, s) in all(m).into_iter().filter(|(i, _)| i == id) {
            let _ = match what {
                "next" => s.TrySkipNextAsync(),
                "prev" => s.TrySkipPreviousAsync(),
                "pause" => s.TryPauseAsync(),
                "play" => s.TryPlayAsync(),
                _ => s.TryTogglePlayPauseAsync(),
            }
            .and_then(|o| o.join());
        }
    }

    fn look(m: &GlobalSystemMediaTransportControlsSessionManager, covers: &mut HashMap<String, (String, String)>) -> Vec<Song> {
        let mut out: Vec<Song> = Vec::new();
        for (id, s) in all(m) {
            let Some(mut song) = read(&id, &s) else { continue };
            let key = format!("{}\n{}", song.title, song.artist);
            match covers.get(&id) {
                Some((k, art)) if *k == key => song.art = art.clone(),
                _ => {
                    // The cover often comes a moment after the title: only remember it when there is one.
                    song.art = cover(&s).unwrap_or_default();
                    if !song.art.is_empty() {
                        covers.insert(id, (key, song.art.clone()));
                    }
                }
            }
            if !out.iter().any(|o| o.src == song.src) {
                out.push(song);
            }
        }
        out
    }

    fn read(id: &str, s: &GlobalSystemMediaTransportControlsSession) -> Option<Song> {
        let p = s.TryGetMediaPropertiesAsync().and_then(|o| o.join()).ok()?;
        let i = s.GetPlaybackInfo().ok()?;
        let c = i.Controls().ok()?;
        let title: String = p.Title().ok()?.to_string().chars().take(200).collect();
        (!title.trim().is_empty()).then(|| Song {
            src: format!("app:{id}"),
            name: app_name(id).0,
            title,
            artist: p.Artist().map(|a| a.to_string().chars().take(200).collect()).unwrap_or_default(),
            art: String::new(),
            on: i.PlaybackStatus() == Ok(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing),
            next: c.IsNextEnabled().unwrap_or(false),
            prev: c.IsPreviousEnabled().unwrap_or(false),
        })
    }

    fn cover(s: &GlobalSystemMediaTransportControlsSession) -> Option<String> {
        let f = s.TryGetMediaPropertiesAsync().and_then(|o| o.join()).ok()?.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
        let n = f.Size().ok().filter(|n| (1..1_500_000).contains(n))? as u32;
        let r = DataReader::CreateDataReader(&f.GetInputStreamAt(0).ok()?).ok()?;
        r.LoadAsync(n).ok()?.join().ok()?;
        let mut b = vec![0u8; r.UnconsumedBufferLength().ok()? as usize];
        r.ReadBytes(&mut b).ok()?;
        let kind = if b.starts_with(&[0x89, b'P']) { "png" } else if b.starts_with(&[0xff, 0xd8]) { "jpeg" } else { return None };
        Some(format!("data:image/{kind};base64,{}", crate::store::b64_encode(&b)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_music() {
        assert!(site("https://soundcloud.com/a") && site("https://listen.tidal.com/x") && site("https://music.youtube.com/watch?v=1"));
        assert!(!site("https://www.youtube.com/watch") && !site("https://notsoundcloud.com/") && !site("http://soundcloud.com/") && !site("https://evil.com/soundcloud.com"));
        assert_eq!(app_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), ("Spotify".into(), true));
        assert_eq!(app_name("com.soundcloud.desktop"), ("SoundCloud".into(), true));
        assert_eq!(app_name("Chrome"), ("Chrome".into(), false));
        assert_eq!(app_name("C:\\x\\vlc.exe"), ("vlc".into(), false));
        assert_eq!(app_name("msedgewebview2.exe").0, "Another app");
    }

    #[test]
    fn pauses_for_a_video_and_goes_on() {
        let s = |on| vec![("app:sc".to_string(), on)];
        let pause = vec![("app:sc".to_string(), "pause")];
        let play = vec![("app:sc".to_string(), "play")];
        let mut a = Auto::default();
        for _ in 0..5 { assert!(a.step(false, &s(true)).is_empty()); }
        assert!(a.step(true, &s(true)).is_empty() && a.step(false, &s(true)).is_empty(), "a ping");
        assert!(a.step(false, &s(true)).is_empty(), "nothing was paused, so nothing to start");
        a.step(true, &s(true));
        assert_eq!(a.step(true, &s(true)), pause);
        for _ in 0..9 { assert!(a.step(true, &s(false)).is_empty()); }
        assert!(a.step(false, &s(false)).is_empty(), "maybe the next video");
        assert_eq!(a.step(false, &s(false)), play);
        assert!(a.step(false, &s(true)).is_empty() && a.step(false, &s(true)).is_empty());
        // Paused by the user before: stays so.
        for on in [false, false] { a.step(false, &s(on)); }
        for site in [true, true, true, false, false, false] { assert!(a.step(site, &s(false)).is_empty()); }
        // Play pressed during the video: both go on, and it isn't touched afterwards.
        for _ in 0..3 { a.step(false, &s(true)); }
        a.step(true, &s(true));
        assert_eq!(a.step(true, &s(true)), pause);
        for _ in 0..4 { assert!(a.step(true, &s(false)).is_empty()); }
        for site in [true, true, false, false, false] { assert!(a.step(site, &s(true)).is_empty()); }
        // Another song starts: the first one stops, for good.
        let two = |x, y| vec![("app:sc".to_string(), x), ("tab:1".to_string(), y)];
        assert!(a.step(false, &two(true, true)).is_empty());
        assert_eq!(a.step(false, &two(true, true)), pause);
        for _ in 0..4 { assert!(a.step(false, &two(false, true)).is_empty()); }
        assert!(Auto::default().step(false, &two(true, true)).is_empty() && Auto::default().step(false, &two(true, true)).is_empty());
    }

    #[test]
    fn list_of_songs() {
        let app = |id: &str, t: &str| Song { src: format!("app:{id}"), title: t.into(), ..Default::default() };
        let tab = from_page(7, &serde_json::json!({ "title": "Song A", "on": true, "art": "javascript:1" })).unwrap();
        assert!(tab.src == "tab:7" && tab.on && tab.art.is_empty());
        assert!(from_page(7, &serde_json::json!({ "off": 1, "title": "x" })).is_none());
        let apps = [app("Spotify", "Song B"), app("Chrome", "Video"), app("webview", "Song A"), app("webview2", "Cat video")];
        let l = list(vec![tab], &apps, &["Cat video - YouTube".into()], &[], &[]);
        let l: Vec<_> = l.as_array().unwrap().iter().map(|s| (s["title"].as_str().unwrap().to_string(), s["music"] == true)).collect();
        assert_eq!(l, [("Song A".to_string(), true), ("Song B".into(), true), ("Video".into(), false)], "our own tabs once, a video is not music");
        let l = list(vec![], &apps[..2], &[], &["Chrome".into()], &["Spotify".into()]);
        assert!(l[0]["music"] == false && l[1]["music"] == true, "the user decides");
    }
}

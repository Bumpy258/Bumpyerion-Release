//! The mini player (picture-in-picture): a small window without a frame, always on top, that loads the page again and
//! shows only its video. `pip_button.js` runs in the pages, `pip.js` in the mini player.
use crate::store::Place;
use serde_json::Value;
use tao::dpi::{PhysicalPosition, PhysicalSize};
use tao::window::{ResizeDirection, Window};
use wry::WebView;

const BUTTON_JS: &str = include_str!("pip_button.js");
/// Sites that are for watching: the button shows there.
const SITES: [&str; 13] = ["youtube.com", "twitch.tv", "kick.com", "netflix.com", "disneyplus.com", "primevideo.com", "hulu.com", "max.com", "hbomax.com", "crunchyroll.com", "paramountplus.com", "vimeo.com", "plex.tv"];

/// Where the button shows: our list and the user's own sites. Null: everywhere.
pub fn sites<'a>(all: bool, own: impl Iterator<Item = &'a str>) -> Value {
    if all { Value::Null } else { SITES.into_iter().chain(own).collect::<Vec<_>>().into() }
}

pub fn button(sites: &Value) -> String {
    BUTTON_JS.replace("__SITES__", &sites.to_string())
}
const MINI_JS: &str = include_str!("pip.js");
const GAP: i32 = 12;

pub type Area = (i32, i32, i32, i32);

pub struct Pip {
    pub view: WebView,
    pub win: Window,
    /// The tab or side panel the video came from.
    pub tab: u32,
    pub url: String,
    /// Where the video is (below 0: unknown) and if it plays.
    pub at: (f64, bool),
    ratio: f64,
    /// Being resized: the size before.
    sizing: Option<(i32, i32)>,
}

/// The page to load for a video at second `t`. None: not a web page.
pub fn page(page: &str, t: f64) -> Option<String> {
    if !page.starts_with("http://") && !page.starts_with("https://") {
        return None;
    }
    let host = page.split('/').nth(2).unwrap_or("").to_lowercase();
    if t < 1.0 || !host.ends_with("youtube.com") || page.contains("/shorts/") {
        return Some(page.to_string());
    }
    let mut u = url_without_time(page);
    u.push(if u.contains('?') { '&' } else { '?' });
    Some(format!("{u}t={}s", t.floor() as u64))
}

/// A link that already has a time would win over ours.
fn url_without_time(page: &str) -> String {
    let base = page.split('#').next().unwrap_or(page);
    let Some((path, q)) = base.split_once('?') else { return base.to_string() };
    let q: Vec<&str> = q.split('&').filter(|p| !p.starts_with("t=") && !p.starts_with("start=")).collect();
    if q.is_empty() { path.to_string() } else { format!("{path}?{}", q.join("&")) }
}

pub fn script(m: &Value, opacity: f64) -> String {
    MINI_JS
        .replace("__T__", &format!("{:.1}", m["t"].as_f64().unwrap_or(0.0).max(0.0)))
        .replace("__PAUSED__", if m["paused"] == true { "true" } else { "false" })
        .replace("__BOX__", if m["box"] == true { "true" } else { "false" })
        .replace("__OP__", &format!("{:.2}", opacity.clamp(0.3, 1.0)))
}

/// Where it opens: the last place if that is still on a screen, else at the bottom right.
pub fn first_place(last: Option<&Place>, scale: f64, near: (i32, i32), area: impl Fn((i32, i32)) -> Option<Area>) -> Option<Area> {
    if let Some(p) = last.filter(|p| p.w >= 100 && p.h >= 60) {
        let r = (p.x, p.y, p.w as i32, p.h as i32);
        return Some(inside(r, area((r.0 + r.2 / 2, r.1 + r.3 / 2))?));
    }
    let a = area(near)?;
    let (w, h) = ((480.0 * scale) as i32, (270.0 * scale) as i32);
    Some(inside((a.0 + a.2 - w - GAP, a.1 + a.3 - h - GAP, w, h), a))
}

/// Not bigger than the screen and all of it visible.
fn inside((x, y, w, h): Area, a: Area) -> Area {
    let (w, h) = (w.min(a.2), h.min(a.3));
    (x.clamp(a.0, a.0 + a.2 - w), y.clamp(a.1, a.1 + a.3 - h), w, h)
}

/// Near an edge it goes to it, so near a corner it goes into the corner.
fn snap(r: Area, a: Area, reach: i32) -> Area {
    let (x, y, w, h) = inside(r, a);
    let one = |at: i32, len: i32, from: i32, all: i32| {
        if at - from < reach { from + GAP } else if from + all - at - len < reach { from + all - len - GAP } else { at }
    };
    inside((one(x, w, a.0, a.2), one(y, h, a.1, a.3), w, h), a)
}

/// The shape of the video, so there are no black bars. The side nearest to the screen's edge stays where it is.
fn fit((x, y, w, h): Area, ratio: f64, by_height: bool, a: Area) -> Area {
    let ratio = ratio.clamp(0.3, 4.0);
    let mut nw = if by_height { h as f64 * ratio } else { w as f64 };
    nw = nw.min(a.2 as f64).min(a.3 as f64 * ratio);
    let (nw, nh) = (nw.round() as i32, (nw / ratio).round() as i32);
    let nx = if x + w / 2 > a.0 + a.2 / 2 { x + w - nw } else { x };
    let ny = if y + h / 2 > a.1 + a.3 / 2 { y + h - nh } else { y };
    inside((nx, ny, nw, nh), a)
}

impl Pip {
    pub fn new(win: Window, view: WebView, tab: u32, url: String) -> Pip {
        Pip { view, win, tab, url, at: (-1.0, false), ratio: 0.0, sizing: None }
    }

    fn rect(&self) -> Option<Area> {
        let (p, s) = (self.win.outer_position().ok()?, self.win.inner_size());
        Some((p.x, p.y, s.width as i32, s.height as i32))
    }

    fn put(&self, r: Area) {
        self.win.set_inner_size(PhysicalSize::new(r.2, r.3));
        self.win.set_outer_position(PhysicalPosition::new(r.0, r.1));
    }

    pub fn drag(&mut self) {
        let _ = self.win.drag_window();
    }

    pub fn resize(&mut self, d: &str) {
        use ResizeDirection::*;
        let d = match d { "n" => North, "s" => South, "w" => West, "e" => East, "nw" => NorthWest, "ne" => NorthEast, "sw" => SouthWest, "se" => SouthEast, _ => return };
        self.sizing = self.rect().map(|r| (r.2, r.3));
        let _ = self.win.drag_resize_window(d);
    }

    /// The video's shape is known, or a new one started.
    pub fn shape(&mut self, ratio: f64, area: impl Fn((i32, i32)) -> Option<Area>) -> Option<Place> {
        if !ratio.is_finite() || ratio <= 0.0 {
            return None;
        }
        self.ratio = ratio;
        let r = self.rect()?;
        let to = fit(r, ratio, false, area((r.0 + r.2 / 2, r.1 + r.3 / 2))?);
        self.done(r, to)
    }

    /// The mouse let go after dragging or resizing.
    pub fn drop(&mut self, area: impl Fn((i32, i32)) -> Option<Area>) -> Option<Place> {
        let r = self.rect()?;
        let a = area((r.0 + r.2 / 2, r.1 + r.3 / 2))?;
        let mut to = r;
        if let Some((w, _)) = self.sizing.take() {
            if self.ratio > 0.0 {
                to = fit(r, self.ratio, r.2 == w, a);
            }
        }
        self.done(r, snap(to, a, (40.0 * self.win.scale_factor()) as i32))
    }

    fn done(&self, from: Area, to: Area) -> Option<Place> {
        if from != to {
            self.put(to);
        }
        Some(Place { x: to.0, y: to.1, w: to.2 as u32, h: to.3 as u32, max: false })
    }

    pub fn see_through(&self, v: f64) {
        #[cfg(windows)]
        {
            use tao::platform::windows::WindowExtWindows;
            #[link(name = "user32")]
            extern "system" {
                fn GetWindowLongW(h: isize, i: i32) -> i32;
                fn SetWindowLongW(h: isize, i: i32, v: i32) -> i32;
                fn SetLayeredWindowAttributes(h: isize, key: u32, alpha: u8, flags: u32) -> i32;
            }
            let h = self.win.hwnd() as isize;
            unsafe {
                SetWindowLongW(h, -20, GetWindowLongW(h, -20) | 0x80000);
                SetLayeredWindowAttributes(h, 0, (v.clamp(0.3, 1.0) * 255.0).round() as u8, 2);
            }
        }
        #[cfg(target_os = "linux")]
        {
            use gtk::prelude::WidgetExt;
            use tao::platform::unix::WindowExtUnix;
            self.win.gtk_window().set_opacity(v.clamp(0.3, 1.0));
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        let _ = v;
    }

    /// Windows 11 rounds the corners of every window by itself. Not this one.
    pub fn square(&self) {
        #[cfg(windows)]
        {
            use tao::platform::windows::WindowExtWindows;
            #[link(name = "dwmapi")]
            extern "system" {
                fn DwmSetWindowAttribute(h: isize, a: u32, v: *const u32, n: u32) -> i32;
            }
            unsafe { DwmSetWindowAttribute(self.win.hwnd() as isize, 33, &1, 4) };
        }
    }
}

/// Is the left mouse button down?
#[cfg(windows)]
pub fn held() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(k: i32) -> i16;
        fn GetSystemMetrics(i: i32) -> i32;
    }
    // 23: the buttons are swapped for left-handed people.
    unsafe { GetAsyncKeyState(if GetSystemMetrics(23) != 0 { 2 } else { 1 }) < 0 }
}
#[cfg(not(windows))]
pub fn held() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: Area = (0, 0, 1920, 1040);

    #[test]
    fn opens_where_it_was() {
        let at = |x, y| Place { x, y, w: 640, h: 360, max: false };
        let area = |_| Some(A);
        assert_eq!(first_place(Some(&at(100, 200)), 1.0, (0, 0), area), Some((100, 200, 640, 360)));
        assert_eq!(first_place(Some(&at(3000, 200)), 1.0, (0, 0), area), Some((1280, 200, 640, 360)), "its screen is gone: still visible");
        assert_eq!(first_place(None, 1.5, (0, 0), area), Some((1920 - 720 - 12, 1040 - 405 - 12, 720, 405)));
        assert_eq!(first_place(None, 1.0, (0, 0), |_| None), None);
    }

    #[test]
    fn snaps_into_corners() {
        assert_eq!(snap((20, 30, 480, 270), A, 40), (12, 12, 480, 270));
        assert_eq!(snap((1430, 760, 480, 270), A, 40), (1428, 758, 480, 270));
        assert_eq!(snap((700, 300, 480, 270), A, 40), (700, 300, 480, 270), "in the middle it stays");
        assert_eq!(snap((-200, 300, 480, 270), A, 40).0, 12);
        assert_eq!(snap((0, 0, 4000, 3000), A, 40), (0, 0, 1920, 1040));
    }

    #[test]
    fn takes_the_shape_of_the_video() {
        assert_eq!(fit((1428, 758, 480, 270), 1.0, false, A), (1428, 548, 480, 480), "grows away from the corner");
        assert_eq!(fit((12, 12, 480, 540), 16.0 / 9.0, true, A), (12, 12, 960, 540));
        let tall = fit((12, 12, 900, 500), 9.0 / 16.0, false, A);
        assert!(tall.3 <= 1040 && (tall.2 as f64 / tall.3 as f64 - 0.5625).abs() < 0.01);
    }

    #[test]
    fn button_only_where_wanted() {
        let s = sites(false, ["my.site"].into_iter());
        assert!(s.as_array().unwrap().iter().any(|x| x == "my.site") && !s.to_string().contains("facebook"));
        assert!(button(&s).contains("\"youtube.com\"") && button(&sites(true, [].into_iter())).contains("SITES = null"));
    }

    #[test]
    fn right_page_and_time() {
        assert_eq!(page("https://www.youtube.com/watch?v=a&t=5s#x", 42.7).unwrap(), "https://www.youtube.com/watch?v=a&t=42s");
        assert_eq!(page("https://www.youtube.com/watch?v=a", 0.2).unwrap(), "https://www.youtube.com/watch?v=a");
        assert_eq!(page("https://a.com/v?t=5", 42.0).unwrap(), "https://a.com/v?t=5");
        assert!(page("file:///c:/x", 1.0).is_none() && page("javascript:1", 1.0).is_none());
        let s = script(&serde_json::json!({ "t": 5.25, "box": true, "paused": "\"+x" }), 9.0);
        assert!(s.contains("T = 5.2") && s.contains("BOX = true") && s.contains("PAUSED = false") && s.contains("OP = 1.00"));
    }
}

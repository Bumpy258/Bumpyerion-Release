//! Small persistent data (bookmarks, history, last session) plus download helpers.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("ferrox")
}

/// Read a settings file. One that can't be understood is kept as `<name>.bad`, not overwritten.
pub fn load_json<T: DeserializeOwned + Default>(name: &str) -> T {
    let path = config_dir().join(name);
    let Ok(bytes) = std::fs::read(&path) else { return T::default() };
    serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        let _ = std::fs::rename(&path, path.with_file_name(format!("{name}.bad")));
        T::default()
    })
}

pub fn save_json<T: Serialize>(name: &str, value: &T) {
    if let Ok(json) = serde_json::to_vec(value) {
        let _ = write_atomic(&config_dir().join(name), &json);
    }
}

/// Write to a temp file, flush it to disk, then swap it in: a crash can't leave a half-written file.
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

/// Everything a backup holds. History and open tabs are left out on purpose.
const BACKUP_FILES: [&str; 10] =
    ["settings.json", "words.json", "bookmarks.json", "workspaces.json", "userscripts.json", "habits.json", "reading.json", "pw_never.json", "corner.json", "vault.json"];

/// One JSON file with your data. The vault stays encrypted; the AI key (plain text) is left out.
pub fn make_backup() -> String {
    let mut files = serde_json::Map::new();
    for name in BACKUP_FILES {
        let Ok(bytes) = std::fs::read(config_dir().join(name)) else { continue };
        let Ok(mut v) = serde_json::from_slice::<serde_json::Value>(&bytes) else { continue };
        if name == "settings.json" {
            if let Some(o) = v.as_object_mut() {
                for k in ["ai_key", "ai_enabled", "update_repo"] {
                    o.remove(k);
                }
            }
        }
        files.insert(name.into(), v);
    }
    let themes: Vec<String> = std::fs::read_dir(config_dir().join("themes")).into_iter().flatten().flatten().filter_map(|f| {
        let name = f.file_name().to_string_lossy().to_string();
        name.strip_suffix(".txt").map(theme_pic).filter(|d| !d.is_empty())
    }).collect();
    serde_json::json!({ "ferrox_backup": 1, "files": files, "themes": themes }).to_string()
}

/// A backup once a week, in Documents. The last four stay. `today`: "2027-01-02".
pub fn weekly_backup(dir: &Path, today: &str) -> bool {
    const NAME: &str = "Bumpyerion-backup-";
    let mut old: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .map(|f| f.file_name().to_string_lossy().to_string())
        .filter(|n| n.strip_prefix(NAME).and_then(|n| n.strip_suffix(".json")).is_some_and(|d| d.len() == 10 && d.bytes().all(|b| b.is_ascii_digit() || b == b'-')))
        .collect();
    old.sort();
    let fresh = |n: &String| std::fs::metadata(dir.join(n)).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().map_or(true, |e| e.as_secs() < 7 * 86_400 - 3600));
    if old.last().is_some_and(fresh) || write_atomic(&dir.join(format!("{NAME}{today}.json")), make_backup().as_bytes()).is_err() {
        return false;
    }
    for n in old.iter().rev().skip(3) {
        let _ = std::fs::remove_file(dir.join(n));
    }
    true
}

pub fn backups_dir() -> PathBuf {
    downloads_dir().with_file_name("Documents").join("Bumpyerion backups")
}

fn backup_files(text: &str) -> Option<Vec<(&'static str, String)>> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    if v["ferrox_backup"] != 1 {
        return None;
    }
    let f = v["files"].as_object()?;
    let found: Vec<_> = BACKUP_FILES.iter().filter_map(|n| Some((*n, f.get(*n)?.to_string()))).collect();
    (!found.is_empty()).then_some(found)
}

/// Check a backup and leave it for the next start (the running app would overwrite the files).
pub fn queue_restore(text: &str) -> bool {
    backup_files(text).is_some() && write_atomic(&config_dir().join("restore.json"), text.as_bytes()).is_ok()
}

/// Runs first at startup. Files being replaced are kept as `<name>.old`.
pub fn apply_restore() {
    let queued = config_dir().join("restore.json");
    let Ok(text) = std::fs::read_to_string(&queued) else { return };
    for pic in serde_json::from_str::<serde_json::Value>(&text).ok().and_then(|v| v["themes"].as_array().cloned()).unwrap_or_default().iter().take(200) {
        let _ = save_theme_pic(pic.as_str().unwrap_or("")); // checks what it is
    }
    for (name, json) in backup_files(&text).unwrap_or_default() {
        let path = config_dir().join(name);
        let _ = std::fs::rename(&path, path.with_file_name(format!("{name}.old")));
        let _ = write_atomic(&path, json.as_bytes());
    }
    let _ = std::fs::remove_file(queued);
}

fn theme_pic_file(id: &str) -> Option<PathBuf> {
    crate::control::valid_pic(id).then(|| config_dir().join("themes").join(format!("{id}.txt")))
}

/// Keep a theme's picture (a data: address). Gives its name.
pub fn save_theme_pic(data: &str) -> Option<String> {
    let (kind, body) = data.strip_prefix("data:image/")?.split_once(";base64,")?;
    if !["jpeg", "gif", "png", "webp"].contains(&kind) || data.len() > 12_000_000 || body.len() < 20 || !body.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b)) {
        return None;
    }
    let id = crate::update::hash(data.as_bytes())[..16].to_string();
    let file = theme_pic_file(&id)?;
    std::fs::create_dir_all(file.parent()?).ok()?;
    write_atomic(&file, data.as_bytes()).ok()?;
    Some(id)
}

pub fn theme_pic(id: &str) -> String {
    theme_pic_file(id).and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default()
}

/// Pictures no theme uses any more.
pub fn drop_theme_pics(used: &[&str]) {
    for f in std::fs::read_dir(config_dir().join("themes")).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().to_string();
        if name.strip_suffix(".txt").is_some_and(|id| crate::control::valid_pic(id) && !used.contains(&id)) {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

/// One page saved to read later.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct ReadItem {
    pub url: String,
    pub title: String,
    pub added: u64,
    pub read: bool,
}

pub const READING_MAX: usize = 500;

/// Adds a web page to the top of the reading list (again if it was there). False for non-web pages.
pub fn reading_add(list: &mut Vec<ReadItem>, url: &str, title: &str, now: u64) -> bool {
    let l = url.to_ascii_lowercase();
    if !(l.starts_with("http://") || l.starts_with("https://")) || url.len() > 2000 {
        return false;
    }
    list.retain(|r| r.url != url);
    let t = title.trim();
    let title: String = if t.is_empty() || t == "Loading..." { host_of(url).unwrap_or_else(|| url.to_string()) } else { t.chars().take(200).collect() };
    list.insert(0, ReadItem { url: url.to_string(), title, added: now, read: false });
    list.truncate(READING_MAX);
    true
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    /// Folder name; empty means the top level. "Speed Dial" feeds the start page tiles.
    pub folder: String,
    /// Show only the site's icon in the bookmarks bar.
    pub icon: bool,
}

impl Default for Bookmark {
    fn default() -> Self {
        Bookmark { title: String::new(), url: String::new(), folder: String::new(), icon: false }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct HistoryItem {
    pub title: String,
    pub url: String,
    /// Unix seconds.
    pub time: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct SessionTab {
    pub url: String,
    pub title: String,
    pub pinned: bool,
    /// 0 = no group, 1..=6 = coloured group.
    pub group: u8,
    /// Seconds into the video, and pixels down the page.
    #[serde(skip_serializing_if = "zero")]
    pub at: u32,
    #[serde(skip_serializing_if = "zero")]
    pub down: u32,
}

fn zero(n: &u32) -> bool {
    *n == 0
}

impl Default for SessionTab {
    fn default() -> Self {
        SessionTab { url: String::new(), title: String::new(), pinned: false, group: 0, at: 0, down: 0 }
    }
}

/// Where a window was, in screen pixels: the outer corner, and the size inside the frame.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub max: bool,
}

impl Place {
    /// Can the window still be grabbed there? Its screen may be gone. Screens are (x, y, width, height).
    pub fn on_screen(&self, screens: &[(i32, i32, i32, i32)]) -> bool {
        self.w >= 200 && self.h >= 200 && screens.iter().any(|&(x, y, w, h)| {
            let seen = (self.x + self.w as i32).min(x + w) - self.x.max(x);
            seen >= 120 && self.y >= y - 12 && self.y < y + h - 60
        })
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Session {
    pub tabs: Vec<SessionTab>,
    pub active: usize,
    /// More windows, when there were several.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<Session>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Record a visit. A repeat of the most recent URL only refreshes it.
pub fn add_history(list: &mut Vec<HistoryItem>, url: &str, title: &str, time: u64, cap: usize) {
    if let Some(last) = list.last_mut() {
        if last.url == url {
            last.time = time;
            if !title.is_empty() {
                last.title = title.to_string();
            }
            return;
        }
    }
    list.push(HistoryItem { title: title.to_string(), url: url.to_string(), time });
    if list.len() > cap {
        let extra = list.len() - cap;
        list.drain(..extra);
    }
}

/// Every page once, newest first, with how often it was opened. For the address bar.
pub fn pages(list: &[HistoryItem], max: usize) -> Vec<serde_json::Value> {
    let mut count = std::collections::HashMap::<&str, u32>::new();
    for h in list {
        *count.entry(&h.url).or_default() += 1;
    }
    list.iter()
        .rev()
        .filter_map(|h| count.remove(h.url.as_str()).map(|n| serde_json::json!({ "title": h.title, "url": h.url, "time": h.time, "n": n })))
        .take(max)
        .collect()
}

/// The "(9)" at the start of many page titles: unread notifications.
pub fn unread_count(title: &str) -> u32 {
    let t = title.trim_start();
    let Some(rest) = t.strip_prefix('(') else { return 0 };
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || !rest[digits.len()..].starts_with(')') {
        return 0;
    }
    digits.parse().unwrap_or(0)
}

/// Encode a PowerShell script for `-EncodedCommand` (base64 of UTF-16LE), which avoids
/// every command-line quoting problem.
pub fn ps_encoded(script: &str) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let mut out = String::new();
    for ch in bytes.chunks(3) {
        let n = (ch[0] as u32) << 16 | (*ch.get(1).unwrap_or(&0) as u32) << 8 | *ch.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18 & 63) as usize] as char);
        out.push(T[(n >> 12 & 63) as usize] as char);
        out.push(if ch.len() > 1 { T[(n >> 6 & 63) as usize] as char } else { '=' });
        out.push(if ch.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    out
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 (with padding).
pub fn b64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() / 3 * 4 + 4);
    for ch in bytes.chunks(3) {
        let n = (ch[0] as u32) << 16 | (*ch.get(1).unwrap_or(&0) as u32) << 8 | *ch.get(2).unwrap_or(&0) as u32;
        out.push(B64[(n >> 18 & 63) as usize] as char);
        out.push(B64[(n >> 12 & 63) as usize] as char);
        out.push(if ch.len() > 1 { B64[(n >> 6 & 63) as usize] as char } else { '=' });
        out.push(if ch.len() > 2 { B64[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// Standard base64 decoder; None on any invalid character or length.
pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let s = s.trim_end_matches('=');
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = B64.iter().position(|b| *b == c)? as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits & 0xff) as u8);
        }
    }
    if s.len() % 4 == 1 {
        return None;
    }
    Some(out)
}

/// Bookmarks from a Chromium-style "Bookmarks" file (Opera, Opera GX, Chrome, Edge, Brave).
/// The folder is the bookmark's nearest parent folder; the bookmarks bar itself is the top level.
pub fn parse_chromium_bookmarks(json: &str) -> Vec<Bookmark> {
    fn walk(node: &serde_json::Value, folder: &str, depth: usize, out: &mut Vec<Bookmark>) {
        if depth > 12 || out.len() > 20000 {
            return;
        }
        match node["type"].as_str() {
            Some("url") => out.push(Bookmark {
                title: node["name"].as_str().unwrap_or("").chars().take(200).collect(),
                url: node["url"].as_str().unwrap_or("").to_string(),
                folder: folder.chars().take(60).collect(),
                icon: node["name"].as_str().unwrap_or("").trim().is_empty(), // how other browsers do icon-only
            }),
            Some("folder") => {
                let name = node["name"].as_str().unwrap_or("");
                if let Some(kids) = node["children"].as_array() {
                    for k in kids {
                        walk(k, if name.is_empty() { folder } else { name }, depth + 1, out);
                    }
                }
            }
            _ => {}
        }
    }
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let mut out = Vec::new();
    if let Some(roots) = v["roots"].as_object() {
        for (key, root) in roots {
            if let Some(kids) = root["children"].as_array() {
                // The bar's own items sit at the top level; "Other" and "Synced" keep their names.
                let top = if key == "bookmark_bar" { "" } else { root["name"].as_str().unwrap_or("") };
                for k in kids {
                    walk(k, top, 0, &mut out);
                }
            }
        }
    }
    clean_bookmarks(out)
}

/// Browsers whose bookmarks can be imported: (label, path of the Bookmarks file).
pub fn browser_bookmark_files() -> Vec<(String, PathBuf)> {
    let mut cands: Vec<(&str, PathBuf)> = Vec::new();
    #[cfg(windows)]
    {
        let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        if let Some(r) = &roaming {
            cands.push(("Opera", r.join("Opera Software").join("Opera Stable")));
            cands.push(("Opera GX", r.join("Opera Software").join("Opera GX Stable")));
        }
        if let Some(l) = &local {
            cands.push(("Chrome", l.join("Google").join("Chrome").join("User Data")));
            cands.push(("Edge", l.join("Microsoft").join("Edge").join("User Data")));
            cands.push(("Brave", l.join("BraveSoftware").join("Brave-Browser").join("User Data")));
            cands.push(("Vivaldi", l.join("Vivaldi").join("User Data")));
        }
    }
    #[cfg(not(windows))]
    {
        let cfg = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
        if let Some(c) = &cfg {
            cands.push(("Chrome", c.join("google-chrome")));
            cands.push(("Chromium", c.join("chromium")));
            cands.push(("Brave", c.join("BraveSoftware").join("Brave-Browser")));
            cands.push(("Edge", c.join("microsoft-edge")));
            cands.push(("Vivaldi", c.join("vivaldi")));
            cands.push(("Opera", c.join("opera")));
        }
    }
    let mut out = Vec::new();
    for (name, base) in cands {
        // Opera keeps the file right in its folder; the others use profile folders.
        let direct = base.join("Bookmarks");
        if direct.is_file() {
            out.push((name.to_string(), direct));
            continue;
        }
        for prof in ["Default", "Profile 1", "Profile 2", "Profile 3"] {
            let f = base.join(prof).join("Bookmarks");
            if f.is_file() {
                let label = if prof == "Default" { name.to_string() } else { format!("{name} ({prof})") };
                out.push((label, f));
            }
        }
    }
    out
}

/// Host of an http(s) URL, lower-case, without "www." or a port.
pub fn host_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let auth = rest.split(['/', '?', '#']).next()?;
    let auth = auth.rsplit('@').next()?;
    let host = if auth.starts_with('[') { auth } else { auth.split(':').next()? };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    if host.is_empty() || host.len() > 253 || host.chars().any(|c| c.is_whitespace() || c == '\'' || c == '"') {
        None
    } else {
        Some(host)
    }
}

/// Keep only sane imported bookmarks (http/https, bounded sizes).
pub fn clean_bookmarks(list: Vec<Bookmark>) -> Vec<Bookmark> {
    list.into_iter()
        .filter(|b| (b.url.starts_with("https://") || b.url.starts_with("http://")) && b.url.len() <= 2000 && !b.url.contains(char::is_whitespace))
        .map(|b| Bookmark {
            title: b.title.trim().chars().take(200).collect(),
            url: b.url,
            folder: b.folder.trim().chars().take(60).collect(),
            icon: b.icon,
        })
        .collect()
}

/// Add `incoming` bookmarks that aren't already there (by URL), up to `cap` total.
/// Returns how many were added.
pub fn merge_bookmarks(existing: &mut Vec<Bookmark>, incoming: Vec<Bookmark>, cap: usize) -> usize {
    let mut n = 0;
    for b in incoming {
        if existing.len() >= cap {
            break;
        }
        if !existing.iter().any(|e| e.url == b.url) {
            existing.push(b);
            n += 1;
        }
    }
    n
}

/// Most-visited sites from history as (url, title), one entry per host.
pub fn frequent_sites(history: &[HistoryItem], n: usize) -> Vec<(String, String)> {
    let mut counts: Vec<(String, u32, String, String)> = Vec::new(); // host, count, url, title
    for h in history {
        let Some(host) = host_of(&h.url) else { continue };
        match counts.iter_mut().find(|c| c.0 == host) {
            Some(c) => {
                c.1 += 1;
                if !h.title.is_empty() {
                    c.3 = h.title.clone();
                }
            }
            None => {
                let root = h.url.splitn(4, '/').take(3).collect::<Vec<_>>().join("/");
                counts.push((host, 1, root, h.title.clone()));
            }
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1));
    counts.into_iter().take(n).map(|c| (c.2, if c.3.is_empty() { c.0 } else { c.3 })).collect()
}

// ---- downloads ------------------------------------------------------------

pub fn downloads_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join("Downloads"))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Strip anything Windows (and Linux) don't allow in a file name.
pub fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let cleaned = cleaned.trim().trim_end_matches('.').trim();
    if cleaned.is_empty() { "download".to_string() } else { cleaned.to_string() }
}

pub fn filename_from_url(url: &str) -> String {
    let no_query = url.split(['?', '#']).next().unwrap_or(url);
    let last = no_query.rsplit('/').next().unwrap_or("");
    sanitize_filename(last)
}

/// `name`, or `name (1)`, `name (2)`... if it already exists in `dir`.
/// The file in `dir` that a download called `name` would clash with. The web engine has usually
/// already turned "a.zip" into "a (1).zip" by the time we hear about it, so that is undone first,
/// unless the address itself has the number in it.
pub fn same_name(dir: &Path, name: &str, url: &str) -> Option<PathBuf> {
    let is_file = |p: &Path| std::fs::symlink_metadata(p).map_or(false, |m| m.is_file());
    let p = Path::new(name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    if let Some((base, n)) = stem.strip_suffix(')').and_then(|s| s.rsplit_once(" (")) {
        let numbered = !base.is_empty() && !n.is_empty() && n.len() < 4 && n.chars().all(|c| c.is_ascii_digit());
        let file = url.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("");
        if numbered && !file.contains(&format!("({n})")) && !file.to_lowercase().contains(&format!("%28{n}%29")) {
            let old = dir.join(match p.extension().and_then(|e| e.to_str()) {
                Some(e) => format!("{base}.{e}"),
                None => base.to_string(),
            });
            if is_file(&old) {
                return Some(old);
            }
        }
    }
    let old = dir.join(name);
    is_file(&old).then_some(old)
}

/// The folder for downloads: the chosen one, or Downloads when that one is not there right now
/// (a USB stick that is out, for example).
pub fn download_folder(chosen: &str) -> PathBuf {
    let p = Path::new(chosen);
    if !chosen.is_empty() && p.is_absolute() && p.is_dir() { p.to_path_buf() } else { downloads_dir() }
}

/// Move a finished download to another folder, also to another drive. The file only gets its
/// final name once it is complete, and the original goes last.
pub fn move_into(file: &Path, dir: &Path) -> Option<PathBuf> {
    let name = file.file_name()?.to_str()?;
    if !file.is_file() || !dir.is_dir() {
        return None;
    }
    if file.parent() == Some(dir) {
        return Some(file.to_path_buf());
    }
    let to = unique_path(dir, name);
    if std::fs::rename(file, &to).is_ok() {
        return Some(to);
    }
    let part = dir.join(format!("{name}.ferrox-part"));
    let ok = std::fs::copy(file, &part).is_ok() && std::fs::rename(&part, &to).is_ok();
    if !ok {
        let _ = std::fs::remove_file(&part);
        return None;
    }
    let _ = std::fs::remove_file(file);
    Some(to)
}

/// Put a finished download in the place of an older file, in one step. When that fails (the old
/// file is open in another program, for example) both files stay as they are.
pub fn replace_file(new: &Path, old: &Path) -> bool {
    new != old && new.is_file() && std::fs::rename(new, old).is_ok()
}

pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let p = Path::new(name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("download");
    let ext = p.extension().and_then(|s| s.to_str());
    for i in 1..1000 {
        let candidate = match ext {
            Some(e) => format!("{stem} ({i}).{e}"),
            None => format!("{stem} ({i})"),
        };
        let path = dir.join(candidate);
        if !path.exists() {
            return path;
        }
    }
    first
}

/// File types that can run code. We never launch these from the downloads list;
/// the user can still reveal them in Explorer.
pub fn is_risky_ext(path: &Path) -> bool {
    const RISKY: &[&str] = &[
        "exe", "msi", "bat", "cmd", "com", "scr", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf",
        "wsh", "hta", "jar", "lnk", "reg", "dll", "cpl", "msc", "pif", "appx", "msix", "iso",
    ];
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| RISKY.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_stay_reachable() {
        let screens = [(0, 0, 1920, 1080), (1920, 200, 1280, 720)];
        let at = |x, y| super::Place { x, y, w: 1000, h: 700, max: false }.on_screen(&screens);
        assert!(at(100, 50) && at(-8, -8) && at(2000, 300) && at(-800, 0), "on a screen, or a good part of it");
        assert!(!at(-950, 0) && !at(5000, 100) && !at(100, 1070) && !at(100, -400) && !at(2000, 950), "gone, or only a sliver");
        assert!(!super::Place::default().on_screen(&screens));
    }

    #[test]
    fn download_folders() {
        let d = std::env::temp_dir().join(format!("ferrox-dir-{}", std::process::id()));
        let (a, b) = (d.join("a"), d.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        assert_eq!(super::download_folder(a.to_str().unwrap()), a);
        for bad in ["", "relative", d.join("gone").to_str().unwrap()] {
            assert_eq!(super::download_folder(bad), super::downloads_dir(), "{bad}");
        }
        std::fs::write(a.join("x.zip"), "new").unwrap();
        std::fs::write(b.join("x.zip"), "old").unwrap();
        assert_eq!(super::move_into(&a.join("x.zip"), &b), Some(b.join("x (1).zip")), "never over another file");
        assert!(!a.join("x.zip").exists() && std::fs::read_to_string(b.join("x.zip")).unwrap() == "old");
        assert_eq!(super::move_into(&b.join("x.zip"), &b), Some(b.join("x.zip")), "already there");
        assert!(super::move_into(&a.join("gone"), &b).is_none() && super::move_into(&b.join("x.zip"), &d.join("gone")).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn downloads_with_the_same_name() {
        let d = std::env::temp_dir().join(format!("ferrox-same-{}", std::process::id()));
        std::fs::create_dir_all(d.join("folder")).unwrap();
        std::fs::write(d.join("a.zip"), "old").unwrap();
        let hit = |n: &str, u: &str| super::same_name(&d, n, u).map(|p| p.file_name().unwrap().to_string_lossy().to_string());
        assert_eq!(hit("a.zip", ""), Some("a.zip".into()));
        assert_eq!(hit("a (1).zip", "https://x.com/a.zip?k=1"), Some("a.zip".into()), "renamed by the engine");
        assert_eq!(hit("a (1).zip", "https://x.com/a%20(1).zip"), None, "really called that");
        assert_eq!(hit("a (1).zip", "https://x.com/a%20%281%29.zip"), None);
        assert_eq!(hit("b.zip", ""), None);
        assert_eq!(hit("b (1).zip", ""), None);
        assert_eq!(hit("folder", ""), None, "never a folder");
        std::fs::write(d.join("a (1).zip"), "new").unwrap();
        assert!(super::replace_file(&d.join("a (1).zip"), &d.join("a.zip")));
        assert!(std::fs::read_to_string(d.join("a.zip")).unwrap() == "new" && !d.join("a (1).zip").exists());
        assert!(!super::replace_file(&d.join("gone.zip"), &d.join("a.zip")) && !super::replace_file(&d.join("a.zip"), &d.join("a.zip")));
        assert_eq!(std::fs::read_to_string(d.join("a.zip")).unwrap(), "new");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn config_files_survive_damage_and_restore() {
        let dir = std::env::temp_dir().join(format!("ferrox-store-{}", std::process::id()));
        // Only this test reads the config folder.
        std::env::set_var(if cfg!(windows) { "APPDATA" } else { "XDG_CONFIG_HOME" }, &dir);
        save_json("x.json", &vec![1, 2, 3]);
        assert_eq!(load_json::<Vec<i32>>("x.json"), vec![1, 2, 3]);
        std::fs::write(config_dir().join("x.json"), "[1, 2").unwrap();
        assert!(load_json::<Vec<i32>>("x.json").is_empty());
        save_json("x.json", &vec![9]);
        assert_eq!(std::fs::read_to_string(config_dir().join("x.json.bad")).unwrap(), "[1, 2");

        // Backup and restore.
        save_json("settings.json", &serde_json::json!({ "theme": "ice", "ai_key": "sk-secret" }));
        save_json("bookmarks.json", &serde_json::json!([{ "title": "a", "url": "https://a.com" }]));
        let pic = save_theme_pic("data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAAB").unwrap();
        save_json("words.json", &serde_json::json!(["bumpy"]));
        let backup = make_backup();
        drop_theme_pics(&[]);
        assert!(theme_pic(&pic).is_empty() && backup.contains("bumpy"));
        let week = dir.join("weekly");
        for d in ["2026-12-01", "2026-12-08", "2026-12-15", "2026-12-22"] {
            write_atomic(&week.join(format!("Bumpyerion-backup-{d}.json")), b"{}").unwrap();
        }
        std::fs::write(week.join("Bumpyerion-backup-mine.json"), "x").unwrap();
        assert!(!weekly_backup(&week, "2026-12-23"), "the last one is from this week");
        std::fs::File::options().write(true).open(week.join("Bumpyerion-backup-2026-12-22.json")).unwrap().set_modified(SystemTime::now() - std::time::Duration::from_secs(8 * 86_400)).unwrap();
        assert!(weekly_backup(&week, "2026-12-30"));
        let mut left: Vec<String> = std::fs::read_dir(&week).unwrap().flatten().map(|f| f.file_name().to_string_lossy().to_string()).collect();
        left.sort();
        assert_eq!(left, ["08", "15", "22", "30"].map(|d| format!("Bumpyerion-backup-2026-12-{d}.json")).into_iter().chain(["Bumpyerion-backup-mine.json".to_string()]).collect::<Vec<_>>());
        assert!(!backup.contains("sk-secret"));
        save_json("bookmarks.json", &serde_json::json!([]));
        assert!(!queue_restore("{}") && !queue_restore(r#"{"ferrox_backup":1,"files":{"../evil.json":1}}"#));
        assert!(queue_restore(&backup));
        apply_restore();
        assert_eq!(load_json::<Vec<Bookmark>>("bookmarks.json").len(), 1);
        assert!(theme_pic(&pic).starts_with("data:image/png"), "theme pictures come back");
        assert_eq!(std::fs::read_to_string(config_dir().join("bookmarks.json.old")).unwrap(), "[]");
        assert!(!config_dir().join("restore.json").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reading_list_adds_dedupes_and_caps() {
        use super::*;
        let mut l: Vec<ReadItem> = Vec::new();
        assert!(reading_add(&mut l, "https://a.com/x", "A page", 5));
        assert!(reading_add(&mut l, "https://b.com/", "", 6));
        assert!(!reading_add(&mut l, "ferrox://corner", "Home", 7));
        assert!(!reading_add(&mut l, "javascript:alert(1)", "x", 7));
        assert!(!reading_add(&mut l, "file:///c:/a.txt", "x", 7));
        assert_eq!(l[0].title, "b.com");
        l[1].read = true;
        assert!(reading_add(&mut l, "https://a.com/x", "A page", 9)); // saved again: on top, unread
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].url.as_str(), l[0].read, l[0].added), ("https://a.com/x", false, 9));
        for i in 0..600 {
            reading_add(&mut l, &format!("https://s.com/{i}"), "t", i);
        }
        assert_eq!(l.len(), READING_MAX);
    }

    #[test]
    fn base64_roundtrip_and_chromium_bookmarks() {
        for n in 0..40usize {
            let data: Vec<u8> = (0..n).map(|i| (i * 37 + 11) as u8).collect();
            assert_eq!(b64_decode(&b64_encode(&data)).unwrap(), data, "n={n}");
        }
        assert_eq!(b64_encode(b"Man"), "TWFu");
        assert!(b64_decode("@@@@").is_none());
        let json = r#"{"roots":{"bookmark_bar":{"name":"Bookmarks bar","children":[
            {"type":"url","name":"Top","url":"https://top.com/"},
            {"type":"folder","name":"Work","children":[
              {"type":"url","name":"Docs","url":"https://docs.com/"},
              {"type":"folder","name":"Deep","children":[{"type":"url","name":"D","url":"https://deep.com/"}]},
              {"type":"url","name":"Bad","url":"javascript:alert(1)"}]}]},
          "other":{"name":"Other bookmarks","children":[{"type":"url","name":"O","url":"https://o.com/"}]}}}"#;
        let b = parse_chromium_bookmarks(json);
        let f = |u: &str| b.iter().find(|x| x.url == u).map(|x| x.folder.clone());
        assert_eq!(b.len(), 4);
        assert_eq!(f("https://top.com/"), Some(String::new()));
        assert_eq!(f("https://docs.com/"), Some("Work".into()));
        assert_eq!(f("https://deep.com/"), Some("Deep".into()));
        assert_eq!(f("https://o.com/"), Some("Other bookmarks".into()));
        assert!(parse_chromium_bookmarks("not json").is_empty());
    }

    use super::*;

    #[test]
    fn pages_once_with_a_count() {
        let mut h = Vec::new();
        for (i, u) in ["https://a.com/", "https://b.com/", "https://a.com/"].iter().enumerate() {
            add_history(&mut h, u, &format!("T{i}"), i as u64, 100);
        }
        let p = pages(&h, 10);
        assert!(p.len() == 2 && p[0]["url"] == "https://a.com/" && p[0]["n"] == 2 && p[0]["title"] == "T2" && p[1]["n"] == 1);
        assert_eq!(pages(&h, 1).len(), 1);
    }

    #[test]
    fn history_dedupes_and_caps() {
        let mut h = Vec::new();
        add_history(&mut h, "https://a.com", "A", 1, 3);
        add_history(&mut h, "https://a.com", "A2", 2, 3);
        assert_eq!(h.len(), 1);
        assert_eq!((h[0].title.as_str(), h[0].time), ("A2", 2));
        for (i, u) in ["b", "c", "d"].iter().enumerate() {
            add_history(&mut h, &format!("https://{u}.com"), u, 10 + i as u64, 3);
        }
        assert_eq!(h.len(), 3);
        assert_eq!(h[0].url, "https://b.com");
    }

    #[test]
    fn filenames() {
        assert_eq!(sanitize_filename("a<b>:c?.txt"), "a_b__c_.txt");
        assert_eq!(sanitize_filename("   "), "download");
        assert_eq!(filename_from_url("https://x.com/dir/file.zip?token=1#top"), "file.zip");
        assert_eq!(filename_from_url("https://x.com/"), "download");
    }

    #[test]
    fn unique_names() {
        let dir = std::env::temp_dir().join(format!("ferrox-test-{}", now_secs()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = unique_path(&dir, "a.txt");
        assert_eq!(first, dir.join("a.txt"));
        std::fs::write(&first, "x").unwrap();
        let second = unique_path(&dir, "a.txt");
        assert_eq!(second, dir.join("a (1).txt"));
        std::fs::write(&second, "x").unwrap();
        assert_eq!(unique_path(&dir, "a.txt"), dir.join("a (2).txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn risky_extensions() {
        assert!(is_risky_ext(Path::new("C:/x/Setup.EXE")));
        assert!(is_risky_ext(Path::new("run.ps1")));
        assert!(!is_risky_ext(Path::new("photo.png")));
        assert!(!is_risky_ext(Path::new("noext")));
    }

    #[test]
    fn hosts_and_imports() {
        assert_eq!(host_of("https://www.Example.com:8080/a?b#c").as_deref(), Some("example.com"));
        assert_eq!(host_of("http://user:pw@x.org/").as_deref(), Some("x.org"));
        assert_eq!(host_of("ftp://x.org"), None);
        assert_eq!(host_of("https:///x"), None);
        let list = vec![
            Bookmark { title: " A ".into(), url: "https://a.com/".into(), folder: " F ".into(), ..Default::default() },
            Bookmark { title: "bad".into(), url: "javascript:alert(1)".into(), folder: "".into(), ..Default::default() },
            Bookmark { title: "sp".into(), url: "https://a.com/x y".into(), folder: "".into(), ..Default::default() },
        ];
        let c = clean_bookmarks(list);
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].title.as_str(), c[0].folder.as_str()), ("A", "F"));
        let mut ex = vec![Bookmark { title: "x".into(), url: "https://a.com/".into(), folder: "".into(), ..Default::default() }];
        assert_eq!(merge_bookmarks(&mut ex, c, 10), 0);
        let more = vec![Bookmark { title: "n".into(), url: "https://n.com/".into(), folder: "".into(), ..Default::default() }];
        assert_eq!(merge_bookmarks(&mut ex, more, 2), 1);
        assert_eq!(merge_bookmarks(&mut ex, vec![Bookmark { title: "o".into(), url: "https://o.com/".into(), folder: "".into(), ..Default::default() }], 2), 0);
    }

    #[test]
    fn frequent_sites_by_host() {
        let h = |u: &str| HistoryItem { title: "T".into(), url: u.into(), time: 0 };
        let hist = vec![h("https://a.com/1"), h("https://b.com/"), h("https://www.a.com/2"), h("https://a.com/3")];
        let f = frequent_sites(&hist, 5);
        assert_eq!(f[0].0, "https://a.com");
        assert_eq!(f.len(), 2);
    }

    #[test]
    fn powershell_encoding() {
        // python: base64.b64encode('Write-Host "hi" é'.encode('utf-16-le'))
        assert_eq!(ps_encoded("Hi"), "SABpAA==");
        assert_eq!(ps_encoded("abc"), "YQBiAGMA");
        assert_eq!(ps_encoded("é"), "6QA=");
    }

    #[test]
    fn old_files_still_load() {
        let b: Bookmark = serde_json::from_str(r#"{"title":"t","url":"https://x.com"}"#).unwrap();
        assert_eq!(b.folder, "");
        let t: SessionTab = serde_json::from_str(r#"{"url":"https://x.com","title":"t"}"#).unwrap();
        assert!(!t.pinned && t.group == 0);
    }

    #[test]
    fn unread_counts() {
        assert_eq!(unread_count("(9) Claude, Save Sim Gaming"), 9);
        assert_eq!(unread_count("  (120) Inbox"), 120);
        assert_eq!(unread_count("Inbox (9)"), 0);
        assert_eq!(unread_count("(x) hi"), 0);
        assert_eq!(unread_count("() hi"), 0);
        assert_eq!(unread_count("(9 hi"), 0);
    }

    #[test]
    fn session_defaults() {
        let s: Session = serde_json::from_str("{}").unwrap();
        assert!(s.tabs.is_empty());
        assert_eq!(s.active, 0);
    }
}

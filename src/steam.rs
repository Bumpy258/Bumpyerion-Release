//! Finds installed Steam games and notices when one is running. Everything is read from files (and
//! on Windows the registry) that Steam keeps on this computer: no login and nothing is sent anywhere.

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Game {
    pub id: u32,
    pub name: String,
    /// Unix time it was last played, 0 for never.
    pub last: u64,
}

/// The quoted words of one line of a Steam text file: `"name"  "Half-Life \"2\""`.
fn quoted(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut inside) = (Vec::new(), String::new(), false);
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' if inside => cur.extend(chars.next()),
            '"' if inside => {
                out.push(std::mem::take(&mut cur));
                inside = false;
            }
            '"' => inside = true,
            _ if inside => cur.push(c),
            _ => {}
        }
    }
    out
}

/// The first value of `key` in a Steam text file (names are compared without case).
fn value(text: &str, key: &str) -> Option<String> {
    text.lines().map(quoted).find(|w| w.len() == 2 && w[0].eq_ignore_ascii_case(key)).map(|mut w| w.remove(1))
}

fn game(manifest: &str) -> Option<Game> {
    let id: u32 = value(manifest, "appid")?.parse().ok()?;
    let name: String = value(manifest, "name")?.chars().filter(|c| !c.is_control()).take(120).collect();
    let installed = value(manifest, "StateFlags").and_then(|f| f.parse::<u32>().ok()).unwrap_or(0) & 4 != 0;
    // Steam keeps its own helpers in the same place as games.
    let tool = id == 228_980 || ["Proton ", "Steam Linux Runtime", "Steamworks "].iter().any(|p| name.starts_with(p));
    (id > 0 && installed && !tool && !name.is_empty()).then(|| Game { id, name, last: value(manifest, "LastPlayed").and_then(|t| t.parse().ok()).unwrap_or(0) })
}

/// Installed games of one Steam folder, most recently played first.
fn games_in(root: &Path) -> Vec<Game> {
    let mut libs = vec![root.to_path_buf()];
    let text = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    libs.extend(text.lines().map(quoted).filter(|w| w.len() == 2 && w[0] == "path").map(|w| PathBuf::from(&w[1])));
    let mut out: Vec<Game> = Vec::new();
    for lib in libs {
        let Ok(files) = std::fs::read_dir(lib.join("steamapps")) else { continue };
        for f in files.flatten() {
            let n = f.file_name().to_string_lossy().to_string();
            if n.starts_with("appmanifest_") && n.ends_with(".acf") {
                if let Some(g) = std::fs::read(f.path()).ok().and_then(|b| game(&String::from_utf8_lossy(&b))) {
                    if !out.iter().any(|o| o.id == g.id) {
                        out.push(g);
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| b.last.cmp(&a.last).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

pub fn games() -> Vec<Game> {
    root().map(|r| games_in(&r)).unwrap_or_default()
}

#[cfg(windows)]
mod reg {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(key: isize, sub: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut u8, len: *mut u32) -> i32;
    }

    /// A value of HKEY_CURRENT_USER\Software\Valve\Steam as raw bytes. `flags`: 2 = text, 16 = number.
    fn read(name: &str, flags: u32) -> Option<Vec<u8>> {
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (sub, name) = (w("Software\\Valve\\Steam"), w(name));
        let mut buf = vec![0u8; 2048];
        let mut len = buf.len() as u32;
        let hkcu = 0x8000_0001u32 as i32 as isize;
        // SAFETY: both strings end in 0, and `len` is the real size of `buf`.
        let r = unsafe { RegGetValueW(hkcu, sub.as_ptr(), name.as_ptr(), flags, std::ptr::null_mut(), buf.as_mut_ptr(), &mut len) };
        buf.truncate(len as usize);
        (r == 0).then_some(buf)
    }

    pub fn number(name: &str) -> Option<u32> {
        read(name, 16)?.get(..4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn text(name: &str) -> Option<String> {
        let units: Vec<u16> = read(name, 2)?.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|u| *u != 0).collect();
        String::from_utf16(&units).ok()
    }
}

/// Steam's folder, if it is installed.
#[cfg(windows)]
pub fn root() -> Option<PathBuf> {
    reg::text("SteamPath").map(PathBuf::from).into_iter().chain([PathBuf::from("C:\\Program Files (x86)\\Steam")]).find(|p| p.join("steamapps").is_dir())
}

#[cfg(not(windows))]
pub fn root() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam", "snap/steam/common/.local/share/Steam"]
        .iter()
        .map(|p| home.join(p))
        .find(|p| p.join("steamapps").is_dir())
}

/// The number of the account that used Steam last on this computer.
pub fn account() -> Option<u64> {
    account_in(&std::fs::read_to_string(root()?.join("config").join("loginusers.vdf")).ok()?)
}

fn account_in(text: &str) -> Option<u64> {
    let (mut id, mut first) = (None, None);
    for w in text.lines().map(quoted) {
        if w.len() == 1 {
            if let Ok(n) = w[0].parse::<u64>() {
                id = Some(n);
                first = first.or(id);
            }
        } else if w.len() == 2 && w[0].eq_ignore_ascii_case("MostRecent") && w[1] == "1" {
            return id;
        }
    }
    first
}

pub fn wish_url(account: u64) -> String {
    format!("https://api.steampowered.com/IWishlistService/GetWishlist/v1/?steamid={account}")
}

/// The game numbers in the answer. None: this is no answer. An empty or private wishlist has no items.
pub fn wishlist(json: &str) -> Option<Vec<u32>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let r = v.get("response")?;
    Some(r["items"].as_array().map(|a| a.iter().filter_map(|i| i["appid"].as_u64().and_then(|n| u32::try_from(n).ok())).take(400).collect()).unwrap_or_default())
}

pub fn names_url(ids: &[u32]) -> String {
    let ids: Vec<_> = ids.iter().map(|i| serde_json::json!({ "appid": i })).collect();
    let q = serde_json::json!({ "ids": ids, "context": { "language": "english", "country_code": "US" } }).to_string();
    let q: String = q.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    format!("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={q}")
}

pub fn names(json: &str) -> Vec<(u32, String)> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let list = v["response"]["store_items"].as_array().cloned().unwrap_or_default();
    list.iter().filter_map(|i| Some((u32::try_from(i["appid"].as_u64()?).ok()?, i["name"].as_str()?.to_string()))).collect()
}

/// Steam apps people leave running all day: Wallpaper Engine, SteamVR, Soundpad, Lossless Scaling, OBS.
const NOT_GAMES: [u32; 5] = [431_960, 250_820, 629_520, 993_090, 1_905_180];

/// The id of the Steam game being played now, 0 for none.
pub fn running() -> u32 {
    let id = running_app();
    if NOT_GAMES.contains(&id) { 0 } else { id }
}

#[cfg(windows)]
fn running_app() -> u32 {
    reg::number("RunningAppID").unwrap_or(0)
}

#[cfg(not(windows))]
fn running_app() -> u32 {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return 0 };
    std::fs::read_to_string(home.join(".steam/registry.vdf")).ok().and_then(|t| value(&t, "RunningAppID")).and_then(|v| v.parse().ok()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wishlist_of_the_last_account() {
        let users = "\"users\"\n{\n\t\"76561190000000001\"\n\t{\n\t\t\"PersonaName\"\t\"a\"\n\t\t\"MostRecent\"\t\"0\"\n\t}\n\t\"76561190000000002\"\n\t{\n\t\t\"MostRecent\"\t\"1\"\n\t}\n}";
        assert_eq!(account_in(users), Some(76561190000000002));
        assert_eq!(account_in(&users.replace("\"1\"", "\"0\"")), Some(76561190000000001));
        assert_eq!(account_in("nothing"), None);
        assert_eq!(wishlist(r#"{"response":{"items":[{"appid":440,"priority":1},{"appid":620}]}}"#), Some(vec![440, 620]));
        assert_eq!(wishlist(r#"{"response":{}}"#), Some(vec![]));
        assert_eq!(wishlist("<html>"), None);
        assert!(names_url(&[440]).ends_with("%7D") && !names_url(&[440]).contains(['{', '"']));
        assert_eq!(names(r#"{"response":{"store_items":[{"appid":440,"name":"Team Fortress 2"},{"appid":1}]}}"#), vec![(440, "Team Fortress 2".to_string())]);
    }

    #[test]
    fn reads_library_files() {
        let d = std::env::temp_dir().join(format!("ferrox-steam-{}", std::process::id()));
        let (a, b) = (d.join("main"), d.join("second"));
        for p in [&a, &b] {
            std::fs::create_dir_all(p.join("steamapps")).unwrap();
        }
        let put = |lib: &Path, id: u32, name: &str, flags: u32, last: u64| {
            let t = format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"LastPlayed\"\t\t\"{last}\"\n}}\n");
            std::fs::write(lib.join("steamapps").join(format!("appmanifest_{id}.acf")), t).unwrap();
        };
        put(&a, 10, "Old Game", 4, 100);
        put(&a, 11, "Half \\\"Quoted\\\"", 4, 300);
        put(&a, 12, "Still Downloading", 1026, 999);
        put(&a, 228_980, "Steamworks Common Redistributables", 4, 999);
        put(&a, 13, "Proton 9.0", 4, 999);
        put(&b, 20, "On Drive D", 6, 200);
        put(&b, 10, "Old Game", 4, 100);
        let lib = b.to_string_lossy().replace('\\', "\\\\");
        std::fs::write(a.join("steamapps/libraryfolders.vdf"), format!("\"libraryfolders\"\n{{\n\"1\"\n{{\n\"path\"\t\"{lib}\"\n\"apps\"\n{{\n\"20\" \"5\"\n}}\n}}\n}}")).unwrap();
        let g = games_in(&a);
        assert_eq!(g.iter().map(|g| (g.id, g.name.as_str())).collect::<Vec<_>>(), [(11, "Half \"Quoted\""), (20, "On Drive D"), (10, "Old Game")]);
        let _ = std::fs::remove_dir_all(d);
        assert_eq!(value("\"x\"\n\t\"runningappid\"\t\t\"440\"", "RunningAppID").as_deref(), Some("440"));
        assert!(games_in(Path::new("/nope")).is_empty() && game("garbage").is_none());
    }
}

//! Keeps Bumpyerion up to date from the GitHub releases of `update_repo`.
//!
//! A new release is downloaded in the background and checked (size, GitHub's SHA-256 when it gives
//! one, file type). It is installed when Bumpyerion closes, or at once with "Restart to update".
//! Until then the running version is untouched, and a failed install leaves it in place.

use crate::store;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A newer release, as GitHub describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub version: String,
    pub url: String,
    size: u64,
    sha256: String,
}

/// A checked download waiting to be installed (`update/ready.json`).
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Ready {
    pub version: String,
    /// The installer (Windows) or the unpacked program (Linux).
    file: PathBuf,
    sha256: String,
    /// Installs that were started but didn't change the version.
    tries: u32,
    /// An older version, picked on purpose. Never installed by itself.
    pub back: bool,
}

/// What the update card shows. `st`: "", "checking", "latest", "available", "loading", "ready" or "failed".
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub st: &'static str,
    pub version: String,
    /// Where to get it by hand.
    pub url: String,
}

impl Status {
    pub fn new(st: &'static str, version: &str, url: &str) -> Self {
        Self { st, version: version.into(), url: url.into() }
    }
}

pub fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| v.trim_start_matches(['v', 'V']).split('.').map(|p| p.parse().unwrap_or(0)).collect::<Vec<u32>>();
    let (mut a, mut b) = (parts(a), parts(b));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a > b
}

pub fn repo_ok(repo: &str) -> bool {
    let part = |p: &str| !p.is_empty() && p != "." && p != ".." && p.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c));
    repo.split_once('/').map_or(false, |(a, b)| part(a) && part(b))
}

fn web() -> (String, String) {
    // Tests of a debug build can point this at a local server; release builds can't be redirected.
    #[cfg(debug_assertions)]
    if let Ok(t) = std::env::var("FERROX_UPDATE_TEST") {
        return (format!("{t}/api"), t);
    }
    ("https://api.github.com".into(), "https://github.com".into())
}

/// The file for this system in GitHub's "latest release" answer. `Err` when the answer is unusable,
/// `Ok(None)` when `current` is the newest.
fn pick(json: &str, repo: &str, site: &str, current: &str, linux: bool) -> Result<Option<Found>, ()> {
    let rel: Value = serde_json::from_str(json).map_err(|_| ())?;
    let version = number(&rel).ok_or(())?;
    if !newer(&version, current) {
        return Ok(None);
    }
    file_of(&rel, version, repo, site, linux).map(Some)
}

/// The version in a release's tag; None for anything else, such as "v1-test".
fn number(rel: &Value) -> Option<String> {
    let v = rel["tag_name"].as_str()?.trim_start_matches(['v', 'V']);
    (!v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.')).then(|| v.to_string())
}

/// Versions before this one can't update themselves, so going back to them would be a dead end.
const OLDEST: &str = "0.2.0.15";

/// Our own repo was renamed. GitHub forwards the old name, but its download links carry the name of the
/// day, so both are tried and trusted.
const OURS: [&str; 2] = ["Bumpy258/Ferrox-Release", "Bumpy258/Bumpyerion-Release"];

/// The repo itself, then its other names.
fn names(repo: &str) -> Vec<&str> {
    let ours = OURS.iter().any(|o| o.eq_ignore_ascii_case(repo));
    std::iter::once(repo).chain(OURS.into_iter().filter(|o| ours && !o.eq_ignore_ascii_case(repo))).collect()
}

/// The newest release before `current`.
fn pick_previous(json: &str, repo: &str, site: &str, current: &str, linux: bool) -> Result<Found, ()> {
    let all: Vec<Value> = serde_json::from_str(json).map_err(|_| ())?;
    let mut best: Option<(String, &Value)> = None;
    for r in all.iter().filter(|r| r["draft"] != true && r["prerelease"] != true) {
        let Some(v) = number(r) else { continue };
        if newer(current, &v) && !newer(OLDEST, &v) && best.as_ref().map_or(true, |(b, _)| newer(&v, b)) {
            best = Some((v, r));
        }
    }
    let (v, r) = best.ok_or(())?;
    file_of(r, v, repo, site, linux)
}

/// Download the version before this one, ready to be installed.
pub fn go_back(repo: &str, current: &str) -> Option<String> {
    if !repo_ok(repo) || !can_install() {
        return None;
    }
    let (api, site) = web();
    let f = names(repo).into_iter().find_map(|r| pick_previous(&crate::fetch_text(&format!("{api}/repos/{r}/releases?per_page=30"), 20), r, &site, current, cfg!(not(windows))).ok())?;
    fetch(&f, true).then_some(f.version)
}

fn file_of(rel: &Value, version: String, repo: &str, site: &str, linux: bool) -> Result<Found, ()> {
    let want = |n: &str| if linux { n.contains("linux") && n.contains("x86_64") && n.ends_with(".tar.gz") } else { n.contains("setup") && n.ends_with(".exe") };
    let asset = rel["assets"].as_array().and_then(|l| l.iter().find(|a| want(&a["name"].as_str().unwrap_or("").to_lowercase()))).ok_or(())?;
    let url = asset["browser_download_url"].as_str().unwrap_or("").to_string();
    // The address goes into a download command: only this repo's release files, only plain characters.
    if !names(repo).iter().any(|r| url.to_lowercase().starts_with(&format!("{site}/{r}/releases/download/").to_lowercase())) || url.len() > 500 || !url.chars().all(|c| c.is_ascii_alphanumeric() || "-._~:/%".contains(c)) {
        return Err(());
    }
    let sha256 = asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("").to_lowercase();
    Ok(Found { version, url, size: asset["size"].as_u64().unwrap_or(0), sha256 })
}

pub fn check(repo: &str, current: &str) -> Result<Option<Found>, ()> {
    if !repo_ok(repo) {
        return Err(());
    }
    let (api, site) = web();
    let ask = |r: &str| pick(&crate::fetch_text(&format!("{api}/repos/{r}/releases/latest"), 20), r, &site, current, cfg!(not(windows)));
    names(repo).into_iter().map(ask).find(|a| a.is_ok()).unwrap_or(Err(()))
}

/// Which version is the newest: only a look at where "latest" leads. GitHub counts and limits the real question
/// (60 an hour), but not this one. None: no answer.
pub fn newest(repo: &str) -> Option<String> {
    if !repo_ok(repo) {
        return None;
    }
    tag_in(&crate::curl_get(&format!("{}/{repo}/releases/latest", web().1), true, 15)?)
}

/// The version in the last "location: .../releases/tag/v1.2.3" of the answer.
fn tag_in(head: &str) -> Option<String> {
    let line = head.lines().filter(|l| l.to_ascii_lowercase().starts_with("location:")).filter_map(|l| l.split("/releases/tag/").nth(1)).last()?;
    let v = line.trim().trim_start_matches(['v', 'V']);
    (!v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.')).then(|| v.to_string())
}

/// Nothing to ask GitHub about: `now` is not newer than what runs, or it is the one we already know about.
pub fn known(now: &str, current: &str, had: &Status, wait: bool) -> Option<Status> {
    if !newer(now, current) {
        return Some(Status::new("latest", "", ""));
    }
    (had.version == now && (had.st == "ready" || had.st == "available" && wait)).then(|| had.clone())
}

fn dir() -> PathBuf {
    store::config_dir().join("update")
}

pub fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Is this the file GitHub listed, and really an installer / archive?
fn genuine(bytes: &[u8], f: &Found) -> bool {
    let magic: &[u8] = if cfg!(windows) { b"MZ" } else { &[0x1f, 0x8b] };
    f.size > 0 && bytes.len() as u64 == f.size && bytes.starts_with(magic) && (f.sha256.is_empty() || hash(bytes) == f.sha256)
}

/// Download, check and unpack a release so that installing it later is quick. False: nothing changed.
pub fn download(f: &Found) -> bool {
    fetch(f, false)
}

fn fetch(f: &Found, back: bool) -> bool {
    let d = dir();
    let _ = std::fs::remove_dir_all(&d);
    if std::fs::create_dir_all(&d).is_err() {
        return false;
    }
    let file = d.join(if cfg!(windows) { "Ferrox-Setup.exe" } else { "ferrox.tar.gz" });
    let ok = crate::fetch_file(&f.url, &file) && std::fs::read(&file).map_or(false, |b| genuine(&b, f));
    let ready = if ok { unpack(&file) } else { None };
    let done = ready.and_then(|file| {
        let sha256 = hash(&std::fs::read(&file).ok()?);
        store::write_atomic(&d.join("ready.json"), &serde_json::to_vec(&Ready { version: f.version.clone(), file, sha256, tries: 0, back }).ok()?).ok()
    });
    if done.is_none() {
        let _ = std::fs::remove_dir_all(&d);
    }
    done.is_some()
}

#[cfg(windows)]
fn unpack(file: &Path) -> Option<PathBuf> {
    Some(file.to_path_buf())
}

/// Linux: take the program out of the archive and make sure it starts on this computer.
#[cfg(not(windows))]
fn unpack(file: &Path) -> Option<PathBuf> {
    let d = file.parent()?;
    let ok = Command::new("tar").arg("-xzf").arg(file).arg("-C").arg(d).arg("--no-same-owner").status().ok()?.success();
    let new = d.join("Ferrox-linux-x86_64").join("ferrox");
    let out = Command::new(&new).arg("--version").output().ok()?;
    (ok && out.status.success() && (out.stdout.starts_with(b"Ferrox ") || out.stdout.starts_with(b"Bumpyerion "))).then_some(new)
}

/// The waiting update, if it is newer than `current`. Leftovers of an installed one are removed.
pub fn ready(current: &str) -> Option<Ready> {
    let r: Ready = serde_json::from_slice(&std::fs::read(dir().join("ready.json")).ok()?).unwrap_or_default();
    // Going back is tried once, right after it was asked for.
    let wanted = if r.back { newer(current, &r.version) && r.tries == 0 } else { newer(&r.version, current) };
    if wanted && r.tries < 3 && r.file.is_file() {
        return Some(r);
    }
    if !wanted {
        let _ = std::fs::remove_dir_all(dir());
    }
    None
}

/// Has installing this version failed three times? Then it is offered as a normal download instead.
pub fn gave_up(version: &str) -> bool {
    std::fs::read(dir().join("ready.json")).ok().and_then(|b| serde_json::from_slice::<Ready>(&b).ok()).map_or(false, |r| r.version == version && r.tries >= 3)
}

/// Only a normally installed Bumpyerion replaces itself, not one run from a build folder.
pub fn can_install() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    if cfg!(windows) {
        exe.with_file_name("unins000.exe").is_file()
    } else {
        std::env::var_os("HOME").map_or(false, |h| exe == Path::new(&h).join(".local/bin/ferrox"))
    }
}

/// Install a waiting update. Call this last, when everything is saved: Bumpyerion must exit right after.
pub fn install(current: &str, restart: bool) -> bool {
    let Some(mut r) = ready(current) else { return false };
    let Ok(exe) = std::env::current_exe() else { return false };
    // The file sat on disk for a while: make sure it is still the one that was checked.
    if !can_install() || std::fs::read(&r.file).map_or(true, |b| hash(&b) != r.sha256) {
        return false;
    }
    r.tries += 1;
    if let Ok(b) = serde_json::to_vec(&r) {
        let _ = store::write_atomic(&dir().join("ready.json"), &b);
    }
    // An older version has only the old name.
    let exe = if cfg!(windows) && r.back { exe.with_file_name("ferrox.exe") } else { exe };
    run(&r.file, &exe, restart)
}

/// Windows: a hidden helper waits for Bumpyerion to exit, then runs the installer without windows.
#[cfg(windows)]
fn run(file: &Path, exe: &Path, restart: bool) -> bool {
    use std::os::windows::process::CommandExt;
    let q = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let script = format!(
        "Wait-Process -Id {} -Timeout 30 -ErrorAction SilentlyContinue; \
         try {{ Start-Process -FilePath '{}' -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/NOCLOSEAPPLICATIONS' -Wait }} catch {{ }}; {}",
        std::process::id(),
        q(file),
        if restart { format!("Start-Process -FilePath '{}'", q(exe)) } else { String::new() }
    );
    Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-EncodedCommand", store::ps_encoded(&script).as_str()])
        .creation_flags(0x0800_0000)
        .spawn()
        .is_ok()
}

/// Linux: swap the program file in one step (the running copy keeps working until it exits).
#[cfg(not(windows))]
fn run(file: &Path, exe: &Path, restart: bool) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let new = exe.with_file_name("ferrox.new");
    let ok = std::fs::copy(file, &new).is_ok()
        && std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).is_ok()
        && std::fs::rename(&new, exe).is_ok();
    if !ok {
        let _ = std::fs::remove_file(&new);
    }
    if restart {
        // Start again once this copy has let go of its single-instance port.
        let _ = Command::new("sh")
            .args(["-c", "i=0; while kill -0 \"$1\" 2>/dev/null && [ $i -lt 100 ]; do sleep 0.1; i=$((i+1)); done; exec \"$2\"", "sh"])
            .arg(std::process::id().to_string())
            .arg(exe)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
    ok
}

/// Linux: an update only swaps the program, so the menu entry and the desktop icon made by an older
/// install.sh still say Ferrox. Their file names stay where other settings point to them.
#[cfg(not(windows))]
pub fn new_name(share: &Path, desktop: Option<&Path>) {
    use std::os::unix::fs::PermissionsExt;
    let renamed = |f: &Path| std::fs::read_to_string(f).ok().filter(|t| t.contains("\nName=Ferrox\n")).map(|t| t.replace("\nName=Ferrox\n", "\nName=Bumpyerion\n"));
    let entry = share.join("applications/ferrox.desktop");
    // Which window belongs to it.
    if let Some(t) = std::fs::read_to_string(&entry).ok().filter(|t| t.contains("[Desktop Entry]") && !t.contains("StartupWMClass")) {
        let _ = store::write_atomic(&entry, format!("{}\nStartupWMClass=bumpyerion\n", t.trim_end()).as_bytes());
    }
    if let Some(t) = renamed(&entry) {
        let _ = std::fs::write(share.join("icons/hicolor/256x256/apps/ferrox.png"), include_bytes!("../linux/ferrox-256.png"));
        let _ = store::write_atomic(&entry, t.as_bytes());
    }
    let Some(old) = desktop.map(|d| d.join("Ferrox.desktop")) else { return };
    if let Some(t) = renamed(&old) {
        let new = old.with_file_name("Bumpyerion.desktop");
        if std::fs::write(&new, t).is_ok() && std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).is_ok() {
            let _ = Command::new("gio").arg("set").arg(&new).args(["metadata::trusted", "true"]).status();
            let _ = std::fs::remove_file(&old);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_look_at_the_newest() {
        let head = "HTTP/2 301\r\nlocation: https://github.com/Bumpy258/Bumpyerion-Release/releases/latest\r\n\r\nHTTP/2 302\r\nLocation: https://github.com/Bumpy258/Bumpyerion-Release/releases/tag/v0.2.0.42\r\n\r\nHTTP/2 200\r\n";
        assert_eq!(tag_in(head).as_deref(), Some("0.2.0.42"));
        assert!(tag_in("HTTP/2 200\r\n").is_none() && tag_in("location: https://github.com/a/b/releases/tag/nightly\r\n").is_none());
        let had = |st| Status::new(st, "2.0", "u");
        assert_eq!(known("1.0", "1.0", &had("ready"), false).unwrap().st, "latest");
        assert_eq!(known("2.0", "1.0", &had("ready"), false).unwrap(), had("ready"));
        assert!(known("2.0", "1.0", &had("available"), false).is_none(), "a download that failed is tried again");
        assert_eq!(known("2.0", "1.0", &had("available"), true).unwrap().st, "available");
        assert!(known("3.0", "1.0", &had("ready"), true).is_none() && known("2.0", "1.0", &Status::default(), true).is_none());
    }

    #[cfg(not(windows))]
    #[test]
    fn linux_entries_get_the_new_name() {
        let d = std::env::temp_dir().join(format!("ferrox-name-{}", std::process::id()));
        let (share, desk) = (d.join("share"), d.join("Desktop"));
        for x in [share.join("applications"), share.join("icons/hicolor/256x256/apps"), desk.clone()] {
            std::fs::create_dir_all(x).unwrap();
        }
        let old = "[Desktop Entry]\nType=Application\nName=Ferrox\nExec=/home/x/.local/bin/ferrox %U\nIcon=ferrox\n";
        std::fs::write(share.join("applications/ferrox.desktop"), old).unwrap();
        std::fs::write(desk.join("Ferrox.desktop"), old).unwrap();
        new_name(&share, Some(&desk));
        for f in [share.join("applications/ferrox.desktop"), desk.join("Bumpyerion.desktop")] {
            let t = std::fs::read_to_string(f).unwrap();
            assert!(t.contains("Name=Bumpyerion\n") && t.contains("Exec=/home/x/.local/bin/ferrox %U"));
        }
        assert!(!desk.join("Ferrox.desktop").exists() && share.join("icons/hicolor/256x256/apps/ferrox.png").exists());
        new_name(&share, None); // nothing left to do
        assert_eq!(std::fs::read_to_string(share.join("applications/ferrox.desktop")).unwrap().matches("StartupWMClass=bumpyerion").count(), 1);
        new_name(&d.join("nowhere"), Some(&d));
        let _ = std::fs::remove_dir_all(d);
    }

    const SITE: &str = "https://github.com";

    fn release(tag: &str, url: &str) -> String {
        serde_json::json!({ "tag_name": tag, "assets": [
            { "name": "notes.txt", "browser_download_url": "x" },
            { "name": "Ferrox-linux-x86_64.tar.gz", "size": 5, "digest": "sha256:AB", "browser_download_url": url },
            { "name": "Ferrox-Setup.exe", "size": 9, "browser_download_url": url },
        ] })
        .to_string()
    }

    #[test]
    fn finds_only_newer_files_from_the_right_place() {
        let good = "https://github.com/Bumpy258/Ferrox-Release/releases/download/v0.2.0.13/f";
        let p = |tag: &str, url: &str, linux| pick(&release(tag, url), "Bumpy258/Ferrox-Release", SITE, "0.2.0.12", linux);
        for (tag, want) in [("v0.2.0", false), ("v0.2.0.9", false), ("v0.2.0.12", false), ("v0.2.0.13", true), ("0.3.0", true)] {
            assert_eq!(p(tag, good, true).unwrap().is_some(), want, "{tag}");
        }
        let f = p("v0.2.0.13", good, true).unwrap().unwrap();
        assert_eq!((f.version.as_str(), f.size, f.sha256.as_str()), ("0.2.0.13", 5, "ab"));
        assert_eq!(p("v0.2.0.13", good, false).unwrap().unwrap().size, 9);
        // The files are called Bumpyerion since v0.2.0.49.
        for (name, linux) in [("Bumpyerion-Setup.exe", false), ("Bumpyerion-linux-x86_64.tar.gz", true)] {
            let r = release("v0.2.0.13", good).replace("Ferrox-Setup.exe", "Bumpyerion-Setup.exe").replace("Ferrox-linux", "Bumpyerion-linux");
            assert!(r.contains(name) && pick(&r, "Bumpy258/Ferrox-Release", SITE, "0.2.0.12", linux).unwrap().is_some());
        }
        let new = good.replace("Ferrox", "Bumpyerion");
        assert!(p("v0.2.0.13", &new, false).is_ok(), "our repo under its new name");
        assert!(pick(&release("v0.2.0.13", &new), "a/b", SITE, "0.2.0.12", false).is_err(), "not for other repos");
        assert_eq!((names("bumpy258/bumpyerion-release"), names("a/b")), (vec!["bumpy258/bumpyerion-release", OURS[0]], vec!["a/b"]));
        for bad in ["https://evil.com/f", "https://github.com/other/repo/releases/download/v1/f", "https://github.com/Bumpy258/Ferrox-Release/releases/download/v1/f'; calc", ""] {
            assert!(p("v0.2.0.13", bad, true).is_err(), "{bad}");
        }
        assert!(p("v1.0'; x", good, true).is_err() && pick("<html>", "a/b", SITE, "1", true).is_err() && pick("", "a/b", SITE, "1", true).is_err());
        assert!(repo_ok("Bumpy258/Ferrox-Release") && !repo_ok("a/b/c") && !repo_ok("a") && !repo_ok("../x") && !repo_ok("a/b'c"));
    }

    #[test]
    fn goes_back_one_version() {
        let rel = |tag: &str, draft: bool, pre: bool| {
            let mut r: Value = serde_json::from_str(&release(tag, "https://github.com/a/b/releases/download/x/f")).unwrap();
            r["draft"] = draft.into();
            r["prerelease"] = pre.into();
            r
        };
        let list = Value::Array(vec![rel("v0.2.0.18", false, false), rel("v0.2.0.17-test", true, true), rel("v0.2.0.16", false, true), rel("v0.2.0.15", false, false), rel("v0.2.0.17", false, false), rel("v0.2.0.9", false, false)]).to_string();
        let back = |from: &str| pick_previous(&list, "a/b", SITE, from, true).map(|f| f.version);
        assert_eq!(back("0.2.0.18"), Ok("0.2.0.17".into()));
        assert_eq!(back("0.2.0.17"), Ok("0.2.0.15".into()), "not the pre-release");
        assert!(back("0.2.0.15").is_err(), "older ones can't update themselves");
        assert!(pick_previous(&list, "other/repo", SITE, "0.2.0.18", true).is_err() && pick_previous("", "a/b", SITE, "1", true).is_err());
    }

    #[test]
    fn rejects_broken_downloads() {
        let magic: &[u8] = if cfg!(windows) { b"MZ" } else { &[0x1f, 0x8b] };
        let body = [magic, &b"rest"[..]].concat();
        let f = Found { version: "1".into(), url: String::new(), size: 6, sha256: hash(&body) };
        assert!(genuine(&body, &f));
        assert!(!genuine(&body[..5], &f)); // cut off
        let mut changed = body.clone();
        changed[5] = b'X';
        assert!(!genuine(&changed, &f)); // altered
        assert!(genuine(&changed, &Found { sha256: String::new(), ..f.clone() })); // GitHub gave no fingerprint
        assert!(!genuine(b"<html>", &Found { sha256: String::new(), ..f })); // an error page
    }
}

//! Which game is being played now: a Steam game, or (on Windows) any other one that is in front.

/// A running game: its Steam number (`OTHER` when it isn't from Steam) and, for those, its name.
pub type Now = (u32, String);
pub const OTHER: u32 = u32::MAX;

/// Folders that only hold games.
const FOLDERS: [&str; 11] = [
    "\\steamapps\\common\\", "\\epic games\\", "\\riot games\\", "\\xboxgames\\", "\\roblox\\versions\\", "\\gog galaxy\\games\\", "\\gog games\\",
    "\\ubisoft game launcher\\games\\", "\\ea games\\", "\\origin games\\", "\\windowsapps\\microsoft.minecraft",
];
/// Programs in those folders, or on Windows' list of games, that aren't a game themselves.
const NOT: [&str; 29] = [
    "launcher", "crash", "setup", "unins", "install", "update", "helper", "wallpaper", "obs64", "soundpad", "vrmonitor", "vrserver", "losslessscaling", "riotclient", "leagueclient",
    "robloxstudio", "chrome", "msedge", "firefox", "opera", "brave", "vivaldi", "bumpyerion", "ferrox", "discord", "spotify", "vlc", "steam", "explorer",
];

/// The name of the game when this program in front is one. `listed`: Windows itself knows it as a game.
pub fn game(path: &str, title: &str, listed: bool) -> Option<String> {
    let low = path.replace('/', "\\").to_ascii_lowercase();
    let stem = low.rsplit('\\').next().filter(|s| !s.is_empty())?.trim_end_matches(".exe");
    let title = title.trim();
    if matches!(stem, "javaw" | "java") {
        return title.starts_with("Minecraft").then(|| "Minecraft".to_string()); // other Java programs are no games
    }
    if NOT.iter().any(|n| stem.contains(n)) || !listed && !FOLDERS.iter().any(|f| low.contains(f)) {
        return None;
    }
    let real = path.rsplit(['\\', '/']).next()?;
    let name = if title.is_empty() { real.get(..real.len().saturating_sub(4)).unwrap_or(real) } else { title };
    Some(name.chars().filter(|c| !c.is_control()).take(40).collect())
}

#[cfg(windows)]
#[derive(Default)]
pub struct Watch(Option<(windows::Win32::Foundation::HANDLE, String)>);

#[cfg(windows)]
impl Watch {
    pub fn now(&mut self) -> Now {
        use windows::Win32::{Foundation::{CloseHandle, WAIT_TIMEOUT}, System::Threading::WaitForSingleObject};
        let id = crate::steam::running();
        if let Some((h, name)) = &self.0 {
            // SAFETY: the handle stays open as long as it is in here. Alt+Tab doesn't end a game, closing it does.
            unsafe {
                if WaitForSingleObject(*h, 0) == WAIT_TIMEOUT {
                    return if id > 0 { (id, String::new()) } else { (OTHER, name.clone()) };
                }
                let _ = CloseHandle(*h);
            }
            self.0 = None;
        }
        if id > 0 {
            return (id, String::new());
        }
        self.0 = front();
        self.0.as_ref().map_or((0, String::new()), |g| (OTHER, g.1.clone()))
    }
}

#[cfg(not(windows))]
#[derive(Default)]
pub struct Watch;

#[cfg(not(windows))]
impl Watch {
    pub fn now(&mut self) -> Now {
        (crate::steam::running(), String::new())
    }
}

/// The program in front, if it is a game.
#[cfg(windows)]
fn front() -> Option<(windows::Win32::Foundation::HANDLE, String)> {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE},
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId},
    };
    // SAFETY: plain questions to Windows, with buffers of the size we tell.
    unsafe {
        let w = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid));
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        let mut b = [0u16; 200];
        let n = GetWindowTextW(w, &mut b) as usize;
        let title = String::from_utf16_lossy(&b[..n]);
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, pid).ok()?;
        let (mut p, mut n) = ([0u16; 1024], 1024u32);
        let path = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(p.as_mut_ptr()), &mut n).is_ok().then(|| String::from_utf16_lossy(&p[..n as usize]));
        match path.and_then(|p| game(&p, &title, listed(&p))) {
            Some(name) => Some((h, name)),
            None => {
                let _ = CloseHandle(h);
                None
            }
        }
    }
}

/// Windows keeps a list of the games it has seen (for Game Mode and the Game Bar).
#[cfg(windows)]
fn listed(path: &str) -> bool {
    use windows::{core::{w, HSTRING, PWSTR}, Win32::System::Registry::{RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_SZ}};
    let mut found = false;
    // SAFETY: every buffer is as big as we say, and the key is closed again.
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!("System\\GameConfigStore\\Children"), None, KEY_READ, &mut k).is_err() {
            return false;
        }
        for i in 0..2000 {
            let (mut name, mut n) = ([0u16; 256], 256u32);
            if RegEnumKeyExW(k, i, Some(PWSTR(name.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            let (mut v, mut len) = ([0u16; 1024], 2048u32);
            if RegGetValueW(k, &HSTRING::from_wide(&name[..n as usize]), w!("MatchedExeFullPath"), RRF_RT_REG_SZ, None, Some(v.as_mut_ptr().cast()), Some(&mut len)).is_ok() {
                let t = String::from_utf16_lossy(&v[..(len as usize / 2).saturating_sub(1)]);
                if t.eq_ignore_ascii_case(path) {
                    found = true;
                    break;
                }
            }
        }
        let _ = RegCloseKey(k);
    }
    found
}

/// Let the game go first when the processor is busy. Gives the programs that were changed, for `back`.
#[cfg(windows)]
pub fn step_back() -> Vec<u32> {
    use windows::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS};
    let mut all = family();
    all.retain(|p| turn(*p, NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS));
    all
}

#[cfg(windows)]
pub fn back(all: &[u32]) {
    use windows::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS};
    let ours = family(); // a number can belong to another program by now
    for p in all.iter().filter(|p| ours.contains(p)) {
        turn(*p, BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS);
    }
}

#[cfg(windows)]
fn turn(pid: u32, from: windows::Win32::System::Threading::PROCESS_CREATION_FLAGS, to: windows::Win32::System::Threading::PROCESS_CREATION_FLAGS) -> bool {
    use windows::Win32::{Foundation::CloseHandle, System::Threading::{GetPriorityClass, OpenProcess, SetPriorityClass, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION}};
    // SAFETY: the handle is closed again.
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION, false, pid) else { return false };
        // The web engine already put its hidden pages lower: those stay as they are.
        let ok = GetPriorityClass(h) == from.0 && SetPriorityClass(h, to).is_ok();
        let _ = CloseHandle(h);
        ok
    }
}

/// Bumpyerion and the parts of the web engine it started.
#[cfg(windows)]
fn family() -> Vec<u32> {
    use windows::Win32::{Foundation::CloseHandle, System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS}};
    let mut list: Vec<(u32, u32)> = Vec::new();
    // SAFETY: dwSize tells how big the entry is, and the handle is closed again.
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return vec![std::process::id()] };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more {
            if String::from_utf16_lossy(&e.szExeFile).to_ascii_lowercase().starts_with("msedgewebview2.exe") {
                list.push((e.th32ProcessID, e.th32ParentProcessID));
            }
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    let mut ours = vec![std::process::id()];
    let mut i = 0;
    while i < ours.len() {
        let p = ours[i];
        ours.extend(list.iter().filter(|(c, par)| *par == p && !ours.contains(c)).map(|x| x.0).collect::<Vec<_>>());
        i += 1;
    }
    ours
}

#[cfg(not(windows))]
pub fn step_back() -> Vec<u32> {
    Vec::new()
}

#[cfg(not(windows))]
pub fn back(_: &[u32]) {}

#[cfg(test)]
mod tests {
    use super::game;

    #[test]
    fn what_is_a_game() {
        let g = |p: &str, t: &str, l: bool| game(p, t, l);
        assert_eq!(g(r"C:\Users\a\.minecraft\runtime\bin\javaw.exe", "Minecraft* 1.21.4 - Singleplayer", false).as_deref(), Some("Minecraft"));
        assert_eq!(g(r"C:\Program Files\Java\bin\javaw.exe", "Tax program", true), None);
        assert_eq!(g(r"D:\Epic Games\Fortnite\Binaries\FortniteClient-Win64-Shipping.exe", "Fortnite  ", false).as_deref(), Some("Fortnite"));
        assert_eq!(g(r"C:\Program Files (x86)\Epic Games\Launcher\EpicGamesLauncher.exe", "Epic Games", false), None);
        assert_eq!(g(r"C:\Riot Games\VALORANT\live\VALORANT-Win64-Shipping.exe", "", false).as_deref(), Some("VALORANT-Win64-Shipping"));
        assert_eq!(g(r"E:\Stuff\osu!\osu!.exe", "osu!", true).as_deref(), Some("osu!"), "on the list of Windows");
        assert_eq!(g(r"C:\Windows\notepad.exe", "notes", false), None);
        assert_eq!(g(r"C:\Program Files\Google\Chrome\Application\chrome.exe", "x", true), None);
        assert_eq!(g("", "", true), None);
    }
}

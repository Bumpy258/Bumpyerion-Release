//! A small log of things that went wrong, and a report a user can read and pass on.
//! Nothing here is ever sent anywhere by Bumpyerion. Web addresses and the home folder are taken out.

use crate::store;
use std::path::PathBuf;

const MAX: usize = 20_000;

fn file() -> PathBuf {
    store::config_dir().join("problems.log")
}

/// Exists while Bumpyerion runs; "crashed" inside when the main part stopped with an error.
fn marker() -> PathBuf {
    store::config_dir().join("running")
}

/// Take out web addresses, the home folder and control characters.
pub fn clean(text: &str, home: &str) -> String {
    let mut t = text.to_string();
    if home.len() > 3 {
        for h in [home.to_string(), home.replace('\\', "/"), home.replace('\\', "\\\\")] {
            t = t.replace(&h, "~");
        }
    }
    t.lines()
        .map(|l| l.split(' ').map(|w| if w.contains("://") { "[address]" } else { w }).collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect()
}

pub fn log(text: &str) {
    let home = crate::home_dir().map(|h| h.to_string_lossy().to_string()).unwrap_or_default();
    let old = std::fs::read_to_string(file()).unwrap_or_default();
    let all = format!("{old}[{} UTC, v{}] {}\n", when(store::now_secs()), crate::full_version(), clean(text, &home).chars().take(3000).collect::<String>());
    let skip = all.chars().count().saturating_sub(MAX);
    let _ = std::fs::create_dir_all(store::config_dir());
    let _ = std::fs::write(file(), all.chars().skip(skip).collect::<String>());
}

/// "2026-12-24 21:55" from seconds since 1970.
pub fn when(secs: u64) -> String {
    let (days, rest) = ((secs / 86400) as i64, secs % 86400);
    let z = days + 719468;
    let (era, doe) = (z.div_euclid(146097), z.rem_euclid(146097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{}-{m:02}-{d:02} {:02}:{:02}", yoe + era * 400 + i64::from(m <= 2), rest / 3600, rest % 3600 / 60)
}

/// Call once at the start. True when the last run crashed.
pub fn start() -> bool {
    let last = std::fs::read_to_string(marker()).ok();
    let crashed = last.as_deref() == Some("crashed");
    if last.is_some() && !crashed {
        log("Bumpyerion did not close normally last time. This also happens when the computer was turned off.");
    }
    let _ = std::fs::create_dir_all(store::config_dir());
    let _ = std::fs::write(marker(), "running");
    let show = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let t = std::thread::current();
        let main = t.name() == Some("main");
        log(&format!("{}: {info}", if main { "CRASH" } else { "Error in the background" }));
        if main {
            let _ = std::fs::write(marker(), "crashed");
        }
        show(info);
    }));
    crashed
}

pub fn closed() {
    let _ = std::fs::remove_file(marker());
}

/// The text of the report. `about` holds a few plain facts such as the number of tabs.
pub fn report(about: &str) -> String {
    let os = sysinfo::System::long_os_version().unwrap_or_default();
    let log = std::fs::read_to_string(file()).unwrap_or_default();
    format!(
        "Bumpyerion problem report\n\nThis file is only on your computer until you send it to someone.\nIt has no passwords, web addresses, history or notes. Read it before you share it.\n\n\
         Version: v{}\nSystem: {os} ({})\nWeb engine: {}\n{about}\n\nWhat went wrong (newest last):\n{}",
        crate::full_version(),
        std::env::consts::ARCH,
        wry::webview_version().unwrap_or_else(|_| "unknown".into()),
        if log.is_empty() { "Nothing was recorded.\n" } else { &log }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_private_in_the_log() {
        let t = clean("failed at C:\\Users\\bob\\AppData\\x opening https://bank.example/me?id=1 now\r\nC:/Users/bob/y", "C:\\Users\\bob");
        assert_eq!(t, "failed at ~\\AppData\\x opening [address] now\n~/y");
        assert_eq!(clean("plain", ""), "plain");
    }

    #[test]
    fn dates() {
        assert_eq!((when(0).as_str(), when(1_798_149_300).as_str(), when(1_709_164_800).as_str()), ("1970-01-01 00:00", "2026-12-24 21:55", "2024-02-29 00:00"));
    }
}

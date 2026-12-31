//! `ferrox.exe`: the old name of the program (before v0.2.0.49). The updater of older versions, taskbar pins and other
//! programs may still start it. It only opens `bumpyerion.exe` beside it, with the same address.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    let Some(new) = std::env::current_exe().ok().map(|e| e.with_file_name(if cfg!(windows) { "bumpyerion.exe" } else { "bumpyerion" })) else { return };
    let _ = std::process::Command::new(new).args(std::env::args_os().skip(1)).spawn();
}

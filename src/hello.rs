//! Unlock the password vault with Windows Hello (PIN, fingerprint or face).
//!
//! Windows keeps a private key that only works after you prove it's you. It signs a random text that
//! never changes, so the answer is always the same, and only this Windows account can make it.
//! That answer locks a copy of the vault's key in `hello.json`. Bumpyerion never sees the PIN, and the
//! file is useless on its own. The master password keeps working.

use std::path::PathBuf;
use zeroize::Zeroizing;

/// The answer of Windows. It must not show up in any log.
pub struct Secret(pub Zeroizing<Vec<u8>>);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Secret")
    }
}

/// What came back from the Windows box.
#[derive(Debug)]
pub enum Reply {
    /// Can this computer do it at all?
    Can(bool),
    /// Set up: the text that was signed.
    Setup([u8; 32], Result<Secret, String>),
    /// Unlock, and then save the waiting password (true).
    Unlock(bool, Result<Secret, String>),
}

pub fn file() -> PathBuf {
    crate::store::config_dir().join("hello.json")
}

#[cfg(windows)]
mod imp {
    use super::Secret;
    use windows::Security::Credentials::*;
    use windows::Security::Cryptography::CryptographicBuffer;
    use zeroize::Zeroizing;

    const NAME: &str = "Bumpyerion passwords";

    pub fn supported() -> bool {
        KeyCredentialManager::IsSupportedAsync().and_then(|o| o.join()).unwrap_or(false)
    }

    /// Windows opens its box behind other windows when a desktop program asks. Bring it to the front.
    fn raise_box() {
        #[link(name = "user32")]
        extern "system" {
            fn FindWindowW(class: *const u16, name: *const u16) -> isize;
            fn SetForegroundWindow(h: isize) -> i32;
        }
        std::thread::spawn(|| {
            let class: Vec<u16> = "Credential Dialog Xaml Host\0".encode_utf16().collect();
            for _ in 0..40 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                let h = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
                if h != 0 {
                    unsafe { SetForegroundWindow(h) };
                    return;
                }
            }
        });
    }

    fn why(s: KeyCredentialStatus) -> String {
        match s {
            KeyCredentialStatus::UserCanceled => "Cancelled. Your master password still works",
            KeyCredentialStatus::UserPrefersPassword => "Use your master password",
            KeyCredentialStatus::NotFound => "Windows forgot this. Unlock with your master password, then turn it on again",
            KeyCredentialStatus::SecurityDeviceLocked => "Windows locked this for now. Use your master password",
            _ => "Windows could not do it. Use your master password",
        }
        .into()
    }

    /// Ask Windows to sign `text`. Waits for the person, so never call this on the window's own thread.
    pub fn sign(text: &[u8], create: bool) -> Result<Secret, String> {
        let bad = |e: windows::core::Error| format!("Windows could not do it ({:#x}). Use your master password", e.code().0);
        raise_box();
        let name = NAME.into();
        let r = if create { KeyCredentialManager::RequestCreateAsync(&name, KeyCredentialCreationOption::ReplaceExisting) } else { KeyCredentialManager::OpenAsync(&name) };
        let r = r.and_then(|o| o.join()).map_err(bad)?;
        let s = r.Status().map_err(bad)?;
        if s != KeyCredentialStatus::Success {
            return Err(why(s));
        }
        let buf = CryptographicBuffer::CreateFromByteArray(text).map_err(bad)?;
        if create {
            raise_box();
        }
        let r = r.Credential().and_then(|c| c.RequestSignAsync(&buf)).and_then(|o| o.join()).map_err(bad)?;
        let s = r.Status().map_err(bad)?;
        if s != KeyCredentialStatus::Success {
            return Err(why(s));
        }
        let mut out = windows::core::Array::<u8>::new();
        r.Result().and_then(|b| CryptographicBuffer::CopyToByteArray(&b, &mut out)).map_err(bad)?;
        if out.len() < 32 {
            return Err("Windows gave an empty answer. Use your master password".into());
        }
        Ok(Secret(Zeroizing::new(out.to_vec())))
    }

    pub fn forget() {
        std::thread::spawn(|| {
            let _ = KeyCredentialManager::DeleteAsync(&NAME.into()).and_then(|o| o.join());
        });
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Secret;

    pub fn supported() -> bool {
        false
    }

    pub fn sign(_: &[u8], _: bool) -> Result<Secret, String> {
        Err("This only works on Windows".into())
    }

    pub fn forget() {}
}

pub use imp::{sign, supported};

/// Turn it off: the file and the key in Windows both go.
pub fn off() {
    let _ = std::fs::remove_file(file());
    imp::forget();
}

//! Encrypted password vault.
//!
//! * The whole vault is one JSON document encrypted with AES-256-GCM.
//! * The key comes from the user's master password via Argon2id and a random salt.
//! * The master password and key are never written to disk; the key lives in memory
//!   only while the vault is unlocked and is wiped when it locks.
//! * Every save uses a fresh random nonce and is written atomically.

use aes_gcm::aead::rand_core::RngCore;
use aes_gcm::aead::{Aead, KeyInit, OsRng, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Instant;
use zeroize::Zeroizing;

const AAD: &[u8] = b"ferrox-vault-v1";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: u64,
    pub origin: String,
    pub username: String,
    pub password: String,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
struct Data {
    entries: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
struct FileFormat {
    v: u32,
    salt: String,
    nonce: String,
    ct: String,
}

pub struct Vault {
    path: PathBuf,
    key: Option<Zeroizing<[u8; 32]>>,
    salt: [u8; 16],
    exists: bool,
    data: Data,
    pub last_used: Instant,
}

#[derive(Debug, PartialEq)]
pub enum Upsert {
    Added,
    Updated,
    Unchanged,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

fn derive_key(master: &str, salt: &[u8; 16]) -> Result<Zeroizing<[u8; 32]>, String> {
    // 19 MiB, 2 passes, 1 lane: the OWASP-recommended minimum for Argon2id.
    let params = Params::new(19 * 1024, 2, 1, Some(32)).map_err(|e| e.to_string())?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0u8; 32]);
    argon.hash_password_into(master.as_bytes(), salt, &mut *key).map_err(|e| e.to_string())?;
    Ok(key)
}

const HELLO: &[u8] = b"bumpyerion-hello-v1";

enum How<'a> {
    Master(&'a str),
    Key(Zeroizing<[u8; 32]>),
}

fn hello_cipher(answer: &[u8]) -> Aes256Gcm {
    use sha2::{Digest, Sha256};
    let k = Zeroizing::new(<[u8; 32]>::from(Sha256::new().chain_update(HELLO).chain_update(answer).finalize()));
    Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&*k))
}

/// The text Windows Hello signs, from `hello.json`.
pub fn hello_text(file: &str) -> Option<[u8; 32]> {
    unhex(&serde_json::from_str::<FileFormat>(file).ok()?.salt)?.try_into().ok()
}

pub fn random_bytes() -> [u8; 32] {
    let mut b = [0u8; 32];
    OsRng.fill_bytes(&mut b);
    b
}

/// 32 random hex digits.
pub fn random_token() -> String {
    let mut b = [0u8; 16];
    OsRng.fill_bytes(&mut b);
    hex(&b)
}

impl Vault {
    /// Look at the vault file (without unlocking it).
    pub fn open(path: PathBuf) -> Self {
        // A file that can't be read still counts as a vault, so it is never overwritten by a new one.
        let exists = path.exists();
        Self { path, key: None, salt: [0; 16], exists, data: Data::default(), last_used: Instant::now() }
    }

    pub fn exists(&self) -> bool {
        self.exists
    }

    pub fn unlocked(&self) -> bool {
        self.key.is_some()
    }

    pub fn touch(&mut self) {
        self.last_used = Instant::now();
    }

    /// Make a brand-new, empty vault protected by `master`.
    pub fn create(&mut self, master: &str) -> Result<(), String> {
        if self.exists {
            return Err("A vault already exists".into());
        }
        if master.chars().count() < 8 {
            return Err("Use at least 8 characters for the master password".into());
        }
        OsRng.fill_bytes(&mut self.salt);
        self.key = Some(derive_key(master, &self.salt)?);
        self.data = Data::default();
        if let Err(e) = self.save() {
            self.lock();
            return Err(e);
        }
        self.exists = true;
        self.touch();
        Ok(())
    }

    pub fn unlock(&mut self, master: &str) -> Result<(), String> {
        self.unlock_with(How::Master(master))
    }

    fn unlock_with(&mut self, how: How) -> Result<(), String> {
        if !self.exists {
            return Err("No vault yet".into());
        }
        let text = std::fs::read_to_string(&self.path).map_err(|e| e.to_string())?;
        let damaged = || format!("The vault file is damaged. Nothing was overwritten. Restore it from a backup, or delete it to start over: {}", self.path.display());
        let f: FileFormat = serde_json::from_str(&text).map_err(|_| damaged())?;
        let salt: [u8; 16] = unhex(&f.salt).and_then(|s| s.try_into().ok()).ok_or_else(damaged)?;
        let nonce = unhex(&f.nonce).filter(|n| n.len() == 12).ok_or_else(damaged)?;
        let ct = unhex(&f.ct).ok_or_else(damaged)?;
        let key = match how {
            How::Master(m) => derive_key(m, &salt)?,
            How::Key(k) => k,
        };
        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&*key));
        let plain = cipher
            .decrypt(Nonce::from_slice(&nonce), Payload { msg: &ct, aad: AAD })
            .map_err(|_| "Wrong master password".to_string())?;
        self.data = serde_json::from_slice(&plain).map_err(|_| "Vault contents are damaged".to_string())?;
        self.salt = salt;
        self.key = Some(key);
        self.touch();
        Ok(())
    }

    /// A copy of the key, locked with what Windows Hello answered to `text`. For `hello.json`.
    pub fn hello_wrap(&self, text: &[u8; 32], answer: &[u8]) -> Result<String, String> {
        let key = self.key.as_ref().ok_or("Vault is locked")?;
        let mut nonce = [0u8; 12];
        OsRng.fill_bytes(&mut nonce);
        let ct = hello_cipher(answer).encrypt(Nonce::from_slice(&nonce), Payload { msg: &**key, aad: HELLO }).map_err(|_| "Encryption failed")?;
        serde_json::to_string(&FileFormat { v: 1, salt: hex(text), nonce: hex(&nonce), ct: hex(&ct) }).map_err(|e| e.to_string())
    }

    /// Open the vault with that copy.
    pub fn hello_unlock(&mut self, file: &str, answer: &[u8]) -> Result<(), String> {
        let old = || "This no longer fits your passwords. Use your master password, then turn it on again".to_string();
        let f: FileFormat = serde_json::from_str(file).map_err(|_| old())?;
        let nonce = unhex(&f.nonce).filter(|n| n.len() == 12).ok_or_else(old)?;
        let ct = unhex(&f.ct).ok_or_else(old)?;
        let plain = Zeroizing::new(hello_cipher(answer).decrypt(Nonce::from_slice(&nonce), Payload { msg: &ct, aad: HELLO }).map_err(|_| old())?);
        let mut key = Zeroizing::new([0u8; 32]);
        if plain.len() != 32 {
            return Err(old());
        }
        key.copy_from_slice(&plain);
        self.unlock_with(How::Key(key)).map_err(|e| if e == "Wrong master password" { old() } else { e })
    }

    /// Forget the key and the decrypted data.
    pub fn lock(&mut self) {
        self.key = None; // Zeroizing wipes the key on drop
        self.data = Data::default();
    }

    /// Delete the vault file and everything in it.
    pub fn reset(&mut self) {
        self.lock();
        let _ = std::fs::remove_file(&self.path);
        self.exists = false;
    }

    fn save(&self) -> Result<(), String> {
        let key = self.key.as_ref().ok_or("Vault is locked")?;
        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&**key));
        let mut nonce = [0u8; 12];
        OsRng.fill_bytes(&mut nonce);
        let plain = Zeroizing::new(serde_json::to_vec(&self.data).map_err(|e| e.to_string())?);
        let ct = cipher
            .encrypt(Nonce::from_slice(&nonce), Payload { msg: &plain, aad: AAD })
            .map_err(|_| "Encryption failed".to_string())?;
        let file = FileFormat { v: 1, salt: hex(&self.salt), nonce: hex(&nonce), ct: hex(&ct) };
        let json = serde_json::to_string(&file).map_err(|e| e.to_string())?;
        crate::store::write_atomic(&self.path, json.as_bytes()).map_err(|e| e.to_string())
    }

    /// Write the change to the disk. If that fails, take it back, so it never looks saved.
    fn commit(&mut self, old: Data) -> Result<(), String> {
        self.save().map_err(|e| {
            self.data = old;
            format!("Could not save: {e}")
        })
    }

    pub fn entries(&self) -> &[Entry] {
        &self.data.entries
    }

    pub fn find(&self, origin: &str, username: &str) -> Option<&Entry> {
        self.data.entries.iter().find(|e| e.origin == origin && e.username == username)
    }

    pub fn for_origin(&self, origin: &str) -> Vec<&Entry> {
        self.data.entries.iter().filter(|e| e.origin == origin).collect()
    }

    pub fn get(&self, id: u64) -> Option<&Entry> {
        self.data.entries.iter().find(|e| e.id == id)
    }

    pub fn upsert(&mut self, origin: &str, username: &str, password: &str) -> Result<Upsert, String> {
        if !self.unlocked() {
            return Err("Vault is locked".into());
        }
        self.touch();
        let old = self.data.clone();
        if let Some(e) = self.data.entries.iter_mut().find(|e| e.origin == origin && e.username == username) {
            if e.password == password {
                return Ok(Upsert::Unchanged);
            }
            e.password = password.to_string();
            self.commit(old)?;
            return Ok(Upsert::Updated);
        }
        let id = self.data.entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
        self.data.entries.push(Entry {
            id,
            origin: origin.to_string(),
            username: username.to_string(),
            password: password.to_string(),
        });
        self.commit(old)?;
        Ok(Upsert::Added)
    }

    /// Change a saved login. An empty password keeps the old one.
    pub fn edit(&mut self, id: u64, username: &str, password: &str) -> Result<(), String> {
        if !self.unlocked() {
            return Err("Vault is locked".into());
        }
        self.touch();
        let Some(i) = self.data.entries.iter().position(|e| e.id == id) else { return Err("That login is gone".into()) };
        let origin = self.data.entries[i].origin.clone();
        if self.data.entries.iter().any(|e| e.id != id && e.origin == origin && e.username == username) {
            return Err("You already have a login with that name for this site".into());
        }
        let old = self.data.clone();
        let e = &mut self.data.entries[i];
        e.username = username.to_string();
        if !password.is_empty() {
            e.password = password.to_string();
        }
        self.commit(old)
    }

    pub fn delete(&mut self, id: u64) -> Result<(), String> {
        if !self.unlocked() {
            return Err("Vault is locked".into());
        }
        self.touch();
        let old = self.data.clone();
        self.data.entries.retain(|e| e.id != id);
        self.commit(old)
    }
}

/// `scheme://host[:port]` for an http(s) URL, lowercased. Anything else gives `None`.
/// One finding from the password health check. Passwords never leave Rust.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Health {
    pub id: u64,
    pub origin: String,
    pub username: String,
    pub reused: bool,
    pub weak: Option<String>,
}

const COMMON: &[&str] = &[
    "password", "123456", "12345678", "123456789", "qwerty", "abc123", "111111", "iloveyou", "admin",
    "letmein", "welcome", "monkey", "dragon", "passw0rd", "football", "000000", "qwerty123", "1q2w3e4r",
];

/// Why a password is weak, or None if it looks fine (length, variety, common words).
pub fn weakness(pw: &str, username: &str) -> Option<String> {
    let l = pw.to_lowercase();
    if COMMON.iter().any(|c| l == *c) {
        return Some("very common password".into());
    }
    if pw.chars().count() < 8 {
        return Some("shorter than 8 characters".into());
    }
    let classes = [
        pw.chars().any(|c| c.is_ascii_lowercase()),
        pw.chars().any(|c| c.is_ascii_uppercase()),
        pw.chars().any(|c| c.is_ascii_digit()),
        pw.chars().any(|c| !c.is_ascii_alphanumeric()),
    ]
    .iter()
    .filter(|b| **b)
    .count();
    if pw.chars().count() < 12 && classes < 2 {
        return Some("only one kind of character".into());
    }
    let first = pw.chars().next();
    if pw.chars().all(|c| Some(c) == first) {
        return Some("the same character repeated".into());
    }
    let u = username.split('@').next().unwrap_or("").to_lowercase();
    if u.len() >= 4 && l.contains(&u) {
        return Some("contains your username".into());
    }
    None
}

/// One login whose password is in a known leak.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Leak {
    pub id: u64,
    pub origin: String,
    pub username: String,
    /// How often it was seen.
    pub n: u64,
    #[serde(skip)]
    hash: String,
}

/// Which of these are leaked? `ask` gets the first 5 of the 40 letters of a fingerprint and gives every leaked rest with
/// that start, so nobody learns which password it was about. None: no answer, so we don't know.
pub fn leaked(list: Vec<Leak>, mut ask: impl FnMut(&str) -> String) -> Option<Vec<Leak>> {
    let mut known: std::collections::HashMap<String, String> = Default::default();
    let mut out = Vec::new();
    for mut l in list {
        let (start, rest) = l.hash.split_at(5);
        if !known.contains_key(start) {
            let text = ask(start);
            if !text.lines().next().is_some_and(|t| t.len() > 36 && t.as_bytes()[35] == b':') {
                return None;
            }
            known.insert(start.to_string(), text);
        }
        l.n = known[start].lines().find_map(|t| t.trim().strip_prefix(rest)?.strip_prefix(':')?.parse().ok()).unwrap_or(0);
        if l.n > 0 {
            out.push(l);
        }
    }
    Some(out)
}

impl Vault {
    /// What the leak check needs: fingerprints (SHA-1), never the passwords.
    pub fn for_leaks(&self) -> Vec<Leak> {
        use sha1::{Digest, Sha1};
        let hex = |p: &str| Sha1::digest(p.as_bytes()).iter().map(|b| format!("{b:02X}")).collect::<String>();
        self.entries().iter().map(|e| Leak { id: e.id, origin: e.origin.clone(), username: e.username.clone(), n: 0, hash: hex(&e.password) }).collect()
    }

    /// Reused and weak passwords across all saved logins.
    pub fn health(&self) -> Vec<Health> {
        let es = self.entries();
        es.iter()
            .filter_map(|e| {
                let reused = es.iter().filter(|o| o.password == e.password).count() > 1;
                let weak = weakness(&e.password, &e.username);
                if reused || weak.is_some() {
                    Some(Health { id: e.id, origin: e.origin.clone(), username: e.username.clone(), reused, weak })
                } else {
                    None
                }
            })
            .collect()
    }
}

pub fn origin_of(url: &str) -> Option<String> {
    let (scheme, rest) = if let Some(r) = url.strip_prefix("https://") {
        ("https", r)
    } else if let Some(r) = url.strip_prefix("http://") {
        ("http", r)
    } else {
        return None;
    };
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?.to_ascii_lowercase();
    if host.is_empty() || host.contains(char::is_whitespace) {
        return None;
    }
    Some(format!("{scheme}://{host}"))
}

/// Passwords are only saved and filled over HTTPS (or on this computer).
pub fn is_secure_origin(origin: &str) -> bool {
    let this_pc = |a: &str| matches!(a.split(':').next(), Some("localhost" | "127.0.0.1"));
    origin.starts_with("https://") || origin.strip_prefix("http://").map_or(false, this_pc)
}

#[cfg(test)]
mod tests {
    #[test]
    fn opens_with_the_answer_of_windows() {
        let p = std::env::temp_dir().join(format!("ferrox-vault-hello-{}.json", random_token()));
        let mut v = Vault::open(p.clone());
        assert!(v.hello_wrap(&[1; 32], b"x").is_err(), "locked");
        v.create("master-password-1").unwrap();
        v.upsert("https://a.com", "bob", "one").unwrap();
        let (text, answer) = (random_bytes(), [7u8; 256]);
        let file = v.hello_wrap(&text, &answer).unwrap();
        assert_eq!(hello_text(&file), Some(text));
        let key = hex(&**v.key.as_ref().unwrap());
        assert!(!file.contains(&key) && !file.contains(&hex(&answer)));
        v.lock();
        assert!(v.hello_unlock(&file, &[8u8; 256]).is_err() && !v.unlocked(), "someone else");
        assert!(v.hello_unlock("{}", &answer).is_err() && !v.unlocked());
        v.hello_unlock(&file, &answer).unwrap();
        v.upsert("https://a.com", "bob", "two").unwrap(); // still fits after a change
        v.lock();
        v.hello_unlock(&file, &answer).unwrap();
        assert_eq!(v.find("https://a.com", "bob").unwrap().password, "two");
        v.lock();
        v.unlock("master-password-1").unwrap(); // the master password still works
        // Another vault (a backup, or a new one): it says so and stays locked.
        v.reset();
        v.create("master-password-2").unwrap();
        v.lock();
        assert!(v.hello_unlock(&file, &answer).unwrap_err().contains("turn it on again") && !v.unlocked());
        let _ = std::fs::remove_file(p);
    }

    /// A save that fails must not look saved: the next try has to write it again.
    #[test]
    fn failed_save_changes_nothing() {
        let dir = std::env::temp_dir().join(format!("ferrox-vault-fail-{}", random_token()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("vault.json");
        let mut v = Vault::open(p.clone());
        v.create("master-password-1").unwrap();
        v.upsert("https://a.com", "bob", "one").unwrap();
        let away = dir.with_extension("away");
        std::fs::rename(&dir, &away).unwrap();
        std::fs::write(&dir, "").unwrap(); // a file where the folder should be: nothing can be written
        assert!(v.upsert("https://a.com", "eve", "two").is_err());
        assert!(v.upsert("https://a.com", "bob", "new").is_err());
        assert!(v.edit(1, "bobby", "").is_err());
        assert!(v.delete(1).is_err());
        let mut fresh = Vault::open(p.clone());
        assert!(fresh.create("master-password-1").is_err() && !fresh.unlocked());
        std::fs::remove_file(&dir).unwrap();
        std::fs::rename(&away, &dir).unwrap();
        assert_eq!(v.entries().len(), 1);
        assert_eq!(v.find("https://a.com", "bob").unwrap().password, "one");
        assert_eq!(v.upsert("https://a.com", "eve", "two"), Ok(Upsert::Added));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn leaks_by_the_start_only() {
        let dir = std::env::temp_dir().join(format!("ferrox-leak-{}", std::process::id()));
        let mut v = super::Vault::open(dir.join("v.json"));
        v.create("a long master password").unwrap();
        v.upsert("https://a.com", "bob", "password").unwrap(); // 5BAA61E4C9B93F3F0682250B6CF8331B7EE68FD8
        v.upsert("https://b.com", "bob", "password").unwrap();
        v.upsert("https://c.com", "bob", "c0rrect-Horse-battery!").unwrap();
        let mut asked = Vec::new();
        let none = "0000000000000000000000000000000000A:0\r\n";
        let l = super::leaked(v.for_leaks(), |s| {
            asked.push(s.to_string());
            if s == "5BAA6" { format!("{none}1E4C9B93F3F0682250B6CF8331B7EE68FD8:9545824\r\n") } else { none.into() }
        }).unwrap();
        assert_eq!(l.iter().map(|l| (l.origin.as_str(), l.n)).collect::<Vec<_>>(), [("https://a.com", 9_545_824), ("https://b.com", 9_545_824)]);
        assert!(asked.len() == 2 && asked.iter().all(|a| a.len() == 5), "{asked:?}");
        assert!(!serde_json::to_string(&l).unwrap().contains("E4C9B"));
        assert!(super::leaked(v.for_leaks(), |_| String::new()).is_none() && super::leaked(v.for_leaks(), |_| "<html>".into()).is_none(), "no answer is not good news");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn weakness_rules() {
        assert!(super::weakness("password", "x").is_some());
        assert!(super::weakness("short1", "x").is_some());
        assert!(super::weakness("aaaaaaaaaaaa", "x").is_some());
        assert!(super::weakness("abcdefghij", "x").is_some());
        assert!(super::weakness("bobsmith-Pass-9x!", "bobsmith@x.com").is_some());
        assert!(super::weakness("c0rrect-Horse-battery!", "bob").is_none());
    }

    use super::*;

    #[test]
    fn logins_can_be_edited() {
        let p = std::env::temp_dir().join(format!("ferrox-edit-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let mut v = Vault::open(p.clone());
        assert!(v.edit(1, "a", "").is_err(), "locked");
        v.create("master-password-1").unwrap();
        v.upsert("https://a.com", "bob", "one").unwrap();
        v.upsert("https://a.com", "", "two").unwrap();
        let id = v.find("https://a.com", "").unwrap().id;
        assert!(v.edit(id, "bob", "").is_err(), "two with one name");
        v.edit(id, "eve", "").unwrap();
        assert_eq!(v.find("https://a.com", "eve").unwrap().password, "two");
        v.edit(id, "eve", "three").unwrap();
        assert!(v.edit(99, "x", "").is_err());
        let mut again = Vault::open(p.clone());
        again.unlock("master-password-1").unwrap();
        assert_eq!(again.find("https://a.com", "eve").unwrap().password, "three");
        let _ = std::fs::remove_file(p);
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ferrox-vault-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d.join("vault.json")
    }

    #[test]
    fn create_save_lock_unlock() {
        let path = tmp("a");
        let mut v = Vault::open(path.clone());
        assert!(!v.exists());
        assert!(v.create("short").is_err());
        v.create("correct horse battery").unwrap();
        assert_eq!(v.upsert("https://a.com", "bob", "pw1").unwrap(), Upsert::Added);
        assert_eq!(v.upsert("https://a.com", "bob", "pw1").unwrap(), Upsert::Unchanged);
        assert_eq!(v.upsert("https://a.com", "bob", "pw2").unwrap(), Upsert::Updated);
        v.upsert("https://b.com", "amy", "x").unwrap();
        v.lock();
        assert!(!v.unlocked());
        assert!(v.entries().is_empty());
        assert!(v.upsert("https://c.com", "z", "z").is_err());

        // Fresh handle on the same file, like after restarting the app.
        let mut v2 = Vault::open(path.clone());
        assert!(v2.exists());
        assert_eq!(v2.unlock("wrong password!"), Err("Wrong master password".to_string()));
        assert!(!v2.unlocked());
        v2.unlock("correct horse battery").unwrap();
        assert_eq!(v2.find("https://a.com", "bob").unwrap().password, "pw2");
        assert_eq!(v2.for_origin("https://b.com").len(), 1);
        let id = v2.find("https://b.com", "amy").unwrap().id;
        v2.delete(id).unwrap();
        assert!(v2.get(id).is_none());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn file_has_no_plaintext_and_detects_tampering() {
        let path = tmp("b");
        let mut v = Vault::open(path.clone());
        v.create("master-password-1").unwrap();
        v.upsert("https://secret-site.example", "alice@example.com", "hunter2-hunter2").unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        for needle in ["secret-site", "alice", "hunter2", "master-password"] {
            assert!(!raw.contains(needle), "plaintext leaked: {needle}");
        }
        // Flip one hex digit of the ciphertext.
        let mut f: FileFormat = serde_json::from_str(&raw).unwrap();
        let first = f.ct.remove(0);
        f.ct.insert(0, if first == '0' { '1' } else { '0' });
        std::fs::write(&path, serde_json::to_string(&f).unwrap()).unwrap();
        let mut v2 = Vault::open(path.clone());
        assert!(v2.unlock("master-password-1").is_err());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn damaged_file_is_never_replaced() {
        let path = tmp("d");
        let mut v = Vault::open(path.clone());
        v.create("master-password-3").unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        let cut = &raw[..raw.len() - 2];
        std::fs::write(&path, cut).unwrap();
        let mut v = Vault::open(path.clone());
        assert!(v.exists());
        assert!(v.create("another-password").is_err());
        assert!(v.unlock("master-password-3").unwrap_err().contains("damaged"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), cut);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn nonce_changes_every_save_and_reset_deletes() {
        let path = tmp("c");
        let mut v = Vault::open(path.clone());
        v.create("master-password-2").unwrap();
        let n1 = std::fs::read_to_string(&path).unwrap();
        v.upsert("https://a.com", "u", "p").unwrap();
        let n2 = std::fs::read_to_string(&path).unwrap();
        let f1: FileFormat = serde_json::from_str(&n1).unwrap();
        let f2: FileFormat = serde_json::from_str(&n2).unwrap();
        assert_ne!(f1.nonce, f2.nonce);
        assert_eq!(f1.salt, f2.salt);
        v.reset();
        assert!(!path.exists() && !v.exists() && !v.unlocked());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn origins() {
        assert_eq!(origin_of("https://Example.com/login?a=1").as_deref(), Some("https://example.com"));
        assert_eq!(origin_of("https://user:pw@site.org:8443/x").as_deref(), Some("https://site.org:8443"));
        assert_eq!(origin_of("http://localhost:3000/").as_deref(), Some("http://localhost:3000"));
        assert_eq!(origin_of("data:text/html,hi"), None);
        assert_eq!(origin_of("https:///x"), None);
        assert!(is_secure_origin("https://a.com"));
        assert!(is_secure_origin("http://localhost:3000"));
        assert!(!is_secure_origin("http://a.com"));
        assert!(!is_secure_origin("http://localhost.evil.com"));
        assert!(!is_secure_origin("http://127.0.0.1.evil.com"));
    }
}

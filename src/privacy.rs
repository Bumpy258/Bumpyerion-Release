//! Privacy helpers: tracking-parameter stripping, HTTPS upgrades, and the flags the
//! webview callbacks read (they run on other threads, so they use atomics).

use std::sync::atomic::AtomicBool;

#[derive(Default)]
pub struct Flags {
    pub https_only: AtomicBool,
    pub strip_tracking: AtomicBool,
    pub block_camera: AtomicBool,
    pub block_mic: AtomicBool,
    pub block_location: AtomicBool,
    pub block_notifications: AtomicBool,
    /// Where downloads go. Empty: the Downloads folder.
    pub download_dir: std::sync::Mutex<String>,
    /// Sites you continue to without a good certificate: host and certificate. The second one is for private tabs.
    pub cert_ok: std::sync::Mutex<std::collections::HashMap<String, String>>,
    /// A page may not open ads or turn into one. The second: you asked for one yourself, a moment ago.
    pub no_ad_pages: AtomicBool,
    pub ad_ok: std::sync::Mutex<Option<(u32, std::time::Instant)>>,
    /// This tab opened another one just now.
    pub opened: std::sync::Mutex<Option<(u32, std::time::Instant)>>,
    pub cert_private: std::sync::Mutex<std::collections::HashMap<String, String>>,
}

/// Query parameters that only exist to follow you around.
const TRACKING_PARAMS: &[&str] = &[
    "fbclid", "gclid", "dclid", "gbraid", "wbraid", "msclkid", "yclid", "igshid", "mc_eid",
    "mc_cid", "_hsenc", "_hsmi", "mkt_tok", "twclid", "ttclid", "li_fat_id", "vero_id", "oly_enc_id",
    "oly_anon_id", "__s", "s_cid",
];

fn is_tracking_param(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    k.starts_with("utm_") || TRACKING_PARAMS.contains(&k.as_str())
}

/// Remove tracking parameters from an http(s) URL. `None` means nothing to remove.
pub fn strip_tracking(url: &str) -> Option<String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return None;
    }
    let (before_frag, frag) = match url.split_once('#') {
        Some((b, f)) => (b, Some(f)),
        None => (url, None),
    };
    let (base, query) = before_frag.split_once('?')?;
    let mut removed = false;
    let kept: Vec<&str> = query
        .split('&')
        .filter(|p| {
            let key = p.split('=').next().unwrap_or("");
            let drop = is_tracking_param(key);
            removed |= drop;
            !drop
        })
        .collect();
    if !removed {
        return None;
    }
    let mut out = base.to_string();
    if !kept.is_empty() {
        out.push('?');
        out.push_str(&kept.join("&"));
    }
    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    Some(out)
}

pub fn host_of(rest: &str) -> &str {
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    authority.rsplit('@').next().unwrap_or("")
}

/// Hosts that never get upgraded: this computer and private networks.
pub fn is_local_host(host: &str) -> bool {
    let h = host.split(':').next().unwrap_or("").to_ascii_lowercase();
    if h == "localhost" || h.ends_with(".local") || h.ends_with(".localhost") || h.ends_with(".internal") {
        return true;
    }
    if h.starts_with('[') {
        return true;
    }
    if let Ok(ip) = h.parse::<std::net::Ipv4Addr>() {
        return ip.is_private() || ip.is_loopback() || ip.is_link_local();
    }
    // Bare names without a dot (like "router") are local too.
    !h.contains('.')
}

/// `http://example.com/x` -> `https://example.com/x`. `None` when it should stay as is.
pub fn upgrade_https(url: &str) -> Option<String> {
    let rest = url.strip_prefix("http://")?;
    let host = host_of(rest);
    if host.is_empty() || is_local_host(host) {
        return None;
    }
    // An explicit non-default port usually isn't an HTTPS port.
    if let Some((_, port)) = host.rsplit_once(':') {
        if !port.is_empty() && port != "80" {
            return None;
        }
    }
    let rest = if let Some(stripped) = rest.strip_prefix(host) {
        // Drop an explicit :80 so the HTTPS URL uses the default port.
        let h = host.strip_suffix(":80").unwrap_or(host);
        format!("{h}{stripped}")
    } else {
        rest.to_string()
    };
    Some(format!("https://{rest}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_only_tracking_params() {
        assert_eq!(
            strip_tracking("https://a.com/p?id=7&utm_source=x&fbclid=abc&q=hi#top").as_deref(),
            Some("https://a.com/p?id=7&q=hi#top")
        );
        assert_eq!(strip_tracking("https://a.com/p?utm_medium=x&gclid=1").as_deref(), Some("https://a.com/p"));
        assert_eq!(strip_tracking("https://a.com/p?id=7&q=hi"), None);
        assert_eq!(strip_tracking("https://a.com/p"), None);
        assert_eq!(strip_tracking("https://a.com/p#utm_source=x"), None);
        assert_eq!(strip_tracking("data:text/html,hi?utm_source=1"), None);
        assert_eq!(strip_tracking("https://a.com/?UTM_Campaign=1&x=2").as_deref(), Some("https://a.com/?x=2"));
    }

    #[test]
    fn upgrades_http_but_not_local() {
        assert_eq!(upgrade_https("http://example.com/a?b=1").as_deref(), Some("https://example.com/a?b=1"));
        assert_eq!(upgrade_https("http://example.com").as_deref(), Some("https://example.com"));
        assert_eq!(upgrade_https("http://example.com:80/x").as_deref(), Some("https://example.com/x"));
        assert_eq!(upgrade_https("http://example.com:8080/x"), None);
        assert_eq!(upgrade_https("http://localhost:3000/"), None);
        assert_eq!(upgrade_https("http://192.168.1.5/admin"), None);
        assert_eq!(upgrade_https("http://127.0.0.1/"), None);
        assert_eq!(upgrade_https("http://172.20.0.1/"), None);
        assert_eq!(upgrade_https("http://myrouter/"), None);
        assert_eq!(upgrade_https("https://example.com/"), None);
        assert_eq!(upgrade_https("http://8.8.8.8/x").as_deref(), Some("https://8.8.8.8/x"));
        assert_eq!(upgrade_https("http://172.200.0.1/").as_deref(), Some("https://172.200.0.1/"));
    }
}

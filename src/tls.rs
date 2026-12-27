//! Sites without a good certificate: our own page with "Go back" and "Continue anyway". The answer is kept for that site
//! and that certificate only: with another certificate it asks again.
use crate::{store, Events, UserEvent};
use serde_json::json;
use wry::WebView;

/// The buttons of the page go here. Nothing is ever loaded from it.
pub const BUTTON: &str = "https://bumpyerion.invalid/";
/// Kept for a site that only works without a secure connection at all.
pub const PLAIN: &str = "http";

/// A page that could not be opened safely.
#[derive(Clone, Debug, Default)]
pub struct Bad {
    pub url: String,
    /// "name", "date", "revoked", "trust", or "tls": no secure connection at all.
    pub kind: &'static str,
    /// The certificate (SHA-256), or `PLAIN`.
    pub cert: String,
    /// 0: found, 1: our page is being put in, 2: it is there.
    pub step: u8,
    /// The version without security was tried a moment ago, and it sent us back here.
    pub tried: bool,
}

pub fn page(b: &Bad, accent: &str) -> String {
    let host = store::host_of(&b.url).unwrap_or_default();
    let why = match (b.kind, b.tried) {
        ("name", _) => "The certificate of this site belongs to another site. That can be a small mistake of the owner, or someone who pretends to be this site.",
        ("date", _) => "The certificate of this site is not valid today. The owner may have forgotten to renew it, or the clock of your computer is wrong.",
        ("revoked", _) => "The certificate of this site was withdrawn. That happens when it was stolen, for example.",
        ("tls", true) => "This site has no secure connection, and it doesn't work without one either. The problem is at the site, or something in between blocks it.",
        ("tls", _) => "This site did not answer with a secure connection. The problem is at the site, or something in between blocks it.",
        _ => "Your computer doesn't know who made the certificate of this site. That is normal for a device at home, but not for a site on the internet.",
    };
    let tip = match (b.kind, b.tried) {
        ("tls", true) => "Try again later.",
        ("tls", _) => "Continue tries the old way without security (http). It may not work. Others in between could read what you send, so don't type passwords or card numbers.",
        _ => "Someone could read what you send there. Don't type passwords or card numbers. If you continue, Bumpyerion remembers it for this site.",
    };
    let accent = if accent.len() == 7 && accent.starts_with('#') && accent[1..].chars().all(|c| c.is_ascii_hexdigit()) { accent } else { "#ff2d55" };
    let d = json!({ "host": host, "title": if b.kind == "tls" { "No secure connection" } else { "This site is not secure" }, "why": why, "tip": tip, "go": !b.tried, "check": b.kind == "tls" && b.step == 2, "back": "#14141c", "accent": accent, "on": if light(accent) { "#111118" } else { "#ffffff" } });
    include_str!("badpage.js").replace("__DATA__", &d.to_string())
}

fn light(c: &str) -> bool {
    let v = |i: usize| u32::from_str_radix(&c[i..i + 2], 16).unwrap_or(0);
    v(1) * 299 + v(3) * 587 + v(5) * 114 > 150_000
}

/// The same address without security. None: it isn't a normal https address.
pub fn plain(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    (!host.is_empty() && !host.contains(':')).then(|| format!("http://{rest}"))
}

fn id_of(cert: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(cert).iter().map(|b| format!("{b:02x}")).collect()
}

/// Does the user's answer count for this certificate?
pub fn allowed(f: &crate::privacy::Flags, private: bool, host: &str, cert: &str) -> bool {
    let has = |m: &std::sync::Mutex<std::collections::HashMap<String, String>>| m.lock().is_ok_and(|m| m.get(host).is_some_and(|c| c == cert));
    has(&f.cert_ok) || private && has(&f.cert_private)
}

pub fn clean(cert: &str) -> bool {
    cert.is_empty() || cert == PLAIN || cert.len() == 64 && cert.chars().all(|c| c.is_ascii_hexdigit())
}

/// For the page at `url`: is there no secure connection at all? (Asks the site once more; curl says it with code 35.)
pub fn check_tls(url: String, tell: impl FnOnce(Bad) + Send + 'static) {
    std::thread::spawn(move || {
        let sink = if cfg!(windows) { "NUL" } else { "/dev/null" };
        let code = crate::curl(10).args(["-I", "-o", sink, "--"]).arg(&url).status().ok().and_then(|s| s.code());
        if code == Some(35) {
            tell(Bad { url, kind: "tls", cert: PLAIN.into(), step: 2, tried: false });
        }
    });
}

#[cfg(windows)]
pub fn watch(v: &WebView, id: u32, ev: Events, flags: std::sync::Arc<crate::privacy::Flags>, private: bool) {
    use std::{cell::RefCell, rc::Rc};
    use webview2_com::{take_pwstr, Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler, NavigationStartingEventHandler, ServerCertificateErrorDetectedEventHandler};
    use windows_core::{Interface, PWSTR};
    use wry::WebViewExtWindows;
    let w = v.webview();
    let mut token = Default::default();
    // The page that is on its way. Pictures and scripts from bad sites stay blocked, without a question.
    let going: Rc<RefCell<String>> = Rc::default();
    let g = going.clone();
    let h = NavigationStartingEventHandler::create(Box::new(move |_, args| {
        if let Some(a) = args {
            let mut u = PWSTR::null();
            unsafe { a.Uri(&mut u)? };
            *g.borrow_mut() = take_pwstr(u);
        }
        Ok(())
    }));
    let _ = unsafe { w.add_NavigationStarting(&h, &mut token) };
    let (g, ev2) = (going.clone(), ev.clone());
    let h = NavigationCompletedEventHandler::create(Box::new(move |_, args| {
        let url = g.take();
        if let Some(a) = args {
            let (mut ok, mut why) = (Default::default(), Default::default());
            unsafe {
                a.IsSuccess(&mut ok)?;
                a.WebErrorStatus(&mut why)?;
            }
            // Not for: a certificate (handled below), no such site, offline, too slow, stopped.
            if !ok.as_bool() && url.starts_with("https://") && !url.starts_with(BUTTON) && !matches!(why.0, 1..=5 | 7 | 11 | 13 | 14 | 17 | 18) {
                let _ = ev2.send_event(UserEvent::PageFailed(id, url));
            }
        }
        Ok(())
    }));
    let _ = unsafe { w.add_NavigationCompleted(&h, &mut token) };
    let Ok(w14) = w.cast::<ICoreWebView2_14>() else { return };
    let h = ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_, args| {
        let Some(a) = args else { return Ok(()) };
        let (mut u, mut pem, mut why) = (PWSTR::null(), PWSTR::null(), Default::default());
        unsafe {
            a.RequestUri(&mut u)?;
            a.ErrorStatus(&mut why)?;
            a.ServerCertificate()?.ToPemEncoding(&mut pem)?;
        }
        let (url, cert) = (take_pwstr(u), id_of(take_pwstr(pem).as_bytes()));
        let Some(host) = store::host_of(&url) else { return Ok(()) };
        if allowed(&flags, private, &host, &cert) {
            return unsafe { a.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW) };
        }
        let page = going.borrow().clone();
        if store::host_of(&page).as_ref() == Some(&host) && page.starts_with("https://") {
            unsafe { a.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL)? };
            let kind = match why.0 { 1 => "name", 2 => "date", 4 => "revoked", _ => "trust" };
            let _ = ev.send_event(UserEvent::BadCert(id, Bad { url: page, kind, cert, ..Default::default() }));
        }
        Ok(())
    }));
    let _ = unsafe { w14.add_ServerCertificateErrorDetected(&h, &mut token) };
}

#[cfg(target_os = "linux")]
pub fn watch(v: &WebView, id: u32, ev: Events, flags: std::sync::Arc<crate::privacy::Flags>, private: bool) {
    use gtk::gio::{prelude::TlsCertificateExt, TlsCertificateFlags as F, TlsError};
    use webkit2gtk::{WebContextExt, WebViewExt};
    let w = wry::WebViewExtUnix::webview(v);
    let ev2 = ev.clone();
    w.connect_load_failed_with_tls_errors(move |w, url, cert, why| {
        let Some(host) = store::host_of(url) else { return false };
        let sum = id_of(cert.certificate().map(|c| c.to_vec()).unwrap_or_default().as_slice());
        if allowed(&flags, private, &host, &sum) {
            let (Some(c), Some(full)) = (w.context(), url.split('/').nth(2).and_then(|h| h.rsplit('@').next()).map(|h| h.split(':').next().unwrap_or(h).to_string())) else { return false };
            c.allow_tls_certificate_for_host(cert, &full);
            w.load_uri(url);
            return true;
        }
        let kind = if why.contains(F::REVOKED) { "revoked" } else if why.contains(F::BAD_IDENTITY) && !why.contains(F::UNKNOWN_CA) { "name" } else if why.intersects(F::EXPIRED | F::NOT_ACTIVATED) && !why.contains(F::UNKNOWN_CA) { "date" } else { "trust" };
        ev.send_event(UserEvent::BadCert(id, Bad { url: url.into(), kind, cert: sum, ..Default::default() })).is_ok()
    });
    w.connect_load_failed(move |_, _, url, e| {
        url.starts_with("https://") && e.kind::<TlsError>().is_some() && ev2.send_event(UserEvent::BadCert(id, Bad { url: url.into(), kind: "tls", cert: PLAIN.into(), ..Default::default() })).is_ok()
    });
}

/// Put our page in the place of the engine's error page. The address stays the one of the site.
#[cfg(windows)]
pub fn show(v: &WebView, _url: &str, js: &str) {
    let _ = v.evaluate_script(js);
}

#[cfg(target_os = "linux")]
pub fn show(v: &WebView, url: &str, js: &str) {
    use webkit2gtk::WebViewExt;
    let js = js.replace("</", "<\\/");
    wry::WebViewExtUnix::webview(v).load_alternate_html(&format!("<!doctype html><meta charset=utf-8><script>addEventListener('DOMContentLoaded',function(){{{js}}})</script>"), url, None);
}

/// Forget the answers, so it asks again. On Linux the engine only does that after a restart.
#[cfg(windows)]
pub fn forget(v: &WebView) {
    use webview2_com::{ClearServerCertificateErrorActionsCompletedHandler, Microsoft::Web::WebView2::Win32::ICoreWebView2_14};
    use windows_core::Interface;
    use wry::WebViewExtWindows;
    if let Ok(w) = v.webview().cast::<ICoreWebView2_14>() {
        let done = ClearServerCertificateErrorActionsCompletedHandler::create(Box::new(|_| Ok(())));
        let _ = unsafe { w.ClearServerCertificateErrorActions(&done) };
    }
}

#[cfg(target_os = "linux")]
pub fn forget(_v: &WebView) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_count_for_one_certificate() {
        let f = crate::privacy::Flags::default();
        let (a, b) = (id_of(b"one"), id_of(b"two"));
        f.cert_ok.lock().unwrap().insert("a.com".into(), a.clone());
        f.cert_private.lock().unwrap().insert("p.com".into(), a.clone());
        assert!(allowed(&f, false, "a.com", &a) && !allowed(&f, false, "a.com", &b) && !allowed(&f, false, "b.com", &a));
        assert!(allowed(&f, true, "p.com", &a) && !allowed(&f, false, "p.com", &a), "private answers stay private");
        assert!(clean(&a) && clean("") && clean(PLAIN) && !clean("x") && !clean(&"g".repeat(64)));
    }

    #[test]
    fn plain_address() {
        assert_eq!(plain("https://a.com/x?y=1").as_deref(), Some("http://a.com/x?y=1"));
        assert!(plain("https://a.com:8443/").is_none() && plain("http://a.com/").is_none() && plain("https://").is_none());
    }

    #[test]
    fn page_text_is_safe() {
        let b = Bad { url: "https://a.com/".into(), kind: "date", ..Default::default() };
        assert!(page(&b, "#00ff88").contains("#00ff88") && !page(&b, "red;x").contains("red;x"));
        assert!(page(&Bad { tried: true, kind: "tls", ..b }, "").contains("\"go\":false"));
    }
}

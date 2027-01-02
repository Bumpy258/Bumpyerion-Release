//! The part of the ad blocker that looks at whole addresses and at the page: EasyList and EasyPrivacy, and links that
//! look like a paid click. (The proxy stops whole sites; it can't see more than their name.)
use crate::{proxy::ProxyState, store};
use adblock::{lists::{FilterSet, ParseOptions}, request::Request, Engine};
use std::sync::{atomic::Ordering, Arc};
use wry::WebView;

const LISTS: [&str; 2] = ["https://easylist.to/easylist/easylist.txt", "https://easylist.to/easylist/easyprivacy.txt"];

/// Does this address carry the codes of a paid click? They are for the ad network's bill; the site behind it changes daily.
pub fn paid_click(url: &str) -> bool {
    let Some((_, q)) = url.split_once('?') else { return false };
    let (mut sure, mut maybe) = (0, 0);
    let mut seen = Vec::new();
    for p in q.split(['&', ';', '#']).take(60) {
        let (k, v) = p.split_once('=').unwrap_or((p, ""));
        let k: String = k.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
        if v.is_empty() || seen.contains(&k) {
            continue;
        }
        match k.as_str() {
            "costcpc" | "costcpm" | "cpccost" | "zoneid" | "placementid" | "subidshort" | "bannerid" | "adzoneid" => sure += 1,
            "publisherid" | "pubid" | "campaignid" | "subid" | "clickid" | "creativeid" | "cost" => maybe += 1,
            _ => {}
        }
        seen.push(k);
    }
    sure > 0 && sure + maybe > 1
}

/// The whole filter list, ready to ask.
pub fn build(texts: &[String]) -> Engine {
    let mut set = FilterSet::new(false);
    for t in texts {
        set.add_filter_list(t.clone(), ParseOptions::default());
    }
    Engine::new_with_filter_set(set)
}

/// Load the lists from disk; fetch them when they are missing or 4 days old. `None`: nothing new.
/// Gives back the texts of a fresh download (Linux needs them in another form).
pub fn load(state: &ProxyState, force: bool, fetch: impl Fn(&str) -> String) -> (bool, Option<Vec<String>>) {
    let path = store::config_dir().join("ads.dat");
    let mut have = false;
    if let Ok(b) = std::fs::read(&path) {
        let mut e = Engine::new_with_list_text("");
        have = e.deserialize(&b).is_ok(); // no: written by another version, or damaged
        if have {
            state.set_engine(Some(e));
        }
    }
    let fresh = have && std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() < 4 * 86_400);
    if fresh && !force {
        return (true, None);
    }
    // Tests on a computer without internet bring their own.
    let own = std::env::var("FERROX_LISTS").ok().filter(|_| cfg!(debug_assertions));
    let texts: Vec<String> = LISTS.iter().map(|u| own.as_ref().map_or_else(|| fetch(u), |d| std::fs::read_to_string(format!("{d}/{}", u.rsplit('/').next().unwrap_or(""))).unwrap_or_default())).collect();
    // An error page or half a file: keep what we have.
    if texts.iter().any(|t| !t.starts_with("[Adblock") || t.lines().count() < 5_000) {
        return (false, None);
    }
    let e = build(&texts);
    let ok = store::write_atomic(&path, &e.serialize()).is_ok();
    state.set_engine(Some(e));
    (ok, Some(texts))
}

impl ProxyState {
    pub fn set_engine(&self, e: Option<Engine>) {
        if let Ok(mut x) = self.engine.write() {
            *x = e;
        }
    }

    fn on(&self) -> bool {
        self.adblock.load(Ordering::Relaxed)
    }

    /// Should this part of a page be stopped? `kind`: "image", "script", "subdocument", "popup", ...
    pub fn stops(&self, url: &str, page: &str, kind: &str) -> bool {
        if !self.on() || !url.starts_with("http") || store::host_of(page).is_some_and(|h| self.allows(&h)) || store::host_of(url).is_some_and(|h| self.allows(&h)) {
            return false;
        }
        let Ok(r) = Request::new(url, page, kind, "GET") else { return false };
        r.is_third_party && matches!(kind, "subdocument" | "popup") && paid_click(url) || self.engine.read().is_ok_and(|e| e.as_ref().is_some_and(|e| e.check_network_request(&r).should_block()))
    }

    /// Not the same site, for example an ad instead of the page's own next page.
    pub fn other_site(&self, url: &str, page: &str) -> bool {
        Request::new(url, page, "popup", "GET").is_ok_and(|r| r.is_third_party)
    }

    /// A page wants to open or become another site: is that an ad? The site's own pages never are.
    pub fn ad_page(&self, url: &str, page: &str) -> bool {
        Request::new(url, page, "popup", "GET").is_ok_and(|r| r.is_third_party) && (self.stops(url, page, "popup") || store::host_of(url).is_some_and(|h| self.is_blocked(&h)))
    }

    /// The style that hides ad boxes on this page. Without `names` the part for this site, else the part for these classes and ids.
    pub fn hides(&self, page: &str, names: Option<(Vec<&str>, Vec<&str>)>) -> String {
        if !self.on() || store::host_of(page).is_none_or(|h| self.allows(&h)) {
            return String::new();
        }
        let Ok(e) = self.engine.read() else { return String::new() };
        let Some(e) = e.as_ref() else { return String::new() };
        let site = e.url_cosmetic_resources(page);
        let list: Vec<String> = match names {
            None => site.hide_selectors.into_iter().collect(),
            Some(_) if site.generichide => Vec::new(),
            Some((classes, ids)) => e.hidden_class_id_selectors(classes, ids, &site.exceptions),
        };
        // One rule each: a selector the engine doesn't know must not spoil the others.
        list.iter().filter(|s| !s.contains(['{', '}'])).map(|s| format!("{s}{{display:none!important}}\n")).collect()
    }
}

/// Look at everything a page loads.
#[cfg(windows)]
pub fn watch(v: &WebView, state: Arc<ProxyState>) {
    use std::{cell::RefCell, rc::Rc};
    use webview2_com::{take_pwstr, Microsoft::Web::WebView2::Win32::*, NavigationStartingEventHandler, WebResourceRequestedEventHandler};
    use windows_core::{w, Interface, PWSTR};
    use wry::WebViewExtWindows;
    let (view, env) = (v.webview(), v.environment());
    let mut token = Default::default();
    // The page itself is never stopped here, only what it loads.
    let page: Rc<RefCell<String>> = Rc::default();
    let p = page.clone();
    let h = NavigationStartingEventHandler::create(Box::new(move |_, args| {
        if let Some(a) = args {
            let mut u = PWSTR::null();
            unsafe { a.Uri(&mut u)? };
            *p.borrow_mut() = take_pwstr(u);
        }
        Ok(())
    }));
    let h2 = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(a) = args else { return Ok(()) };
        if !state.on() {
            return Ok(());
        }
        let (mut u, mut ctx) = (PWSTR::null(), Default::default());
        unsafe {
            a.Request()?.Uri(&mut u)?;
            a.ResourceContext(&mut ctx)?;
        }
        let (url, page) = (take_pwstr(u), page.borrow());
        let kind = match ctx {
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT if state.refused.lock().is_ok_and(|r| *r == url) => "refused",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT if url.split('#').next() == page.split('#').next() => return Ok(()),
            // A box from a whole ad site is the proxy's: it gets a note with "Allow".
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT if store::host_of(&url).is_some_and(|h| state.is_blocked(&h)) => return Ok(()),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "subdocument",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
            _ => "other",
        };
        if kind == "refused" || state.stops(&url, &page, kind) {
            state.blocked.fetch_add(1, Ordering::Relaxed);
            unsafe { a.SetResponse(&env.CreateWebResourceResponse(None, 403, w!("Blocked"), w!("Access-Control-Allow-Origin: *"))?)? };
        }
        Ok(())
    }));
    unsafe {
        let _ = view.add_NavigationStarting(&h, &mut token);
        // The newer way also sees boxes from other sites.
        let ok = view.cast::<ICoreWebView2_22>().is_ok_and(|v| v.AddWebResourceRequestedFilterWithRequestSourceKinds(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL).is_ok());
        if !ok {
            let _ = view.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);
        }
        let _ = view.add_WebResourceRequested(&h2, &mut token);
    }
}

/// WebKit has its own filter: it gets the lists as rules, once, and keeps them ready on disk.
#[cfg(target_os = "linux")]
pub mod rules {
    use super::*;
    use crate::{Events, UserEvent};
    use gtk::glib::{ffi as glib_ffi, gobject_ffi, translate::{from_glib_full, ToGlibPtr}};
    use webkit2gtk::{ffi, WebViewExt};

    /// The rules, ready for a page. Lives as long as the app.
    #[derive(Clone, Copy, Debug)]
    pub struct Rules(*mut ffi::WebKitUserContentFilter);
    // Only made and used on the main thread; it only travels in an event.
    unsafe impl Send for Rules {}

    /// EasyList in WebKit's own words.
    pub fn json(texts: &[String]) -> Option<Vec<u8>> {
        let mut set = FilterSet::new(true);
        for t in texts {
            set.add_filter_list(t.clone(), ParseOptions::default());
        }
        serde_json::to_vec(&set.into_content_blocking().ok()?.0).ok()
    }

    struct Job(Events, bool);

    unsafe extern "C" fn done(store: *mut gobject_ffi::GObject, res: *mut gtk::gio::ffi::GAsyncResult, data: glib_ffi::gpointer) {
        let job = Box::from_raw(data as *mut Job);
        let (store, mut err) = (store as *mut ffi::WebKitUserContentFilterStore, std::ptr::null_mut());
        let f = if job.1 { ffi::webkit_user_content_filter_store_save_finish(store, res, &mut err) } else { ffi::webkit_user_content_filter_store_load_finish(store, res, &mut err) };
        if !err.is_null() {
            let e: gtk::glib::Error = from_glib_full(err);
            if job.1 {
                eprintln!("Ad rules: {e}");
            }
        } else if !f.is_null() {
            let _ = job.0.send_event(UserEvent::AdRules(Rules(f)));
        }
    }

    /// Give WebKit new rules (it takes some seconds, beside us), or take the ones from last time.
    pub fn prepare(new: Option<Vec<u8>>, ev: Events) {
        let dir = store::config_dir().join("ad-rules").to_string_lossy().to_string();
        unsafe {
            let s = ffi::webkit_user_content_filter_store_new(dir.to_glib_none().0);
            let job = Box::into_raw(Box::new(Job(ev, new.is_some()))) as glib_ffi::gpointer;
            match new {
                Some(b) => {
                    let b = gtk::glib::Bytes::from_owned(b);
                    ffi::webkit_user_content_filter_store_save(s, c"ads".as_ptr(), b.to_glib_none().0, std::ptr::null_mut(), Some(done), job);
                }
                None => ffi::webkit_user_content_filter_store_load(s, c"ads".as_ptr(), std::ptr::null_mut(), Some(done), job),
            }
        }
    }

    /// Switch the rules on or off for one page.
    pub fn set(v: &WebView, rules: Option<Rules>) {
        let Some(m) = wry::WebViewExtUnix::webview(v).user_content_manager() else { return };
        unsafe {
            ffi::webkit_user_content_manager_remove_all_filters(m.to_glib_none().0);
            if let Some(r) = rules {
                ffi::webkit_user_content_manager_add_filter(m.to_glib_none().0, r.0);
            }
        }
    }
}

#[cfg(target_os = "linux")]
pub fn watch(_v: &WebView, _state: Arc<ProxyState>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_that_are_paid_clicks() {
        for u in ["https://odd-name.example/click.php?key=wmm5&SUB_ID_SHORT=01a2&COST_CPC=0.002645&PLACEMENT_ID=305&CAMPAIGN_ID=147&PUBLISHER_ID=132&ZONE_ID=594", "https://x.example/?zoneid=5&campaignid=7", "https://x.example/go?banner_id=1&click_id=abc"] {
            assert!(paid_click(u), "{u}");
        }
        for u in ["https://shop.example/p?utm_source=x&campaign_id=5&ad_id=7", "https://shop.example/?campaign_id=1&click_id=2", "https://www.google.com/search?q=zone_id+cost_cpc", "https://bank.example/login?client_id=1&state=2&redirect_uri=x", "https://dns.example/zones?zone_id=5", "https://a.example/?ZONE_ID=&COST_CPC=", "https://a.example/"] {
            assert!(!paid_click(u), "{u}");
        }
    }

    #[test]
    fn lists_stop_parts_of_pages() {
        let s = ProxyState::new(true, 0);
        s.set_engine(Some(build(&["[Adblock Plus 2.0]\n/ads/banner_\n||pops.example^$popup\n##.ad-box\n##.ad-box > a\nnews.example###promo\nfine.example#@#.ad-box\n@@||calm.example^$generichide\n".into()])));
        let page = "https://news.example/a";
        assert!(s.stops("https://news.example/ads/banner_1.gif", page, "image") && !s.stops("https://news.example/logo.gif", page, "image"));
        assert!(s.ad_page("https://pops.example/x", page) && !s.ad_page("https://good.example/x", page));
        let paid = "https://odd.example/c?zone_id=1&cost_cpc=2";
        assert!(s.ad_page(paid, page) && s.stops(paid, page, "subdocument") && !s.ad_page(paid, "https://www.odd.example/"), "a site's own pages are its own");
        assert!(!s.stops(paid, page, "image"), "a picture is left to the lists");
        assert!(s.hides(page, None).contains("#promo{display:none"));
        assert!(s.hides(page, Some((vec!["ad-box", "text"], vec![]))).contains(".ad-box{display"));
        assert!(s.hides("https://calm.example/", Some((vec!["ad-box"], vec![]))).is_empty() && !s.hides("https://fine.example/", Some((vec!["ad-box"], vec![]))).contains(".ad-box{"));
        s.set_allow(vec!["news.example".into()]);
        assert!(!s.stops("https://news.example/ads/banner_1.gif", page, "image") && s.hides(page, None).is_empty() && !s.ad_page(paid, page), "paused on this site");
    }
}

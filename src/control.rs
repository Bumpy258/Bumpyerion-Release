//! "Bumpy Control"-style resource monitoring and persisted settings.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use sysinfo::{Pid, ProcessesToUpdate, System};

/// A shortcut in the left sidebar.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct SideSite {
    pub name: String,
    pub url: String,
    /// How this icon opens: "" = follow the global setting (video sites default to the
    /// current tab), or "panel" / "tab" / "newtab".
    pub mode: String,
}

impl Default for SideSite {
    fn default() -> Self {
        SideSite { name: String::new(), url: String::new(), mode: String::new() }
    }
}

/// Per-site preferences, keyed by host (without "www.").
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct SitePref {
    /// 0.0 = use the default (100%).
    pub zoom: f64,
    /// Ad blocker paused for this site's own domains.
    pub adblock_off: bool,
    /// This site may open new tabs to other sites.
    pub tabs_ok: bool,
    /// Videos on this site may start by themselves.
    pub play_ok: bool,
    /// The PiP button shows on this site too.
    pub pip_ok: bool,
    /// Force a dark look on this site.
    pub dark: bool,
    /// No typing help on this site.
    pub type_off: bool,
    /// No warnings on this site.
    pub warn_off: bool,
    /// Boxes you blocked here with "Block this" (CSS selectors).
    pub blocks: Vec<String>,
    /// "Continue anyway" on the "Not secure" page: which certificate, or "http".
    pub cert_ok: String,
}

/// A user-chosen keyboard shortcut, e.g. combo "ctrl+shift+k" -> action "palette".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct KeyBind {
    pub combo: String,
    pub action: String,
}

/// Actions a shortcut or the command palette may trigger.
pub const ACTIONS: &[&str] = &[
    "palette", "tab_search", "workspaces", "sitedata", "scripts", "notes", "themes", "screenshot_area", "strip_next", "strip_prev", "newtab", "new_window", "private_tab", "reopen", "lock_app", "history", "downloads", "bookmarks",
    "settings", "privacy", "control", "cleaner", "passwords", "sites", "reader", "dark",
    "mute_all", "print", "reading", "reading_add", "screenshot", "screenshot_full", "phone", "translate", "split", "home", "find", "focus_url", "bookmark", "reload",
];

/// Actions handled by the browser UI (the rest are handled in Rust).
pub const UI_ACTIONS: &[&str] = &[
    "palette", "tab_search", "workspaces", "sitedata", "scripts", "notes", "themes", "history", "downloads", "bookmarks", "settings", "privacy", "control", "cleaner",
    "passwords", "sites", "find", "focus_url", "reading",
];

/// "ctrl+shift+k", "alt+f5", "f9": modifiers in fixed order, then one key.
pub fn valid_combo(c: &str) -> bool {
    let parts: Vec<&str> = c.split('+').collect();
    let Some((key, mods)) = parts.split_last() else { return false };
    let order = ["ctrl", "alt", "shift"];
    let mut last = -1i32;
    for m in mods {
        match order.iter().position(|o| o == m) {
            Some(i) if (i as i32) > last => last = i as i32,
            _ => return false,
        }
    }
    let key_ok = (key.len() == 1 && key.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit()))
        || (key.starts_with('f') && key[1..].parse::<u8>().map_or(false, |n| (1..=12).contains(&n)));
    // A bare letter would steal normal typing.
    key_ok && (!mods.is_empty() || key.starts_with('f') && key.len() > 1)
}

pub fn clean_keys(list: Vec<KeyBind>) -> Vec<KeyBind> {
    let mut out: Vec<KeyBind> = Vec::new();
    for k in list {
        if valid_combo(&k.combo) && ACTIONS.contains(&k.action.as_str()) && !out.iter().any(|o| o.combo == k.combo) {
            out.push(k);
        }
        if out.len() >= 40 {
            break;
        }
    }
    out
}

/// Lowercase host names only (letters, digits, dots, dashes), at most 100.
/// Height in logical pixels of the tab bar for each size step (the last one is also used for bigger values).
pub fn tab_bar_height(size: u8) -> f64 {
    [20.0, 26.0, 32.0, 38.0, 46.0, 54.0, 64.0][size.min(6) as usize]
}

/// Height of the address-bar row for each size step (it grows and shrinks with the tab bar).
pub fn tool_bar_height(size: u8) -> f64 {
    [30.0, 38.0, 48.0, 54.0, 60.0, 68.0, 78.0][size.min(6) as usize]
}

/// Width of the sidebar for each size step.
pub fn side_width(size: u8) -> f64 {
    [30.0, 36.0, 40.0, 46.0, 54.0, 64.0, 76.0][size.min(6) as usize]
}

/// Animations a theme can put behind the start page (drawn in corner.html).
pub const EFFECTS: &[&str] = &["none", "grid", "rain", "embers", "stars", "snow", "sunset", "sweep", "bubbles"];

/// What a theme looks like. An empty colour means "Bumpyerion's own", which follows dark or light.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Look {
    pub bg: String,
    pub bg2: String,
    pub bg3: String,
    pub line: String,
    pub fg: String,
    pub dim: String,
    pub accent: String,
    pub accent2: String,
    pub fx: String,
    /// The tab in front. Empty: like the panels.
    pub tab: String,
    /// The picture behind it all: the name of a file in `themes`. Empty: none.
    pub pic: String,
    /// The picture is behind the bars and panels too, not only on the start page.
    pub wide: bool,
    /// 0..=40 pixels, and 0..=90 and 0..=100 percent.
    pub blur: u8,
    pub dark: u8,
    pub glass: u8,
    pub font: String,
    /// Round corners in pixels, plus 1. 0: Bumpyerion's own.
    pub round: u8,
}

/// The notes on articles (warn.js). All off until you turn them on.
pub const WARNINGS: &[&str] = &["left", "right", "politics", "heavy", "opinion", "bait"];

/// Fonts a theme can ask for (the names are in ui.html).
pub const FONTS: &[&str] = &["", "bahnschrift", "verdana", "trebuchet", "georgia", "consolas", "comic", "impact"];

impl Look {
    /// Themes come from files friends send, and end up inside pages: keep only plain colours.
    pub fn clean(mut self) -> Self {
        for c in [&mut self.bg, &mut self.bg2, &mut self.bg3, &mut self.line, &mut self.fg, &mut self.dim, &mut self.accent, &mut self.accent2, &mut self.tab] {
            if !valid_color(c) {
                c.clear();
            }
        }
        if !EFFECTS.contains(&self.fx.as_str()) {
            self.fx = "none".into();
        }
        if !valid_pic(&self.pic) {
            self.pic.clear();
        }
        if !FONTS.contains(&self.font.as_str()) {
            self.font.clear();
        }
        (self.blur, self.dark, self.glass, self.round) = (self.blur.min(40), self.dark.min(90), self.glass.min(100), self.round.min(21));
        self
    }
}

/// The name of a picture is made from what is in it: 16 letters and digits, so never a path.
pub fn valid_pic(p: &str) -> bool {
    p.len() == 16 && p.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Repaint the Bumpyerion icon (RGBA, `size` pixels wide): the tile gets the theme's gradient, the B
/// black or white, whichever reads better. Without a theme colour the icon stays as it is.
pub fn themed_icon(rgba: &[u8], size: usize, look: Option<&Look>) -> Vec<u8> {
    let rgb = |h: &str| valid_color(h).then(|| [1, 3, 5].map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f32));
    let mut out = rgba.to_vec();
    let Some(a) = look.and_then(|l| rgb(&l.accent)) else { return out };
    let b = look.and_then(|l| rgb(&l.accent2)).unwrap_or(a);
    let letter = if a[0] * 0.3 + a[1] * 0.59 + a[2] * 0.11 > 110.0 { 13.0 } else { 255.0 };
    for (i, p) in out.chunks_exact_mut(4).enumerate() {
        let along = (i % size + i / size) as f32 / (2 * size) as f32;
        let tile = ((p[0] as f32 - 13.0) / 242.0).clamp(0.0, 1.0); // red is 255 on the tile, 13 on the letter
        for k in 0..3 {
            let grad = a[k] + (b[k] - a[k]) * along;
            p[k] = (letter + (grad - letter) * tile) as u8;
        }
    }
    out
}

/// A theme made or imported by the user.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct MyTheme {
    pub name: String,
    pub look: Look,
}

pub fn clean_themes(list: Vec<MyTheme>) -> Vec<MyTheme> {
    let mut out: Vec<MyTheme> = Vec::new();
    for t in list {
        let name: String = t.name.chars().filter(|c| !c.is_control()).take(30).collect::<String>().trim().to_string();
        if !name.is_empty() {
            out.retain(|o| o.name != name); // saving under the same name replaces it
            out.push(MyTheme { name, look: t.look.clean() });
        }
    }
    let extra = out.len().saturating_sub(30);
    out.drain(..extra);
    out
}

/// `key words` in the address bar searches `url` (where `%s` stands for the words).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SearchShortcut {
    pub key: String,
    pub url: String,
}

pub fn default_search_shortcuts() -> Vec<SearchShortcut> {
    [
        ("g", "https://www.google.com/search?q=%s"),
        ("yt", "https://www.youtube.com/results?search_query=%s"),
        ("w", "https://en.wikipedia.org/w/index.php?search=%s"),
        ("gh", "https://github.com/search?q=%s"),
        ("r", "https://www.reddit.com/search/?q=%s"),
        ("a", "https://www.amazon.com/s?k=%s"),
        ("steam", "https://store.steampowered.com/search/?term=%s"),
    ]
    .iter()
    .map(|(k, u)| SearchShortcut { key: k.to_string(), url: u.to_string() })
    .collect()
}

/// Keeps only safe shortcuts: a short lowercase key and an https address with `%s` in it.
pub fn clean_search_shortcuts(list: Vec<SearchShortcut>) -> Vec<SearchShortcut> {
    let mut out: Vec<SearchShortcut> = Vec::new();
    for s in list {
        let key = s.key.trim().to_ascii_lowercase();
        let url = s.url.trim().to_string();
        let key_ok = !key.is_empty() && key.len() <= 10 && key.chars().all(|c| c.is_ascii_alphanumeric());
        let host_ok = url
            .strip_prefix("https://")
            .and_then(|r| r.split(|c| c == '/' || c == '?' || c == '#').next())
            .map_or(false, |h| !h.is_empty() && !h.contains('@') && h.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == ':'));
        if key_ok && host_ok && url.len() <= 300 && url.matches("%s").count() == 1 && !out.iter().any(|o| o.key == key) {
            out.push(SearchShortcut { key, url });
        }
        if out.len() >= 40 {
            break;
        }
    }
    out
}

/// If `text` is `<key> <words>`, returns the address template and the words.
pub fn match_search_shortcut<'a>(text: &str, list: &'a [SearchShortcut]) -> Option<(&'a str, String)> {
    let t = text.trim();
    let (first, rest) = t.split_once(char::is_whitespace)?;
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    let key = first.to_ascii_lowercase();
    list.iter().find(|s| s.key == key).map(|s| (s.url.as_str(), rest.to_string()))
}

pub fn clean_hosts(list: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for h in list {
        let h = h.trim().to_ascii_lowercase();
        let h = h.trim_start_matches("www.").to_string();
        if h.is_empty() || h.len() > 253 || !h.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
            continue;
        }
        if !out.contains(&h) {
            out.push(h);
        }
        if out.len() >= 100 {
            break;
        }
    }
    out
}

pub fn valid_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub const BLOCKS_MAX: usize = 60;

/// One box of "Block this": a plain selector, never a whole page and never a rule of its own.
pub fn valid_block(s: &str) -> bool {
    !s.is_empty() && s.len() <= 400 && !s.contains(['{', '}', ';', '<', ',', '@']) && !s.contains("/*") && !s.chars().any(char::is_control)
        && !["html", "body", "*", ":root"].contains(&s.trim().to_ascii_lowercase().as_str())
}

pub fn clean_prefs(map: HashMap<String, SitePref>) -> HashMap<String, SitePref> {
    map.into_iter()
        .filter(|(h, p)| {
            !h.is_empty() && h.len() <= 253 && !h.contains(char::is_whitespace)
                && (p.zoom == 0.0 || (0.3..=4.0).contains(&p.zoom))
                && (p.zoom != 0.0 || p.adblock_off || p.dark || p.tabs_ok || p.play_ok || p.pip_ok || p.type_off || p.warn_off || !p.blocks.is_empty() || !p.cert_ok.is_empty())
                && crate::tls::clean(&p.cert_ok)
                && p.blocks.len() <= BLOCKS_MAX && p.blocks.iter().all(|b| valid_block(b))
        })
        .take(500)
        .collect()
}

fn default_sites() -> Vec<SideSite> {
    [
        ("Discord", "https://discord.com/app"),
        ("Twitch", "https://www.twitch.tv"),
        ("YouTube", "https://www.youtube.com"),
        ("Reddit", "https://www.reddit.com"),
    ]
    .iter()
    .map(|(n, u)| SideSite { name: n.to_string(), url: u.to_string(), mode: String::new() })
    .collect()
}

/// Keep only sane sidebar entries: http(s) URLs, short names, at most 24.
pub fn clean_sites(input: Vec<SideSite>) -> Vec<SideSite> {
    input
        .into_iter()
        .filter(|s| (s.url.starts_with("https://") || s.url.starts_with("http://"))
            && s.url.len() <= 2048 && !s.url.contains(char::is_whitespace))
        .map(|s| SideSite {
            name: s.name.trim().chars().take(40).collect(),
            url: s.url,
            mode: if ["panel", "tab", "newtab"].contains(&s.mode.as_str()) { s.mode } else { String::new() },
        })
        .take(24)
        .collect()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    /// The colours and animation of `theme`; None until the UI has picked it once.
    pub look: Option<Look>,
    pub my_themes: Vec<MyTheme>,
    /// Animations: "off", "calm" or "full".
    pub motion: String,
    /// Slowly shifting colours along the top bar.
    pub glow: bool,
    /// While a Steam game runs: background tabs sleep and the network is capped at `game_net_kbps`.
    pub game_mode: bool,
    pub game_net_kbps: u64,
    /// Price, review and compatibility links on Steam store pages.
    pub steam_tools: bool,
    /// The Settings group that was open last.
    pub set_cat: String,
    /// A download with a name that is already there: "ask", "replace" or "keep" (both).
    pub same_name: String,
    /// Folder for downloads; empty: the Downloads folder.
    pub download_dir: String,
    /// The small box opens when a download starts.
    pub dl_popup: bool,
    /// Ask for a folder at every download.
    pub download_ask: bool,
    /// Stores to tell about when a game there is free to keep (`alerts::STORES`).
    pub free_alerts: Vec<String>,
    /// The G button, and which signed-in account its links open (0 = the first).
    pub google_button: bool,
    /// Addresses the ad blocker lets through (from the button on a stopped box).
    pub allow_hosts: Vec<String>,
    /// The key at the top: the saved passwords.
    pub pw_button: bool,
    pub google_user: u64,
    /// Kinds of alerts that are switched off (`alerts::KINDS`).
    pub alerts_off: Vec<String>,
    /// No alert pops up. Games are still added to the list of past alerts.
    pub alerts_quiet: bool,
    /// Hours between two looks for sales and free games. `0` = never.
    pub alert_hours: u64,
    pub adblock: bool,
    /// Browser-wide RAM cap in MiB. `0` = off.
    pub ram_limit_mb: u64,
    /// Network cap in KiB/s. `0` = off.
    pub net_limit_kbps: u64,
    /// Put background tabs to sleep after this many minutes. `0` = off.
    pub idle_minutes: u64,
    /// GitHub repo ("owner/name") whose latest release is checked for updates.
    pub update_repo: String,
    /// "auto" (install by itself), "ask" or "off".
    pub update_mode: String,
    /// Minutes between looking for a new version.
    pub update_every: u64,
    /// Reopen the previous session's tabs on startup.
    pub restore_tabs: bool,
    /// Show the bookmarks bar under the address bar.
    pub bookmarks_bar: bool,
    /// Sidebar shortcuts, and what clicking one does: "panel", "tab" or "newtab".
    pub sidebar_sites: Vec<SideSite>,
    pub sidebar_open: String,
    /// Width of the left side panel in logical pixels.
    pub side_panel_w: u64,
    /// Old setting from builds that had a lock button; migrated to `panel_pinned` on load.
    pub panel_locked: bool,
    /// Pinned right-hand panels dock, shrink the page and stay open; unpinned ones float over the page and close when you click elsewhere.
    pub panel_pinned: bool,
    /// Address-bar shortcuts like `yt cats` (a key, a space, then the search words).
    pub search_shortcuts: Vec<SearchShortcut>,
    /// Sites whose tabs are always muted.
    pub muted_sites: Vec<String>,
    /// Same for the side panel of sidebar sites (pinned = docked and stays open).
    pub side_docked: bool,
    pub site_prefs: HashMap<String, SitePref>,
    pub custom_keys: Vec<KeyBind>,
    /// Privacy and security.
    pub https_only: bool,
    pub strip_tracking: bool,
    pub gpc: bool,
    pub block_popups: bool,
    pub block_camera: bool,
    pub block_mic: bool,
    pub block_location: bool,
    pub block_notifications: bool,
    pub clear_on_exit: bool,
    pub app_lock: bool,
    /// Picture-in-picture button over videos, and Alt+P.
    pub pip_button: bool,
    /// The button on every site, not only on video sites.
    pub pip_all: bool,
    /// Bumpyerion's own right-click menu in pages.
    pub own_ctx: bool,
    /// "Translate this page" in the right-click menu, the language, and "don't ask again".
    pub translate: bool,
    pub translate_to: String,
    pub translate_ok: bool,
    /// Hold the right button and swipe: back, forward, reload, new tab, close.
    pub gestures: bool,
    /// Videos that start by themselves: "all" may, "sound" (only silent ones may) or "none".
    pub autoplay: String,
    /// Names of the six tab groups; empty: the colour.
    pub group_names: Vec<String>,
    /// Remind me to take a break after this many minutes in a game. 0: never.
    pub break_min: u64,
    /// Also show the individual toolbar icons next to the Menu button.
    pub toolbar_icons: bool,
    /// Side panels go on after closing, until they are put to sleep.
    pub awake_panels: bool,
    /// The last few of them stay drawn, ready to show.
    pub warm_panels: bool,
    /// Side panels that sleep when they are closed.
    pub nap_sites: Vec<String>,
    /// Side panels that were muted with their speaker button.
    pub muted_panels: Vec<String>,
    /// PiP window opacity, 0.3 to 1.0.
    pub pip_opacity: f64,
    /// Where the mini player was, and how big.
    pub pip_place: Option<crate::store::Place>,
    /// Sites whose tabs are never put to sleep by the RAM limiter or idle sleeper.
    pub awake_sites: Vec<String>,
    /// "dark", "light", "windows" (follow Windows) or "time" (light by day).
    pub appearance: String,
    /// Start page background: "", "#rrggbb" or "image".
    pub corner_bg: String,
    /// Ctrl+Tab goes to the most recently used tab (off: left to right).
    pub mru_tabs: bool,
    /// Closing a tab goes back to the one you used before it.
    pub close_to_last: bool,
    /// A turning circle on a tab that loads.
    pub tab_spinner: bool,
    /// Hide cookie consent banners on pages.
    pub cookie_banners: bool,
    /// Close messages that complain about the ad blocker.
    pub hide_nags: bool,
    /// Picture, GIF and video ads that the filter lists miss.
    pub media_ads: bool,
    /// A backup by itself once a week.
    pub backup_weekly: bool,
    /// The next word in grey while you type on websites, and the spelling and grammar check.
    pub predict: bool,
    pub grammar: bool,
    /// Which notes to show on articles (see WARNINGS), and your own words and sites.
    pub warn: Vec<String>,
    pub warn_words: Vec<String>,
    /// Music controls in the sidebar; apps that count as music, and that don't.
    pub music: bool,
    /// Pause music while a website plays with sound.
    pub music_pause: bool,
    /// The music gets slowly quieter and louder around that pause.
    pub music_fade: bool,
    /// After a restart: the same time in a video, and the same place on a page.
    pub keep_spot: bool,
    pub music_yes: Vec<String>,
    pub music_no: Vec<String>,
    /// A small picture when the mouse rests on a tab.
    pub tab_pics: bool,
    /// Also block the big downloaded ad list.
    pub big_blocklist: bool,
    /// Browser extensions (Windows, off by default).
    pub extensions: bool,
    /// The revision whose "What's new" was already shown.
    pub seen_rev: u32,
    /// Learn which sites and features you use (local counters only). Off by default.
    pub habits: bool,
    /// Sites that are never counted.
    pub habits_skip: Vec<String>,
    /// Layout: left sidebar and top tab strip can each be hidden.
    pub show_sidebar: bool,
    pub show_tabbar: bool,
    /// Height of the top tab bar: 0 (super thinnier) to 6 (super thick). 2 is the default.
    pub tab_size: u8,
    pub side_size: u8,
    /// Show the ad-block shield and counter in the toolbar.
    pub show_shield: bool,
    /// Address bar suggestions: master switch plus each source.
    pub suggest_enabled: bool,
    pub suggest_history: bool,
    pub suggest_inline: bool,
    pub suggest_ai: bool,
    /// Ask Google/DuckDuckGo for search suggestions while typing in the address bar.
    pub suggest_web: bool,
    /// The rest of the best suggestion in grey in the bar.
    pub suggest_ghost: bool,
    /// Offer to save passwords when you sign in to a site.
    pub pw_offer: bool,
    /// Lock the password vault after this many idle minutes (0 = never).
    pub vault_autolock_min: u64,
    /// Optional AI assist (off by default). Uses the user's own Anthropic API key.
    pub ai_enabled: bool,
    pub ai_key: String,
    pub ai_model: String,
    /// Max AI questions per day (0 = no limit).
    pub ai_daily_cap: u64,
    /// Day number (days since 1970) the `ai_used_today` counter belongs to.
    pub ai_day: u64,
    pub ai_used_today: u64,
    pub ai_tokens_in: u64,
    pub ai_tokens_out: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "crimson".into(),
            look: None,
            my_themes: Vec::new(),
            motion: "calm".into(),
            glow: false,
            game_mode: true,
            game_net_kbps: 1024,
            steam_tools: true,
            set_cat: String::new(),
            same_name: "ask".into(),
            download_dir: String::new(),
            dl_popup: true,
            download_ask: false,
            free_alerts: vec!["steam".into(), "epic".into(), "gog".into()],
            google_button: true,
            allow_hosts: Vec::new(),
            pw_button: true,
            google_user: 0,
            alerts_off: Vec::new(),
            alerts_quiet: false,
            alert_hours: 3,
            adblock: true,
            ram_limit_mb: 0,
            net_limit_kbps: 0,
            idle_minutes: 0,
            update_repo: String::new(),
            update_mode: "auto".into(),
            update_every: 10,
            restore_tabs: true,
            bookmarks_bar: true,
            sidebar_sites: default_sites(),
            sidebar_open: "panel".into(),
            side_panel_w: 440,
            panel_locked: false,
            panel_pinned: false,
            search_shortcuts: default_search_shortcuts(),
            muted_sites: Vec::new(),
            side_docked: false,
            site_prefs: HashMap::new(),
            custom_keys: Vec::new(),
            https_only: false,
            strip_tracking: true,
            gpc: true,
            block_popups: true,
            block_camera: false,
            block_mic: false,
            block_location: false,
            block_notifications: false,
            clear_on_exit: false,
            app_lock: false,
            pip_button: true,
            pip_all: false,
            own_ctx: true,
            gestures: true,
            translate: true,
            translate_to: String::new(),
            translate_ok: false,
            autoplay: "sound".into(),
            group_names: Vec::new(),
            break_min: 0,
            toolbar_icons: false,
            awake_panels: true,
            warm_panels: true,
            nap_sites: Vec::new(),
            muted_panels: Vec::new(),
            pip_opacity: 1.0,
            pip_place: None,
            awake_sites: Vec::new(),
            appearance: "dark".into(),
            corner_bg: String::new(),
            mru_tabs: true,
            close_to_last: true,
            tab_spinner: true,
            cookie_banners: true,
            hide_nags: true,
            media_ads: true,
            backup_weekly: false,
            predict: true,
            grammar: false,
            warn: Vec::new(),
            warn_words: Vec::new(),
            music: true,
            music_pause: true,
            music_fade: true,
            keep_spot: true,
            music_yes: Vec::new(),
            music_no: Vec::new(),
            tab_pics: true,
            big_blocklist: true,
            extensions: false,
            seen_rev: 0,
            habits: false,
            habits_skip: Vec::new(),
            show_sidebar: true,
            show_tabbar: true,
            tab_size: 2,
            side_size: 3,
            show_shield: true,
            suggest_enabled: true,
            suggest_history: true,
            suggest_inline: true,
            suggest_ai: false, // was "suggest_aimode", on: most people never use it
            suggest_web: true,
            suggest_ghost: true,
            pw_offer: true,
            vault_autolock_min: 15,
            ai_enabled: false,
            ai_key: String::new(),
            ai_model: "claude-haiku-5-5".into(),
            ai_daily_cap: 20,
            ai_day: 0,
            ai_used_today: 0,
            ai_tokens_in: 0,
            ai_tokens_out: 0,
        }
    }
}

/// Models the AI assist may use.
pub const AI_MODELS: &[&str] = &["claude-haiku-5-5", "claude-sonnet-5-5"];

impl Settings {
    /// Reset the per-day question counter when the day changes.
    pub fn roll_ai_day(&mut self, now_secs: u64) {
        let day = now_secs / 86_400;
        if self.ai_day != day {
            self.ai_day = day;
            self.ai_used_today = 0;
        }
    }

    /// Record one finished AI question and its token usage.
    pub fn record_ai_usage(&mut self, now_secs: u64, tokens_in: u64, tokens_out: u64) {
        self.roll_ai_day(now_secs);
        self.ai_used_today += 1;
        self.ai_tokens_in += tokens_in;
        self.ai_tokens_out += tokens_out;
    }

    pub fn load() -> Self {
        let mut s: Settings = crate::store::load_json("settings.json");
        // Older builds had a separate lock; a locked panel is now simply a pinned one.
        if s.panel_locked {
            s.panel_pinned = true;
            s.panel_locked = false;
        }
        s.look = s.look.map(Look::clean);
        s.my_themes = clean_themes(s.my_themes);
        s
    }

    pub fn save(&self) {
        crate::store::save_json("settings.json", self);
    }
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Stats {
    /// Memory used by Bumpyerion plus all its webview child processes, in MiB.
    pub mem_mb: u64,
    /// CPU used by the same process tree, as % of total machine CPU.
    pub cpu_pct: f32,
    pub sys_mem_total_mb: u64,
}

pub struct Monitor {
    sys: System,
    me: Pid,
}

impl Monitor {
    pub fn new() -> Self {
        Self {
            sys: System::new(), // nothing is read yet: that is slow, and the first sample does it
            me: sysinfo::get_current_pid().expect("current pid"),
        }
    }

    /// Sample the process tree rooted at this process.
    pub fn sample(&mut self) -> Stats {
        self.sys.refresh_processes(ProcessesToUpdate::All, true);
        self.sys.refresh_memory();

        let mut children: HashMap<Pid, Vec<Pid>> = HashMap::new();
        // Linux lists every thread too, each with the memory of its whole program: count programs only.
        for (pid, p) in self.sys.processes().iter().filter(|(_, p)| p.thread_kind().is_none()) {
            if let Some(parent) = p.parent() {
                children.entry(parent).or_default().push(*pid);
            }
        }
        let mut seen: HashSet<Pid> = HashSet::new();
        let mut stack = vec![self.me];
        let (mut mem, mut cpu) = (0u64, 0f32);
        while let Some(pid) = stack.pop() {
            if !seen.insert(pid) {
                continue;
            }
            if let Some(p) = self.sys.process(pid) {
                mem += own_memory(pid.as_u32()).unwrap_or(p.memory());
                cpu += p.cpu_usage();
            }
            if let Some(kids) = children.get(&pid) {
                stack.extend(kids.iter().copied());
            }
        }
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
        Stats {
            mem_mb: mem / (1024 * 1024),
            cpu_pct: (cpu / cores).min(100.0),
            sys_mem_total_mb: self.sys.total_memory() / (1024 * 1024),
        }
    }
}

/// Memory only this program uses, in bytes: the number Task Manager shows. What the web engine's
/// programs share would otherwise be counted once for each of them.
#[cfg(windows)]
fn own_memory(pid: u32) -> Option<u64> {
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        cb: u32,
        faults: u32,
        sizes: [usize; 8],
        private_commit: usize,
        private_working_set: usize,
        shared_commit: u64,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn CloseHandle(h: isize) -> i32;
        fn K32GetProcessMemoryInfo(h: isize, c: *mut Counters, cb: u32) -> i32;
    }
    unsafe {
        let h = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
        if h == 0 {
            return None;
        }
        let mut c = Counters::default();
        c.cb = std::mem::size_of::<Counters>() as u32;
        let ok = K32GetProcessMemoryInfo(h, &mut c, c.cb); // fails before Windows 10 22H2
        CloseHandle(h);
        (ok != 0 && c.private_working_set > 0).then_some(c.private_working_set as u64)
    }
}

#[cfg(target_os = "linux")]
fn own_memory(pid: u32) -> Option<u64> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/statm")).ok()?;
    let n: Vec<u64> = s.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    // Pages in memory, minus the shared ones.
    Some(n.get(1)?.saturating_sub(*n.get(2)?) * 4096)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn own_memory(_pid: u32) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_memory_follows_what_the_program_takes() {
        let me = std::process::id();
        let Some(before) = own_memory(me) else { return };
        let block = std::hint::black_box(vec![7u8; 200 << 20]);
        let with = own_memory(me).unwrap();
        assert!(with > before + (150 << 20), "{before} became {with}");
        drop(block);
    }

    #[test]
    fn threads_are_not_counted_as_programs() {
        let mut m = Monitor::new();
        let before = m.sample().mem_mb;
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let all: Vec<_> = (0..40)
            .map(|_| {
                let s = stop.clone();
                std::thread::spawn(move || while !s.load(std::sync::atomic::Ordering::Relaxed) { std::thread::sleep(std::time::Duration::from_millis(5)) })
            })
            .collect();
        std::thread::sleep(std::time::Duration::from_millis(100));
        let with = m.sample().mem_mb;
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        all.into_iter().for_each(|t| t.join().unwrap());
        assert!(with < before * 3 + 60, "{before} MB became {with} MB with 40 idle threads");
    }

    #[test]
    fn icon_takes_theme_colours() {
        // One tile pixel, one letter pixel, one see-through pixel, one more tile pixel.
        let icon = [255, 45, 85, 255, 13, 13, 18, 255, 0, 0, 0, 0, 255, 120, 140, 255];
        assert_eq!(themed_icon(&icon, 2, None), icon);
        let l = Look { accent: "#0000ff".into(), accent2: "#0000ff".into(), ..Default::default() };
        let out = themed_icon(&icon, 2, Some(&l));
        assert_eq!(out[..8], [0, 0, 255, 255, 255, 255, 255, 255]);
        assert_eq!(out[11], 0);
    }

    #[test]
    fn themes_keep_only_plain_colours() {
        let bad = Look { bg: "#101010".into(), accent: "red;}</script>".into(), fx: "<img>".into(), ..Default::default() };
        let mk = |n: &str| MyTheme { name: n.into(), look: bad.clone() };
        let l = clean_themes(vec![mk("A"), mk("  "), mk("B"), mk("A")]);
        assert_eq!(l.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["B", "A"]);
        assert!(l[0].look.bg == "#101010" && l[0].look.accent.is_empty() && l[0].look.fx == "none");
        assert_eq!(clean_themes((0..40).map(|i| mk(&i.to_string())).collect()).len(), 30);
    }

    #[test]
    fn settings_roundtrip_with_missing_fields() {
        let s: Settings = serde_json::from_str(r#"{"theme":"matrix"}"#).unwrap();
        assert_eq!(s.theme, "matrix");
        assert!(s.adblock);
        assert_eq!(s.ram_limit_mb, 0);
    }

    #[test]
    fn sidebar_sites_are_cleaned() {
        let sites = vec![
            SideSite { name: "  Good  ".into(), url: "https://a.com".into(), mode: String::new() },
            SideSite { name: "Bad".into(), url: "javascript:alert(1)".into(), mode: String::new() },
            SideSite { name: "Space".into(), url: "https://a.com/x y".into(), mode: String::new() },
            SideSite { name: "x".repeat(100), url: "http://b.org".into(), mode: String::new() },
        ];
        let c = clean_sites(sites);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].name, "Good");
        assert_eq!(c[1].name.len(), 40);
        let m = clean_sites(vec![
            SideSite { name: "a".into(), url: "https://a.com".into(), mode: "tab".into() },
            SideSite { name: "b".into(), url: "https://b.com".into(), mode: "rm -rf".into() },
        ]);
        assert_eq!((m[0].mode.as_str(), m[1].mode.as_str()), ("tab", ""));
        let old: SideSite = serde_json::from_str(r#"{"name":"x","url":"https://x.com"}"#).unwrap();
        assert_eq!(old.mode, "");
        let many: Vec<SideSite> = (0..40).map(|i| SideSite { name: i.to_string(), url: "https://a.com".into(), mode: String::new() }).collect();
        assert_eq!(clean_sites(many).len(), 24);
        assert_eq!(Settings::default().sidebar_sites.len(), 4);
        let s: Settings = serde_json::from_str(r#"{"theme":"ice"}"#).unwrap();
        assert_eq!(s.sidebar_open, "panel");
        assert_eq!(s.side_panel_w, 440);
        assert!(!s.panel_pinned && !s.side_docked);
        assert_eq!(s.tab_size, 2);
        assert!(side_width(s.side_size) == 46.0 && side_width(99) == 76.0 && s.update_every == 10 && s.music_pause);
        assert_eq!(tab_bar_height(0), 20.0);
        assert_eq!(tab_bar_height(2), 32.0);
        assert_eq!(tab_bar_height(6), 64.0);
        assert_eq!(tab_bar_height(200), 64.0);
        assert_eq!(tool_bar_height(2), 48.0);
        assert_eq!(tool_bar_height(0), 30.0);
        assert_eq!(tool_bar_height(9), 78.0);
        assert!(!s.toolbar_icons);
        assert!(s.mru_tabs && s.cookie_banners && s.hide_nags && s.media_ads && !s.backup_weekly && s.music && s.tab_pics && !s.habits && s.habits_skip.is_empty());
        assert!(s.awake_sites.is_empty() && s.appearance == "dark" && s.corner_bg.is_empty());
        assert_eq!(clean_hosts(vec!["WWW.YouTube.com".into(), "bad host".into(), "youtube.com".into(), "a/b".into()]), vec!["youtube.com".to_string()]);
        assert!(valid_color("#a0Ff12") && !valid_color("red") && !valid_color("#12345") && !valid_color("#12345g"));
        assert!(s.awake_panels && s.pip_place.is_none() && s.pip_opacity == 1.0);
        assert!(valid_combo("ctrl+shift+k") && valid_combo("alt+f5") && valid_combo("f9") && valid_combo("ctrl+1"));
        assert!(!valid_combo("k") && !valid_combo("shift+ctrl+k") && !valid_combo("ctrl+") && !valid_combo("ctrl+kk") && !valid_combo("ctrl+f13"));
        let ks = clean_keys(vec![
            KeyBind { combo: "ctrl+k".into(), action: "palette".into() },
            KeyBind { combo: "ctrl+k".into(), action: "history".into() },
            KeyBind { combo: "ctrl+j".into(), action: "format_disk".into() },
        ]);
        assert_eq!(ks.len(), 1);
        let mut m = HashMap::new();
        m.insert("a.com".to_string(), SitePref { zoom: 1.5, adblock_off: false, ..Default::default() });
        m.insert("b.com".to_string(), SitePref::default());
        m.insert("c.com".to_string(), SitePref { zoom: 9.0, adblock_off: true, ..Default::default() });
        m.insert("d.com".to_string(), SitePref { tabs_ok: true, ..Default::default() });
        m.insert("e.com".to_string(), SitePref { pip_ok: true, ..Default::default() });
        let m = clean_prefs(m);
        assert!(m.len() == 3 && m["d.com"].tabs_ok && m["e.com"].pip_ok);
    }

    #[test]
    fn ai_usage_rolls_over_each_day() {
        let mut s = Settings::default();
        s.record_ai_usage(86_400 * 10 + 5, 100, 50);
        s.record_ai_usage(86_400 * 10 + 99, 20, 10);
        assert_eq!((s.ai_used_today, s.ai_tokens_in, s.ai_tokens_out), (2, 120, 60));
        s.roll_ai_day(86_400 * 11);
        assert_eq!(s.ai_used_today, 0);
        assert_eq!(s.ai_tokens_in, 120); // lifetime totals are kept
        assert!(!Settings::default().ai_enabled);
        assert!(AI_MODELS.contains(&Settings::default().ai_model.as_str()));
    }

    #[test]
    fn search_shortcuts_match_and_clean() {
        let d = default_search_shortcuts();
        assert_eq!(clean_search_shortcuts(d.clone()), d);
        let (u, q) = match_search_shortcut("YT  funny cats ", &d).unwrap();
        assert!(u.starts_with("https://www.youtube.com/") && u.ends_with("%s"));
        assert_eq!(q, "funny cats");
        assert!(match_search_shortcut("yt", &d).is_none()); // no words
        assert!(match_search_shortcut("youtube.com cats", &d).is_none()); // unknown key
        assert!(match_search_shortcut("example.com/a b", &d).is_none());
        let bad = vec![
            SearchShortcut { key: "x".into(), url: "http://a.com/?q=%s".into() },
            SearchShortcut { key: "y".into(), url: "https://a.com/?q=".into() },
            SearchShortcut { key: "z z".into(), url: "https://a.com/?q=%s".into() },
            SearchShortcut { key: "u".into(), url: "https://user@a.com/?q=%s".into() },
            SearchShortcut { key: "n".into(), url: "https://a.com/?q=%s%s".into() },
            SearchShortcut { key: "ok".into(), url: "https://a.com/?q=%s".into() },
            SearchShortcut { key: "OK".into(), url: "https://b.com/?q=%s".into() },
        ];
        let out = clean_search_shortcuts(bad);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].key, "ok");
        assert!(Settings::default().muted_sites.is_empty());
        assert!(ACTIONS.contains(&"print") && ACTIONS.contains(&"mute_all"));
    }

    #[test]
    fn monitor_sees_own_process() {
        let mut m = Monitor::new();
        let _ = m.sample();
        let s = m.sample();
        assert!(s.mem_mb > 0);
        assert!(s.sys_mem_total_mb > 0);
    }

    #[test]
    fn looks_from_friends_are_cleaned() {
        let bad: Look = serde_json::from_str(r##"{"bg":"#101010","tab":"url(x)","pic":"../../settings.jso","font":"x;}","blur":99,"dark":255,"glass":101,"round":200}"##).unwrap();
        let l = bad.clean();
        assert_eq!((l.bg.as_str(), l.tab.as_str(), l.pic.as_str(), l.font.as_str(), l.blur, l.dark, l.glass, l.round), ("#101010", "", "", "", 40, 90, 100, 21));
        assert!(valid_pic("0123456789abcdef") && !valid_pic("0123456789abcde/") && !valid_pic("..\\..\\..\\..\\..\\."));
    }
}

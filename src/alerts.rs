//! Sale alerts for Steam games you follow, and alerts for games that are free to keep.
//! Everything is kept in `alerts.json` on this computer. The answers of the web services are
//! only read as data: numbers, and names shown as plain text.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Stores that can be picked for free game alerts: our name, and the one in the feed.
pub const STORES: [(&str, &str); 5] = [("steam", "Steam"), ("epic", "Epic Games Store"), ("gog", "GOG"), ("itch", "Itch.io"), ("ubisoft", "Ubisoft")];
pub const FREE_FEED: &str = "https://www.gamerpower.com/api/giveaways?platform=pc&type=game&sort-by=date";
const MAX_GAMES: usize = 400;
const MAX_PAST: usize = 40;
/// Kinds of alerts that can be switched off. The others always show.
pub const KINDS: [&str; 5] = ["free", "sale", "update", "new", "popup"];

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Followed {
    pub id: u32,
    pub name: String,
    /// The last price seen, as Steam writes it.
    pub price: String,
    pub percent: u32,
    /// Has a price been read yet? The first one is only remembered.
    known: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Alerts {
    pub games: Vec<Followed>,
    /// Giveaways already seen. None until the first look, which only remembers them.
    free_seen: Option<Vec<u64>>,
    /// Sales and free games found so far, newest first.
    pub past: Vec<Past>,
    /// When the web services last answered.
    pub checked: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Past {
    /// Seconds since 1970.
    pub t: u64,
    pub title: String,
    pub text: String,
    pub url: String,
}

/// What the button of a pop-up does.
#[derive(Clone, Debug, PartialEq)]
pub enum Go {
    /// Open this page; empty: a start page.
    Page(String),
    Settings,
    /// The list of past alerts.
    Past,
    WhatsNew,
    Update,
    /// Let this download replace the older file with the same name.
    Replace(u32),
    /// Pick a folder for this download.
    Folder(u32),
}

/// A small pop-up.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub title: String,
    pub text: String,
    /// The two buttons.
    pub go: &'static str,
    pub no: &'static str,
    pub act: Go,
    /// One of `KINDS`, or empty.
    pub kind: &'static str,
}

/// The game a Steam store address belongs to.
pub fn app_of(url: &str) -> Option<u32> {
    let rest = url.strip_prefix("https://store.steampowered.com/app/")?;
    rest.split(['/', '?', '#']).next()?.parse().ok().filter(|n| *n > 0)
}

pub fn price_url(ids: &[u32]) -> String {
    let ids = ids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    format!("https://store.steampowered.com/api/appdetails?appids={ids}&filters=price_overview")
}

fn short(s: &str, n: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > n { s.chars().take(n - 1).collect::<String>() + "\u{2026}" } else { s }
}

impl Alerts {
    /// Is it time to look again?
    pub fn due(&self, now: u64, hours: u64) -> bool {
        hours > 0 && now.abs_diff(self.checked) >= hours * 3600
    }

    fn remember(&mut self, title: String, text: String, url: &str) {
        self.past.insert(0, Past { t: crate::store::now_secs(), title, text, url: url.into() });
        self.past.truncate(MAX_PAST);
    }

    /// Free game alerts are off: when they come back, only what is new by then counts.
    pub fn forget_free(&mut self) {
        self.free_seen = None;
    }

    pub fn follows(&self, id: u32) -> bool {
        self.games.iter().any(|g| g.id == id)
    }

    /// Follow or stop following. Returns whether the game is followed now.
    pub fn toggle(&mut self, id: u32, name: &str) -> bool {
        if self.follows(id) {
            self.games.retain(|g| g.id != id);
        } else if self.games.len() < MAX_GAMES {
            let name = short(name, 80);
            self.games.push(Followed { id, name: if name.is_empty() { format!("Game {id}") } else { name }, ..Default::default() });
        }
        self.follows(id)
    }

    /// Follow all of these. Returns how many are new, and whether the list is full.
    pub fn follow_all(&mut self, games: &[(u32, String)]) -> (usize, bool) {
        let before = self.games.len();
        for (id, name) in games {
            if !self.follows(*id) {
                self.toggle(*id, name);
            }
        }
        (self.games.len() - before, self.games.len() >= MAX_GAMES)
    }

    /// Take in Steam's answer to `price_url`. A note when a sale starts or gets better.
    pub fn prices(&mut self, json: &str) -> Vec<Note> {
        let Ok(all) = serde_json::from_str::<Value>(json) else { return Vec::new() };
        let mut out = Vec::new();
        for g in &mut self.games {
            let app = &all[g.id.to_string()];
            if app["success"] != true {
                continue;
            }
            // Free or unreleased games have no price: "data" is an empty list then.
            let p = &app["data"]["price_overview"];
            let percent = p["discount_percent"].as_u64().unwrap_or(0).min(100) as u32;
            g.price = short(p["final_formatted"].as_str().unwrap_or(""), 24);
            if g.known && percent > g.percent {
                out.push(Note {
                    title: format!("{} is {percent}% off", short(&g.name, 34)),
                    text: if g.price.is_empty() { "On sale on Steam.".into() } else { format!("Now {} on Steam.", g.price) },
                    go: "Open Steam page",
                    no: "Later",
                    act: Go::Page(format!("https://store.steampowered.com/app/{}/", g.id)),
                    kind: "sale",
                });
            }
            g.percent = percent;
            g.known = true;
        }
        for n in &out {
            if let Go::Page(url) = &n.act {
                self.remember(n.title.clone(), n.text.clone(), url);
            }
        }
        out
    }

    /// Take in the giveaway list. One note, however many games are new.
    pub fn free(&mut self, json: &str, stores: &[String]) -> Option<Note> {
        let list = serde_json::from_str::<Vec<Value>>(json).ok().filter(|l| !l.is_empty())?;
        let first = self.free_seen.is_none();
        let seen = self.free_seen.get_or_insert_with(Vec::new);
        let mut new = Vec::new();
        for g in &list {
            let Some(id) = g["id"].as_u64() else { continue };
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            let on = g["platforms"].as_str().unwrap_or("");
            if let Some((_, store)) = STORES.iter().find(|(k, n)| stores.iter().any(|s| s == k) && on.contains(n)) {
                new.push((g, *store));
            }
        }
        let extra = seen.len().saturating_sub(600);
        seen.drain(..extra);
        if first {
            return None;
        }
        let link = |g: &Value| g["open_giveaway_url"].as_str().filter(|u| crate::feed_url_ok(u)).unwrap_or("").to_string();
        for (g, store) in new.iter().rev() {
            self.remember(short(g["title"].as_str().unwrap_or("A game"), 80), format!("Free to keep ({store})"), &link(g));
        }
        match new.as_slice() {
            [] => None,
            [(g, store)] => {
                Some(Note { title: "Free to keep".into(), text: format!("{} ({store})", short(g["title"].as_str().unwrap_or("A game"), 60)), go: "Get it", no: "Later", act: Go::Page(link(g)), kind: "free" })
            }
            many => {
                let names = many.iter().take(3).map(|(g, _)| short(g["title"].as_str().unwrap_or(""), 26)).collect::<Vec<_>>().join(", ");
                Some(Note { title: format!("{} new free games", many.len()), text: names, go: "Show them", no: "Later", act: Go::Past, kind: "free" })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn price(id: u32, percent: u32) -> String {
        serde_json::json!({ id.to_string(): { "success": true, "data": { "price_overview": { "discount_percent": percent, "final_formatted": "$4.99" } } } }).to_string()
    }

    #[test]
    fn sale_alerts_once_per_sale() {
        let mut a = Alerts::default();
        assert!(a.toggle(440, "  Team \n Game ") && a.games[0].name == "Team Game");
        assert!(a.prices(&price(440, 20)).is_empty(), "already on sale when you followed it");
        assert!(a.prices(&price(440, 20)).is_empty() && a.prices("").is_empty() && a.prices(r#"{"440":{"success":false}}"#).is_empty());
        let n = a.prices(&price(440, 50));
        assert!(n.len() == 1 && n[0].title == "Team Game is 50% off" && n[0].text.contains("$4.99") && n[0].act == Go::Page("https://store.steampowered.com/app/440/".into()));
        assert!(a.prices(&price(440, 50)).is_empty());
        assert!(a.prices(r#"{"440":{"success":true,"data":[]}}"#).is_empty(), "no price");
        assert_eq!(a.prices(&price(440, 10)).len(), 1, "a new sale later");
        assert!(!a.toggle(440, "") && a.games.is_empty());
    }

    #[test]
    fn free_alerts_only_for_new_games_in_your_stores() {
        let g = |id: u32, on: &str| serde_json::json!({ "id": id, "title": format!("Game {id}"), "platforms": on, "open_giveaway_url": "https://www.gamerpower.com/open/x" });
        let list = |v: Vec<Value>| Value::Array(v).to_string();
        let stores = vec!["steam".to_string(), "epic".to_string()];
        let mut a = Alerts::default();
        assert!(a.free("", &stores).is_none() && a.free_seen.is_none(), "offline is not a first look");
        assert!(a.free(&list(vec![g(1, "PC, Steam")]), &stores).is_none(), "the first look only remembers");
        assert!(a.free(&list(vec![g(1, "PC, Steam"), g(2, "PC, GOG")]), &stores).is_none(), "another store");
        let n = a.free(&list(vec![g(3, "PC, Epic Games Store"), g(1, "PC, Steam")]), &stores).unwrap();
        assert!(n.text == "Game 3 (Epic Games Store)" && matches!(&n.act, Go::Page(u) if u.starts_with("https://")));
        assert!(a.free(&list(vec![g(3, "PC, Epic Games Store")]), &stores).is_none());
        let two = a.free(&list(vec![g(4, "Steam"), g(5, "Steam")]), &stores).unwrap();
        assert!(two.title == "2 new free games" && two.act == Go::Past);
        assert_eq!(a.past.iter().map(|p| p.title.as_str()).collect::<Vec<_>>(), ["Game 4", "Game 5", "Game 3"], "every game can be found again");
        assert!(a.past[0].text.contains("Steam") && a.past[0].url.starts_with("https://"));
        assert!(a.free(&list(vec![g(6, "Steam")]), &[]).is_none());
        a.forget_free();
        assert!(a.free(&list(vec![g(7, "Steam"), g(8, "Steam")]), &stores).is_none(), "switched on again: no flood of old ones");
        for i in 100..200 {
            a.free(&list(vec![g(i, "Steam")]), &stores);
        }
        assert_eq!(a.past.len(), MAX_PAST);
    }

    #[test]
    fn looks_again_in_time() {
        let mut a = Alerts::default();
        assert!(a.due(1_000_000, 3) && !a.due(1_000_000, 0));
        a.checked = 1_000_000;
        assert!(!a.due(1_000_000 + 3 * 3600 - 1, 3) && a.due(1_000_000 + 3 * 3600, 3) && !a.due(1_000_000 + 3 * 3600, 24));
        assert!(a.due(1, 24), "the clock was wrong once");
    }

    #[test]
    fn only_steam_game_pages() {
        assert_eq!(app_of("https://store.steampowered.com/app/440/Team/?x=1"), Some(440));
        for u in ["https://store.steampowered.com/", "https://evil.com/app/440", "https://store.steampowered.com.evil.com/app/440", "https://store.steampowered.com/app/4x", "http://store.steampowered.com/app/440"] {
            assert_eq!(app_of(u), None, "{u}");
        }
    }

    /// Asks the real services. Run on GitHub, not required for a release.
    #[test]
    #[ignore]
    fn live() {
        assert!(crate::curl_get(FREE_FEED, false, 20).is_some_and(|t| t.len() > 100), "curl");
        let p: Value = serde_json::from_str(&crate::fetch_text(&price_url(&[413150, 620]), 20)).expect("Steam prices");
        assert!(p["620"]["data"]["price_overview"]["final_formatted"].is_string(), "{p}");
        let f: Vec<Value> = serde_json::from_str(&crate::fetch_text(FREE_FEED, 20)).expect("giveaways");
        println!("giveaways: {} platforms: {:?}", f.len(), f.iter().take(8).map(|g| &g["platforms"]).collect::<Vec<_>>());
        assert!(f[0]["id"].is_u64() && f[0]["platforms"].is_string());
        let n = crate::fetch_text("https://store.steampowered.com/feeds/news/app/730/?cc=US&l=english", 20);
        println!("news: {} bytes, {} items, {}", n.len(), n.matches("<item>").count(), n.chars().take(300).collect::<String>());
        assert!(n.contains("<item>"));
    }
}

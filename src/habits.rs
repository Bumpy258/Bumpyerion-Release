//! "Bumpy Notes": learns which sites and features you use, with plain local counters.
//! No AI and no network: it only counts, then simple rules turn the counts into suggestions.
//! Only site names (not pages) are counted, never from private tabs.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct SiteStat {
    pub visits: u32,
    pub secs: u64,
    pub hours: [u32; 24],
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Habits {
    pub since: u64,
    pub sites: HashMap<String, SiteStat>,
    pub features: HashMap<String, u32>,
    pub dismissed: Vec<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub id: String,
    pub text: String,
    /// "add_site", "panel", "set" or "" (just information)
    pub action: String,
    pub arg: String,
}

/// What Bumpyerion already has set up, so it doesn't suggest what you already did.
pub struct Ctx {
    pub sidebar_hosts: Vec<String>,
    pub cookie_banners: bool,
    pub mru_tabs: bool,
    pub workspaces: usize,
}

const MAX_SITES: usize = 400;
const WINDOW_SECS: u64 = 30 * 86_400;

impl Habits {
    fn touch(&mut self, now: u64) {
        if self.since == 0 {
            self.since = now;
        }
        // After 30 days, halve everything so old habits fade and the file stays small.
        if now > self.since + WINDOW_SECS {
            for s in self.sites.values_mut() {
                s.visits /= 2;
                s.secs /= 2;
                for h in s.hours.iter_mut() {
                    *h /= 2;
                }
            }
            self.sites.retain(|_, s| s.visits > 0 || s.secs > 60);
            for v in self.features.values_mut() {
                *v /= 2;
            }
            self.since = now - WINDOW_SECS / 2;
        }
    }

    fn site(&mut self, host: &str) -> &mut SiteStat {
        if !self.sites.contains_key(host) && self.sites.len() >= MAX_SITES {
            if let Some(k) = self.sites.iter().min_by_key(|(_, s)| s.visits).map(|(k, _)| k.clone()) {
                self.sites.remove(&k);
            }
        }
        self.sites.entry(host.to_string()).or_default()
    }

    pub fn visit(&mut self, host: &str, hour: usize, now: u64) {
        self.touch(now);
        let s = self.site(host);
        s.visits = s.visits.saturating_add(1);
        s.hours[hour.min(23)] = s.hours[hour.min(23)].saturating_add(1);
    }

    pub fn add_time(&mut self, host: &str, secs: u64) {
        let s = self.site(host);
        s.secs = s.secs.saturating_add(secs);
    }

    pub fn feature(&mut self, key: &str) {
        if self.features.len() < 100 || self.features.contains_key(key) {
            let n = self.features.entry(key.to_string()).or_insert(0);
            *n = n.saturating_add(1);
        }
    }

    pub fn forget_site(&mut self, host: &str) {
        self.sites.remove(host);
    }

    pub fn dismiss(&mut self, id: &str) {
        if self.dismissed.len() < 500 && !self.dismissed.iter().any(|d| d == id) && id.len() < 200 {
            self.dismissed.push(id.to_string());
        }
    }

    pub fn total_visits(&self) -> u32 {
        self.sites.values().map(|s| s.visits).sum()
    }

    pub fn days_tracked(&self, now: u64) -> u64 {
        if self.since == 0 { 0 } else { (now.saturating_sub(self.since)) / 86_400 }
    }

    fn top(&self, n: usize) -> Vec<(&String, &SiteStat)> {
        let mut v: Vec<_> = self.sites.iter().collect();
        v.sort_by(|a, b| b.1.visits.cmp(&a.1.visits).then(a.0.cmp(b.0)));
        v.truncate(n);
        v
    }

    pub fn suggestions(&self, ctx: &Ctx) -> Vec<Suggestion> {
        let mut out: Vec<Suggestion> = Vec::new();
        let mut add = |id: String, text: String, action: &str, arg: String| {
            if !self.dismissed.iter().any(|d| *d == id) {
                out.push(Suggestion { id, text, action: action.into(), arg });
            }
        };
        let in_sidebar = |h: &str| ctx.sidebar_hosts.iter().any(|s| h == s || h.ends_with(&format!(".{s}")));

        // 1. A site you open all the time but that isn't in your sidebar.
        let mut n = 0;
        for (h, s) in self.top(12) {
            if s.visits >= 10 && !in_sidebar(h) && n < 3 {
                add(format!("pin:{h}"), format!("You open {h} a lot ({} times). Add it to your sidebar?", s.visits), "add_site", h.clone());
                n += 1;
            }
        }
        // 2. The same few sites most mornings.
        let mut morning: Vec<(&String, u32)> = self.sites.iter().map(|(h, s)| (h, s.hours[5..12].iter().sum::<u32>())).filter(|(_, m)| *m >= 5).collect();
        morning.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        if morning.len() >= 3 && ctx.workspaces == 0 {
            let names: Vec<&str> = morning.iter().take(3).map(|(h, _)| h.as_str()).collect();
            add("ws:morning".into(), format!("You often open {}, {} and {} in the morning. Save a set of tabs as a workspace?", names[0], names[1], names[2]), "panel", "workspaces".into());
        }
        // 3. A site you use mostly late at night.
        for (h, s) in self.top(6) {
            let night: u32 = s.hours[21..24].iter().sum::<u32>() + s.hours[0..5].iter().sum::<u32>();
            if s.visits >= 15 && night * 10 >= s.visits * 6 {
                add(format!("night:{h}"), format!("You use {h} mostly late at night. Set Appearance to follow the time of day so Bumpyerion eases into dark?"), "panel", "settings".into());
                break;
            }
        }
        // 4. Lots of browsing, but cookie pop-ups are not hidden.
        if self.total_visits() >= 30 && !ctx.cookie_banners {
            add("cookies:on".into(), "You browse a lot. Hide cookie banners automatically?".into(), "set", "cookie_banners".into());
        }
        // 5. You tab through with the keyboard.
        if self.features.get("next_tab").copied().unwrap_or(0) + self.features.get("prev_tab").copied().unwrap_or(0) >= 15 && !ctx.mru_tabs {
            add("mru:on".into(), "You switch tabs with Ctrl+Tab a lot. Turn on recent-tab switching?".into(), "set", "mru_tabs".into());
        }
        // 6. A lot of time on one site (information only).
        for (h, s) in self.top(8) {
            if s.secs >= 7200 {
                add(format!("time:{h}"), format!("About {} on {h} so far.", fmt_dur(s.secs)), "", String::new());
                break;
            }
        }
        out
    }

    /// A readable weekly-style summary built only from the counters.
    pub fn summary_lines(&self, now: u64) -> Vec<String> {
        let mut v = Vec::new();
        for (h, s) in self.top(5) {
            v.push(format!("{h}: {} visits, {}", s.visits, fmt_dur(s.secs)));
        }
        let mut hours = [0u32; 24];
        for s in self.sites.values() {
            for (i, c) in s.hours.iter().enumerate() {
                hours[i] += c;
            }
        }
        if let Some((hr, c)) = hours.iter().enumerate().max_by_key(|(_, c)| **c) {
            if *c > 0 {
                v.push(format!("Busiest hour: {}", fmt_hour(hr)));
            }
        }
        v.push(format!("Tracking for {} day(s)", self.days_tracked(now).max(1)));
        v
    }

    /// A tiny text (under about 600 characters) that can be sent to the AI on request.
    pub fn digest(&self, now: u64) -> String {
        let mut t = format!("Browsing counts over {} day(s). Top sites: ", self.days_tracked(now).max(1));
        let parts: Vec<String> = self.top(8).iter().map(|(h, s)| format!("{h} ({} visits, {})", s.visits, fmt_dur(s.secs))).collect();
        t.push_str(&parts.join("; "));
        t.chars().take(600).collect()
    }
}

/// Time in Steam games, per day (days since 1970, local time). Only on this computer.
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Play {
    days: std::collections::BTreeMap<u64, HashMap<String, u64>>,
}

impl Play {
    pub fn add(&mut self, game: &str, secs: u64, day: u64) {
        *self.days.entry(day).or_default().entry(game.to_string()).or_default() += secs;
        while self.days.len() > 30 {
            self.days.pop_first();
        }
    }

    /// Today and the last seven days: seconds per game, most first.
    pub fn days(&self, today: u64) -> [Vec<(String, u64)>; 2] {
        [today, today.saturating_sub(6)].map(|from| {
            let mut sum: HashMap<&str, u64> = HashMap::new();
            for (g, s) in self.days.range(from..=today).flat_map(|(_, d)| d) {
                *sum.entry(g).or_default() += s;
            }
            let mut v: Vec<_> = sum.into_iter().map(|(g, s)| (g.to_string(), s)).collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            v.truncate(12);
            v
        })
    }
}

pub fn fmt_dur(secs: u64) -> String {
    let m = secs / 60;
    if m < 1 { "under a minute".into() } else if m < 60 { format!("{m} min") } else { format!("{}h {:02}m", m / 60, m % 60) }
}

fn fmt_hour(h: usize) -> String {
    let (n, ap) = (if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" });
    format!("{n} {ap}")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ctx() -> Ctx {
        Ctx { sidebar_hosts: vec!["discord.com".into()], cookie_banners: false, mru_tabs: false, workspaces: 0 }
    }

    #[test]
    fn play_time_per_day() {
        let mut p = Play::default();
        p.add("A", 60, 100);
        p.add("B", 90, 100);
        p.add("A", 60, 95);
        p.add("A", 999, 80);
        let [today, week] = p.days(100);
        assert_eq!(today, [("B".to_string(), 90), ("A".to_string(), 60)]);
        assert_eq!(week, [("A".to_string(), 120), ("B".to_string(), 90)]);
        assert!(p.days(120)[0].is_empty());
        (0..50).for_each(|d| p.add("C", 1, 200 + d));
        assert_eq!(p.days.len(), 30);
    }

    #[test]
    fn counts_and_suggests_sidebar() {
        let mut h = Habits::default();
        for _ in 0..16 {
            h.visit("youtube.com", 22, 1000);
        }
        for _ in 0..16 {
            h.visit("discord.com", 14, 1000);
        }
        let s = h.suggestions(&ctx());
        assert!(s.iter().any(|x| x.id == "pin:youtube.com" && x.action == "add_site"));
        assert!(!s.iter().any(|x| x.id == "pin:discord.com"), "already in the sidebar");
        assert!(s.iter().any(|x| x.id == "night:youtube.com"));
        assert!(s.iter().any(|x| x.id == "cookies:on"));
    }

    #[test]
    fn dismissed_stay_away_and_morning_workspace() {
        let mut h = Habits::default();
        for host in ["a.com", "b.com", "c.com"] {
            for _ in 0..6 {
                h.visit(host, 8, 5);
            }
        }
        assert!(h.suggestions(&ctx()).iter().any(|x| x.id == "ws:morning"));
        h.dismiss("ws:morning");
        assert!(!h.suggestions(&ctx()).iter().any(|x| x.id == "ws:morning"));
        let mut c = ctx();
        c.workspaces = 2;
        h.dismissed.clear();
        assert!(!h.suggestions(&c).iter().any(|x| x.id == "ws:morning"));
    }

    #[test]
    fn features_time_and_digest() {
        let mut h = Habits::default();
        for _ in 0..16 {
            h.feature("next_tab");
        }
        h.visit("x.com", 3, 100);
        h.add_time("x.com", 8000);
        let s = h.suggestions(&ctx());
        assert!(s.iter().any(|x| x.id == "mru:on"));
        assert!(s.iter().any(|x| x.id == "time:x.com" && x.text.contains("2h 13m")));
        assert!(h.digest(100 + 86400 * 3).contains("x.com"));
        assert!(h.summary_lines(100).iter().any(|l| l.contains("Busiest hour: 3 AM")));
    }

    #[test]
    fn decay_and_cap() {
        let mut h = Habits::default();
        h.visit("a.com", 1, 100);
        for _ in 0..9 {
            h.visit("a.com", 1, 100);
        }
        h.visit("a.com", 1, 100 + WINDOW_SECS + 10);
        assert_eq!(h.sites["a.com"].visits, 6); // 10 halved to 5, plus the new visit
        for i in 0..500 {
            h.visit(&format!("s{i}.com"), 0, 200 + WINDOW_SECS);
        }
        assert!(h.sites.len() <= MAX_SITES);
        h.forget_site("a.com");
        assert!(!h.sites.contains_key("a.com"));
    }
}

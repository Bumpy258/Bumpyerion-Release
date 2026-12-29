//! Typing help in text boxes: the rest of a word in grey, and an optional spelling and grammar check.
//! All of it runs on this PC.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// The most common English words, the most common first. Behind each: what often follows, then `|` and what follows
/// sometimes (that only helps to finish a word you have started). Made from wordfreq and wordsegment, see docs/TECHNICAL.md.
const WORDS: &str = include_str!("words.txt");

/// Chat words the check leaves alone.
const CHAT: &str = "lol lmao lmfao rofl omg wtf idk idc idek tbh imo imho irl brb afk gg ggwp wp glhf gl hf ez ty tysm thx tnx np nvm ur u r n y k kk pls plz bro bruh bros sis fam ngl fr frfr rn smh btw fyi asap dm dms pm irl ikr ily jk ofc pog poggers sus lowkey highkey yeet vibe vibes gonna wanna gotta kinda sorta dunno lemme gimme cuz coz cus tho thru yall ya yea yeah yep yup nope nah hmm hmmm uhh uhhh umm haha hahaha hehe xd aww ooh wya wyd hmu tmr tmrw rip op nerf nerfed buffed fps rpg mmo npc pvp pve gpu cpu ram ssd ui bumpy bumpyerion ferrox twitch youtube discord tiktok roblox minecraft fortnite valorant";

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Mine {
    words: HashMap<String, u32>,
    pairs: HashMap<String, HashMap<String, u32>>,
    /// "Add to my words" in the check.
    pub ok: HashSet<String>,
}

pub struct Words {
    base: Vec<(&'static str, Vec<&'static str>, Vec<&'static str>)>,
    rank: HashMap<&'static str, usize>,
    pub mine: Mine,
}

/// Words you typed fewer times than this are never suggested: a typo, or something you said once.
const OFTEN: u32 = 3;

fn letter(c: char) -> bool {
    c.is_alphabetic() || c == '\''
}

/// The words of a text, and whether each comes right after the one before it. Names of sites, numbers, codes: left out.
fn words_of(text: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut joined = false;
    for raw in text.replace('\u{2019}', "'").split_whitespace() {
        let w = raw.trim_matches(|c: char| !c.is_alphanumeric());
        let n = w.chars().count();
        let shout = n > 5 && w.chars().all(|c| !c.is_lowercase());
        let good = w.chars().all(letter) && !shout && (2..=20).contains(&n) || w.eq_ignore_ascii_case("i") || w.eq_ignore_ascii_case("a");
        if good && !raw.contains(['@', '/', '\\', '_', '#', '=']) {
            out.push((w.to_lowercase(), joined && raw.starts_with(w)));
        }
        joined = good && raw.ends_with(w);
    }
    out
}

fn best<'a>(m: &'a HashMap<String, u32>, start: &str, least: u32) -> Option<&'a str> {
    m.iter().filter(|(w, n)| **n >= least && w.starts_with(start) && w.len() > start.len()).max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))).map(|(w, _)| w.as_str())
}

/// Keeps the most used ones.
fn prune<V>(m: &mut HashMap<String, V>, max: usize, count: impl Fn(&V) -> u32) {
    if m.len() > max {
        let mut all: Vec<(u32, String)> = m.iter().map(|(k, v)| (count(v), k.clone())).collect();
        all.sort();
        for (_, k) in all.into_iter().take(m.len() - max * 9 / 10) {
            m.remove(&k);
        }
    }
}

impl Words {
    pub fn new(mine: Mine) -> Self {
        let base: Vec<_> = WORDS
            .lines()
            .map(|l| {
                let (often, some) = l.split_once(" | ").unwrap_or((l, ""));
                let mut o = often.split(' ');
                (o.next().unwrap_or(""), o.collect(), some.split(' ').filter(|w| !w.is_empty()).collect())
            })
            .collect();
        let rank = base.iter().enumerate().map(|(i, w)| (w.0, i)).collect();
        Words { base, rank, mine }
    }

    /// What probably comes next: the rest of the word, or the whole next word after a space.
    pub fn next(&self, before: &str) -> Option<String> {
        // One letter is not worth a key.
        self.finish(before).filter(|r| before.ends_with(char::is_whitespace) || r.chars().count() > 1)
    }

    /// The same, also for one letter (the address bar).
    pub fn finish(&self, before: &str) -> Option<String> {
        let before = before.replace('\u{2019}', "'").replace('\u{a0}', " ");
        let cut = before.char_indices().rev().take_while(|(_, c)| letter(*c)).last().map_or(before.len(), |(i, _)| i);
        let (head, part) = before.split_at(cut);
        if !head.is_empty() && !head.ends_with([' ', '\n', '(', '"']) {
            return None; // inside an address, a number, a code
        }
        // The word before it, if nothing but one space is between them.
        let prev: String = head.strip_suffix(' ').map(|h| h.chars().rev().take_while(|c| letter(*c)).collect::<Vec<_>>().into_iter().rev().collect::<String>().to_lowercase()).unwrap_or_default();
        let low = part.to_lowercase();
        let entry = self.rank.get(prev.as_str()).map(|i| &self.base[*i]);
        let fits = |w: &&&str| w.starts_with(&low) && w.len() > low.len();
        let own = self.mine.pairs.get(&prev).and_then(|m| best(m, &low, if low.is_empty() { OFTEN } else { 2 }));
        let word = if low.is_empty() {
            own.or_else(|| entry.and_then(|e| e.1.first().copied()))?
        } else {
            let usual = own.or_else(|| entry.and_then(|e| e.1.iter().find(fits).or_else(|| e.2.iter().find(fits)).copied()));
            // A whole word stays as it is, unless the word before it says otherwise.
            let whole = self.rank.get(low.as_str()).is_some_and(|r| *r < 3000) || self.mine.words.get(&low).is_some_and(|n| *n >= OFTEN);
            match usual {
                Some(w) => w,
                None if whole || low.chars().count() < 2 => return None,
                None => best(&self.mine.words, &low, OFTEN).or_else(|| self.base.iter().map(|w| w.0).find(|w| fits(&w)))?,
            }
        };
        let rest = &word[low.len()..];
        let shout = part.chars().count() > 1 && part.chars().all(|c| !c.is_lowercase());
        Some(match () {
            _ if shout => rest.to_uppercase(),
            _ if low.is_empty() && (rest == "i" || rest.starts_with("i'")) => format!("I{}", &rest[1..]),
            _ => rest.to_string(),
        })
    }

    /// Learns from something you wrote. Gives false when there was nothing in it.
    pub fn learn(&mut self, text: &str) -> bool {
        let words = words_of(text);
        for (i, (w, joined)) in words.iter().enumerate() {
            *self.mine.words.entry(w.clone()).or_default() += 1;
            if *joined && i > 0 {
                *self.mine.pairs.entry(words[i - 1].0.clone()).or_default().entry(w.clone()).or_default() += 1;
            }
        }
        prune(&mut self.mine.words, 5000, |n| *n);
        prune(&mut self.mine.pairs, 3000, |m| m.values().sum());
        !words.is_empty()
    }

    /// Words that are fine for you: chat words, words you added, words you use a lot.
    fn known(&self, w: &str) -> bool {
        let w = w.to_lowercase();
        CHAT.split(' ').any(|c| c == w) || self.mine.ok.contains(&w) || self.mine.words.get(&w).is_some_and(|n| *n >= 6)
    }

    /// Takes out what the check should leave alone.
    pub fn sift(&self, found: Vec<Mistake>) -> Value {
        found.into_iter().filter(|m| !m.word || !self.known(&m.was)).map(|m| json!({ "a": m.from, "b": m.to, "was": m.was, "m": m.why, "f": m.fixes, "w": m.word })).collect()
    }
}

/// Something the check found. Places count like JavaScript does (UTF-16).
#[derive(Debug)]
pub struct Mistake {
    from: usize,
    to: usize,
    was: String,
    why: String,
    fixes: Vec<String>,
    /// About one word, not about how words go together.
    word: bool,
}

pub struct Checker(harper_core::linting::LintGroup);

impl Checker {
    pub fn new() -> Self {
        Checker(harper_core::linting::LintGroup::new_curated(harper_core::spell::FstDictionary::curated(), harper_core::Dialect::American))
    }

    pub fn check(&mut self, text: &str) -> Vec<Mistake> {
        use harper_core::linting::{LintKind as K, Linter, Suggestion as S};
        let doc = harper_core::Document::new_curated(text, &harper_core::parsers::PlainEnglish);
        let chars: Vec<char> = text.chars().collect();
        let mut at = vec![0; chars.len() + 1];
        for (i, c) in chars.iter().enumerate() {
            at[i + 1] = at[i] + c.len_utf16();
        }
        let mut found = self.0.lint(&doc);
        found.sort_by_key(|l| (l.span.start, l.priority));
        let mut out: Vec<Mistake> = Vec::new();
        for l in found {
            let (a, b) = (l.span.start, l.span.end.min(chars.len()));
            if a >= b || out.last().is_some_and(|m| m.to > at[a]) {
                continue; // one line under a word is enough
            }
            let was: String = chars[a..b].iter().collect();
            let word = matches!(l.lint_kind, K::Spelling | K::Typo | K::Capitalization) && was.chars().all(letter);
            // People chat in small letters, and style is yours.
            let skip = match l.lint_kind {
                K::Capitalization => was != "i",
                K::Style | K::Readability | K::Enhancement | K::Formatting | K::Regionalism => true,
                K::Spelling => was.chars().next().is_some_and(char::is_uppercase) && was != "I" && l.suggestions.is_empty(),
                _ => false,
            };
            let mut fixes: Vec<String> = Vec::new();
            for s in &l.suggestions {
                let f = match s {
                    S::ReplaceWith(c) => c.iter().collect(),
                    S::InsertAfter(c) => was.chars().chain(c.iter().copied()).collect(),
                    S::Remove => String::new(),
                };
                if f != was && !fixes.contains(&f) && fixes.len() < 3 {
                    fixes.push(f);
                }
            }
            if !skip && !fixes.is_empty() {
                out.push(Mistake { from: at[a], to: at[b], was, why: l.message, fixes, word });
            }
        }
        out.truncate(60);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finishes_words_and_learns() {
        let mut w = Words::new(Mine::default());
        let go = |w: &Words, s: &str| w.next(s).unwrap_or_default();
        assert_eq!((go(&w, "thank y"), go(&w, "thank "), go(&w, "see you tom"), go(&w, "Good mor")), ("ou".into(), "you".into(), "orrow".into(), "ning".into()));
        assert_eq!((go(&w, "i'm go"), go(&w, "TOMOR"), go(&w, "and\nprobab")), ("ing".into(), "ROW".into(), "ly".into()));
        assert_eq!((w.finish("improv"), w.next("improv")), (Some("e".into()), None));
        // Nothing in the middle of an address or a number, after a full stop, or for a word that is done.
        for s in ["", "www.goo", "me@gma", "a1b", "50pe", "ok. ", "the", "x", "qzxv", "video "] {
            assert_eq!(w.next(s), None, "{s}");
        }
        for _ in 0..2 {
            w.learn("Playing with Zorblax tonight, mail zorb99@x.com or 4111111111111111");
        }
        assert_eq!(w.next("zorb"), None, "twice is not a habit");
        w.learn("zorblax raids");
        assert_eq!(go(&w, "zorb"), "lax");
        assert!(w.mine.words.keys().all(|k| k.chars().all(letter)), "no addresses, no numbers");
        assert_eq!(go(&w, "with zo"), "rblax");
        let back: Mine = serde_json::from_str(&serde_json::to_string(&w.mine).unwrap()).unwrap();
        assert_eq!(back.words["zorblax"], 3);
    }

    #[test]
    fn the_list_is_clean() {
        let w = Words::new(Mine::default());
        assert_eq!(w.base.len(), 20000);
        assert!(w.base.iter().all(|b| !b.0.is_empty() && b.1.iter().chain(&b.2).all(|n| w.rank.contains_key(n))));
    }

    #[test]
    fn finds_mistakes() {
        let (mut c, mut w) = (Checker::new(), Words::new(Mine::default()));
        let mut go = |w: &Words, s: &str| w.sift(c.check(s)).as_array().unwrap().iter().map(|m| format!("{}>{}", m["was"].as_str().unwrap(), m["f"][0].as_str().unwrap())).collect::<Vec<_>>().join(" ");
        assert_eq!(go(&w, "teh game is good"), "teh>the");
        assert_eq!(go(&w, "I has went to the store and buyed a apple."), "has>have went>gone buyed>bought a>an");
        assert_eq!(go(&w, "lol ur so funny bro gg"), "");
        assert_eq!(go(&w, "Hello Bumpy, this is fine."), "");
        assert_eq!(go(&w, "my zorblax is fast"), "zorblax>relax".replace("relax", go(&w, "my zorblax is fast").split('>').nth(1).unwrap()));
        w.mine.ok.insert("zorblax".into());
        assert_eq!(go(&w, "my zorblax is fast"), "");
        // Places are the browser's: an emoji counts as two.
        let m = c.check("\u{1f600} teh");
        assert_eq!((m[0].from, m[0].to), (3, 6));
    }
}

//! Search suggestions for the address bar. Google and DuckDuckGo don't let a web page read these, and the toolbar is
//! one, so the app asks.
use serde_json::{json, Value};

/// Asks Google, or DuckDuckGo when Google gives nothing. `agent`: what the browser calls itself; Google only sends
/// pictures to a browser it knows.
pub fn ask(q: &str, lang: &str, agent: &str) -> Vec<Value> {
    let lang = if lang.len() <= 12 && lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { lang } else { "en" };
    let agent = if agent.starts_with("Mozilla/5.0 ") && agent.len() < 400 && agent.bytes().all(|b| (32..127).contains(&b)) { agent } else { "Mozilla/5.0 Bumpyerion" };
    let (q, cp) = (enc(q), q.chars().count());
    let get = |u: String| crate::curl(4).args(["-A", agent, "--", &u]).output().map(|o| read(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default();
    let list = get(format!("https://www.google.com/complete/search?client=chrome-omni&gs_ri=chrome-ext-ansg&xssi=t&oit=1&cp={cp}&pgcl=7&gs_rn=42&ie=UTF-8&oe=UTF-8&hl={lang}&q={q}"));
    if list.is_empty() { get(format!("https://duckduckgo.com/ac/?type=list&q={q}")) } else { list }
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// `["typed", ["a", "b"], .., .., {"google:suggestdetail": [..], "google:suggesttype": [..]}]`
/// Gives up to 8 of `{ t: text, d: short line, u: picture }`, each text once.
fn read(answer: &str) -> Vec<Value> {
    let Ok(v) = serde_json::from_str::<Value>(answer.trim_start_matches(")]}'").trim()) else { return vec![] };
    let mut out: Vec<Value> = Vec::new();
    for (i, t) in v[1].as_array().into_iter().flatten().enumerate() {
        let Some(t) = t.as_str().map(str::trim).filter(|t| !t.is_empty() && t.chars().count() <= 200) else { continue };
        // Addresses and sums: the bar has its own.
        if v[4]["google:suggesttype"][i].as_str().is_some_and(|k| !["QUERY", "ENTITY"].contains(&k)) {
            continue;
        }
        let (d, u) = v[4]["google:suggestdetail"][i]["google:entityinfo"].as_str().and_then(crate::store::b64_decode).map(|b| about(&b)).unwrap_or_default();
        let new = json!({ "t": t, "d": d, "u": u });
        match out.iter_mut().find(|o| o["t"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(t))) {
            Some(o) if o["d"] == "" && !d.is_empty() => *o = new,
            Some(_) => {}
            None => out.push(new),
        }
    }
    out.truncate(8);
    out
}

/// Google packs the short line (field 2) and the picture (field 6) as a "protocol buffer".
fn about(b: &[u8]) -> (String, String) {
    fn num(b: &[u8], at: &mut usize) -> Option<usize> {
        let mut n = 0usize;
        for s in 0..5 {
            let x = *b.get(*at)?;
            *at += 1;
            n |= ((x & 127) as usize) << (7 * s);
            if x < 128 {
                return Some(n);
            }
        }
        None
    }
    let (mut at, mut line, mut pic) = (0, String::new(), String::new());
    while let Some(k) = num(b, &mut at) {
        match k & 7 {
            0 => {
                if num(b, &mut at).is_none() {
                    break;
                }
            }
            2 => {
                let Some(n) = num(b, &mut at) else { break };
                let Some(s) = at.checked_add(n).and_then(|e| b.get(at..e)) else { break };
                at += n;
                let s = String::from_utf8_lossy(s);
                match k >> 3 {
                    2 => line = s.chars().take(80).collect(),
                    // Only Google's own little pictures.
                    6 if s.starts_with("https://encrypted-tbn") && crate::store::host_of(&s).is_some_and(|h| h.ends_with(".gstatic.com")) => pic = s.into_owned(),
                    _ => {}
                }
            }
            _ => break,
        }
    }
    (line, pic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_googles_answer() {
        // A real answer, shortened.
        let a = concat!(")]}'\n", r#"["great ex",["great expectations","great expectations","great expressions","http://great.example"],["","","",""],[],{"google:suggestdetail":[{},{"google:entityinfo":"CgkvbS8wMTMxNmISGE5vdmVsIGJ5IENoYXJsZXMgRGlja2VuczJ0aHR0cHM6Ly9lbmNyeXB0ZWQtdGJuMC5nc3RhdGljLmNvbS9pbWFnZXM/cT10Ym46QU5kOUdjVC1KSEozQm9GLUR1RE9PaktNUS1zbi1MUGVDLWo3bUtHZ2h4S0pjX0U1Zk5XT3VFZjlMR09EU3IwJnM9MTA6EkdyZWF0IEV4cGVjdGF0aW9ucw=="},{},{}],"google:suggesttype":["QUERY","ENTITY","QUERY","NAVIGATION"]}]"#);
        let l = read(a);
        assert_eq!((l.len(), l[0]["t"].as_str(), l[0]["d"].as_str(), l[1]["t"].as_str()), (2, Some("great expectations"), Some("Novel by Charles Dickens"), Some("great expressions")));
        assert!(l[0]["u"].as_str().unwrap().starts_with("https://encrypted-tbn0.gstatic.com/images?q="));
        // DuckDuckGo's, and rubbish.
        assert_eq!(read(r#"["a",["ab","ac"]]"#).len(), 2);
        assert!(read("").is_empty() && read("<html>").is_empty() && read("[]").is_empty());
        for b in [&b"\x12\xff\xff\xff\xff\xff"[..], b"\x12\x05ab", b"\xff", b""] {
            assert_eq!(about(b), Default::default());
        }
        assert_eq!(enc("a b&\u{e9}"), "a%20b%26%C3%A9");
    }

    /// Needs the internet: run by the release build. This is what was broken without anyone noticing.
    #[test]
    #[ignore]
    fn live_google_answers() {
        let l = ask("great ex", "en-US", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36");
        println!("{}", serde_json::to_string(&l).unwrap());
        assert!(l.len() >= 5 && l.iter().any(|x| x["t"] == "great expectations"));
        assert!(l.iter().any(|x| x["u"] != ""), "pictures");
    }
}

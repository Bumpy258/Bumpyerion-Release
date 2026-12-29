//! Local filtering/throttling HTTP proxy.
//!
//! Every tab's traffic is routed through this proxy, which gives us two
//! "Fer"-style features without needing access to the webview's network stack:
//!
//! * **Ad / tracker blocking** - requests (and HTTPS CONNECT tunnels) to hosts on
//!   the blocklist are refused with a 403.
//! * **Network limiter** - one shared token bucket caps total bandwidth.
//!
//! The proxy never decrypts TLS; it only sees the destination host.

use std::collections::{HashMap, HashSet};
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};

/// Domains that are blocked when the ad blocker is on (suffix match).
const DEFAULT_BLOCKLIST: &[&str] = &[
    "mydownloadsitecenter.com", "myhelpfuldownloads.com", "mydownloadvideosolutions.com", // fake download pages
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "google-analytics.com",
    "googletagmanager.com",
    "googletagservices.com",
    "adservice.google.com",
    "adnxs.com",
    "adsrvr.org",
    "advertising.com",
    "taboola.com",
    "outbrain.com",
    "criteo.com",
    "criteo.net",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "casalemedia.com",
    "scorecardresearch.com",
    "quantserve.com",
    "moatads.com",
    "amazon-adsystem.com",
    "media.net",
    "yieldmo.com",
    "smartadserver.com",
    "adform.net",
    "bidswitch.net",
    "3lift.com",
    "sharethrough.com",
    "zedo.com",
    "hotjar.com",
    "mixpanel.com",
    "segment.io",
    "branch.io",
    "app-measurement.com",
    "ads.twitter.com",
    "analytics.twitter.com",
    "ads.linkedin.com",
    "ads.yahoo.com",
    "adsystem.com",
    "popads.net",
    "propellerads.com",
    "exoclick.com",
    "juicyads.com",
];

/// Shared, thread-safe proxy settings and counters.
pub struct ProxyState {
    pub adblock: AtomicBool,
    /// Bandwidth cap in KiB/s. `0` means unlimited.
    pub limit_kbps: AtomicU64,
    pub blocked: AtomicU64,
    blocklist: HashSet<String>,
    /// The big downloaded list. Exact names only: it lists every host it means.
    extra: RwLock<HashSet<String>>,
    /// Whole addresses and page parts (see `ads.rs`).
    pub engine: RwLock<Option<adblock::Engine>>,
    /// The last ad page that was refused. Windows may already be on its way to it.
    pub refused: Mutex<String>,
    /// Sites (and their subdomains) where the ad blocker is paused: it only stops
    /// blocking requests to the site's own domains, not third-party ads on it.
    allow: Mutex<HashSet<String>>,
    bucket: Mutex<Bucket>,
    /// Open tunnels, so a running download can be cut when the user cancels it.
    conns: Mutex<Vec<ConnInfo>>,
    next_conn: AtomicU64,
    /// Hosts that refuse new connections for a few seconds after a cancel
    /// (stops the browser from quietly resuming the download).
    cut_hosts: Mutex<Vec<(String, Instant)>>,
    born: Instant,
}

struct ConnInfo {
    id: u64,
    host: String,
    /// Bytes received from the server so far.
    down: Arc<AtomicU64>,
    /// Milliseconds since `born` of the last bytes received.
    last_ms: Arc<AtomicU64>,
    client: TcpStream,
    upstream: TcpStream,
}

struct Bucket {
    available: f64,
    last: Instant,
}

impl ProxyState {
    pub fn new(adblock: bool, limit_kbps: u64) -> Arc<Self> {
        Arc::new(Self {
            adblock: AtomicBool::new(adblock),
            limit_kbps: AtomicU64::new(limit_kbps),
            blocked: AtomicU64::new(0),
            blocklist: DEFAULT_BLOCKLIST.iter().map(|s| s.to_string()).collect(),
            extra: RwLock::new(HashSet::new()),
            engine: RwLock::new(None),
            refused: Mutex::default(),
            allow: Mutex::new(HashSet::new()),
            bucket: Mutex::new(Bucket { available: 0.0, last: Instant::now() }),
            conns: Mutex::new(Vec::new()),
            next_conn: AtomicU64::new(1),
            cut_hosts: Mutex::new(Vec::new()),
            born: Instant::now(),
        })
    }

    /// How many bytes each open connection has received (taken when a download starts).
    pub fn snapshot(&self) -> HashMap<u64, u64> {
        self.conns.lock().map(|c| c.iter().map(|i| (i.id, i.down.load(Ordering::Relaxed))).collect()).unwrap_or_default()
    }

    /// Cancel a download: close the connections that have carried at least `min_bytes` since
    /// `snap` and were active in the last few seconds, and keep their hosts shut for 12 seconds.
    /// Returns the hosts that were cut.
    pub fn cancel_transfers(&self, snap: &HashMap<u64, u64>, min_bytes: u64) -> Vec<String> {
        let now_ms = self.born.elapsed().as_millis() as u64;
        let mut hosts = Vec::new();
        if let Ok(mut conns) = self.conns.lock() {
            conns.retain(|c| {
                let delta = c.down.load(Ordering::Relaxed).saturating_sub(snap.get(&c.id).copied().unwrap_or(0));
                let recent = now_ms.saturating_sub(c.last_ms.load(Ordering::Relaxed)) < 5000;
                if delta >= min_bytes && recent {
                    let _ = c.client.shutdown(std::net::Shutdown::Both);
                    let _ = c.upstream.shutdown(std::net::Shutdown::Both);
                    if !hosts.contains(&c.host) {
                        hosts.push(c.host.clone());
                    }
                    false
                } else {
                    true
                }
            });
        }
        if let Ok(mut cut) = self.cut_hosts.lock() {
            let until = Instant::now() + Duration::from_secs(12);
            for h in &hosts {
                cut.retain(|(x, _)| x != h);
                cut.push((h.clone(), until));
            }
        }
        hosts
    }

    fn is_cut(&self, host: &str) -> bool {
        let Ok(mut cut) = self.cut_hosts.lock() else { return false };
        let now = Instant::now();
        cut.retain(|(_, until)| *until > now);
        cut.iter().any(|(h, _)| h == host)
    }

    pub fn set_extra(&self, hosts: HashSet<String>) {
        if let Ok(mut e) = self.extra.write() {
            *e = hosts;
        }
    }

    pub fn extra_len(&self) -> usize {
        self.extra.read().map_or(0, |e| e.len())
    }

    /// Replace the list of sites where blocking is paused.
    pub fn set_allow(&self, hosts: Vec<String>) {
        if let Ok(mut a) = self.allow.lock() {
            *a = hosts.into_iter().map(|h| h.to_ascii_lowercase()).collect();
        }
    }

    /// Is blocking paused for this site?
    pub fn allows(&self, host: &str) -> bool {
        let Ok(allow) = self.allow.lock() else { return false };
        let mut rest = host;
        !allow.is_empty()
            && loop {
                if allow.contains(rest) {
                    break true;
                }
                rest = match rest.find('.') {
                    Some(i) => &rest[i + 1..],
                    None => break false,
                };
            }
    }

    /// True if `host` (or any parent domain of it) is on the blocklist.
    pub fn is_blocked(&self, host: &str) -> bool {
        if !self.adblock.load(Ordering::Relaxed) {
            return false;
        }
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        if self.allows(&host) {
            return false;
        }
        if self.extra.read().map_or(false, |e| e.contains(&host)) {
            return true;
        }
        let mut rest = host.as_str();
        loop {
            if self.blocklist.contains(rest) {
                return true;
            }
            match rest.find('.') {
                Some(i) => rest = &rest[i + 1..],
                None => return false,
            }
        }
    }

    /// Account for `n` bytes and sleep if we are over the configured rate.
    fn throttle(&self, n: usize) {
        let kbps = self.limit_kbps.load(Ordering::Relaxed);
        if kbps == 0 {
            return;
        }
        let rate = (kbps * 1024) as f64; // bytes per second
        let sleep_for = {
            let mut b = self.bucket.lock().unwrap();
            let now = Instant::now();
            let elapsed = now.duration_since(b.last).as_secs_f64();
            b.last = now;
            // Allow at most a one second burst.
            b.available = (b.available + elapsed * rate).min(rate);
            b.available -= n as f64;
            if b.available < 0.0 {
                Some(Duration::from_secs_f64(-b.available / rate))
            } else {
                None
            }
        };
        // Wait it out in short steps, so changing the limit takes effect right away.
        let until = Instant::now() + sleep_for.unwrap_or_default();
        while self.limit_kbps.load(Ordering::Relaxed) == kbps {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            thread::sleep(left.min(Duration::from_millis(250)));
        }
    }
}

/// Host names from a hosts file ("0.0.0.0 ads.example.com # note").
pub fn parse_hosts(text: &str) -> HashSet<String> {
    text.lines()
        .filter_map(|l| {
            let mut w = l.split('#').next()?.split_whitespace();
            let (ip, host) = (w.next()?, w.next()?);
            let ok = ip == "0.0.0.0" && host.contains('.') && host != "0.0.0.0" && host.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b));
            ok.then(|| host.to_ascii_lowercase())
        })
        .collect()
}

/// Start the proxy on a random localhost port and return that port.
pub fn start(state: Arc<ProxyState>) -> io::Result<u16> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    thread::Builder::new().name("ferrox-proxy".into()).spawn(move || {
        for conn in listener.incoming() {
            if let Ok(stream) = conn {
                let st = state.clone();
                thread::spawn(move || {
                    let _ = handle(stream, st);
                });
            }
        }
    })?;
    Ok(port)
}

/// Read until the end of the HTTP header block. Returns (head, leftover body bytes).
fn read_head(stream: &mut TcpStream) -> io::Result<(Vec<u8>, Vec<u8>)> {
    let mut buf = Vec::with_capacity(2048);
    let mut chunk = [0u8; 2048];
    loop {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = find(&buf, b"\r\n\r\n") {
            let rest = buf.split_off(pos + 4);
            return Ok((buf, rest));
        }
        if buf.len() > 64 * 1024 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "header too large"));
        }
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Split `host:port` (handles bracketed IPv6) with a default port.
fn split_host_port(s: &str, default: u16) -> (String, u16) {
    if let Some(stripped) = s.strip_prefix('[') {
        if let Some(end) = stripped.find(']') {
            let host = stripped[..end].to_string();
            let port = stripped[end + 1..].trim_start_matches(':').parse().unwrap_or(default);
            return (host, port);
        }
    }
    match s.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) && !p.is_empty() => {
            (h.to_string(), p.parse().unwrap_or(default))
        }
        _ => (s.to_string(), default),
    }
}

fn deny(stream: &mut TcpStream) {
    let body = "Blocked by Bumpyerion ad blocker";
    let _ = write!(
        stream,
        "HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
}

fn handle(mut client: TcpStream, state: Arc<ProxyState>) -> io::Result<()> {
    client.set_nodelay(true).ok();
    let (head, leftover) = read_head(&mut client)?;
    let head_str = String::from_utf8_lossy(&head).into_owned();
    let mut lines = head_str.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");
    let version = parts.next().unwrap_or("HTTP/1.1");

    if method.eq_ignore_ascii_case("CONNECT") {
        let (host, port) = split_host_port(target, 443);
        if state.is_cut(&host) {
            deny(&mut client);
            return Ok(());
        }
        if state.is_blocked(&host) {
            state.blocked.fetch_add(1, Ordering::Relaxed);
            deny(&mut client);
            return Ok(());
        }
        let upstream = match connect(&host, port) {
            Ok(s) => s,
            Err(_) => {
                let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n");
                return Ok(());
            }
        };
        client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")?;
        if !leftover.is_empty() {
            let mut up = upstream.try_clone()?;
            up.write_all(&leftover)?;
        }
        pipe(client, upstream, state, &host);
        return Ok(());
    }

    // Plain HTTP: absolute-form request target, e.g. GET http://host/path HTTP/1.1
    let rest = target
        .strip_prefix("http://")
        .or_else(|| target.strip_prefix("HTTP://"));
    let Some(rest) = rest else {
        let _ = client.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n");
        return Ok(());
    };
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = split_host_port(authority, 80);
    if state.is_cut(&host) {
        deny(&mut client);
        return Ok(());
    }
    if state.is_blocked(&host) {
        state.blocked.fetch_add(1, Ordering::Relaxed);
        deny(&mut client);
        return Ok(());
    }
    let mut upstream = match connect(&host, port) {
        Ok(s) => s,
        Err(_) => {
            let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n");
            return Ok(());
        }
    };

    // Rebuild the head in origin-form and force one request per connection so a
    // reused client socket can never be sent to the wrong upstream host.
    let mut out = format!("{} {} {}\r\n", method, path, version);
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("proxy-connection:") || lower.starts_with("connection:") {
            continue;
        }
        out.push_str(line);
        out.push_str("\r\n");
    }
    out.push_str("Connection: close\r\n\r\n");
    upstream.write_all(out.as_bytes())?;
    if !leftover.is_empty() {
        upstream.write_all(&leftover)?;
    }
    pipe(client, upstream, state, &host);
    Ok(())
}

fn connect(host: &str, port: u16) -> io::Result<TcpStream> {
    // Try every resolved address, IPv4 first. Using only the first one can
    // stall for the whole timeout when a site's IPv6 address is unreachable.
    let mut addrs: Vec<std::net::SocketAddr> = (host, port).to_socket_addrs()?.collect();
    addrs.sort_by_key(|a| a.is_ipv6());
    let mut last = io::Error::new(io::ErrorKind::NotFound, "no address");
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, Duration::from_secs(4)) {
            Ok(s) => {
                s.set_nodelay(true).ok();
                return Ok(s);
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Copy bytes both ways, throttled, until either side closes.
fn pipe(client: TcpStream, upstream: TcpStream, state: Arc<ProxyState>, host: &str) {
    let (c2, u2) = match (client.try_clone(), upstream.try_clone()) {
        (Ok(a), Ok(b)) => (a, b),
        _ => return,
    };
    let (down, last_ms) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
    let id = state.next_conn.fetch_add(1, Ordering::Relaxed);
    if let (Ok(cc), Ok(uc)) = (client.try_clone(), upstream.try_clone()) {
        if let Ok(mut conns) = state.conns.lock() {
            if conns.len() < 2000 {
                conns.push(ConnInfo { id, host: host.to_ascii_lowercase(), down: down.clone(), last_ms: last_ms.clone(), client: cc, upstream: uc });
            }
        }
    }
    let st = state.clone();
    let up = thread::spawn(move || copy_throttled(client, upstream, st, None));
    copy_throttled(u2, c2, state.clone(), Some((down, last_ms)));
    let _ = up.join();
    if let Ok(mut conns) = state.conns.lock() {
        conns.retain(|c| c.id != id);
    }
}

/// `count` is set for the server-to-browser direction: it tallies the bytes received.
fn copy_throttled(mut from: TcpStream, mut to: TcpStream, state: Arc<ProxyState>, count: Option<(Arc<AtomicU64>, Arc<AtomicU64>)>) {
    let mut buf = vec![0u8; 128 * 1024];
    loop {
        // Small pieces while limited, so connections take turns instead of waiting many seconds.
        let max = if state.limit_kbps.load(Ordering::Relaxed) == 0 { buf.len() } else { 16 * 1024 };
        match from.read(&mut buf[..max]) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if let Some((down, last)) = &count {
                    down.fetch_add(n as u64, Ordering::Relaxed);
                    last.store(state.born.elapsed().as_millis() as u64, Ordering::Relaxed);
                }
                state.throttle(n);
                if to.write_all(&buf[..n]).is_err() {
                    break;
                }
            }
        }
    }
    let _ = to.shutdown(std::net::Shutdown::Write);
    let _ = from.shutdown(std::net::Shutdown::Read);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocklist_matches_subdomains() {
        let s = ProxyState::new(true, 0);
        assert!(s.is_blocked("doubleclick.net"));
        assert!(s.is_blocked("ad.doubleclick.net"));
        assert!(s.is_blocked("A.B.Criteo.com."));
        assert!(!s.is_blocked("notdoubleclick.net"));
        assert!(!s.is_blocked("example.com"));
        s.set_allow(vec!["doubleclick.net".into()]);
        assert!(!s.is_blocked("ad.doubleclick.net"));
        assert!(s.is_blocked("a.criteo.com"));
        s.set_allow(vec![]);
        assert!(s.is_blocked("ad.doubleclick.net"));
        s.adblock.store(false, Ordering::Relaxed);
        assert!(!s.is_blocked("doubleclick.net"));
    }

    #[test]
    fn downloaded_list() {
        let l = parse_hosts("# c\n127.0.0.1 localhost\n0.0.0.0 0.0.0.0\n0.0.0.0 Ads.Example.com # x\n<html> no.example.com\n");
        assert_eq!(l.len(), 1);
        let s = ProxyState::new(true, 0);
        s.set_extra(l);
        assert!(s.is_blocked("ads.example.com") && !s.is_blocked("example.com") && !s.is_blocked("x.ads.example.com"));
        s.set_allow(vec!["example.com".into()]);
        assert!(!s.is_blocked("ads.example.com"));
    }

    #[test]
    fn host_port_split() {
        assert_eq!(split_host_port("example.com:8443", 443), ("example.com".into(), 8443));
        assert_eq!(split_host_port("example.com", 80), ("example.com".into(), 80));
        assert_eq!(split_host_port("[::1]:3000", 80), ("::1".into(), 3000));
    }

    #[test]
    fn proxy_blocks_and_forwards() {
        // Tiny upstream HTTP server.
        let up = TcpListener::bind("127.0.0.1:0").unwrap();
        let up_port = up.local_addr().unwrap().port();
        thread::spawn(move || {
            for c in up.incoming() {
                let mut c = c.unwrap();
                let mut b = [0u8; 1024];
                let _ = c.read(&mut b);
                let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi");
            }
        });

        let state = ProxyState::new(true, 0);
        let port = start(state.clone()).unwrap();

        // Forwarded request.
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(c, "GET http://127.0.0.1:{up_port}/x HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
        let mut resp = String::new();
        c.read_to_string(&mut resp).unwrap();
        assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
        assert!(resp.ends_with("hi"));

        // Blocked CONNECT.
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(c, "CONNECT ads.doubleclick.net:443 HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut resp = String::new();
        c.read_to_string(&mut resp).unwrap();
        assert!(resp.starts_with("HTTP/1.1 403"), "{resp}");
        assert_eq!(state.blocked.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn throttle_slows_transfer() {
        let s = ProxyState::new(false, 64); // 64 KiB/s
        let t = Instant::now();
        for _ in 0..6 {
            s.throttle(32 * 1024); // 192 KiB total
        }
        // 192 KiB at 64 KiB/s with a 1s initial burst allowance of 0 => ~2s+.
        assert!(t.elapsed() >= Duration::from_millis(1500), "{:?}", t.elapsed());
    }

    #[test]
    fn limit_holds_with_many_connections() {
        let s = ProxyState::new(false, 256);
        let t = Instant::now();
        let all: Vec<_> = (0..16)
            .map(|_| {
                let s = s.clone();
                thread::spawn(move || s.throttle(64 * 1024))
            })
            .collect();
        all.into_iter().for_each(|h| h.join().unwrap());
        // 1 MiB at 256 KiB/s is 4 seconds.
        assert!(t.elapsed() >= Duration::from_millis(3700), "{:?}", t.elapsed());
    }

    #[test]
    fn cancel_cuts_a_running_transfer() {
        use std::io::{Read, Write};
        // A fake file server that sends data forever.
        let srv = TcpListener::bind("127.0.0.1:0").unwrap();
        let sport = srv.local_addr().unwrap().port();
        thread::spawn(move || {
            for c in srv.incoming() {
                let mut c = c.unwrap();
                thread::spawn(move || {
                    let chunk = vec![7u8; 16 * 1024];
                    while c.write_all(&chunk).is_ok() {
                        thread::sleep(Duration::from_millis(2));
                    }
                });
            }
        });
        let state = ProxyState::new(false, 0);
        let port = start(state.clone()).unwrap();
        let snap = state.snapshot();
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "CONNECT 127.0.0.1:{sport} HTTP/1.1\r\nHost: 127.0.0.1:{sport}\r\n\r\n").unwrap();
        let mut got = vec![0u8; 4096];
        let n = s.read(&mut got).unwrap();
        assert!(String::from_utf8_lossy(&got[..n]).contains("200"));
        let mut total = 0usize;
        let t0 = Instant::now();
        while total < 300_000 && t0.elapsed() < Duration::from_secs(5) {
            total += s.read(&mut got).unwrap_or(0);
        }
        assert!(total >= 300_000);
        let hosts = state.cancel_transfers(&snap, 64 * 1024);
        assert_eq!(hosts, vec!["127.0.0.1".to_string()]);
        // The stream now ends quickly.
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let t1 = Instant::now();
        loop {
            match s.read(&mut got) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            assert!(t1.elapsed() < Duration::from_secs(3), "stream did not stop");
        }
        // New connections to that host are refused for a moment.
        let mut s2 = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s2, "CONNECT 127.0.0.1:{sport} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut r = String::new();
        s2.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let _ = s2.read_to_string(&mut r);
        assert!(r.contains("403"), "{r}");
        // Small transfers are left alone.
        let snap2 = state.snapshot();
        assert!(state.cancel_transfers(&snap2, 64 * 1024).is_empty());
    }
}

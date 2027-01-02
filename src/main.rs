//! Bumpyerion - a gaming-flavoured browser shell in Rust.
//!
//! Architecture
//! ------------
//! * One `tao` window.
//! * One "chrome" webview (tabs, address bar, sidebar, panels) rendered from
//!   `ui.html`, talking to Rust over IPC.
//! * One child webview per tab, stacked on top of the chrome in the content
//!   area. Hibernating a tab simply drops its webview.
//! * All tab traffic goes through a local proxy (`proxy.rs`) that provides the
//!   ad blocker and the network limiter.
//! * `store.rs` holds bookmarks, history, the last session and download helpers.

#![recursion_limit = "256"] // the state we send to the toolbar has many parts
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod ads;
mod alerts;
mod control;
mod games;
mod habits;
mod hello;
mod music;
mod pip;
mod privacy;
mod problems;
mod proxy;
mod steam;
mod store;
mod update;
mod suggest;
mod tls;
mod typing;
mod vault;

use control::{Monitor, SideSite, Settings, Stats};
use proxy::ProxyState;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use store::{Bookmark, HistoryItem, Session, SessionTab};
use vault::Vault;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Window, WindowBuilder};
use wry::dpi::{LogicalPosition, LogicalSize as WLogicalSize};
use wry::{
    NewWindowResponse, PageLoadEvent, PermissionKind, PermissionResponse, ProxyConfig, ProxyEndpoint,
    Rect, WebView, WebViewBuilder,
};

/// The GitHub repo (owner/name) baked into this build for updates, from update-repo.txt.
/// The last number of the version (v0.2.0.N).
fn revision() -> u32 {
    include_str!("../revision.txt").trim().parse().unwrap_or(0)
}

/// Grows with every version, also when the last number starts again at 1: 0.2.0.51 is 51, 0.2.1.1 is 1001.
fn seen_number() -> u32 {
    env!("CARGO_PKG_VERSION").rsplit('.').next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0) * 1000 + revision()
}

/// For example "0.2.0.13".
fn full_version() -> String {
    format!("{}.{}", env!("CARGO_PKG_VERSION"), revision())
}

/// The lower of two speed caps, where 0 means no cap.
fn stricter(a: u64, b: u64) -> u64 {
    if a == 0 || b == 0 { a.max(b) } else { a.min(b) }
}

fn default_update_repo() -> String {
    include_str!("../update-repo.txt")
        .lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .filter(|r| {
            let mut p = r.split('/');
            let ok = |x: &str| !x.is_empty() && x.len() <= 100 && x.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-');
            matches!((p.next(), p.next(), p.next()), (Some(a), Some(b), None) if ok(a) && ok(b))
        })
        .unwrap_or("")
        .to_string()
}

const UI_HTML: &str = include_str!("ui.html");
/// The "What's new" list. GitHub makes the release notes from the same file.
const NEWS: &str = include_str!("../news.json");
/// Small boxes under the toolbar, only as tall as they need to be.
const SMALL_BOXES: [&str; 6] = ["dlbox", "pwbox", "google", "music", "phone", "translate"];
/// Panels that open as a card in the middle of the window.
const BIG_PANELS: [&str; 3] = ["whatsnew", "welcome", "downloads"];

fn ui_html() -> String {
    UI_HTML.replace("\"__NEWS__\"", NEWS).replace("\"__IC__\"", ICONS)
}
const CORNER_HTML: &str = include_str!("corner.html");

/// Injected into the top frame of every tab: forwards browser shortcuts that
/// would otherwise be swallowed by the page, and reports back/forward state.
/// The Rust side only accepts the fixed set of keys listed in `handle_shortcut`.
/// The side panel's header strip (floats over the page, like the Menu).
const HEAD_HTML: &str = r#"<!doctype html><meta charset="utf-8"><style>
html,body{margin:0;height:100%;background:var(--bg2,#14141c);color:var(--fg,#e8e8f0);font:13px "Segoe UI",system-ui,sans-serif;user-select:none;overflow:hidden}
#h{height:100%;box-sizing:border-box;display:flex;align-items:center;gap:4px;padding:0 6px 0 12px;border-bottom:1px solid var(--line,#2a2a3a);border-right:1px solid var(--line,#2a2a3a)}
#nm{flex:1;min-width:0;font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
#lk{color:var(--accent,#ff2d55);font-size:12px}
button{width:28px;height:28px;border:0;border-radius:7px;background:transparent;color:var(--dim,#8a8aa0);cursor:pointer;font-size:14px}
button:hover{background:var(--bg3,#1c1c27);color:var(--fg,#e8e8f0)}
button.on{color:var(--accent,#ff2d55)}
#sleep{filter:grayscale(.6)}#sleep:hover{filter:none}
</style><div id="h"><span id="lk"></span><span id="nm"></span>
<button id="mute"></button>
<button id="sleep" title="Sleep: this panel stops completely, no sound and no memory. Click its icon to wake it up.">&#127769;</button>
<button id="pin" title="Pin: dock the panel, shrink the page and keep it open">&#128204;</button>
<button id="reload" title="Reload">&#10227;</button>
<button id="tab" title="Open in the current tab">&#8689;</button>
<button id="newtab" title="Open in a new tab">&#10138;</button>
<button id="close" title="Close side panel">&#10005;</button></div>
<script>
(function () {
  var D = window.__init || { vars: {} }, send = function (a) { window.ipc.postMessage(JSON.stringify({ a: a })); };
  Object.keys(D.vars || {}).forEach(function (k) {
    var v = String(D.vars[k]);
    if (/^[a-z0-9_]+$/i.test(k) && /^(#[0-9a-f]{3,8}|rgba?\([0-9., %]+\))$/i.test(v)) document.documentElement.style.setProperty('--' + k, v);
  });
  ['mute', 'sleep', 'pin', 'reload', 'tab', 'newtab', 'close'].forEach(function (id) { document.getElementById(id).onclick = function () { send(id); }; });
  // Draws one point in the corner again and again for a moment. Nobody sees it.
  window.__wake = function () {
    var end = Date.now() + 400, n = 0, e = document.createElement('i');
    e.style.cssText = 'position:fixed;left:0;bottom:1px;width:1px;height:1px'; document.body.appendChild(e);
    (function f() { if (Date.now() > end) return e.remove(); e.style.background = n++ % 2 ? 'rgba(128,128,128,.02)' : 'rgba(128,128,128,.01)'; requestAnimationFrame(f); })();
  };
  window.__set = function (s) {
    document.getElementById('nm').textContent = String(s.name || '');
    document.getElementById('lk').textContent = s.lock ? '\uD83D\uDD12' : '\u26A0';
    var mu = document.getElementById('mute'); mu.textContent = s.muted ? '\uD83D\uDD07' : '\uD83D\uDD0A'; mu.title = s.muted ? 'Muted. Click for sound.' : 'Mute this panel';
    document.getElementById('pin').classList.toggle('on', !!s.pinned);
    document.getElementById('pin').title = s.pinned ? 'Pinned: docked, the page makes room and the panel stays open. Click to unpin.' : 'Unpinned: floats over the page and closes when you click elsewhere. Click to pin.';
  };
})();
</script>"#;

/// Area screenshot: shows the captured page full size, lets you drag a rectangle, and sends
/// the cropped picture back. Nothing is uploaded anywhere.
const SHOT_HTML: &str = r#"<!doctype html><meta charset="utf-8"><style>
html,body{margin:0;height:100%;overflow:hidden;background:#000;user-select:none;font:13px "Segoe UI",system-ui,sans-serif;cursor:crosshair}
canvas{position:fixed;inset:0;width:100vw;height:100vh;display:block}
#dim{position:fixed;inset:0;background:rgba(0,0,0,.45)}
#sel{position:fixed;display:none;border:1px solid #fff;box-shadow:0 0 0 9999px rgba(0,0,0,.5);box-sizing:border-box}
#bar{position:fixed;display:none;gap:6px;background:#14141c;border:1px solid #333;border-radius:8px;padding:6px;cursor:default}
#bar button{background:#1c1c27;color:#e8e8f0;border:1px solid #3a3a4a;border-radius:6px;padding:5px 12px;cursor:pointer}
#bar button:hover{border-color:#ff2d55}
#hint{position:fixed;top:12px;left:50%;transform:translateX(-50%);background:#14141ccc;color:#e8e8f0;padding:6px 14px;border-radius:14px}
</style><canvas id="c"></canvas><div id="dim"></div><div id="sel"></div><div id="hint">Drag to choose an area. Click for the whole page. Esc cancels.</div>
<div id="bar"><button id="bc">Copy</button><button id="bs">Save</button><button id="bb">Copy and save</button><button id="bx">Cancel</button></div>
<script>
(function () {
  var send = function (o) { window.ipc.postMessage(JSON.stringify(o)); };
  var cv = document.getElementById('c'), sel = document.getElementById('sel'), bar = document.getElementById('bar'), dim = document.getElementById('dim');
  var img = new Image(), r = null, a = null, done = false;
  img.onload = function () { cv.width = img.naturalWidth; cv.height = img.naturalHeight; cv.getContext('2d').drawImage(img, 0, 0); };
  img.src = window.__shot || '';
  var norm = function (x1, y1, x2, y2) { return { x: Math.min(x1, x2), y: Math.min(y1, y2), w: Math.abs(x2 - x1), h: Math.abs(y2 - y1) }; };
  var show = function () {
    sel.style.display = 'block'; sel.style.left = r.x + 'px'; sel.style.top = r.y + 'px'; sel.style.width = r.w + 'px'; sel.style.height = r.h + 'px';
  };
  var finish = function () {
    done = true; document.getElementById('hint').style.display = 'none';
    bar.style.display = 'flex';
    bar.style.left = Math.max(6, Math.min(r.x, innerWidth - bar.offsetWidth - 6)) + 'px';
    var below = r.y + r.h + 8; bar.style.top = (below + 44 > innerHeight ? Math.max(6, r.y - 44) : below) + 'px';
  };
  document.addEventListener('mousedown', function (e) {
    if (e.button !== 0 || bar.contains(e.target)) return;
    if (done) { done = false; bar.style.display = 'none'; sel.style.display = 'none'; dim.style.display = 'block'; }
    a = { x: e.clientX, y: e.clientY }; r = norm(a.x, a.y, a.x, a.y);
  });
  document.addEventListener('mousemove', function (e) {
    if (!a || done) return; r = norm(a.x, a.y, e.clientX, e.clientY);
    if (r.w > 3 || r.h > 3) { dim.style.display = 'none'; show(); }
  });
  document.addEventListener('mouseup', function (e) {
    if (!a || done) return; r = norm(a.x, a.y, e.clientX, e.clientY); a = null;
    if (r.w < 6 || r.h < 6) r = { x: 0, y: 0, w: innerWidth, h: innerHeight };
    dim.style.display = 'none'; show(); finish();
  });
  var crop = function (save, copy) {
    var sx = cv.width / innerWidth, sy = cv.height / innerHeight;
    var out = document.createElement('canvas'); out.width = Math.max(1, Math.round(r.w * sx)); out.height = Math.max(1, Math.round(r.h * sy));
    out.getContext('2d').drawImage(cv, Math.round(r.x * sx), Math.round(r.y * sy), out.width, out.height, 0, 0, out.width, out.height);
    send({ k: 'crop', data: out.toDataURL('image/png'), save: save, copy: copy });
  };
  document.getElementById('bc').onclick = function () { crop(false, true); };
  document.getElementById('bs').onclick = function () { crop(true, false); };
  document.getElementById('bb').onclick = function () { crop(true, true); };
  document.getElementById('bx').onclick = function () { send({ k: 'cancel' }); };
  window.addEventListener('keydown', function (e) {
    if (e.key === 'Escape') send({ k: 'cancel' });
    else if (e.key === 'Enter' && done) crop(true, true);
  }, true);
})();
</script>"#;

/// The Menu overlay. It only draws the list it is given and reports clicks; Rust and the
/// browser UI do the rest. Text goes in with textContent, never as HTML.
/// Line icons (16 x 16), by name: for the menu and the settings.
const ICONS: &str = r#"{
    plus: 'M8 3v10M3 8h10', win: 'M2.5 3.500h11v9h-11zM2.500 6.200h11', mask: 'M2 6h12c0 4-1.500 6-3.300 6S8.500 10.500 8 10.500 6.900 12 5.300 12 2 10 2 6z', undo: 'M13 8a5 5 0 1 1-1.600-3.700M13 2.500v3h-3', find: 'M7 12A5 5 0 1 0 7 2a5 5 0 0 0 0 10zM10.700 10.700 14 14', page: 'M4 2h5.500L12.500 5v9H4zM9.500 2v3h3',
    clock: 'M8 14A6 6 0 1 0 8 2a6 6 0 0 0 0 12zM8 4.800V8l2.300 1.500', down: 'M8 2.500v7M5 7l3 3 3-3M3 13h10', star: 'M8 2.200l1.800 3.700 4 .500-2.900 2.800.700 4L8 11.300l-3.600 1.900.700-4L2.200 6.400l4-.500z', key: 'M5.500 13a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM7.700 7.800 13 2.500M11 4.500l2 2', globe: 'M8 14A6 6 0 1 0 8 2a6 6 0 0 0 0 12zM2 8h12M8 2c4 4 4 8 0 12M8 2C4 6 4 10 8 14',
    bolt: 'M9 1.800 3.500 9H8l-1 5.200L12.500 7H8z', brush: 'M13.500 2.500 8 8M5 7.500 8.500 11 5 14c-1.500 0-3-1-3-3z', shield: 'M8 2l5 2v4c0 3-2 5-5 6-3-1-5-3-5-6V4z', grid: 'M2.500 2.500h4v4h-4zM9.500 2.500h4v4h-4zM2.500 9.500h4v4h-4zM9.500 9.500h4v4h-4z', drop: 'M8 2c2.500 3 4 5 4 7.200a4 4 0 0 1-8 0C4 7 5.500 5 8 2z',
    gear: 'M8 10.200A2.200 2.200 0 1 0 8 5.800a2.200 2.200 0 0 0 0 4.400zM8 1.800v2M8 12.200v2M1.800 8h2M12.200 8h2M3.600 3.600 5 5M11 11l1.400 1.400M12.400 3.600 11 5M5 11l-1.400 1.400', exit: 'M6.500 2.500h-4v11h4M10 5l3 3-3 3M13 8H6', cam: 'M2 5h3l1-1.700h4L11 5h3v8H2zM8 11a2.200 2.200 0 1 0 0-4.400A2.200 2.200 0 0 0 8 11z', lines: 'M3 4h10M3 8h10M3 12h6',
    moon: 'M13 9.500A5.500 5.500 0 0 1 6.500 3 5.500 5.500 0 1 0 13 9.500z', mute: 'M2.500 6v4H5l3 2.500v-9L5 6zM10.500 6.500l3 3M13.500 6.500l-3 3', bell: 'M4 11V7a4 4 0 0 1 8 0v4l1 1H3zM7 14h2', code: 'M5.500 4.500 2 8l3.500 3.500M10.500 4.500 14 8l-3.500 3.500', play: 'M2.500 3.500h11v9h-11zM6.800 6v4L10 8z', keys: 'M1.500 4.500h13v7h-13zM4 7h.1M6.700 7h.1M9.400 7h.1M12 7h.1M5 9.300h6', box: 'M2.500 5.500h11V13h-11zM2 3h12v2.500H2zM6.500 8h3', help: 'M8 14A6 6 0 1 0 8 2a6 6 0 0 0 0 12zM6.200 6.300a1.900 1.900 0 1 1 2.600 1.900c-.6.300-.8.600-.8 1.300M8 11.600h.1', pad: 'M5 5h6a3.500 3.500 0 0 1 3.300 4.500l-.600 2a1.500 1.500 0 0 1-2.600.500L10 10.500H6L4.900 12a1.500 1.500 0 0 1-2.600-.500l-.600-2A3.500 3.500 0 0 1 5 5zM5.500 7v2M4.500 8h2M10.500 8h.1', full: 'M2.500 6V2.500H6M10 2.500h3.500V6M13.500 10v3.500H10M6 13.500H2.500V10', scis: 'M4.500 6.500a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM4.500 13.500a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM6.200 5.600 13.500 11M6.200 10.400 13.500 5', copy: 'M5.500 5.500h8v8h-8zM3.500 10.500h-1v-8h8v1', clip: 'M4 3.500h8v10.500H4zM6 2h4v2.500H6z', puzzle: 'M3 5.500h3a1.600 1.600 0 1 1 3 0h3.500V9a1.600 1.600 0 1 0 0 3v1.500H3z' }"#;
const MENU_HTML: &str = r#"<!doctype html><meta charset="utf-8"><style>
html,body{margin:0;height:100%;background:var(--bg2,#14141c);color:var(--fg,#e8e8f0);font:13px "Segoe UI",system-ui,sans-serif;user-select:none;overflow:hidden}
#w{height:100%;box-sizing:border-box;overflow-y:auto;padding:4px 0;border-left:1px solid var(--line,#2a2a3a);animation:var(--glide,none)}
@keyframes glide{from{transform:translateX(28px);opacity:0}}
.mi{display:flex;justify-content:space-between;align-items:center;padding:4px 14px;font-size:12.5px;min-height:18px;cursor:pointer;gap:12px}
.mi:hover{background:var(--bg3,#1c1c27)}
kbd{background:var(--bg,#0d0d12);border:1px solid var(--line,#2a2a3a);border-radius:5px;padding:1px 6px;font:10.5px system-ui;color:var(--dim,#8a8aa0)}
.sep{height:1px;background:var(--line,#2a2a3a);margin:4px 0}
.dot{display:inline-block;width:8px;height:8px;border-radius:50%;background:var(--accent,#ff2d55);margin-left:8px;vertical-align:1px}
.bk{justify-content:flex-start;height:26px;gap:9px;box-sizing:border-box}.bk span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.bk img{filter:drop-shadow(0 0 1px #fff)}.bk img,.bk i{width:16px;height:16px;flex:none;border-radius:4px}.bk i{background:var(--line,#2a2a3a);font:700 10px/16px system-ui;text-align:center}
.drop{border:1px solid var(--line,#2a2a3a)!important;animation:none!important}
.mz{display:flex;gap:4px;align-items:center}
/* The main menu: big buttons, groups in boxes with a title, and a bottom row. */
#w.main{display:flex;flex-direction:column;padding:10px 10px 0}
.top{display:flex;gap:7px;margin-bottom:4px}.top div{flex:1;border:1px solid var(--line,#2a2a3a);border-radius:10px;padding:8px 2px 7px;text-align:center;font-size:11.5px;cursor:pointer}.top div:hover{background:var(--bg3,#1c1c27);border-color:var(--accent,#ff2d55)}
.top svg,.foot svg{width:16px;height:16px;fill:none;stroke:var(--accent,#ff2d55);stroke-width:1.4;stroke-linecap:round;stroke-linejoin:round}.top svg{display:block;margin:0 auto 5px}
.gh{font-weight:600;font-size:12.5px;margin:9px 3px 6px}.grp{background:var(--bg3,#1c1c27);border-radius:10px;padding:4px 0;margin-bottom:6px}.grp .mi{padding:5px 12px}.grp .mi:hover{background:color-mix(in srgb,var(--accent,#ff2d55) 16%,transparent)}
.main kbd{background:none;border:0;padding:0;font-size:11.5px}.ch{color:var(--dim,#8a8aa0);font-size:15px;line-height:1}
.nt{background:var(--accent,#ff2d55);color:#fff;border-radius:10px;margin-bottom:8px;font-weight:600}.nt svg,.nt:hover svg{stroke:#fff}.nt:hover{background:var(--accent,#ff2d55);filter:brightness(1.1)}.nt .dot{display:none}
.foot{position:sticky;bottom:0;margin:auto -10px 0;padding:7px 12px;display:flex;justify-content:space-between;background:var(--bg2,#14141c);border-top:1px solid var(--line,#2a2a3a)}.foot div{display:flex;gap:7px;align-items:center;padding:4px 8px;border-radius:7px;cursor:pointer;font-size:12.5px}.foot div:hover{background:var(--bg3,#1c1c27)}
.mi svg{width:15px;height:15px;flex:none;fill:none;stroke:var(--dim,#8a8aa0);stroke-width:1.4;stroke-linecap:round;stroke-linejoin:round;margin-right:10px;vertical-align:-3px}.mi:hover svg{stroke:var(--accent,#ff2d55)}
.mz button{background:var(--bg,#0d0d12);color:var(--fg,#e8e8f0);border:1px solid var(--line,#2a2a3a);border-radius:6px;min-width:24px;height:20px;cursor:pointer}
.mz button:hover{border-color:var(--accent,#ff2d55);color:var(--accent,#ff2d55)}
.mz b{min-width:42px;text-align:center;font-weight:500;cursor:pointer}.main .mz button{border-radius:50%;width:25px;height:25px;min-width:0;padding:0;font-size:15px;line-height:1;background:var(--bg,#0d0d12)}.main .mz svg{margin:0;width:13px;height:13px;vertical-align:-2px}.vb{width:1px;height:18px;background:var(--line,#2a2a3a);margin:0 6px}
.main .zm{padding:8px 12px}.main .zm:hover{background:none}.main .zm:hover>span svg{stroke:var(--dim,#8a8aa0)}
.grp .mi.open{background:color-mix(in srgb,var(--accent,#ff2d55) 16%,transparent)}
.sw{flex:none;width:30px;height:16px;border-radius:9px;background:var(--line,#2a2a3a);position:relative}.sw:after{content:"";position:absolute;top:2px;left:2px;width:12px;height:12px;border-radius:50%;background:#fff}.sw.on{background:var(--accent,#ff2d55)}.sw.on:after{left:16px}
.fly{border:1px solid var(--line,#2a2a3a)!important;border-right:0!important;animation:none!important;padding:8px 8px 4px!important}.fly .mi>span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.fly .gh{margin-top:6px}
</style><div id="w"></div><script>
(function () {
  var D = window.__init || { items: [], vars: {} }, send = function (o) { window.ipc.postMessage(JSON.stringify(o)); };
  var paint = function () { Object.keys(D.vars || {}).forEach(function (k) {
    var v = String(D.vars[k]);
    if (/^[a-z0-9_]+$/i.test(k) && /^(#[0-9a-f]{3,8}|rgba?\([0-9., %]+\))$/i.test(v)) document.documentElement.style.setProperty('--' + k, v);
  }); };
  paint();
  if (D.vars && D.vars.glide) document.documentElement.style.setProperty('--glide', 'glide .2s ease-out');
  var w = document.getElementById('w'), zl = null, IC = __IC__;
  if (D.vars && D.vars.drop) w.className = 'drop';
  var svg = function (n) {
    if (!IC[n]) return null;
    var g = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), p = document.createElementNS('http://www.w3.org/2000/svg', 'path');
    g.setAttribute('viewBox', '0 0 16 16'); p.setAttribute('d', IC[n]); g.appendChild(p); return g;
  };
  var main = !(D.vars && D.vars.drop), box = null;
  // fly: a list that opened beside the menu.
  var fly = !!(D.vars && D.vars.fly), wait = 0, openRow = null;
  if (main) w.className = fly ? 'main fly' : 'main';
  // Rows go straight into a dropdown; in the main menu they go into the box they belong to.
  var put = function (d, kind) {
    if (!main) { w.appendChild(d); return; }
    if (!box || box.className !== kind) { box = document.createElement('div'); box.className = kind; w.appendChild(box); }
    box.appendChild(d);
  };
  var draw = function () { (D.items || []).forEach(function (it, i) {
    var d = document.createElement('div'), ic;
    if (main && it.sep) { box = null; return; }
    if (it.h) { d.className = 'gh'; d.textContent = it.h; box = null; w.appendChild(d); return; }
    if (it.b || it.ft) {
      ic = svg(it.i); if (ic) d.appendChild(ic);
      d.appendChild(document.createTextNode(it.l)); d.title = it.t || '';
      d.onclick = function () { send({ k: 'pick', i: i, how: '' }); };
      put(d, it.b ? 'top' : 'foot'); return;
    }
    if (it.sep) { d.className = 'sep'; }
    else if (it.zoom) {
      d.className = 'mi zm'; d.style.cursor = 'default';
      var l = document.createElement('span'); l.textContent = 'Zoom'; ic = svg('find'); if (ic) l.insertBefore(ic, l.firstChild); d.appendChild(l);
      var z = document.createElement('span'); z.className = 'mz';
      var mk = function (t, a, title) { var b = document.createElement('button'); b.textContent = t; if (title) b.title = title; b.onclick = function (e) { e.stopPropagation(); send({ k: 'zoom', a: a }); }; z.appendChild(b); };
      mk('\u2212', 'zoom_out', 'Smaller');
      zl = document.createElement('b'); zl.title = 'Back to 100%'; zl.onclick = function () { send({ k: 'zoom', a: 'zoom_reset' }); }; zl.textContent = it.zoom + '%'; z.appendChild(zl);
      mk('+', 'zoom_in', 'Bigger');
      var bar = document.createElement('i'); bar.className = 'vb'; z.appendChild(bar);
      mk('', 'fullscreen', 'Full screen (F11)'); ic = svg('full'); if (ic) z.lastChild.appendChild(ic);
      d.appendChild(z);
    } else {
      d.className = 'mi'; d.onclick = function (e) { send({ k: 'pick', i: i, how: e.ctrlKey || e.metaKey ? 'tab' : '' }); };
      if (it.u !== undefined) {
        // A bookmark: icon first, middle-click for a new tab, right-click to edit.
        d.className = 'mi bk'; d.title = it.t || '';
        d.onauxclick = function (e) { if (e.button === 1) { e.preventDefault(); send({ k: 'pick', i: i, how: 'tab' }); } };
        d.oncontextmenu = function (e) { e.preventDefault(); send({ k: 'pick', i: i, how: 'edit' }); };
        var fb = function () { var f = document.createElement('i'); f.textContent = it.f || (it.l || '?').charAt(0).toUpperCase(); return f; };
        if (/^(https?:\/\/|data:image\/png;)/.test(it.u)) { var im = document.createElement('img'); im.onerror = function () { im.replaceWith(fb()); }; im.src = it.u; d.appendChild(im); } else d.appendChild(fb());
      }
      var more = main && /\s*\u203A$/.test(it.l || ''), s = document.createElement('span'); s.textContent = more ? it.l.replace(/\s*\u203A$/, '') : it.l || '';
      ic = svg(it.i); if (ic) s.insertBefore(ic, s.firstChild);
      if (/^#[0-9a-f]{6}$/i.test(it.c || '')) { var col = document.createElement('i'); col.style.cssText = 'display:inline-block;width:11px;height:11px;border-radius:4px;margin-right:13px;vertical-align:-1px;background:' + it.c; s.insertBefore(col, s.firstChild); }
      d.appendChild(s);
      if (it.d) { var dt = document.createElement('i'); dt.className = 'dot'; s.appendChild(dt); }
      if (it.k) { var kb = document.createElement('kbd'); kb.textContent = it.k; d.appendChild(kb); }
      if (it.sw !== undefined) { var sw = document.createElement('i'); sw.className = 'sw' + (it.sw ? ' on' : ''); d.appendChild(sw); }
      if (more && !fly) {
        // Opens beside the menu, on a click or when the mouse rests on it.
        var show = function () { clearTimeout(wait); if (openRow === d) return; if (openRow) openRow.classList.remove('open'); openRow = d; d.classList.add('open'); send({ k: 'sub', i: i, y: d.getBoundingClientRect().top }); };
        d.onclick = show; d.onmouseenter = function () { clearTimeout(wait); wait = setTimeout(show, openRow ? 120 : 200); };
      } else if (main && !fly) d.onmouseenter = function () { clearTimeout(wait); wait = setTimeout(function () { if (!openRow) return; openRow.classList.remove('open'); openRow = null; send({ k: 'sub', i: -1 }); }, 250); };
      if (more) { var ch = document.createElement('i'); ch.className = 'ch'; ch.style.fontStyle = 'normal'; ch.textContent = '\u203A'; d.appendChild(ch); }
    }
    if (it.n) { d.className = 'mi nt'; box = null; w.appendChild(d); return; }
    put(d, 'grp');
  }); if (fly) w.style.height = 'auto', send({ k: 'h', h: Math.ceil(w.getBoundingClientRect().height) }), w.style.height = ''; };
  draw();
  if (window.requestAnimationFrame) requestAnimationFrame(function () { requestAnimationFrame(function () { setTimeout(function () { send({ k: 'up' }); }, 20); }); });
  w.addEventListener('mouseleave', function () { clearTimeout(wait); });
  window.__load = function (d) { D = d; box = null; zl = null; w.textContent = ''; w.scrollTop = 0; w.style.height = 'auto'; paint(); draw(); w.style.height = ''; };
  window.__zoom = function (p) { if (zl) zl.textContent = p + '%'; };
  window.addEventListener('keydown', function (e) { if (e.key === 'Escape') send({ k: 'close' }); }, true);
})();
</script>"#;

/// The floating tab. Its data is plain text, never markup.
#[cfg(not(target_os = "linux"))]
const GHOST_HTML: &str = r#"<!DOCTYPE html><html><head><meta charset="utf-8"><style>
html,body{margin:0;height:100%;overflow:hidden}
body{display:flex;align-items:center;gap:8px;box-sizing:border-box;padding:0 12px;font:13px 'Segoe UI',system-ui,sans-serif;background:var(--bg3,#1c1c27);color:var(--fg,#e8e8f0);border:1px solid var(--accent,#ff2d55);border-top-width:3px;user-select:none}
img{width:16px;height:16px;flex:none}span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap;flex:1}
b{background:var(--accent,#ff2d55);color:#000;border-radius:9px;padding:1px 7px;font-size:12px}
</style></head><body><script>
var D = __D__, L = D.look || {};
['bg3', 'fg', 'accent'].forEach(function (k) { if (/^#[0-9a-f]{6}$/i.test(L[k] || '')) document.documentElement.style.setProperty('--' + k, L[k]); });
if (/^(https?:\/\/|data:image\/png;)/.test(D.icon || '')) { var i = document.createElement('img'); i.onerror = function () { i.remove(); }; i.src = D.icon; document.body.appendChild(i); }
var s = document.createElement('span'); s.textContent = D.title || 'Tab'; document.body.appendChild(s);
if (D.n > 1) { var b = document.createElement('b'); b.textContent = D.n + ' tabs'; document.body.appendChild(b); }
</script></body></html>"#;

/// The small "new version" note over the bottom right corner of the page.
const TOAST_HTML: &str = r#"<!doctype html><meta charset="utf-8"><style>
html,body{margin:0;height:100%;overflow:hidden;background:var(--bg2,#14141c);color:var(--fg,#e8e8f0);font:13px "Segoe UI",system-ui,sans-serif;user-select:none}
#t{height:100%;box-sizing:border-box;border:1px solid var(--line,#2a2a3a);border-left:4px solid var(--accent,#ff2d55);padding:12px 14px}
b,small{display:block;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}b{font-size:14px;margin-bottom:3px}small{color:var(--dim,#8a8aa0);font-size:12px}
div.r{display:flex;gap:8px;margin-top:10px}
#w{display:flex;justify-content:space-between;gap:8px;color:var(--dim,#8a8aa0);font-size:11px;margin-bottom:5px}#off{cursor:pointer;text-decoration:underline}#off:hover{color:var(--fg,#e8e8f0)}
button{background:var(--bg,#0d0d12);color:var(--fg,#e8e8f0);border:1px solid var(--line,#2a2a3a);border-radius:8px;padding:6px 14px;cursor:pointer;font:inherit}
button.p{background:var(--accent,#ff2d55);border-color:transparent;color:var(--on,#000);font-weight:700}
</style><div id="t"><div id="w"><span>Bumpyerion alert</span><span id="off">Turn this off</span></div><b id="h"></b><small id="s"></small><div class="r"><button class="p" id="go"></button><button id="no">Later</button></div></div>
<script>
(function () {
  var D = window.__init || {}, L = D.look || {}, send = function (a) { window.ipc.postMessage(a); }, $ = function (i) { return document.getElementById(i); };
  ['bg', 'bg2', 'line', 'fg', 'dim', 'accent'].forEach(function (k) { if (/^#[0-9a-f]{6}$/i.test(L[k] || '')) document.documentElement.style.setProperty('--' + k, L[k]); });
  if (L.accent) { var c = [1, 3, 5].map(function (i) { return parseInt(L.accent.substr(i, 2), 16); }); document.documentElement.style.setProperty('--on', c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11 > 110 ? '#000' : '#fff'); }
  $('h').textContent = D.title; $('s').textContent = D.text; $('go').textContent = D.go; $('no').textContent = D.no;
  $('go').onclick = function () { send('go'); }; $('no').onclick = function () { send('no'); };
  if (D.kind === 'popup') setTimeout(function () { send('no'); }, 10000);
  if (D.kind) $('off').onclick = function () { send('off'); }; else $('off').remove();
})();
</script>"#;

/// Junk tabs: a page may open its own site, the link you clicked, or a sign-in. Any other site is stopped
/// and asked about. The page must not notice: many keep a layer over the video until their ad has opened.
const JUNK_SCRIPT: &str = r#"
(function () {
  if (window.__ferJunk) return;
  try { Object.defineProperty(window, '__ferJunk', { value: true }); } catch (e) { return; }
  var POPOK = __POPOK__, realOpen = window.open, clicked = null, last = null;
  var tell = function (m) { try { if (window.ipc) window.ipc.postMessage(JSON.stringify(m)); } catch (e) {} };
  // Boxes can't talk to the app: they pass it on to the page around them.
  var ask = function (u) { if (window.top === window) tell({ k: 'junk_tab', url: u }); else window.top.postMessage({ __ferJunkTab: u }, '*'); };
  if (window.top === window) window.addEventListener('message', function (e) {
    var u = e.data && typeof e.data === 'object' && e.data.__ferJunkTab;
    if (typeof u === 'string') { e.stopImmediatePropagation(); if (/^https?:/.test(u) && u.length < 4000) tell({ k: 'junk_tab', url: u }); }
  });
  var siteOf = function (h) { var p = h.replace(/\.$/, '').split('.'), n = p.length; return p.slice(n > 2 && p[n - 1].length === 2 && p[n - 2].length < 4 ? -3 : -2).join('.'); };
  // The site in the address bar.
  var own = function () {
    try { return window.top.location.hostname; } catch (e) {}
    try { var a = location.ancestorOrigins; return new URL(a[a.length - 1]).hostname; } catch (e) { return location.hostname; }
  };
  // The codes ad networks put in a paid click (the app looks closer, see ads.rs).
  var paid = function (u) {
    var sure = 0, all = 0;
    u.searchParams.forEach(function (v, k) {
      k = k.toLowerCase().replace(/[^a-z0-9]/g, ''); if (!v) return;
      if (/^(costcp[cm]|cpccost|(ad)?zoneid|placementid|subidshort|bannerid)$/.test(k)) { sure++; all++; } else if (/^(pub(lisher)?id|campaignid|subid|clickid|creativeid|cost)$/.test(k)) all++;
    });
    return sure > 0 && all > 1;
  };
  // The address when it is junk, else null.
  var junk = function (u) {
    try { u = new URL(u, document.baseURI); } catch (e) { return null; }
    if (!/^https?:$/.test(u.protocol)) return null;
    var from = own();
    if (POPOK.indexOf(from.replace(/^www\./, '')) >= 0) return null;
    if ([siteOf(from), siteOf(location.hostname)].indexOf(siteOf(u.hostname)) >= 0) return null;
    if (paid(u)) return u.href; // whatever you clicked, this is a paid ad
    if (clicked && Date.now() - clicked.t < 3000 && siteOf(clicked.h) === siteOf(u.hostname)) return null;
    if (/(^|[.\/_-])(log-?in|sign-?in|sso|openid|oauth2?|authorize|auth|accounts?|paypal|checkout)([.\/_]|$)/i.test(u.hostname + u.pathname)) return null;
    return u.href;
  };
  var newTab = function (a) { return a && a.href && a.target && !/^_(self|top|parent)$/i.test(a.target) && !a.hasAttribute('download'); };
  // Nothing to see in it: a layer that is only there to catch clicks.
  var seeThrough = function (el) {
    if (!el || !el.isConnected || /^(HTML|BODY|VIDEO|CANVAS|IFRAME|BUTTON|INPUT)$/.test(el.tagName) || el.textContent.trim() || el.querySelector('img,svg,video,canvas,iframe,button,input')) return false;
    var c = getComputedStyle(el);
    return +c.opacity < 0.1 || c.backgroundImage === 'none' && /^(transparent|rgba\(.*, 0(\.0\d*)?\))$/.test(c.backgroundColor);
  };
  var over = function (x, y, what) { return document.elementsFromPoint(x, y).some(function (e) { return what.test(e.tagName); }); };
  var away = function (el) { el.style.setProperty('pointer-events', 'none', 'important'); };
  // An ad was stopped: take away the layer it came from when a box is under it. Over a plain video it can be the player's own.
  var clear = function () { if (last && Date.now() - last.t < 1000 && seeThrough(last.el) && over(last.x, last.y, /^IFRAME$/)) away(last.el); };
  // Some pages change a link at the moment you press it.
  var first = null, same = function (a, b) { try { return siteOf(new URL(a).hostname) === siteOf(new URL(b).hostname); } catch (e) { return true; } };
  window.addEventListener('pointerdown', function (e) { var a = e.isTrusted && e.target.closest && e.target.closest('a[href]'); first = a ? { a: a, h: a.href } : null; }, true);
  ['pointerdown', 'click'].forEach(function (k) {
    window.addEventListener(k, function (e) { if (e.isTrusted) last = { el: e.target, x: e.clientX, y: e.clientY, t: Date.now() }; }, true);
  });
  // Looks like a window that opened, so the page is happy and lets go of the clicks.
  var fake = function () {
    var no = function () {}, w = { closed: false, opener: null, name: '', focus: no, blur: no, postMessage: no, moveTo: no, resizeTo: no, addEventListener: no, removeEventListener: no };
    w.close = function () { w.closed = true; };
    w.location = { href: 'about:blank', replace: no, assign: no, reload: no };
    w.document = { write: no, writeln: no, open: no, close: no };
    w.window = w.self = w;
    return w;
  };
  window.open = function (u) {
    if (navigator.userActivation && !navigator.userActivation.isActive) { tell({ k: 'popup_blocked' }); return null; }
    var bad = u && junk(String(u));
    if (bad) { ask(bad); clear(); return fake(); }
    return realOpen.apply(this, arguments);
  };
  // A new frame has a window.open of its own: give it this one.
  ['contentWindow', 'contentDocument'].forEach(function (k) {
    var d = Object.getOwnPropertyDescriptor(HTMLIFrameElement.prototype, k);
    if (d && d.get) Object.defineProperty(HTMLIFrameElement.prototype, k, { configurable: true, enumerable: d.enumerable, get: function () {
      var v = d.get.call(this);
      try { var w = v && (v.defaultView || v); if (w && !w.__ferJunk && w.open !== window.open) w.open = window.open; } catch (e) {} // another site's frame
      return v;
    } });
  });
  // A link that is not on the page can be "clicked" by a script too.
  var realClick = HTMLElement.prototype.click;
  HTMLAnchorElement.prototype.click = function () {
    var bad = !this.isConnected && newTab(this) && junk(this.href);
    if (bad) { ask(bad); clear(); return; }
    return realClick.call(this);
  };
  HTMLAnchorElement.prototype.dispatchEvent = function (e) {
    var bad = e && e.type === 'click' && !this.isConnected && newTab(this) && junk(this.href);
    if (bad) { ask(bad); clear(); return true; }
    return EventTarget.prototype.dispatchEvent.call(this, e);
  };
  // A form can open a tab too.
  var send = HTMLFormElement.prototype.submit;
  HTMLFormElement.prototype.submit = function () {
    var bad = this.target && !/^_(self|top|parent)$/i.test(this.target) && !document.getElementsByName(this.target).length && junk(this.action);
    if (bad) { ask(bad); clear(); return; }
    return send.call(this);
  };
  window.addEventListener('click', function (e) {
    var a = e.target && e.target.closest ? e.target.closest('a[href]') : null;
    if (!a) return;
    if (e.isTrusted && first && first.a === a && a.href !== first.h && !same(a.href, first.h) && /^https?:/.test(first.h)) { clicked = null; if (junk(a.href)) a.href = first.h; }
    var r = a.getBoundingClientRect();
    var cover = r.width * r.height > innerWidth * innerHeight * 0.6 || e.isTrusted && seeThrough(a) && over(e.clientX, e.clientY, /^(IFRAME|VIDEO)$/);
    if (e.isTrusted && !cover) { clicked = { t: Date.now(), h: a.hostname }; return; } // you picked this link
    var bad = newTab(a) && junk(a.href);
    // The page still gets the click, so it can take the layer away itself.
    if (bad) { e.preventDefault(); ask(bad); if (cover) away(a); }
  }, true);
})();
"#;

/// Runs in every page and every box in it: no videos that start by themselves. Boxes only know the site in the address bar from `ancestorOrigins`.
const VIDEO_SCRIPT: &str = r#"
(function () {
  if (window.__ferVid) return;
  try { Object.defineProperty(window, '__ferVid', { value: true }); } catch (e) { return; }
  var AUTO = '__AUTO__', FREE = __FREE__;
  var top_ = location.hostname;
  try { top_ = window.top.location.hostname; } catch (e) { try { var ao = location.ancestorOrigins; top_ = new URL(ao[ao.length - 1]).hostname; } catch (x) {} }
  top_ = top_.replace(/^www\./, '');
  var free = FREE.some(function (h) { return top_ === h || top_.slice(-h.length - 1) === '.' + h; });
  if (AUTO !== 'all' && !free) {
    // "sound": only the ones you would hear. Any click or key on the page counts as a yes.
    var used = function () { return !navigator.userActivation || navigator.userActivation.hasBeenActive; };
    var stop = function (v) { return !used() && (AUTO === 'none' || !v.muted && v.volume > 0); };
    var play = HTMLMediaElement.prototype.play;
    HTMLMediaElement.prototype.play = function () {
      if (stop(this)) return Promise.reject(new DOMException('Bumpyerion waits until you press play', 'NotAllowedError'));
      return play.apply(this, arguments);
    };
    ['play', 'volumechange'].forEach(function (k) {
      document.addEventListener(k, function (e) { if (e.target instanceof HTMLMediaElement && !e.target.paused && stop(e.target)) e.target.pause(); }, true);
    });
  }
})();
"#;
/// Sites made for watching or listening: they may start by themselves.
const PLAYERS: [&str; 16] = ["youtube.com", "music.youtube.com", "twitch.tv", "netflix.com", "disneyplus.com", "primevideo.com", "hulu.com", "max.com", "crunchyroll.com", "spotify.com", "soundcloud.com", "tiktok.com", "kick.com", "vimeo.com", "paramountplus.com", "plex.tv"];

const TAB_SCRIPT: &str = r#"
(function () {
  if (window.top !== window) return;
  var send = function (o) { try { window.ipc.postMessage(JSON.stringify(o)); } catch (e) {} };
  var CFG = { gpc: __GPC__, popups: __POPUPS__, side: __SIDE__, pwgen: __PWGEN__, steam: __STEAM__, ctx: __CTX__, swipe: __SWIPE__ };
  window.__ferKeys = __KEYS__;
  // Dark look for this page (invert, keeping pictures and video natural).
  window.__ferDark = function (on) {
    var el = document.getElementById('__fer_dark');
    if (on === undefined) on = !el;
    if (!on) { if (el) el.remove(); return false; }
    if (!el) {
      el = document.createElement('style'); el.id = '__fer_dark';
      el.textContent = 'html{filter:invert(1) hue-rotate(180deg)!important;background:#fff}' +
        'img,video,picture,canvas,iframe,svg image{filter:invert(1) hue-rotate(180deg)!important}';
      (document.head || document.documentElement).appendChild(el);
    }
    return true;
  };
  // Reader mode: clean text and large pictures from the main article, built from text only.
  window.__ferReader = function () {
    var old = document.getElementById('__fer_reader');
    if (old) { old.remove(); document.documentElement.style.overflow = ''; return; }
    var best = null, bestLen = 0, cands = document.querySelectorAll('article,main,[role=main],section,div');
    for (var i = 0; i < cands.length && i < 3000; i++) {
      var ps = cands[i].querySelectorAll(':scope > p, :scope > div > p'), len = 0;
      for (var j = 0; j < ps.length; j++) len += ps[j].textContent.length;
      if (len > bestLen) { bestLen = len; best = cands[i]; }
    }
    if (!best || bestLen < 200) { send({ k: 'reader_fail' }); return; }
    var box = document.createElement('div'); box.id = '__fer_reader';
    box.style.cssText = 'position:fixed;inset:0;z-index:2147483646;overflow:auto;background:#fbfaf6;color:#222;';
    var col = document.createElement('div');
    col.style.cssText = 'max-width:680px;margin:0 auto;padding:48px 24px 96px;font:19px/1.75 Georgia,serif;';
    var h = document.createElement('h1'); h.textContent = document.title;
    h.style.cssText = 'font:700 32px/1.25 Georgia,serif;margin:0 0 28px;'; col.appendChild(h);
    var els = best.querySelectorAll('h1,h2,h3,p,blockquote,li,pre,img'), added = 0;
    for (var n = 0; n < els.length && added < 600; n++) {
      var el = els[n];
      if (el.closest('nav,aside,footer,form,header,button,[role=navigation]')) continue;
      var tag = el.tagName.toLowerCase(), node = null;
      if (tag === 'img') {
        var src = el.currentSrc || el.src;
        if ((el.naturalWidth || 0) < 300 || !/^(https?:|data:image)/.test(src || '')) continue;
        node = document.createElement('img'); node.src = src; node.style.cssText = 'max-width:100%;height:auto;margin:16px 0;border-radius:6px;';
      } else {
        var t = (el.textContent || '').replace(/\s+/g, ' ').trim();
        if (t.length < 2) continue;
        node = document.createElement(tag === 'li' ? 'p' : tag === 'h1' ? 'h2' : tag);
        node.textContent = (tag === 'li' ? '\u2022 ' : '') + t;
        if (tag[0] === 'h') node.style.cssText = 'font:700 24px/1.3 Georgia,serif;margin:28px 0 8px;';
        else if (tag === 'blockquote') node.style.cssText = 'border-left:4px solid #bbb;margin:16px 0;padding-left:16px;color:#444;';
        else if (tag === 'pre') node.style.cssText = 'white-space:pre-wrap;font:14px/1.5 monospace;background:#eee;padding:12px;border-radius:6px;';
        else node.style.cssText = 'margin:0 0 16px;';
      }
      col.appendChild(node); added++;
    }
    var x = document.createElement('button'); x.textContent = 'Close reader (Esc)';
    x.style.cssText = 'position:fixed;top:12px;right:16px;padding:8px 14px;border:0;border-radius:8px;background:#222;color:#fff;font:600 13px system-ui;cursor:pointer;';
    var close = function () { box.remove(); document.documentElement.style.overflow = ''; document.removeEventListener('keydown', esc, true); };
    var esc = function (ev) { if (ev.key === 'Escape') close(); };
    x.onclick = close; document.addEventListener('keydown', esc, true);
    box.appendChild(col); box.appendChild(x); document.documentElement.appendChild(box);
    document.documentElement.style.overflow = 'hidden';
  };
  // Tab mute (by muting the page's own audio and video) and a "playing sound" report.
  var muted = false, lastAud = null;
  var applyMute = function () {
    [].forEach.call(document.querySelectorAll('video,audio'), function (v) {
      if (muted) { if (!v.muted) { v.__ferM = true; v.muted = true; } }
      else if (v.__ferM) { v.muted = false; v.__ferM = false; }
    });
  };
  window.__ferMute = function (m) { muted = !!m; applyMute(); };
  // Per-tab volume: scales what the page asks for. Nothing is patched until you use the slider.
  var volF = 1, volD = null, volB = new WeakMap(), mediaP = HTMLMediaElement.prototype;
  var volApply = function (v) { v.volume = v.volume; };
  window.__ferVol = function (f) {
    volF = Math.min(1, Math.max(0, +f || 0));
    if (!volD) {
      if (volF === 1) return;
      volD = Object.getOwnPropertyDescriptor(mediaP, 'volume');
      Object.defineProperty(mediaP, 'volume', { configurable: true, enumerable: true,
        get: function () { return volB.has(this) ? volB.get(this) : volD.get.call(this); },
        set: function (x) { volD.set.call(this, x * volF); volB.set(this, +x); } });
      var play = mediaP.play;
      mediaP.play = function () { volApply(this); return play.apply(this, arguments); };
      document.addEventListener('play', function (e) { if (e.target instanceof HTMLMediaElement) volApply(e.target); }, true);
      // The player's own slider changes the real volume directly.
      document.addEventListener('volumechange', function (e) {
        var v = e.target, real = volD.get.call(v);
        if (Math.abs(real - v.volume * volF) > 0.01) v.volume = real;
      }, true);
    }
    [].forEach.call(document.querySelectorAll('video,audio'), volApply);
  };
  window.__ferMem = function () {
    var m = window.performance && performance.memory;
    if (m) send({ k: 'mem', mb: Math.round(m.usedJSHeapSize / 1048576) });
  };
  setInterval(function () {
    if (muted) applyMute();
    var on = false, vs = document.querySelectorAll('video,audio');
    for (var i = 0; i < vs.length; i++) {
      var v = vs[i];
      if (!v.paused && !v.ended && v.readyState > 2 && v.volume > 0 && (!v.muted || v.__ferM)) { on = true; break; }
    }
    if (on !== lastAud) { lastAud = on; send({ k: 'audio', on: on }); }
  }, 1000);
  // Speed Dial (the start page asks for its tiles).
  if (location.href === 'about:blank' || document.title === 'Corner') { /* requested by the page itself */ }
  var lastClick = 0;
  document.addEventListener('pointerdown', function () {
    var n = Date.now(); if (n - lastClick > 300) { lastClick = n; send({ k: 'page_click' }); }
  }, true);
  if (/^(https?|file):$/.test(location.protocol)) send({ k: 'shown' });
  if (CFG.gpc) {
    try {
      Object.defineProperty(navigator, 'globalPrivacyControl', { value: true });
      Object.defineProperty(navigator, 'doNotTrack', { value: '1' });
    } catch (e) {}
  }
  // Boxes inside the page (video players, ads) that could not load. The app knows why.
  var boxCovers = [];
  var coverBox = function (f, kind, host, url) {
    var r = f.getBoundingClientRect(), cs = getComputedStyle(f);
    var old = [f.style.getPropertyValue('display'), f.style.getPropertyPriority('display')];
    var c = document.createElement('div'), sh = c.attachShadow({ mode: 'closed' });
    var css = function (el, o) { for (var k in o) el.style.setProperty(k, o[k], 'important'); return el; };
    css(c, { display: 'block', 'box-sizing': 'border-box', position: cs.position === 'static' ? 'relative' : cs.position, width: r.width + 'px', height: r.height + 'px', 'max-width': '100%', margin: cs.margin, 'z-index': cs.zIndex });
    if (/absolute|fixed/.test(cs.position)) css(c, { top: cs.top, left: cs.left });
    var el = function (t, o, text) { var e = css(document.createElement(t), o); if (text) e.textContent = text; return e; };
    var box = el('div', { width: '100%', height: '100%', 'box-sizing': 'border-box', display: 'flex', 'flex-direction': 'column', 'align-items': 'center', 'justify-content': 'center', gap: '8px', padding: '12px', overflow: 'hidden', background: '#14141c', color: '#e8e8f0', font: '14px "Segoe UI",system-ui,sans-serif', 'text-align': 'center', border: '1px solid #2a2a3a', 'border-radius': '8px' });
    box.append(el('b', { 'font-size': '16px' }, { ads: "Bumpyerion's ad blocker stopped this box", refused: 'This box could not be shown here' }[kind] || 'This box did not load'));
    box.append(el('span', { color: '#8a8aa0', 'overflow-wrap': 'anywhere' }, { ads: host + ' is on the ad list. Allow it only if you trust it.', refused: host + ' did not allow it, or sent something else.' }[kind] || host + ' did not answer.'));
    var row = el('div', { display: 'flex', gap: '8px', 'flex-wrap': 'wrap', 'justify-content': 'center' });
    var btn = function (t, main, fn) {
      var b = el('button', { background: main ? '#ff2d55' : '#0d0d12', color: main ? '#000' : '#e8e8f0', border: '1px solid ' + (main ? '#ff2d55' : '#2a2a3a'), 'border-radius': '8px', padding: '7px 14px', cursor: 'pointer', font: 'inherit' }, t);
      b.addEventListener('click', function (e) { e.stopPropagation(); if (e.isTrusted) fn(); }); row.append(b);
    };
    var me = { f: f, host: host, again: function () {
      c.remove(); f.style.removeProperty('display'); if (old[0]) f.style.setProperty('display', old[0], old[1]);
      boxCovers.splice(boxCovers.indexOf(me), 1); boxAsked.delete(f);
      try { f.contentWindow.location.replace(url); } catch (e) { f.src = url; } // no extra step for the back button
    } };
    if (kind === 'ads') btn('Allow ' + host, true, function () { send({ k: 'box_allow', url: 'https://' + host + '/' }); });
    btn('Try again', kind !== 'ads', me.again);
    if (kind !== 'ads') btn('Open in a new tab', false, function () { send({ k: 'open_bg', url: url }); });
    box.append(row); sh.append(box);
    f.parentNode.insertBefore(c, f); css(f, { display: 'none' }); boxCovers.push(me);
  };
  window.__ferBox = function (url, kind, host) {
    [].forEach.call(document.querySelectorAll('iframe'), function (f) {
      if (f.src !== url || boxCovers.some(function (b) { return b.f === f; })) return;
      var r = f.getBoundingClientRect(), a = f.getAttribute('allow') || '';
      var player = r.width >= 320 && r.height >= 180 && r.width / r.height < 3 && (f.allowFullscreen || /fullscreen|encrypted|autoplay/.test(a));
      if (player) coverBox(f, kind, host, url);
      else if (kind === 'ads') f.style.setProperty('visibility', 'hidden', 'important'); // an ad: no ugly white square
    });
  };
  window.__ferBoxAgain = function (host) { boxCovers.slice().forEach(function (b) { if (b.host === host) b.again(); }); };
  // Ask once about every box. Not every engine tells when a box failed.
  var boxAsked = new WeakMap();
  setInterval(function () {
    [].forEach.call(document.getElementsByTagName('iframe'), function (f) {
      if (/^https?:/.test(f.src) && boxAsked.get(f) !== f.src) { boxAsked.set(f, f.src); send({ k: 'box', url: f.src }); }
    });
  }, 700);
  // Hide cookie consent banners (optional, Settings).
  if (__COOKIES__) {
    var BAN = ['#onetrust-consent-sdk', '#onetrust-banner-sdk', '#CybotCookiebotDialog', '#CybotCookiebotDialogBodyUnderlay', '.fc-consent-root', '#didomi-host', '#didomi-popup', '.didomi-popup-backdrop', '#usercentrics-root', '#cookie-law-info-bar', '.cli-modal-backdrop', '.cc-window', '.cc-banner', '#qc-cmp2-container', '[id^="sp_message_container"]', '.osano-cm-window', '.osano-cm-dialog', '.cky-consent-container', '.cky-overlay', '#cmpbox', '#cmpwrapper', '.truste_overlay', '.truste_box_overlay', '#truste-consent-track', '#cookiebanner', '#cookie-banner', '#cookie-notice', '#cookieNotice', '.cookie-banner', '.cookie-notice', '#gdpr-cookie-message', '.gdpr-cookie-notice', '#cookie-consent', '.cookie-consent', '#consent-banner', '.consent-banner', '#CookieConsent', '#cookieconsent', '#tarteaucitronRoot', '#hs-eu-cookie-confirmation', '#iubenda-cs-banner', '.iubenda-cs-container', '#cmp-container-id', '.ot-sdk-container', '#onetrust-pc-sdk', '.evidon-banner', '#_evidon_banner'];
    var banSel = BAN.join(',');
    try {
      var bst = document.createElement('style'); bst.setAttribute('data-ferrox', 'cookies');
      bst.textContent = banSel + '{display:none !important;visibility:hidden !important}';
      (document.head || document.documentElement).appendChild(bst);
    } catch (e) {}
    var banTries = 0;
    var banFix = function () {
      var found = false;
      try { found = !!document.querySelector(banSel); } catch (e) {}
      if (found) {
        // Banners often lock the page from scrolling; give scrolling back.
        [document.documentElement, document.body].forEach(function (el) {
          if (el && /hidden|clip/.test(getComputedStyle(el).overflow)) el.style.setProperty('overflow', 'auto', 'important');
        });
      }
      if (++banTries >= 16) clearInterval(banT);
    };
    var banT = setInterval(banFix, 500);
  }
  // Mouse gestures: hold the right button and swipe. Not when the page uses that button itself, or on a drawing (maps, games).
  var swipe = null, swiped = 0, held = null, sign = null;
  if (CFG.swipe) {
    var WAYS = { L: ['back', '\u2190 Back'], R: ['forward', '\u2192 Forward'], U: ['reload', '\u2191 Reload'], D: ['newtab', '\u2193 New tab'], DR: ['close', '\u21b3 Close tab'] };
    var signOff = function () { if (sign) { sign.remove(); sign = null; } };
    window.addEventListener('mousedown', function (e) {
      swipe = e.button === 2 && e.isTrusted && !e.defaultPrevented && !e.shiftKey && !/^(CANVAS|IFRAME|EMBED|OBJECT)$/.test(e.target.tagName) ? { x: e.clientX, y: e.clientY, p: '' } : null;
    });
    window.addEventListener('mousemove', function (e) {
      if (!swipe || !e.isTrusted) return;
      if (!(e.buttons & 2)) { swipe = null; signOff(); return; }
      var dx = e.clientX - swipe.x, dy = e.clientY - swipe.y;
      if (Math.max(Math.abs(dx), Math.abs(dy)) < 36) return;
      var d = Math.abs(dx) > Math.abs(dy) ? dx > 0 ? 'R' : 'L' : dy > 0 ? 'D' : 'U', w;
      if (swipe.p.slice(-1) !== d) swipe.p += d;
      swipe.x = e.clientX; swipe.y = e.clientY; w = WAYS[swipe.p];
      if (!sign) {
        sign = document.createElement('div'); sign.style.cssText = 'all:initial;position:fixed;left:50%;top:50%;transform:translate(-50%,-50%);z-index:2147483647;pointer-events:none;background:#14141ce6;color:#fff;font:600 20px system-ui,sans-serif;padding:14px 24px;border-radius:12px';
        document.documentElement.appendChild(sign);
      }
      sign.textContent = w ? w[1] : '\u2715';
    }, true);
    window.addEventListener('mouseup', function (e) {
      if (e.button !== 2 || !e.isTrusted) return;
      var s = swipe, h = held; swipe = held = null; signOff();
      if (s && s.p) { swiped = Date.now(); e.preventDefault(); e.stopImmediatePropagation(); if (WAYS[s.p]) send({ k: 'swipe', d: WAYS[s.p][0] }); } else if (h) send(h);
    }, true);
    window.addEventListener('contextmenu', function (e) { if (swipe && swipe.p || Date.now() - swiped < 400) { e.preventDefault(); e.stopImmediatePropagation(); } }, true);
  }
  // Right-click: Bumpyerion's own menu, unless the page has one, or in text boxes (the usual one can fix spelling
  // there), or with Shift.
  if (CFG.ctx) window.addEventListener('contextmenu', function (e) {
    if (e.defaultPrevented || e.shiftKey || !e.isTrusted) return;
    var t = e.composedPath()[0] || e.target; if (t.nodeType !== 1) t = t.parentElement;
    if (!t || t.isContentEditable || /^(INPUT|TEXTAREA|SELECT|VIDEO|AUDIO|CANVAS|IFRAME|EMBED|OBJECT)$/.test(t.tagName)) return;
    var a = t.closest('a[href]'), im = t.tagName === 'IMG' ? t : null;
    e.preventDefault();
    var m = { k: 'ctx', x: e.clientX, y: e.clientY, link: a ? a.href : '', img: im ? im.currentSrc || im.src : '', sel: String(window.getSelection() || '').trim().slice(0, 2000) };
    if (swipe) held = m; else send(m); // Linux asks for the menu when the button goes down: wait for the swipe
  });
  window.__ferPic = function (url, copy) {
    // With the page's own login first. If the page may not read it, the app gets it.
    fetch(url).then(function (r) { if (!r.ok) throw 0; return r.blob(); }).then(function (b) {
      if (copy) { var f = new FileReader(); f.onload = function () { send({ k: 'pic_data', d: f.result }); }; f.readAsDataURL(b); return; }
      var a = document.createElement('a'), n = '';
      try { n = decodeURIComponent(new URL(url).pathname.split('/').pop()); } catch (e) {}
      if (!/\.[a-z0-9]{2,5}$/i.test(n)) n = (n || 'picture').slice(0, 60) + '.' + ((b.type.split('/')[1] || 'png').replace('jpeg', 'jpg').replace(/[^a-z0-9].*$/, ''));
      a.href = URL.createObjectURL(b); a.download = n; a.style.display = 'none'; document.body.appendChild(a); a.click(); a.remove(); setTimeout(function () { URL.revokeObjectURL(a.href); }, 60000);
    }).catch(function () { send({ k: 'pic', url: url }); });
  };
  // Ctrl+click on a link opens it in a background tab.
  document.addEventListener('click', function (e) {
    if (!(e.ctrlKey || e.metaKey) || e.shiftKey || e.altKey || e.button !== 0) return;
    var a = e.target && e.target.closest ? e.target.closest('a[href]') : null;
    if (!a || !/^https?:/i.test(a.href)) return;
    e.preventDefault(); e.stopPropagation(); send({ k: 'open_bg', url: a.href });
  }, true);
  // Find in page: counts matches, highlights them all, optional match case.
  var fnd = { q: '', mc: false, marks: [], cur: -1 };
  var fndStyle = function () {
    if (document.getElementById('__ferfs')) return;
    var st = document.createElement('style'); st.id = '__ferfs';
    st.textContent = 'mark.__ferm{background:#ffe14d !important;color:#000 !important;border-radius:2px}mark.__ferm.__fercur{background:#ff8c1a !important}mark.__ferm.__ferhide{background:transparent !important;color:inherit !important}';
    (document.head || document.documentElement).appendChild(st);
  };
  var fndClear = function () {
    fnd.marks.forEach(function (m) {
      var p = m.parentNode; if (!p) return;
      while (m.firstChild) p.insertBefore(m.firstChild, m);
      p.removeChild(m); p.normalize();
    });
    fnd.marks = []; fnd.cur = -1; fnd.q = '';
  };
  window.__ferFindClear = function () { fndClear(); };
  window.__ferFind = function (q, mc, all, step) {
    try {
      fndStyle();
      if (q !== fnd.q || mc !== fnd.mc) {
        fndClear(); fnd.q = q; fnd.mc = mc;
        var needle = mc ? q : q.toLowerCase();
        var w = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT, {
          acceptNode: function (n) {
            var p = n.parentNode; if (!p || !n.nodeValue || !n.nodeValue.trim()) return NodeFilter.FILTER_REJECT;
            var t = p.nodeName; if (/^(SCRIPT|STYLE|NOSCRIPT|TEXTAREA|INPUT|SELECT|OPTION)$/.test(t) || p.closest('mark.__ferm')) return NodeFilter.FILTER_REJECT;
            return NodeFilter.FILTER_ACCEPT;
          }
        });
        var nodes = [], n; while ((n = w.nextNode()) && nodes.length < 20000) nodes.push(n);
        for (var i = 0; i < nodes.length && fnd.marks.length < 2000; i++) {
          var node = nodes[i], text = node.nodeValue, hay = mc ? text : text.toLowerCase(), from = 0, at, pieces = [];
          while ((at = hay.indexOf(needle, from)) !== -1 && fnd.marks.length + pieces.length < 2000) { pieces.push(at); from = at + needle.length; }
          for (var j = pieces.length - 1; j >= 0; j--) {
            var r = node.splitText(pieces[j]); r.splitText(needle.length);
            var mk = document.createElement('mark'); mk.className = '__ferm';
            r.parentNode.insertBefore(mk, r); mk.appendChild(r); fnd.marks.unshift(mk);
          }
        }
        fnd.marks.sort(function (a, b) { return (a.compareDocumentPosition(b) & 4) ? -1 : 1; });
        fnd.cur = -1;
      }
      var n2 = fnd.marks.length;
      if (!n2) { send({ k: 'find_res', n: 0, i: 0 }); return; }
      if (fnd.cur < 0) fnd.cur = 0; else if (step) fnd.cur = (fnd.cur + step + n2) % n2;
      fnd.marks.forEach(function (m, i) {
        m.classList.toggle('__fercur', i === fnd.cur);
        m.classList.toggle('__ferhide', !all && i !== fnd.cur);
      });
      var c = fnd.marks[fnd.cur]; if (c && c.scrollIntoView) c.scrollIntoView({ block: 'center', inline: 'nearest' });
      send({ k: 'find_res', n: n2, i: fnd.cur + 1 });
    } catch (e) {}
  };
  // A drag handle on the right edge of the side panel, so a floating (unpinned) panel can be resized.
  if (CFG.side) {
    var grip = null, drag = null, lastSend = 0;
    var mkGrip = function () {
      if ((grip && grip.isConnected) || !document.body) return;
      grip = document.createElement('div');
      grip.title = 'Drag to resize';
      grip.style.cssText = 'position:fixed;top:0;right:0;width:7px;height:100%;z-index:2147483647;cursor:col-resize;background:rgba(128,128,128,.28);';
      grip.addEventListener('pointerdown', function (e) {
        e.preventDefault(); try { grip.setPointerCapture(e.pointerId); } catch (x) {}
        drag = { x: e.screenX, w: window.innerWidth };
      });
      grip.addEventListener('pointermove', function (e) {
        if (!drag) return;
        var n = Date.now();
        if (n - lastSend > 30) { lastSend = n; send({ k: 'side_resize', w: drag.w + (e.screenX - drag.x), f: false }); }
      });
      grip.addEventListener('pointerup', function (e) {
        if (!drag) return;
        send({ k: 'side_resize', w: drag.w + (e.screenX - drag.x), f: true }); drag = null;
      });
      document.body.appendChild(grip);
    };
    document.addEventListener('DOMContentLoaded', mkGrip); window.addEventListener('load', mkGrip);
    setInterval(mkGrip, 1000);
  }
  window.addEventListener("keydown", function (e) {
    var k = null, c = e.ctrlKey || e.metaKey;
    var combo = (c ? 'ctrl+' : '') + (e.altKey ? 'alt+' : '') + (e.shiftKey ? 'shift+' : '') + String(e.key || '').toLowerCase();
    var ks = window.__ferKeys || [];
    for (var q = 0; q < ks.length; q++) {
      if (ks[q].combo === combo) { e.preventDefault(); e.stopPropagation(); send({ k: ks[q].action }); return; }
    }
    if (e.altKey && !c && !e.shiftKey && e.key.toLowerCase() === 'r') { e.preventDefault(); e.stopPropagation(); send({ k: 'reader' }); return; }
    if (e.altKey && !c && !e.shiftKey && e.key.toLowerCase() === 'd') { e.preventDefault(); e.stopPropagation(); send({ k: 'dark' }); return; }
    if (c && !e.shiftKey && !e.altKey) {
      switch (e.key.toLowerCase()) {
        case "t": k = "newtab"; break;
        case "n": k = "new_window"; break;
        case "w": k = "close"; break;
        case "l": k = "focus_url"; break;
        case "f": k = "find"; break;
        case "d": k = "bookmark"; break;
        case "h": k = "history"; break;
        case "j": k = "downloads"; break;
        case "r": k = "reload"; break;
        case "=": case "+": k = "zoom_in"; break;
        case "-": k = "zoom_out"; break;
        case "0": k = "zoom_reset"; break;
        case "tab": k = "next_tab"; break;
        case "k": k = "palette"; break;
        case "p": k = "print"; break;
        case "pagedown": k = "strip_next"; break;
        case "pageup": k = "strip_prev"; break;
      }
    } else if (c && e.shiftKey && !e.altKey) {
      var kk = e.key.toLowerCase();
      if (kk === "tab") k = "prev_tab";
      else if (kk === "n") k = "private_tab";
      else if (kk === "l") k = "lock_app";
      else if (kk === "t") k = "reopen";
      else if (kk === "a") k = "tab_search";
      else if (kk === "s") k = "screenshot_area";
      else if (kk === "delete") k = "cleaner";
    }
    else if (e.key === "F11") { k = "fullscreen"; }
    else if (e.key === "F5") { k = "reload"; }
    else if (e.key === "F6") { k = "focus_url"; }
    else if (e.altKey && e.key === "ArrowLeft") { k = "back"; }
    else if (e.altKey && e.key === "ArrowRight") { k = "forward"; }
    if (k) { e.preventDefault(); e.stopPropagation(); send({ k: k }); }
  }, true);
  // The page moved: Bumpyerion looks up in the web engine whether Back and Forward work. (A page itself
  // only knows about its own site.)
  function nav() { send({ k: "nav" }); }
  // Sign-in capture: the page only reports what was typed; Rust decides what to do.
  function grab(root) {
    var ps = [].slice.call(root.querySelectorAll('input[type=password]')).filter(function (x) { return x.value; }), n = ps.length;
    // A form to change it has the old one first and the new one twice.
    var pw = n > 1 && ps[n - 1].value === ps[n - 2].value ? ps[n - 1] : ps[0];
    if (!pw) return null;
    var inputs = [].slice.call(root.querySelectorAll('input'));
    var idx = inputs.indexOf(pw), user = '';
    for (var i = idx - 1; i >= 0; i--) {
      var t = (inputs[i].type || 'text').toLowerCase();
      if ((t === 'text' || t === 'email' || t === 'tel') && inputs[i].value) { user = inputs[i].value; break; }
    }
    return { u: user, p: pw.value };
  }
  var isName = function (el) {
    var t = (el.type || 'text').toLowerCase();
    return (t === 'text' || t === 'email' || t === 'tel') && (t === 'email' || /username|email/i.test(el.autocomplete || '') || /user|e?mail|login|identifier|account/i.test((el.name || '') + ' ' + (el.id || '')));
  };
  var form = function (el) { return el && (el.form || (el.closest && el.closest('form'))) || document; };
  // `sure`: the form was sent. Otherwise it only counts once the page moves on.
  function cred(root, sure) {
    var c = grab(root);
    if (c) { send({ k: 'cred', u: c.u, p: c.p, sure: !!sure }); return; }
    // The first step of a sign-in in two steps: only the name.
    var u = [].filter.call(root.querySelectorAll('input'), function (x) { return x.value && isName(x); })[0];
    if (u) send({ k: 'cred_name', u: u.value });
  }
  // Many sign-in pages (Google's too) have a plain button and never send a form.
  document.addEventListener('click', function (e) {
    var b = e.isTrusted && e.target && e.target.closest && e.target.closest('button,[role=button],input[type=submit],input[type=button]');
    if (b) { var f = form(b); cred(f.querySelector('input') ? f : document); }
  }, true);
  // Saved logins under the box. Bumpyerion shows the list itself, so the page can't see it.
  var asked = null;
  if (!CFG.side) document.addEventListener('click', function (e) {
    var el = e.target;
    if (!e.isTrusted || !el || el.tagName !== 'INPUT' || el.readOnly || el.disabled) return;
    var isPw = el.type === 'password';
    if (isPw ? newPw(el) : !(isName(el) && (form(el).querySelector('input[type=password]') || /username/i.test(el.autocomplete || '') || el.type === 'email' && /sign|log|auth|account/i.test(location.href)))) return;
    var r = el.getBoundingClientRect(); asked = el;
    send({ k: 'login_at', x: r.left, y: r.bottom, w: r.width });
  }, true);
  document.addEventListener('input', function () { if (asked) { asked = null; send({ k: 'login_off' }); } }, true);
  document.addEventListener('submit', function (e) {
    cred(e.target && e.target.querySelector ? e.target : document, true);
  }, true);
  document.addEventListener('keydown', function (e) {
    if (e.key === 'Enter' && e.target && e.target.tagName === 'INPUT' && (e.target.type === 'password' || isName(e.target))) cred(form(e.target), e.target.type === 'password');
  }, true);
  // Handy links on Steam game pages.
  var app = CFG.steam && /^(store\.steampowered|steamcommunity)\.com$/.test(location.hostname) && /^\/app\/(\d+)/.exec(location.pathname);
  if (app) document.addEventListener('DOMContentLoaded', function () {
    var id = app[1], bar = document.createElement('div');
    bar.id = '__fersteam';
    bar.style.cssText = 'all:initial;position:fixed;left:16px;bottom:16px;z-index:2147483000;display:flex;gap:6px;align-items:center;background:#0e141bf2;border:1px solid #6cb8ee66;border-radius:12px;padding:7px 9px;box-shadow:0 6px 22px #000a;font:12px system-ui,sans-serif';
    [['Price history', 'https://steamdb.info/app/' + id + '/', 'SteamDB: price history and player numbers'],
      ['Best price', 'https://isthereanydeal.com/steam/app/' + id + '/', 'IsThereAnyDeal: the cheapest legal store right now'],
      ['Reviews', 'https://steamcommunity.com/app/' + id + '/reviews/', 'All player reviews'],
      ['Deck and Linux', 'https://www.protondb.com/app/' + id, 'ProtonDB: does it run on Steam Deck and Linux?'],
      ['Fixes', 'https://www.pcgamingwiki.com/api/appid.php?appid=' + id, 'PCGamingWiki: settings and fixes']].forEach(function (l) {
      var a = document.createElement('a'); a.textContent = l[0]; a.href = l[1]; a.title = l[2]; a.target = '_blank'; a.rel = 'noopener noreferrer';
      a.style.cssText = 'all:initial;font:600 12px system-ui,sans-serif;color:#dfe9f2;background:#1e2a37;border-radius:8px;padding:6px 10px;cursor:pointer';
      bar.appendChild(a);
    });
    // The bell shows once Bumpyerion says whether this game is followed.
    var bell = document.createElement('button'); bell.id = '__ferbell';
    bell.style.cssText = 'all:initial;display:none;font:600 12px system-ui,sans-serif;color:#0e141b;background:#ffc53d;border-radius:8px;padding:6px 10px;cursor:pointer';
    bell.onclick = function (e) { if (e.isTrusted) send({ k: 'follow', n: (document.querySelector('#appHubAppName, .apphub_AppName') || {}).textContent || '' }); };
    window.__ferBell = function (on) {
      bell.style.display = 'inline-block'; bell.textContent = on ? '\uD83D\uDD14 Alert is on' : '\uD83D\uDD15 Tell me when on sale';
      bell.style.background = on ? '#7bd88f' : '#ffc53d'; bell.title = on ? 'Click to stop' : 'Bumpyerion shows a small pop-up when this game goes on sale';
    };
    if (location.hostname === 'store.steampowered.com') { bar.insertBefore(bell, bar.firstChild); send({ k: 'follow_ask' }); }
    var x = document.createElement('span'); x.textContent = '\u2715'; x.title = 'Hide on this page (turn off in Settings)';
    x.style.cssText = 'all:initial;color:#8ea4b8;cursor:pointer;padding:2px 5px;font:12px system-ui'; x.onclick = function () { bar.remove(); };
    bar.appendChild(x); document.body.appendChild(bar);
  });
  // "Suggest password" on sign-up forms.
  var newPw = function (el) {
    var ac = (el.autocomplete || '').toLowerCase();
    if (/current-password|one-time-code/.test(ac)) return false;
    return /new-password/.test(ac) || (el.form || document).querySelectorAll('input[type=password]').length > 1;
  };
  var makePw = function (n) {
    var abc = 'abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789!@#$%*-', s; // 64 characters
    do {
      s = [].map.call(crypto.getRandomValues(new Uint8Array(n)), function (b) { return abc[b & 63]; }).join('');
    } while (!/[a-z]/.test(s) || !/[A-Z]/.test(s) || !/[2-9]/.test(s) || !/[^a-zA-Z0-9]/.test(s));
    return s;
  };
  var sug = null, sugDrop = function () { if (sug) { sug.remove(); sug = null; } };
  if (CFG.pwgen) {
    document.addEventListener('focusin', function (e) {
      var el = e.target;
      if (sug && el === sug.__for) return;
      sugDrop();
      if (!el || el.tagName !== 'INPUT' || el.type !== 'password' || el.value || !newPw(el)) return;
      var r = el.getBoundingClientRect();
      sug = document.createElement('button'); sug.type = 'button'; sug.__for = el;
      sug.textContent = 'Suggest a strong password';
      sug.style.cssText = 'all:initial;position:fixed;z-index:2147483647;left:' + Math.max(4, r.left) + 'px;top:' + Math.min(innerHeight - 40, r.bottom + 4) +
        'px;background:#1c1c26;color:#fff;border:1px solid #ff2d55;border-radius:8px;padding:8px 12px;font:13px system-ui,sans-serif;cursor:pointer;box-shadow:0 4px 16px #0008';
      sug.addEventListener('mousedown', function (ev) { ev.preventDefault(); ev.stopPropagation(); });
      sug.addEventListener('click', function (ev) {
        ev.preventDefault(); ev.stopPropagation();
        if (sug.__done) { sugDrop(); return; }
        var max = el.maxLength > 0 ? el.maxLength : 99, pw = makePw(Math.max(8, Math.min(18, max)));
        var set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
        [].forEach.call((el.form || document).querySelectorAll('input[type=password]'), function (x) {
          if (!newPw(x)) return;
          set.call(x, pw); x.dispatchEvent(new Event('input', { bubbles: true })); x.dispatchEvent(new Event('change', { bubbles: true }));
        });
        try { navigator.clipboard.writeText(pw).catch(function () {}); } catch (x) {}
        sug.__done = true;
        sug.textContent = pw + '   (filled in and copied; Bumpyerion asks to save it when you sign up)';
      });
      (document.body || document.documentElement).appendChild(sug);
    }, true);
    window.addEventListener('scroll', sugDrop, true);
    document.addEventListener('submit', sugDrop, true);
  }
  if (window.navigation) window.navigation.addEventListener("currententrychange", nav);
  window.addEventListener("load", nav);
  document.addEventListener("DOMContentLoaded", nav);
  nav();
})();
"#;

/// Fills a saved login into the current page. `__U__` and `__P__` are replaced by
/// JSON string literals. It only runs when the user clicks Fill for this exact site.
const FILL_SCRIPT: &str = r#"
(function (o, u, p) {
  // The page may have changed since the click: only the login's own site gets it.
  if (new URL(o).origin !== location.origin) return;
  function setv(el, v) {
    var d = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value');
    d.set.call(el, v);
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }
  var inputs = [].slice.call(document.querySelectorAll('input'));
  // Some sign-in pages have a hidden password box before the real one.
  var pws = inputs.filter(function (x) { return x.type === 'password'; });
  var pw = pws.filter(function (x) { return x.getClientRects().length; })[0] || pws[0];
  var user = null;
  var end = pw ? inputs.indexOf(pw) : inputs.length;
  for (var i = end - 1; i >= 0; i--) {
    var t = (inputs[i].type || 'text').toLowerCase();
    if (t === 'text' || t === 'email' || t === 'tel') { user = inputs[i]; break; }
  }
  if (!user && !pw) user = document.querySelector('input[autocomplete=username],input[type=email],input[type=text]');
  if (user && u) setv(user, u);
  if (pw) setv(pw, p);
})(__O__, __U__, __P__);
"#;

// Layout, in logical pixels.
// Heights of the toolbar rows (must match ui.html).
const BOOKMARKS_H: f64 = 32.0;
const PANEL_W: f64 = 340.0;
/// Id used for the left side panel's webview in events (tabs start at 1).
const SIDE_BASE: u32 = 1_000_000_000;

fn is_side(id: u32) -> bool {
    id >= SIDE_BASE
}
/// Shortcuts that also work while typing in a side panel. The others are about the page beside it.
const SIDE_KEYS: [&str; 13] = ["newtab", "new_window", "private_tab", "close", "reopen", "next_tab", "prev_tab", "focus_url", "history", "downloads", "palette", "tab_search", "lock_app"];
const SIDE_HEAD_H: f64 = 36.0;
/// So many closed panels stay drawn, ready to show.
const WARM: usize = 3;
/// Gap between the two halves of a split view.
const SPLIT_GAP: f64 = 4.0;

const HISTORY_CAP: usize = 3000;

#[derive(Debug)]
enum UserEvent {
    /// Message from the chrome webview.
    Ipc(String),
    /// Message from a tab (shortcuts, back/forward state).
    TabMsg(u32, String),
    /// Search suggestions for what was typed in the address bar.
    WebSuggest(String, Vec<Value>),
    /// The spelling and grammar check is done: page, number, what it found.
    Checked(u32, u64, Vec<typing::Mistake>),
    /// Pictures and icons of downloaded files.
    DlPics(Value),
    /// The new page in front has drawn itself (or took too long).
    PageReady(u32),
    /// A site's own icon, as a data: address (Linux: where it is).
    Icon(u32, String),
    /// A tab's title changed.
    Title(u32, String),
    /// A tab started loading a URL.
    Url(u32, String),
    /// The page swapped its content and address without loading a new page (YouTube, CurseForge, ...).
    InPage(u32, String),
    /// A page wants the whole screen for its video, or is done with it.
    FillScreen(u32, bool),
    /// The certificate of a page is not good, or it has no secure connection.
    BadCert(u32, tls::Bad),
    /// A button on our "Not secure" page.
    BadChoice(u32, String),
    /// An https page did not load. Why isn't known yet.
    PageFailed(u32, String),
    /// A tab finished loading a URL.
    Loaded(u32, String),
    /// Load a (rewritten) URL in a tab, or in the side panel when the id is `SIDE_ID`.
    Load(u32, String),
    /// The panel that was opened as this number: had enough time to load (false), or to draw itself (true).
    SideReady(u32, bool),
    /// The Steam wishlist: ids and names. None: no answer.
    Wishlist(Option<Vec<(u32, String)>>),
    /// "Save picture" is done.
    PicSaved(Option<PathBuf>),
    /// A picture to copy. Empty: the site didn't give it.
    PicData(Vec<u8>),
    /// Windows Hello answered.
    Hello(hello::Reply),
    /// Windows: a box inside a page did not load ("refused" or "down").
    #[cfg_attr(not(windows), allow(dead_code))]
    BoxFailed(u32, String, String, &'static str),
    /// The pages before or after the one a tab shows.
    NavList(u32, Vec<Value>),
    /// A tab asked to open a new window (target=_blank / window.open).
    OpenUrl(u32, String),
    /// A download started: (source url, destination path).
    /// A folder was picked: for this download, or (None) for all of them.
    Folder(Option<u32>, PathBuf),
    /// A download was moved to the folder picked for it (or not).
    Moved(u32, Option<PathBuf>),
    /// (tab, address, file, older file with the same name)
    DlStart(u32, String, PathBuf, Option<PathBuf>),
    /// A download finished: (source url, path, success).
    DlDone(String, Option<PathBuf>, bool),
    /// The size a download will have, when the server says (download id, bytes).
    DlTotal(u32, u64),
    /// A screenshot finished: (file, success).
    Shot(PathBuf, bool),
    /// Quit the app (after handing over to an installer).
    Quit,
    /// A tab asked for the mini player window: (tab id, json).
    Pip(u32, String),
    /// Message from the mini player window.
    PipMsg(String),
    /// A link opened from another program (default browser) or a second launch.
    External(String),
    /// Message from the overlay menu window.
    MenuMsg(String),
    /// From the list beside the menu.
    SubMsg(String),
    PopMsg(usize, String),
    /// Songs in other apps.
    Songs(Vec<music::Song>),
    /// The picture of a tab, as a small file in text form.
    Thumb(u32, String),
    /// A tab has been on screen for a moment: take its picture.
    ThumbSoon(u32),
    /// Message from the side panel's header strip.
    HeadMsg(String, bool),
    /// A downloaded feed for the Corner page: (tab, key, text).
    CornerFeed(u32, String, String),
    /// An area screenshot was captured (file, ok).
    AreaShot(PathBuf, bool),
    /// Message from the area-screenshot overlay.
    ShotMsg(String),
    /// 1 Hz housekeeping tick.
    Tick,
    /// Another app took the foreground (Windows).
    FgBlur,
    /// Bumpyerion is the foreground app again.
    FgBack,
    /// Installed Steam games for a start page.
    Games(u32, Vec<steam::Game>),
    /// Something for a function of the toolbar page (and the panel), from a thread.
    UiCall(&'static str, Value),
    /// A game started (see `games::Now`) or stopped (0).
    GameRunning(games::Now),
    ToastMsg(String),
    /// News about a Bumpyerion update.
    /// The state of updates, and if GitHub answered.
    Update(update::Status, bool),
    /// Answers for the sale and free game alerts.
    Alerts(Vec<String>, String),
    /// The version before this one is downloaded (or not).
    Back(Option<String>),
    /// The big ad list finished loading: (worked, the user asked for it).
    Blocklist(bool, bool),
    /// An ad wants to be a page: stopped before it loaded.
    AdPage(u32, String, bool),
    #[cfg(target_os = "linux")]
    AdLists(Vec<String>),
    #[cfg(target_os = "linux")]
    AdRules(ads::rules::Rules),
}

impl UserEvent {
    /// The tab or side panel this is about. It can have moved to another window since.
    fn page(&self) -> Option<u32> {
        use UserEvent::*;
        match self {
            TabMsg(id, _) | Icon(id, _) | Title(id, _) | Url(id, _) | InPage(id, _) | FillScreen(id, _) | BadCert(id, _) | BadChoice(id, _) | PageFailed(id, _) | AdPage(id, ..) | Loaded(id, _) | Load(id, _) | OpenUrl(id, _) | DlStart(id, ..) | Pip(id, _) | BoxFailed(id, ..) | NavList(id, _) | Thumb(id, _) | ThumbSoon(id) | CornerFeed(id, ..) | Games(id, _) => Some(*id),
            _ => None,
        }
    }

    /// From a window's own toolbar, menu or pop-up: means nothing once that window is gone.
    fn from_ui(&self) -> bool {
        use UserEvent::*;
        matches!(self, Ipc(_) | MenuMsg(_) | SubMsg(_) | PopMsg(..) | HeadMsg(..) | ShotMsg(_) | ToastMsg(_) | AreaShot(..))
    }
}

/// Sends events, marked with the window they come from. 0: no window in particular.
#[derive(Clone)]
struct Events {
    proxy: EventLoopProxy<(u32, UserEvent)>,
    win: u32,
}

impl Events {
    fn send_event(&self, e: UserEvent) -> Result<(), ()> {
        self.proxy.send_event((self.win, e)).map_err(|_| ())
    }
}

/// Watches the real Windows foreground window, so an unpinned panel closes when you switch to
/// another app, and every view is re-synced when you come back.
#[cfg(windows)]
mod fgwatch {
    use super::{Events, UserEvent};
    use std::time::Duration;

    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> isize;
        fn GetWindowThreadProcessId(h: isize, pid: *mut u32) -> u32;
    }

    fn ours() -> bool {
        unsafe {
            let h = GetForegroundWindow();
            if h == 0 {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, &mut pid);
            pid == std::process::id()
        }
    }

    pub fn spawn(tx: Events) {
        std::thread::spawn(move || {
            let mut was_ours = true;
            loop {
                std::thread::sleep(Duration::from_millis(100));
                let now_ours = ours();
                // Only report a change that lasts, so a brief hand-off can't close a panel.
                if now_ours != was_ours {
                    std::thread::sleep(Duration::from_millis(150));
                    if ours() == now_ours {
                        let ev = if now_ours { UserEvent::FgBack } else { UserEvent::FgBlur };
                        if tx.send_event(ev).is_err() {
                            break;
                        }
                        was_ours = now_ours;
                    }
                }
            }
        });
    }
}

/// Seconds a page has been out of sight. After `Rest::AFTER` the web engine is asked to use less
/// memory for it; the page keeps running. As soon as it is shown it gets all it wants again.
#[derive(Default)]
struct Rest(u32);

impl Rest {
    const AFTER: u32 = 15;

    /// Once a second. Some(true): ask for less now, Some(false): back to normal, None: no change.
    fn tick(&mut self, hidden: bool) -> Option<bool> {
        if !hidden {
            return (std::mem::take(&mut self.0) >= Self::AFTER).then_some(false);
        }
        if self.0 >= Self::AFTER {
            return None;
        }
        self.0 += 1;
        (self.0 == Self::AFTER).then_some(true)
    }
}

/// A small view over the page. It is made once and then only shown and hidden.
#[derive(Default)]
struct Pop {
    view: Option<WebView>,
    at: (f64, f64, f64, f64),
    on: bool,
    last: Value,
}

struct Tab {
    id: u32,
    /// The tab that was in front when a link opened this one.
    from: Option<u32>,
    /// A page opened it, not you.
    by_page: bool,
    /// A real page has been on screen (the page script reports it).
    shown: bool,
    title: String,
    /// Empty string means the built-in start page (Bumpy Corner).
    url: String,
    /// The page changed its address without loading a new page; goes in the history with its new title.
    moved: bool,
    /// Seconds into the video, and pixels down the page. For after a restart, or a sleep.
    spot: (u32, u32),
    view: Option<WebView>,
    last_active: Instant,
    zoom: f64,
    /// Private tabs use an in-private session and leave no history, session or saved passwords.
    private: bool,
    pinned: bool,
    /// 0 = none, 1..=6 coloured group.
    group: u8,
    muted: bool,
    /// A video or audio element in the page is playing sound.
    audible: bool,
    /// 0.0 to 1.0, set in the tab's right-click menu.
    vol: f64,
    /// Since when it loads.
    busy: Option<Instant>,
    /// Script memory the page reports (MB), only while Bumpy Control is open.
    mem: u64,
    rest: Rest,
}

impl Tab {
    fn hibernated(&self) -> bool {
        self.view.is_none()
    }
}

struct Download {
    id: u32,
    /// The page it started in. Without that page it can't be paused or continued.
    tab: u32,
    url: String,
    name: String,
    path: PathBuf,
    done: bool,
    ok: bool,
    paused: bool,
    size: u64,
    total: u64,
    speed: u64,
    last_size: u64,
    last_at: Instant,
    idle_since: Instant,
    /// Open connections (and their byte counts) when the download began.
    snap: std::collections::HashMap<u64, u64>,
    cancelled: bool,
    cancelled_at: Option<Instant>,
    /// The older file with the same name, until it is settled what happens to it.
    old: Option<PathBuf>,
    /// The answer to "replace it?". None: not answered, so both stay.
    replace: Option<bool>,
    /// The folder picked for this one while it was still running.
    to: Option<PathBuf>,
    /// When it began (seconds), and the site it came from.
    at: u64,
    from: String,
    private: bool,
    /// Open it once it is there.
    after: bool,
    /// Looking on the disk for every file each time is slow.
    missing: std::cell::Cell<Option<(Instant, bool)>>,
}

/// A download as it is kept in downloads.json.
#[derive(Serialize, serde::Deserialize, Default, Clone)]
#[serde(default)]
struct OldDownload {
    url: String,
    name: String,
    path: PathBuf,
    ok: bool,
    cancelled: bool,
    size: u64,
    at: u64,
    from: String,
}

impl OldDownload {
    fn back(self, id: u32) -> Download {
        Download {
            id,
            tab: 0,
            url: self.url,
            name: self.name,
            path: self.path,
            done: true,
            ok: self.ok,
            paused: false,
            size: self.size,
            total: self.size,
            speed: 0,
            last_size: 0,
            last_at: Instant::now(),
            idle_since: Instant::now(),
            snap: Default::default(),
            cancelled: self.cancelled,
            cancelled_at: None,
            old: None,
            replace: None,
            to: None,
            at: self.at,
            from: self.from,
            private: false,
            after: false,
            missing: Default::default(),
        }
    }
}

impl Download {
    fn gone(&self) -> bool {
        if !self.done || !self.ok {
            return false;
        }
        if let Some((at, gone)) = self.missing.get().filter(|m| m.0.elapsed() < Duration::from_secs(3)) {
            let _ = at;
            return gone;
        }
        let gone = !self.path.exists();
        self.missing.set(Some((Instant::now(), gone)));
        gone
    }
}

/// Delete a half-finished download and its temporary copies.
/// Endings browsers give a file while it is still downloading (WebView2, then WebKitGTK).
const PART_EXTS: [&str; 4] = [".partial", ".crdownload", ".download", ".wkdownload"];

fn remove_partial(path: &std::path::Path) {
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        for ext in PART_EXTS {
            let _ = std::fs::remove_file(path.with_file_name(format!("{name}{ext}")));
        }
    }
    let _ = std::fs::remove_file(path);
}

/// Pages can ask for background tabs without a real click, so: one per 0.3 s, 20 per minute.
fn allow_bg_open(recent: &mut Vec<Instant>, now: Instant) -> bool {
    recent.retain(|t| now.duration_since(*t) < Duration::from_secs(60));
    if recent.len() >= 20 || recent.last().map_or(false, |t| now.duration_since(*t) < Duration::from_millis(300)) {
        return false;
    }
    recent.push(now);
    true
}

/// How many bytes a download has written so far, and whether that is the finished file
/// (browsers write to a temporary name until the download completes).
fn download_size(path: &std::path::Path) -> (u64, bool) {
    let mut best = 0u64;
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        for ext in PART_EXTS {
            if let Ok(m) = std::fs::metadata(path.with_file_name(format!("{name}{ext}"))) {
                best = best.max(m.len());
            }
        }
    }
    if best == 0 {
        if let Some(dir) = path.parent() {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for e in rd.flatten().take(400) {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n.starts_with("Unconfirmed") && n.ends_with(".crdownload") {
                        if let Ok(m) = e.metadata() {
                            let fresh = m.modified().ok().and_then(|t| t.elapsed().ok()).map_or(false, |d| d < Duration::from_secs(6));
                            if fresh {
                                best = best.max(m.len());
                            }
                        }
                    }
                }
            }
        }
    }
    let fin = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if fin >= best && fin > 0 {
        (fin, best == 0)
    } else {
        (best, false)
    }
}

/// A small per-site script: CSS and/or JavaScript that runs on matching pages after they load.
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct UserScript {
    id: u32,
    name: String,
    /// Comma-separated sites: "youtube.com", "*.reddit.com" or "*" for every site.
    matches: String,
    css: String,
    js: String,
    enabled: bool,
}

fn script_matches(pattern_list: &str, host: &str) -> bool {
    pattern_list.split(',').any(|p| {
        let p = p.trim().to_ascii_lowercase();
        if p == "*" {
            return true;
        }
        let p = p.trim_start_matches("*.").trim_start_matches("www.");
        !p.is_empty() && (host == p || host.ends_with(&format!(".{p}")))
    })
}

/// The next tab in "recently used" order. `prev` is the snapshot and position of a cycle in
/// progress. Returns the snapshot and the chosen position, or None with fewer than two tabs.
fn mru_step(mru: &[u32], strip: &[u32], active: Option<u32>, prev: Option<(Vec<u32>, usize)>, dir: isize) -> Option<(Vec<u32>, usize)> {
    let (snap, idx) = match prev {
        Some(p) => p,
        None => {
            let mut list: Vec<u32> = mru.iter().copied().filter(|id| strip.contains(id)).collect();
            for id in strip {
                if !list.contains(id) {
                    list.push(*id);
                }
            }
            if let Some(a) = active {
                list.retain(|i| *i != a);
                list.insert(0, a);
            }
            (list, 0)
        }
    };
    if snap.len() < 2 {
        return None;
    }
    let n = snap.len() as isize;
    let mut i = idx as isize;
    for _ in 0..snap.len() {
        i = (i + dir).rem_euclid(n);
        if strip.contains(&snap[i as usize]) {
            return Some((snap.clone(), i as usize));
        }
    }
    None
}

struct Cycle {
    list: Vec<u32>,
    idx: usize,
    last: Instant,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct Workspace {
    name: String,
    tabs: Vec<SessionTab>,
    /// A saved tab group: its colour. 0: a normal workspace.
    #[serde(default)]
    group: u8,
}

#[derive(Serialize)]
struct TabInfo<'a> {
    id: u32,
    title: &'a str,
    url: &'a str,
    active: bool,
    hibernated: bool,
    can_back: bool,
    can_forward: bool,
    private: bool,
    zoom: f64,
    pinned: bool,
    group: u8,
    muted: bool,
    audible: bool,
    keep: bool,
    loading: bool,
    /// Https, but without a good certificate.
    bad: bool,
    vol: f64,
    mem: u64,
}

#[derive(Serialize)]
struct DownloadInfo<'a> {
    id: u32,
    name: &'a str,
    done: bool,
    ok: bool,
    retry: bool,
    size: u64,
    total: u64,
    speed: u64,
    cancelled: bool,
    paused: bool,
    /// Can it be paused?
    pause: bool,
    /// Finished, but the file is no longer there (deleted, moved or renamed).
    gone: bool,
    /// The older file with the same name, while "replace it?" is open.
    same: Option<String>,
    /// Executable-type files can only be revealed, never launched, from the list.
    risky: bool,
    at: u64,
    from: &'a str,
    after: bool,
}

struct App {
    /// How tall the small box under the toolbar wants to be.
    box_h: f64,
    /// The open menu is a list of logins: typing goes on in the page.
    menu_quiet: bool,
    /// Where the list beside the menu goes: its row, and its height.
    sub_at: (f64, f64),
    window: Window,
    chrome: WebView,
    proxy_port: u16,
    proxy: Arc<ProxyState>,
    events: Events,
    settings: Settings,
    monitor: Monitor,
    stats: Stats,
    tabs: Vec<Tab>,
    active: Option<u32>,
    next_id: u32,
    panel_open: bool,
    /// Ticks to wait before the RAM limiter may hibernate another tab, so the
    /// OS has time to actually reclaim the memory.
    limiter_cooldown: u32,
    status: String,
    status_ttl: u32,
    ticks: u64,
    bookmarks: Vec<Bookmark>,
    history: Vec<HistoryItem>,
    history_dirty: bool,
    /// Pages saved to read later.
    reading: Vec<store::ReadItem>,
    /// Which webview last got keyboard focus (Linux), so we only move it when it changes.
    focused: String,
    downloads: Vec<Download>,
    /// Finished downloads whose file was missing at the last look.
    dl_gone: Vec<u32>,
    /// Hidden pages that still belong to a running download.
    parked: Vec<(u32, WebView)>,
    next_download_id: u32,
    saved_session: Session,
    last_tab_shortcut: Instant,
    /// When pages opened background tabs in the last minute.
    bg_opens: Vec<Instant>,
    /// The last tab a page opened, and the last click on a page: one click may open one tab.
    tab_opened: Option<(u32, Instant)>,
    page_clicked: Option<Instant>,
    /// Boxes in pages the ad blocker stopped: the tab and the address.
    dead_boxes: Vec<(u32, String)>,
    /// Unlock with Windows Hello: switched on, possible here, and is its box open now?
    hello_on: bool,
    hello_can: bool,
    hello_busy: bool,
    /// The new side panel is in its place, behind the one before it.
    side_in: bool,
    /// A pinned panel has just come: the page still has its old width, partly outside the window.
    settle: bool,
    /// The open menu is drawn and in its place; which menu it is.
    menu_up: bool,
    menu_seq: u32,
    /// `side` and `low` changed places for a moment, to do something with the lower panel.
    flipped: bool,
    wish_busy: bool,
    /// The page the right-click menu belongs to, and the picture it may save.
    ctx_page: u32,
    pic_want: Option<(u32, String)>,
    /// The picture asked for is to be copied, not saved.
    pic_copy: bool,
    /// Random per run; proves a message came from the start page.
    corner_token: String,
    /// Proves a message came from our own typing help, not from the page.
    type_key: String,
    words: typing::Words,
    /// The check runs on a thread of its own, from the first text on.
    checker: Option<std::sync::mpsc::Sender<(u32, u64, String)>>,
    /// Another app is in front (Windows).
    away: bool,
    /// Animations are paused.
    hold: bool,
    place: Option<store::Place>,
    upd: update::Status,
    /// The last look for a new version, the last time GitHub answered, and the last download that failed.
    upd_look: Option<Instant>,
    upd_time: u64,
    upd_fail: Option<Instant>,
    /// Pausing music for videos, and if the mini player makes sound.
    auto: music::Auto,
    #[cfg(target_os = "linux")]
    ad_rules: Option<ads::rules::Rules>,
    /// Panels that sleep: their site, and the page they were on.
    slept: HashMap<String, String>,
    /// The colour behind each panel's page.
    backs: HashMap<String, (u8, u8, u8, u8)>,
    /// Icons the sites gave, by origin.
    icons: std::collections::BTreeMap<String, String>,
    icons_new: bool,
    /// The page you see. The one you picked (`active`) comes in front once it is drawn: `coming`.
    showing: Option<u32>,
    coming: bool,
    page_seq: u32,
    /// A closed page, still in front until the next one is drawn.
    gone: Option<WebView>,
    /// Pages that show "Not secure", by tab.
    bad: HashMap<u32, tls::Bad>,
    /// When the version without security of a site was tried.
    plain_try: HashMap<String, Instant>,
    saved_at: Instant,
    pip_loud: bool,
    toast_view: Option<WebView>,
    /// The version (and state) the pop-up was already shown for.
    toast_for: String,
    toast_act: Option<alerts::Go>,
    toast_kind: &'static str,
    /// Pop-ups waiting for their turn.
    notes: Vec<alerts::Note>,
    /// The version whose news was seen before this start.
    news_from: u32,
    /// Very first start: show the welcome tour once the window is up.
    tour: bool,
    alerts: alerts::Alerts,
    /// Installed Steam games, last played first: names for game mode, and whose news to show.
    games: Vec<steam::Game>,
    /// The Steam game running now, while game mode is on.
    game: Option<(u32, String)>,
    /// The programs of ours that let the game go first.
    stepped: Vec<u32>,
    /// The QR code of "Send to phone".
    qr: Value,
    /// "Block this" was chosen in this tab: only then may its page name a box. And the last one, for Undo.
    block_want: Option<u32>,
    block_last: Option<(u32, String, String)>,
    /// Start again after installing the update.
    upd_restart: bool,
    /// Where the open menu goes when it is a dropdown (x, y, width, height).
    menu_at: Option<(f64, f64, f64, f64)>,
    /// Extensions are on for this run (a change applies after a restart).
    ext: bool,
    vault: Vault,
    pending: Option<Pending>,
    /// A password typed before a button was pressed: page, name, password. Offered once the page moves on.
    maybe: Option<(u32, String, String, Instant)>,
    /// The name from the first page of a sign-in: site and name.
    first_step: Option<(String, String, Instant)>,
    pw_never: Vec<String>,
    flags: Arc<privacy::Flags>,
    leaving: Option<SideState>,
    side: Option<SideState>,
    /// Side panels that were closed but kept loaded (only when "keep panels loaded" is on).
    kept: Vec<SideState>,
    workspaces: Vec<Workspace>,
    habits: habits::Habits,
    habit_hosts: std::collections::HashMap<u32, String>,
    habit_last: Instant,
    habit_dirty: bool,
    tz_min: i64,
    /// The Menu, drawn as its own overlay view above the page (the page keeps its size).
    menu_view: Option<WebView>,
    /// The list beside the menu: kept hidden while the menu is open, so the next one shows at once.
    sub_view: Option<WebView>,
    /// Small views over the page: the list under the address bar, and the picture of a tab.
    pops: [Pop; 2],
    shot_view: Option<WebView>,
    panel_view: Option<WebView>,
    corner_cfg: String,
    feed_cache: std::collections::HashMap<String, (Instant, String)>,
    feeds_busy: Arc<std::sync::atomic::AtomicUsize>,
    panel_name: String,
    panel_local: bool,
    head_view: Option<WebView>,
    /// A second side panel, under the first, and its header.
    low: Option<SideState>,
    low_head: Option<WebView>,
    /// The page that fills the whole screen (its video), and if the window was full screen before that.
    cinema: Option<(u32, bool)>,
    head_vars: Value,
    scripts: Vec<UserScript>,
    mru: Vec<u32>,
    cyc: Option<Cycle>,
    cycling: bool,
    side_seq: u32,
    locked: bool,
    closed: Vec<ClosedTab>,
    /// The tab shown in the right half of a split view.
    split: Option<u32>,
    /// Which window's parts are in here now.
    wid: u32,
    /// The other windows.
    others: Vec<Win>,
    next_wid: u32,
    /// The window used last: links from other programs and pop-ups go there.
    front: u32,
    /// Windows to open and to close once the current event is done.
    want: Vec<WantWindow>,
    /// The tab stuck to the mouse, what it should show, and the window it would join (0: none).
    ghost: Option<Ghost>,
    ghost_want: Option<Value>,
    /// The Steam game being played (id, name, seconds this time) and the time of the last days.
    playing: Option<(u32, String, u64)>,
    play: habits::Play,
    /// The break reminder: its text and the seconds it stays.
    nudge: Option<(String, u32)>,
    /// The tab whose video is in the mini player: it must not go to sleep.
    pip_tab: Option<u32>,
    /// What plays in our tabs (by tab) and in other apps.
    music_tabs: HashMap<u32, music::Song>,
    music_apps: Vec<music::Song>,
    music_on: Arc<AtomicBool>,
    #[cfg(windows)]
    music_todo: std::sync::mpsc::Sender<(String, String)>,
    /// Tabs that have a picture.
    thumbs: HashSet<u32>,
    nudge_view: Option<Ghost>,
    drop_on: u32,
    closing: Vec<u32>,
    /// Something changed that the other windows may show too.
    stale: std::cell::Cell<bool>,
}

/// The parts of `App` that every window has for itself. `App` holds those of one window at a time;
/// `App::enter` swaps in another window's. Everything else (settings, passwords, downloads...) is shared.
/// The views come before the window, so they are gone when it closes.
struct Win {
    wid: u32,
    tabs: Vec<Tab>,
    side: Option<SideState>,
    kept: Vec<SideState>,
    /// The side panel before this one, on screen until the new one is ready.
    leaving: Option<SideState>,
    toast_view: Option<WebView>,
    menu_view: Option<WebView>,
    /// The list beside the menu: kept hidden while the menu is open, so the next one shows at once.
    sub_view: Option<WebView>,
    /// Small views over the page: the list under the address bar, and the picture of a tab.
    pops: [Pop; 2],
    shot_view: Option<WebView>,
    panel_view: Option<WebView>,
    head_view: Option<WebView>,
    /// A second side panel, under the first, and its header.
    low: Option<SideState>,
    low_head: Option<WebView>,
    /// The page that fills the whole screen (its video), and if the window was full screen before that.
    cinema: Option<(u32, bool)>,
    chrome: WebView,
    showing: Option<u32>,
    coming: bool,
    page_seq: u32,
    gone: Option<WebView>,
    window: Window,
    events: Events,
    active: Option<u32>,
    split: Option<u32>,
    mru: Vec<u32>,
    cyc: Option<Cycle>,
    cycling: bool,
    panel_open: bool,
    panel_name: String,
    panel_local: bool,
    menu_at: Option<(f64, f64, f64, f64)>,
    toast_act: Option<alerts::Go>,
    toast_kind: &'static str,
    status: String,
    status_ttl: u32,
    focused: String,
    hold: bool,
    /// Where the window is when it is not minimised.
    place: Option<store::Place>,
}

/// The small tab that sticks to the mouse while a tab is dragged out of its window.
#[cfg(not(target_os = "linux"))]
struct Ghost {
    _view: WebView,
    window: Window,
}

#[cfg(not(target_os = "linux"))]
impl Ghost {
    fn new(target: &EventLoopWindowTarget<(u32, UserEvent)>, data: &Value, at: (i32, i32), ext: bool, proxy_port: u16, _events: Events) -> Option<Ghost> {
        let b = WindowBuilder::new()
            .with_title("Bumpyerion tab")
            .with_inner_size(LogicalSize::new(data["w"].as_f64().unwrap_or(220.0), 38.0))
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top(true)
            .with_position(tao::dpi::PhysicalPosition::new(at.0, at.1))
            // It must never take the keyboard: that would end the drag.
            .with_focused(false)
            .with_focusable(false);
        #[cfg(windows)]
        let b = tao::platform::windows::WindowBuilderExtWindows::with_skip_taskbar(b, true);
        let window = b.build(target).ok()?;
        let view = new_view(ext)
            .with_proxy_config(ProxyConfig::Http(ProxyEndpoint { host: "127.0.0.1".into(), port: proxy_port.to_string() }))
            .with_background_color((20, 20, 28, 255))
            .with_focused(false)
            .with_html(GHOST_HTML.replace("__D__", &data.to_string().replace('<', "\\u003c")))
            .build(&window)
            .ok()?;
        Some(Ghost { _view: view, window })
    }

    fn place(&self, at: (i32, i32)) {
        self.window.set_outer_position(tao::dpi::PhysicalPosition::new(at.0, at.1));
    }
}

/// Is Esc held down right now?
#[cfg(target_os = "linux")]
fn escape_down() -> bool {
    use gtk::prelude::*;
    let Some(d) = gtk::gdk::Display::default().and_then(|d| d.downcast::<gdkx11::X11Display>().ok()) else { return false };
    let Ok(x) = x11_dl::xlib::Xlib::open() else { return false };
    let mut keys = [0 as std::os::raw::c_char; 32];
    unsafe {
        let d = d.xdisplay() as *mut x11_dl::xlib::Display;
        let code = (x.XKeysymToKeycode)(d, 0xff1b) as usize;
        (x.XQueryKeymap)(d, keys.as_mut_ptr());
        code > 0 && keys[code / 8] as u8 & (1 << (code % 8)) != 0
    }
}

/// Linux: a plain GTK pop-up. The window manager leaves it alone, so it can't take the keyboard.
#[cfg(target_os = "linux")]
struct Ghost(gtk::Window, Option<gtk::glib::SourceId>);

#[cfg(target_os = "linux")]
impl Ghost {
    fn new(_target: &EventLoopWindowTarget<(u32, UserEvent)>, data: &Value, at: (i32, i32), _ext: bool, _port: u16, events: Events) -> Option<Ghost> {
        use gtk::prelude::*;
        let w = gtk::Window::new(gtk::WindowType::Popup);
        let n = data["n"].as_u64().unwrap_or(1);
        let title = data["title"].as_str().unwrap_or("Tab");
        let label = gtk::Label::new(Some(&if n > 1 { format!("{n} tabs: {title}") } else { title.to_string() }));
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_xalign(0.0);
        w.add(&label);
        let color = |k: &str, or: &str| data["look"][k].as_str().filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())).unwrap_or(or).to_string();
        let css = format!(
            "window {{ background: {}; border: 1px solid {a}; border-top-width: 3px; }} label {{ color: {}; padding: 0 12px; font-size: 13px; }}",
            color("bg3", "#1c1c27"), color("fg", "#e8e8f0"), a = color("accent", "#ff2d55")
        );
        let p = gtk::CssProvider::new();
        p.load_from_data(css.as_bytes()).ok()?;
        w.style_context().add_provider(&p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        label.style_context().add_provider(&p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        let wide = data["w"].as_i64().unwrap_or(220) as i32;
        w.set_default_size(wide, 38);
        w.set_size_request(wide, 38);
        let mut g = Ghost(w, None);
        g.place(at);
        g.0.show_all();
        // GTK gives a web view no keys while a mouse button is down, so look at the Esc key itself.
        // (Grabbing the keyboard instead froze the screen for seconds after the drag.)
        g.1 = Some(gtk::glib::timeout_add_local(Duration::from_millis(40), move || {
            if escape_down() {
                let _ = events.send_event(UserEvent::Ipc(r#"{"cmd":"tab_drag_cancel"}"#.into()));
            }
            gtk::glib::ControlFlow::Continue
        }));
        Some(g)
    }

    fn place(&self, at: (i32, i32)) {
        use gtk::prelude::*;
        let s = self.0.scale_factor().max(1);
        self.0.move_(at.0 / s, at.1 / s);
    }
}

#[cfg(target_os = "linux")]
impl Drop for Ghost {
    fn drop(&mut self) {
        use gtk::prelude::*;
        if let Some(s) = self.1.take() {
            s.remove();
        }
        self.0.close();
    }
}

/// A window to open: with these tabs, or these saved tabs, or a start page.
#[derive(Default)]
struct WantWindow {
    tabs: Vec<Tab>,
    session: Option<Session>,
    /// Where the mouse let go of the tab.
    at: Option<(i32, i32)>,
    /// Fill this part of the screen (x, y, width, height).
    snap: Option<(i32, i32, i32, i32)>,
}

struct ClosedTab {
    url: String,
    title: String,
    pinned: bool,
    group: u8,
    /// Tabs of a window that was closed as a whole share a number. 0: closed one by one.
    win: u32,
}

/// The left side panel (a site opened from the sidebar).
struct SideState {
    view: WebView,
    id: u32,
    title: String,
    /// The sidebar entry's URL, used to highlight its icon and to toggle it closed.
    site: String,
    name: String,
    /// Where the panel currently is (it can navigate away from `site`).
    url: String,
    rest: Rest,
}

/// A sign-in the user hasn't decided about yet. The password stays in Rust and
/// is never sent to the browser UI.
struct Pending {
    origin: String,
    username: String,
    password: String,
    update: bool,
    at: Instant,
}

impl App {
    // ---- windows --------------------------------------------------------

    /// Make this window the one `App` works on. False when there is no such window.
    fn enter(&mut self, wid: u32) -> bool {
        if self.wid == wid {
            return true;
        }
        let mut others = std::mem::take(&mut self.others);
        let found = others.iter_mut().find(|w| w.wid == wid);
        let ok = found.is_some();
        if let Some(w) = found {
            macro_rules! swap {
                ($($f:ident)*) => { $(std::mem::swap(&mut self.$f, &mut w.$f);)* };
            }
            swap!(wid tabs side leaving kept toast_view menu_view sub_view pops shot_view panel_view head_view low low_head cinema showing coming page_seq gone chrome window events active split mru cyc cycling
                panel_open panel_name panel_local menu_at toast_act toast_kind status status_ttl focused hold place);
        }
        self.others = others;
        ok
    }

    /// Do something in every window, and end up in the same one.
    fn each_window(&mut self, mut f: impl FnMut(&mut App)) {
        let now = self.wid;
        let rest: Vec<u32> = self.others.iter().map(|w| w.wid).collect();
        f(self);
        for w in rest {
            if self.enter(w) {
                f(self);
            }
        }
        self.enter(now);
    }

    /// The window that has this tab or side panel.
    fn window_of(&self, page: u32) -> Option<u32> {
        let has = |tabs: &[Tab], side: &Option<SideState>, low: &Option<SideState>, kept: &[SideState]| {
            tabs.iter().any(|t| t.id == page) || side.iter().chain(low).chain(kept).any(|s| s.id == page)
        };
        if has(&self.tabs, &self.side, &self.low, &self.kept) {
            return Some(self.wid);
        }
        self.others.iter().find(|w| has(&w.tabs, &w.side, &w.low, &w.kept)).map(|w| w.wid)
    }

    fn window_by_id(&self, id: tao::window::WindowId) -> Option<u32> {
        if self.window.id() == id {
            return Some(self.wid);
        }
        self.others.iter().find(|w| w.window.id() == id).map(|w| w.wid)
    }

    /// Take a tab out of this window, page and all.
    fn take_tab(&mut self, id: u32) -> Option<Tab> {
        let idx = self.tabs.iter().position(|t| t.id == id)?;
        let mut t = self.tabs.remove(idx);
        t.from = None;
        t.group = 0;
        t.pinned = false;
        self.mru.retain(|x| *x != id);
        if self.split == Some(id) {
            self.split = None;
            self.relayout();
        }
        if self.tabs.is_empty() {
            self.active = None;
            self.closing.push(self.wid);
        } else if self.active == Some(id) {
            self.active = None;
            let next = self.tabs[idx.min(self.tabs.len() - 1)].id;
            self.activate(next);
        } else {
            self.push_state();
        }
        Some(t)
    }

    /// Put tabs from another window into this one. The pages keep running where the system allows it.
    fn put_tabs(&mut self, tabs: Vec<Tab>) {
        let Some(last) = tabs.last().map(|t| t.id) else { return };
        for mut t in tabs {
            if let Some(v) = &t.view {
                let _ = v.set_visible(false);
                if !move_view(v, &self.window) {
                    t.view = None; // it loads again when it is shown
                }
            }
            self.tabs.push(t);
        }
        self.relayout();
        self.activate(last);
        self.window.set_focus();
        self.front = self.wid;
    }

    /// Take several tabs out, in the order of the tab bar.
    fn take_tabs(&mut self, ids: &[u32]) -> Vec<Tab> {
        let order: Vec<u32> = self.tabs.iter().map(|t| t.id).filter(|id| ids.contains(id)).collect();
        // The one on screen goes last, so that no sleeping neighbour is woken for a moment.
        let (shown, rest): (Vec<u32>, Vec<u32>) = order.iter().partition(|id| Some(**id) == self.active);
        let mut out: Vec<Tab> = rest.into_iter().chain(shown).filter_map(|id| self.take_tab(id)).collect();
        out.sort_by_key(|t| order.iter().position(|id| *id == t.id));
        out
    }

    /// The other window whose tab bar is under the mouse.
    fn join_target(&self) -> Option<u32> {
        let at = self.window.cursor_position().ok()?;
        let bar = self.top_h();
        // This window is in front: whatever is behind it doesn't count.
        let own = self.window.outer_position().map_or(false, |p| {
            let s = self.window.outer_size();
            let (x, y) = (at.x - p.x as f64, at.y - p.y as f64);
            x >= 0.0 && x < s.width as f64 && y >= 0.0 && y < s.height as f64
        });
        if own {
            return None;
        }
        let hit = self.others.iter().find(|w| {
            let (Ok(p), s) = (w.window.inner_position(), w.window.inner_size()) else { return false };
            let (x, y) = (at.x - p.x as f64, at.y - p.y as f64);
            x >= 0.0 && x < s.width as f64 && y >= -40.0 * w.window.scale_factor() && y < bar * w.window.scale_factor() && !w.window.is_minimized()
        });
        hit.map(|w| w.wid)
    }

    /// The window that would get the tab shows it on its bar.
    fn mark_target(&mut self, to: u32) {
        if to != self.drop_on {
            for w in &self.others {
                if w.wid == to || w.wid == self.drop_on {
                    let _ = w.chrome.evaluate_script(&format!("window.ferrox && window.ferrox.dropHere({})", w.wid == to));
                }
            }
            self.drop_on = to;
        }
    }

    /// Keep the floating tab at the mouse (beside it, so it never gets the clicks itself).
    fn ghost_move(&mut self) {
        let (Some(g), Ok(at)) = (&self.ghost, self.window.cursor_position()) else { return };
        g.place((at.x as i32 + 14, at.y as i32 + 10));
        let to = self.join_target().unwrap_or(0);
        self.mark_target(to);
    }

    fn ghost_show(&mut self, target: &EventLoopWindowTarget<(u32, UserEvent)>, what: &Value) {
        if self.ghost.is_none() {
            let data = serde_json::json!({ "title": what["title"], "icon": what["icon"], "n": what["n"], "look": self.settings.look });
            let Ok(at) = self.window.cursor_position() else { return };
            self.ghost = Ghost::new(target, &data, (at.x as i32 + 14, at.y as i32 + 10), self.ext, self.proxy_port, self.events.clone());
        }
        self.ghost_move();
    }

    /// The drag is over: no floating tab, no marked bar.
    fn ghost_end(&mut self) {
        self.mark_target(0);
        self.ghost = None;
        self.ghost_want = None;
    }

    /// Tabs were let go outside the tab bar: join the window under the mouse, or open a new one.
    fn tab_out(&mut self, ids: &[u32]) {
        let to = self.join_target();
        self.ghost_end();
        if let Some(to) = to {
            let tabs = self.take_tabs(ids);
            if !tabs.is_empty() {
                self.enter(to);
                self.put_tabs(tabs);
            }
        } else if let Ok(at) = self.window.cursor_position() {
            self.tabs_to_window(ids, Some((at.x as i32, at.y as i32)));
        }
    }

    fn tabs_to_window(&mut self, ids: &[u32], at: Option<(i32, i32)>) {
        let snap = at.and_then(|at| snap_at(at, work_area(at)?));
        if self.tabs.iter().all(|t| ids.contains(&t.id)) {
            // All of its tabs: the window itself moves.
            if let Some(r) = snap {
                fill(&self.window, r);
            } else if let Some(at) = at {
                self.window.set_maximized(false);
                self.window.set_outer_position(place_for(at, self.window.scale_factor()));
            }
            return;
        }
        let tabs = self.take_tabs(ids);
        if !tabs.is_empty() {
            self.want.push(WantWindow { tabs, session: None, at, snap });
        }
    }

    fn open_window(&mut self, target: &EventLoopWindowTarget<(u32, UserEvent)>, want: WantWindow) {
        // As big as this window, unless that one fills the screen.
        let size = match self.place {
            Some(p) if self.window.is_maximized() => tao::dpi::PhysicalSize::new(p.w, p.h),
            _ => self.window.inner_size(),
        };
        let screens = screens(target.available_monitors());
        let place = want.session.as_ref().and_then(|s| s.place).filter(|p| p.on_screen(&screens));
        let mut b = WindowBuilder::new().with_title("Bumpyerion").with_inner_size(size).with_min_inner_size(LogicalSize::new(640.0, 400.0));
        if let Some(p) = place {
            b = at_place(b, p);
        } else if let Some(at) = want.at {
            b = b.with_position(place_for(at, self.window.scale_factor()));
        } else if let Ok(p) = self.window.outer_position() {
            b = b.with_position(tao::dpi::PhysicalPosition::new(p.x + 40, p.y + 40));
        }
        let wid = self.next_wid;
        let events = Events { proxy: self.events.proxy.clone(), win: wid };
        let made = b.build(target).ok().and_then(|w| build_chrome(&w, self.ext, self.proxy_port, events.clone()).ok().map(|c| (w, c)));
        let Some((window, chrome)) = made else {
            self.set_status("Couldn't open a new window");
            self.put_tabs(want.tabs);
            self.push_state();
            return;
        };
        self.next_wid += 1;
        set_icon(&window, self.settings.look.as_ref());
        self.others.push(Win {
            wid,
            tabs: Vec::new(),
            side: None,
            leaving: None,
            kept: Vec::new(),
            toast_view: None,
            menu_view: None,
            sub_view: None,
            pops: Default::default(),
            shot_view: None,
            panel_view: None,
            head_view: None,
            low: None,
            low_head: None,
            cinema: None,
            showing: None,
            coming: false,
            page_seq: 0,
            gone: None,
            chrome,
            window,
            events,
            active: None,
            split: None,
            mru: Vec::new(),
            cyc: None,
            cycling: false,
            panel_open: false,
            panel_name: String::new(),
            panel_local: false,
            menu_at: None,
            toast_act: None,
            toast_kind: "",
            status: String::new(),
            status_ttl: 0,
            focused: String::new(),
            hold: self.hold,
            place,
        });
        self.enter(wid);
        if let Some(r) = want.snap {
            fill(&self.window, r);
        }
        match want.session {
            Some(s) => self.restore(&s),
            None if want.tabs.is_empty() => self.new_tab(""),
            None => self.put_tabs(want.tabs),
        }
        self.front = wid;
        self.window.set_focus();
    }

    /// Close one of several windows. Its tabs can be reopened with Ctrl+Shift+T.
    fn close_window(&mut self, wid: u32) {
        if self.others.is_empty() || !self.enter(wid) {
            return;
        }
        for t in self.tabs.iter().filter(|t| !t.private && is_real_url(&t.url)) {
            self.closed.push(ClosedTab { url: t.url.clone(), title: t.title.clone(), pinned: t.pinned, group: t.group, win: wid });
        }
        let extra = self.closed.len().saturating_sub(20);
        self.closed.drain(..extra);
        // Before another window is picked: pages that still download something move there.
        for t in std::mem::take(&mut self.tabs) {
            self.park(t.id, t.view);
        }
        for s in [self.side.take(), self.low.take()].into_iter().flatten() {
            self.park(s.id, Some(s.view));
        }
        let next = self.others.iter().find(|w| w.wid == self.front).or(self.others.last()).map(|w| w.wid);
        if let Some(next) = next {
            self.enter(next);
            // Hidden pages of running downloads must outlive the window they started in.
            for (_, v) in &self.parked {
                move_view(v, &self.window);
            }
            self.others.retain(|w| w.wid != wid);
            self.front = next;
            self.restack();
            self.push_state();
        }
    }

    /// After every event: open and close windows, and show changes everywhere.
    fn settle(&mut self, target: &EventLoopWindowTarget<(u32, UserEvent)>) {
        // The break reminder uses the same small window on top of everything as a dragged tab.
        if let Some((text, left)) = &mut self.nudge {
            if self.nudge_view.is_none() && *left > 0 {
                let look = serde_json::json!({ "title": text.as_str(), "w": 380, "look": self.settings.look });
                let at = target.primary_monitor().map_or((40, 40), |m| (m.position().x + m.size().width as i32 / 2 - (190.0 * m.scale_factor()) as i32, m.position().y + 40));
                self.nudge_view = Ghost::new(target, &look, at, self.ext, self.proxy_port, self.events.clone());
            } else if *left == 0 {
                self.nudge = None;
                self.nudge_view = None;
            }
        }
        if let Some(what) = self.ghost_want.take() {
            self.ghost_show(target, &what);
        }
        if !self.locked {
            for w in std::mem::take(&mut self.want) {
                self.open_window(target, w);
            }
        }
        for w in std::mem::take(&mut self.closing) {
            self.close_window(w);
        }
        if self.stale.take() && !self.others.is_empty() {
            let (now, rest) = (self.wid, self.others.iter().map(|w| w.wid).collect::<Vec<_>>());
            for w in rest {
                self.enter(w);
                self.push_state();
            }
            self.enter(now);
            self.stale.set(false);
        }
    }

    // ---- layout ---------------------------------------------------------

    fn top_h(&self) -> f64 {
        control::tool_bar_height(self.settings.tab_size)
            + if self.settings.show_tabbar { control::tab_bar_height(self.settings.tab_size) } else { 0.0 }
            + if self.settings.bookmarks_bar { BOOKMARKS_H } else { 0.0 }
    }

    fn side_w(&self) -> f64 {
        if self.settings.show_sidebar { control::side_width(self.settings.side_size) } else { 0.0 }
    }

    /// The upper panel, or the one before it, is on the screen.
    fn panel_seen(&self) -> bool {
        self.leaving.is_some() || self.side.is_some() && self.side_in
    }

    fn side_panel_w(&self) -> f64 {
        // Not before there is something to show.
        if self.panel_seen() || self.low.is_some() { self.settings.side_panel_w as f64 } else { 0.0 }
    }

    /// The whole page area (x, y, width, height) in logical pixels.
    fn page_geom(&self) -> (f64, f64, f64, f64) {
        let scale = self.window.scale_factor();
        let size = self.window.inner_size().to_logical::<f64>(scale);
        // Big panels float over the page (like the Menu); only small chrome-only menus still dock.
        let panel = if self.panel_open && (self.panel_local || self.settings.panel_pinned && !self.never_docks()) { PANEL_W } else { 0.0 };
        let top = self.top_h();
        let spw = self.side_panel_w();
        // The side panel floats over the page unless it is pinned, then the page makes room for it.
        let left = self.side_w() + if self.settings.side_docked { spw } else { 0.0 };
        ((left), top, (size.width - left - panel).max(1.0), (size.height - top).max(1.0))
    }

    fn mk_rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect {
            position: LogicalPosition::new(x, y).into(),
            size: WLogicalSize::new(w.max(1.0), h.max(1.0)).into(),
        }
    }

    /// The active tab's area: the whole page, or the left half in split view.
    fn content_rect(&self) -> Rect {
        let (x, y, mut w, h) = self.page_geom();
        if self.settle || self.side.is_none() && self.leaving.is_some() && self.settings.side_docked {
            // A pinned panel comes or goes: the page is moved and made smaller one after the other. Both at once shows a gap.
            w += self.side_panel_w();
        }
        if self.split.is_some() {
            Self::mk_rect(x, y, ((w - SPLIT_GAP) / 2.0).floor(), h)
        } else {
            Self::mk_rect(x, y, w, h)
        }
    }

    fn split_rect(&self) -> Rect {
        let (x, y, w, h) = self.page_geom();
        let lw = ((w - SPLIT_GAP) / 2.0).floor();
        Self::mk_rect(x + lw + SPLIT_GAP, y, w - lw - SPLIT_GAP, h)
    }

    /// Where the side panel's webview goes (below its 36px header, which the chrome draws).
    /// Where the side panel is now: outside the window until it has something to show.
    fn side_place(&self) -> Rect {
        let mut r = self.side_rect();
        if !self.side_in {
            r.position = LogicalPosition::new(-5000.0, 0.0).into();
        }
        r
    }

    /// Top and height for the upper (false) or lower (true) side panel, header included.
    fn side_part(&self, lower: bool) -> (f64, f64) {
        let size = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        let (top, h) = (self.top_h(), (size.height - self.top_h()).max(1.0));
        let two = self.low.is_some() && (self.side.is_some() || self.leaving.is_some());
        if !two { (top, h) } else if lower { (top + h / 2.0, h / 2.0) } else { (top, h / 2.0) }
    }

    fn side_part_rect(&self, lower: bool) -> Rect {
        let (top, h) = self.side_part(lower);
        Self::mk_rect(self.side_w(), top + SIDE_HEAD_H, self.settings.side_panel_w as f64, h - SIDE_HEAD_H)
    }

    fn side_rect(&self) -> Rect {
        self.side_part_rect(self.flipped)
    }

    fn chrome_rect(&self) -> Rect {
        let scale = self.window.scale_factor();
        let size = self.window.inner_size().to_logical::<f64>(scale);
        Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: WLogicalSize::new(size.width.max(1.0), size.height.max(1.0)).into(),
        }
    }

    /// A page draws itself here first: as big as it will be, but outside the window.
    fn away_rect(&self) -> Rect {
        let mut r = self.content_rect();
        r.position = LogicalPosition::new(-9000.0, 0.0).into();
        r
    }

    fn relayout(&self) {
        put(&self.chrome, self.chrome_rect());
        for t in &self.tabs {
            if let Some(v) = &t.view {
                put(v, if self.coming && self.active == Some(t.id) { self.away_rect() } else { self.content_rect() });
            }
        }
        if let Some(sid) = self.split {
            if let Some(v) = self.tabs.iter().find(|t| t.id == sid).and_then(|t| t.view.as_ref()) {
                put(v, self.split_rect());
            }
        }
        if let Some(s) = &self.side {
            put(&s.view, self.side_place());
        }
        if let Some(s) = &self.leaving {
            put(&s.view, self.side_rect());
        }
        if let Some(s) = &self.low {
            put(&s.view, self.side_part_rect(!self.flipped));
        }
        if let Some(h) = &self.low_head {
            put(h, Self::mk_rect(self.side_w(), self.side_part(!self.flipped).0, self.settings.side_panel_w as f64, SIDE_HEAD_H));
        }
        if let Some(h) = &self.head_view {
            put(h, self.head_rect());
        }
        if let Some(p) = &self.panel_view {
            put(p, self.panel_rect());
        }
        for p in &self.pops {
            if let Some(v) = &p.view {
                put(v, self.pop_rect(p));
            }
        }
        if let Some(m) = &self.sub_view {
            put(m, self.sub_rect());
        }
        if let Some(m) = &self.menu_view {
            put(m, self.menu_rect());
        }
        if let Some(v) = &self.toast_view {
            put(v, self.toast_rect());
        }
        if let Some(v) = &self.shot_view {
            let (x, y, w, h) = self.page_geom();
            put(v, Self::mk_rect(x, y, w, h));
        }
        if let Some(v) = self.cinema_view() {
            put(v, self.chrome_rect());
        }
    }

    /// The web engine has to hear that the window moved. Otherwise it thinks its pages are still where they were, for
    /// example on the other screen: lists open, and clicks land, beside the mouse.
    fn tell_moved(&self) {
        let own = [Some(&self.chrome), self.panel_view.as_ref(), self.menu_view.as_ref(), self.sub_view.as_ref(), self.head_view.as_ref(), self.low_head.as_ref(), self.toast_view.as_ref(), self.shot_view.as_ref(), self.gone.as_ref()];
        let pages = self.tabs.iter().filter_map(|t| t.view.as_ref()).chain(self.side.iter().chain(&self.low).chain(&self.leaving).chain(self.kept.iter()).map(|s| &s.view));
        for v in own.into_iter().flatten().chain(pages).chain(self.pops.iter().filter_map(|p| p.view.as_ref())) {
            notify_moved(v);
        }
    }

    fn cinema_view(&self) -> Option<&WebView> {
        let id = self.cinema?.0;
        let tab = self.tabs.iter().find(|t| t.id == id && (self.active == Some(id) || self.split == Some(id)));
        tab.and_then(|t| t.view.as_ref()).or_else(|| self.side.as_ref().filter(|s| s.id == id).map(|s| &s.view))
    }

    /// A page starts or stops filling the screen: the window and the page grow with it.
    fn set_cinema(&mut self, id: u32, on: bool) {
        match self.cinema {
            None if on && !self.locked => {
                self.cinema = Some((id, self.window.fullscreen().is_some()));
                if self.cinema_view().is_none() {
                    self.cinema = None; // nobody sees this page
                    return;
                }
                self.window.set_fullscreen(Some(tao::window::Fullscreen::Borderless(None)));
            }
            Some((now, was)) if !on && now == id => {
                self.cinema = None;
                if !was {
                    self.window.set_fullscreen(None);
                }
            }
            _ => return,
        }
        self.relayout();
        self.restack();
        self.push_state();
    }

    fn leave_cinema(&mut self) {
        let Some((id, _)) = self.cinema else { return };
        self.run_in_page(id, "document.exitFullscreen && document.exitFullscreen().catch(function () {})");
        self.set_cinema(id, false);
    }

    /// Everything that floats goes in front of the pages, in this order.
    fn restack(&self) {
        let side = self.side.as_ref().map(|s| &s.view);
        let before = self.leaving.as_ref().map(|s| &s.view);
        let low = self.low.as_ref().map(|s| &s.view);
        // From the front to the back, each right behind the one before it. The other way round, each of them would be
        // in front of all the others for a moment: a panel over the menu, for example.
        let (full, mut front) = (self.cinema_view(), None::<&WebView>);
        for v in [full, self.pops[1].view.as_ref(), self.pops[0].view.as_ref(), self.sub_view.as_ref(), self.menu_view.as_ref(), self.toast_view.as_ref(), self.shot_view.as_ref(), self.panel_view.as_ref(), self.low_head.as_ref(), low, self.head_view.as_ref(), before, side].into_iter().flatten() {
            if front.is_some() && full.is_some_and(|f| std::ptr::eq(f, v)) {
                continue; // a panel that fills the screen is already in front
            }
            raise_under(v, front);
            front = Some(v);
        }
        // The page you picked, in front of the other pages.
        if let Some(v) = self.active_view().filter(|v| !self.coming && !full.is_some_and(|f| std::ptr::eq(f, *v))) {
            raise_under(v, front);
        }
    }

    fn head_rect(&self) -> Rect {
        // The bar stays for the next panel, outside the window.
        let x = if self.panel_seen() { self.side_w() } else { -5000.0 };
        Self::mk_rect(x, self.side_part(self.flipped).0, self.settings.side_panel_w as f64, SIDE_HEAD_H)
    }

    /// The colour of Bumpyerion's own panels, so they don't flash white before they are drawn.
    fn own_back(&self) -> (u8, u8, u8, u8) {
        let c = self.head_vars["bg2"].as_str().and_then(|c| u32::from_str_radix(c.strip_prefix('#')?, 16).ok().filter(|_| c.len() == 7)).unwrap_or(0x14141c);
        ((c >> 16) as u8, (c >> 8) as u8, c as u8, 255)
    }

    /// The side panel's little header (name, pin, reload, open as tab, close) floats over the page too.
    fn make_head(&mut self) {
        let back = self.own_back();
        let (ev, lower) = (self.events.clone(), self.flipped);
        let init = format!("window.__init = {};", serde_json::json!({ "vars": self.head_vars }));
        let view = new_view(self.ext)
            .with_background_color(back)
            .with_bounds(self.head_rect())
            // Same proxy config as every other view, or WebView2 refuses to share its browser process.
            .with_proxy_config(ProxyConfig::Http(ProxyEndpoint { host: "127.0.0.1".into(), port: self.proxy_port.to_string() }))
            .with_html(HEAD_HTML)
            .with_initialization_script_for_main_only(init, true)
            .with_ipc_handler(move |req| {
                let _ = ev.send_event(UserEvent::HeadMsg(req.body().to_string(), lower));
            })
            .build_as_child(&self.window);
        self.head_view = view.ok();
        self.relayout();
        self.push_head();
    }

    fn push_head(&self) {
        // The name of the one you see: the next panel may still be on its way.
        if let (Some(h), Some(s)) = (&self.head_view, self.leaving.as_ref().or(self.side.as_ref())) {
            let body = serde_json::json!({
                "name": if s.name.is_empty() { s.site.clone() } else { s.name.clone() },
                "lock": s.url.starts_with("https:"),
                "pinned": self.settings.side_docked,
                "muted": self.settings.muted_panels.contains(&s.site)
            });
            let _ = h.evaluate_script(&format!("window.__set && window.__set({body})"));
        }
    }

    fn on_head_msg(&mut self, raw: &str) {
        let Ok(m) = serde_json::from_str::<Value>(raw) else { return };
        let cmd = match m["a"].as_str() {
            Some("sleep") => {
                if let Some(u) = self.side.as_ref().map(|s| s.site.clone()) {
                    self.on_ipc(&serde_json::json!({ "cmd": "side_sleep", "url": u }).to_string());
                }
                return;
            }
            Some("mute") => {
                let Some(s) = &self.side else { return };
                let list = &mut self.settings.muted_panels;
                let on = !list.contains(&s.site);
                list.retain(|x| *x != s.site);
                if on {
                    list.push(s.site.clone());
                    let extra = list.len().saturating_sub(50);
                    list.drain(..extra);
                }
                mute_view(&s.view, on);
                self.settings.save();
                self.push_head();
                return;
            }
            Some("pin") => {
                let now = !self.settings.side_docked;
                self.on_ipc(&serde_json::json!({ "cmd": "side_dock", "docked": now }).to_string());
                self.push_head();
                return;
            }
            Some("reload") => "side_reload",
            Some("tab") => "side_to_tab",
            Some("newtab") => "side_to_newtab",
            Some("close") => "side_close",
            _ => return,
        };
        self.on_ipc(&serde_json::json!({ "cmd": cmd }).to_string());
    }

    fn menu_rect(&self) -> Rect {
        let mut r = self.menu_place();
        if !self.menu_up {
            r.position = LogicalPosition::new(-5000.0, 0.0).into(); // it still draws itself
        }
        r
    }

    fn menu_place(&self) -> Rect {
        let scale = self.window.scale_factor();
        let size = self.window.inner_size().to_logical::<f64>(scale);
        let top = self.top_h();
        if let Some((x, y, w, h)) = self.menu_at {
            // A dropdown under a bookmark folder: keep it inside the window.
            let w = w.min(size.width);
            return Self::mk_rect(x.min(size.width - w).max(0.0), y, w, h.min(size.height - y - 6.0).max(40.0));
        }
        Self::mk_rect((size.width - PANEL_W).max(0.0), top, PANEL_W.min(size.width), (size.height - top).max(1.0))
    }

    /// Beside the menu, next to its row, and never outside the window.
    fn sub_rect(&self) -> Rect {
        let size = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        let (top, w) = (self.top_h(), 330.0_f64.min(size.width));
        let h = self.sub_at.1.min(size.height - top - 8.0).max(40.0);
        let y = (top + self.sub_at.0 - 12.0).min(size.height - h - 8.0).max(top);
        Self::mk_rect((size.width - PANEL_W - w).max(0.0), y, w, h)
    }

    fn pop_rect(&self, p: &Pop) -> Rect {
        let size = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        let (x, y, w, h) = p.at;
        let x = x.min(size.width - w).max(0.0);
        Self::mk_rect(x, y, w.min(size.width - x).max(100.0), h.min(size.height - y - 8.0).max(40.0))
    }

    /// Draw a pop-up over the page. The toolbar keeps the keyboard.
    fn pop_show(&mut self, n: usize, msg: &Value) {
        if self.locked {
            return;
        }
        let f = |k: &str| msg[k].as_f64().filter(|v| (0.0..20_000.0).contains(v)).unwrap_or(0.0);
        let init = serde_json::json!({ "items": msg["items"], "sel": msg["sel"], "v": msg["v"], "vars": msg["vars"], "tip": msg["tip"] });
        let p = &mut self.pops[n];
        p.at = (f("x"), f("y"), f("w"), f("h"));
        p.last = init.clone();
        let was = std::mem::replace(&mut p.on, true);
        let p = &self.pops[n];
        if let Some(v) = &p.view {
            let _ = v.evaluate_script(&format!("window.__load && window.__load({init})"));
            let _ = v.set_bounds(self.pop_rect(p));
            if !was {
                let _ = v.set_visible(true);
                self.restack();
            }
            return;
        }
        self.pop_make(n, &init, true);
    }

    fn pop_make(&mut self, n: usize, init: &Value, show: bool) {
        let ev = self.events.clone();
        self.pops[n].view = new_view(self.ext)
            .with_background_color(self.own_back())
            .with_bounds(self.pop_rect(&self.pops[n]))
            .with_visible(show)
            .with_focused(false)
            .with_proxy_config(ProxyConfig::Http(ProxyEndpoint { host: "127.0.0.1".into(), port: self.proxy_port.to_string() }))
            .with_html(include_str!("suggest.html").replace("__IC__", ICONS))
            .with_initialization_script_for_main_only(format!("window.__init = {init};"), true)
            .with_ipc_handler(move |req| {
                let _ = ev.send_event(UserEvent::PopMsg(n, req.body().to_string()));
            })
            .build_as_child(&self.window)
            .ok();
        if show {
            self.relayout(); // Linux: the first placement can be off
            self.restack();
            // Linux: keys go to the view under the mouse, unless one has the keyboard for sure.
            #[cfg(target_os = "linux")]
            if n == 0 {
                self.focused.clear();
                self.focus_view("chrome");
            }
        }
    }

    fn pop_hide(&mut self, n: usize) {
        self.pops[n].on = false;
        // Kept for the next time. Linux: a view that was hidden can stay black.
        #[cfg(target_os = "linux")]
        if self.pops[n].view.take().is_some() {
            use gtk::prelude::WidgetExt;
            if let Some(v) = self.active_view() {
                wry::WebViewExtUnix::webview(v).queue_draw();
            }
        }
        if let Some(v) = &self.pops[n].view {
            let _ = v.set_visible(false);
        }
    }

    fn on_pop_msg(&mut self, n: usize, raw: &str) {
        let Ok(m) = serde_json::from_str::<Value>(raw) else { return };
        if m["ready"] == 1 {
            // It was still being made when the last list came.
            if let Pop { on: true, view: Some(v), last, .. } = &self.pops[n] {
                let _ = v.evaluate_script(&format!("window.__load({last})"));
            }
            return;
        }
        let (Some(i), Some(v)) = (m["i"].as_u64(), m["v"].as_u64()) else { return };
        let how = m["how"].as_str().filter(|h| ["tab", "x", "fill"].contains(h)).unwrap_or("");
        if how == "x" || how == "fill" {
            // The list took the keyboard with this click: back to the bar.
            self.focused.clear();
            let _ = self.chrome.focus();
            self.focus_view("chrome");
        }
        let _ = self.chrome.evaluate_script(&format!("window.ferrox && window.ferrox.sugPick({i}, {v}, '{how}')"));
    }

    /// Show a list beside the menu.
    fn open_sub(&mut self, msg: &Value) {
        if self.menu_view.is_none() {
            return;
        }
        if let Some(y) = msg["y"].as_f64() {
            self.sub_at.0 = y;
        }
        // A good guess, so it does not have to grow when it is first shown.
        self.sub_at.1 = msg["h"].as_f64().unwrap_or(200.0);
        let init = serde_json::json!({ "items": msg["items"], "vars": msg["vars"] });
        if let Some(v) = &self.sub_view {
            let _ = v.evaluate_script(&format!("window.__load({init})"));
            return; // it says how high it is, and is shown then
        }
        let ev = self.events.clone();
        self.sub_view = new_view(self.ext)
            .with_background_color(self.own_back())
            .with_bounds(self.sub_rect())
            .with_visible(cfg!(target_os = "linux")) // one that starts hidden stays black there
            .with_focused(false)
            .with_proxy_config(ProxyConfig::Http(ProxyEndpoint { host: "127.0.0.1".into(), port: self.proxy_port.to_string() }))
            .with_html(MENU_HTML.replace("__IC__", ICONS))
            .with_initialization_script_for_main_only(format!("window.__init = {init};"), true)
            .with_ipc_handler(move |req| {
                let _ = ev.send_event(UserEvent::SubMsg(req.body().to_string()));
            })
            .build_as_child(&self.window)
            .ok();
        self.relayout(); // Linux: the first placement can be off
        self.restack();
    }

    fn on_sub_msg(&mut self, raw: &str) {
        let Ok(m) = serde_json::from_str::<Value>(raw) else { return };
        match m["k"].as_str() {
            Some("h") => {
                self.sub_at.1 = m["h"].as_f64().unwrap_or(200.0);
                let rect = self.sub_rect();
                if let Some(v) = &self.sub_view {
                    let _ = v.set_bounds(rect);
                    let _ = v.set_visible(true);
                }
                self.restack();
            }
            Some("pick") => {
                if let Some(i) = m["i"].as_u64() {
                    let how = m["how"].as_str().filter(|h| *h == "tab").unwrap_or("");
                    let _ = self.chrome.evaluate_script(&format!("window.ferrox && window.ferrox.subPick({i}, '{how}')"));
                }
            }
            Some("close") => self.close_menu(true),
            _ => {}
        }
    }

    /// The window fills the screen, or not any more.
    fn toggle_fullscreen(&mut self) {
        if self.cinema.is_some() {
            return self.leave_cinema();
        }
        let on = self.window.fullscreen().is_none();
        self.window.set_fullscreen(on.then_some(tao::window::Fullscreen::Borderless(None)));
        self.set_status(if on { "Full screen. Press F11 to go back" } else { "Full screen is off" });
        self.push_state();
    }

    /// Cut, copy or paste in the page.
    fn edit_page(&mut self, what: &str) {
        let Some(id) = self.active else { return };
        self.focused.clear();
        self.focus_view(&format!("t{id}"));
        if let Some(v) = self.active_view() {
            edit_view(v, what);
        }
    }

    fn open_menu(&mut self, items: &Value, vars: &Value) {
        let init = serde_json::json!({ "items": items, "vars": vars });
        let ev = self.events.clone();
        // On Linux a view has to be in its place from the start.
        self.menu_up = cfg!(target_os = "linux");
        self.menu_seq += 1;
        if !self.menu_up {
            // It tells when it is drawn. In case it never does:
            let (ev, seq) = (self.events.clone(), self.menu_seq);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(600));
                let _ = ev.send_event(UserEvent::MenuMsg(format!("{{\"k\":\"up\",\"n\":{seq}}}")));
            });
        }
        let script = format!("window.__init = {};", init);
        let view = new_view(self.ext)
            .with_background_color(self.own_back())
            .with_bounds(self.menu_rect())
            .with_proxy_config(ProxyConfig::Http(ProxyEndpoint { host: "127.0.0.1".into(), port: self.proxy_port.to_string() }))
            .with_html(MENU_HTML.replace("__IC__", ICONS))
            .with_focused(!self.menu_quiet)
            .with_initialization_script_for_main_only(script, true)
            .with_ipc_handler(move |req| {
                let _ = ev.send_event(UserEvent::MenuMsg(req.body().to_string()));
            })
            .build_as_child(&self.window);
        self.menu_view = view.ok();
        if self.menu_quiet {
            self.restack(); // the page keeps the keyboard
        } else if cfg!(target_os = "linux") {
            // A view that was just made doesn't get the keyboard there. The toolbar closes the menu on Esc.
            self.focus_view("chrome");
            self.restack();
        } else {
            self.focus_view("menu");
        }
        // Re-apply the bounds once the view exists: on Linux the first placement can be off by the screen scale.
        self.relayout();
    }

    /// Moves keyboard focus to a named view: "chrome", "panel", "menu", "shot", or "t<tab id>" (side panel too).
    fn focus_view(&mut self, which: &str) {
        if self.focused == which {
            return;
        }
        let view: Option<&WebView> = match which {
            "chrome" => Some(&self.chrome),
            "panel" => self.panel_view.as_ref(),
            "menu" => self.menu_view.as_ref(),
            "shot" => self.shot_view.as_ref(),
            t => t.strip_prefix('t').and_then(|n| n.parse::<u32>().ok()).and_then(|id| {
                if is_side(id) {
                    self.side.iter().chain(&self.low).find(|s| s.id == id).map(|s| &s.view)
                } else {
                    self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref())
                }
            }),
        };
        if let Some(v) = view {
            focus_webview(v);
            self.restack(); // on Linux this also pulls the page to the front
            self.focused = which.to_string();
        }
    }

    fn close_menu(&mut self, tell_chrome: bool) {
        if self.menu_view.is_some() {
            self.focused.clear();
        }
        self.sub_view = None;
        let was = self.menu_view.take().is_some();
        // A page that stands still does not draw the place where the menu was.
        #[cfg(target_os = "linux")]
        if was {
            use gtk::prelude::WidgetExt;
            for v in self.active_view().into_iter().chain(self.side.iter().chain(&self.low).map(|s| &s.view)) {
                wry::WebViewExtUnix::webview(v).queue_draw();
            }
        }
        if was && tell_chrome {
            let _ = self.chrome.evaluate_script("window.ferrox && window.ferrox.menuClosed()");
        }
    }

    fn on_menu_msg(&mut self, raw: &str) {
        let Ok(m) = serde_json::from_str::<Value>(raw) else { return };
        match m["k"].as_str() {
            Some("up") if m["n"].as_u64().is_none_or(|n| n == self.menu_seq as u64) => {
                if !std::mem::replace(&mut self.menu_up, true) {
                    if let Some(v) = &self.menu_view {
                        let _ = v.set_bounds(self.menu_place());
                    }
                }
            }
            Some("pick") => {
                if let Some(i) = m["i"].as_u64() {
                    self.close_menu(false);
                    let how = m["how"].as_str().filter(|h| ["tab", "edit"].contains(h)).unwrap_or("");
                    let _ = self.chrome.evaluate_script(&format!("window.ferrox && window.ferrox.menuPick({i}, '{how}')"));
                }
            }
            Some("sub") => {
                let i = m["i"].as_i64().unwrap_or(-1);
                if i < 0 && cfg!(target_os = "linux") {
                    self.sub_view = None;
                } else if let (true, Some(v)) = (i < 0, &self.sub_view) {
                    let _ = v.set_visible(false);
                }
                let _ = self.chrome.evaluate_script(&format!("window.ferrox && window.ferrox.menuSub({i}, {})", m["y"].as_f64().unwrap_or(0.0)));
            }
            Some("zoom") if m["a"] == "fullscreen" => {
                self.close_menu(true);
                self.toggle_fullscreen();
            }
            Some("zoom") => {
                if let Some(a) = m["a"].as_str().filter(|a| ["zoom_in", "zoom_out", "zoom_reset"].contains(a)) {
                    self.handle_shortcut(a);
                    let pct = self.active_tab().map_or(100, |t| (t.zoom * 100.0).round() as i64);
                    if let Some(v) = &self.menu_view {
                        let _ = v.evaluate_script(&format!("window.__zoom && window.__zoom({pct})"));
                    }
                }
            }
            Some("close") => self.close_menu(true),
            _ => {}
        }
    }

    /// Show or hide every page view (used while a dropdown or the palette is drawn by the
    /// browser UI, which sits underneath the page views).
    fn set_pages_visible(&self, vis: bool) {
        if vis && self.locked {
            return;
        }
        for t in self.tabs.iter().filter(|t| Some(t.id) == self.active || self.coming && Some(t.id) == self.showing) {
            if let Some(v) = &t.view {
                let _ = v.set_visible(vis);
            }
        }
        if let Some(sid) = self.split {
            if let Some(v) = self.tabs.iter().find(|t| t.id == sid).and_then(|t| t.view.as_ref()) {
                let _ = v.set_visible(vis);
            }
        }
        for sp in self.side.iter().chain(&self.low) {
            let _ = sp.view.set_visible(vis);
        }
        self.restack();
    }

    fn set_status(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_ttl = 4;
    }

    // ---- tabs -----------------------------------------------------------

    /// The injected page script with this session's privacy settings filled in.
    fn tab_script(&self, side: bool) -> String {
        let b = |v: bool| if v { "true" } else { "false" };
        TAB_SCRIPT
            .replace("__GPC__", b(self.settings.gpc))
            .replace("__POPUPS__", b(self.settings.block_popups))
            .replace("__SIDE__", b(side))
            .replace("__CTX__", b(self.settings.own_ctx))
            .replace("__SWIPE__", b(self.settings.gestures && !side))
            .replace("__STEAM__", b(self.settings.steam_tools))
            .replace("__PWGEN__", b(self.settings.pw_offer))
            .replace("__COOKIES__", b(self.settings.cookie_banners))
            .replace("__KEYS__", &self.keys_json())
    }

    /// Sites that may open any new tab: the ones allowed in the shield, and your own sidebar sites.
    fn may_open_tabs(&self) -> Vec<String> {
        let mut v: Vec<String> = self.settings.site_prefs.iter().filter(|(_, p)| p.tabs_ok).map(|(h, _)| h.clone()).collect();
        v.extend(self.settings.sidebar_sites.iter().filter_map(|s| store::host_of(&s.url)));
        v
    }

    /// The second check, for tabs a page did manage to ask for: bad sites, and more than one tab per click.
    fn is_junk_tab(&mut self, from: u32, url: &str) -> bool {
        let page = self.tabs.iter().find(|t| t.id == from).map(|t| t.url.clone()).unwrap_or_default();
        let host = store::host_of(&page);
        if !self.settings.block_popups || is_side(from) || host.is_some_and(|h| self.may_open_tabs().contains(&h)) {
            return false;
        }
        let (last, now) = (self.tab_opened, Instant::now());
        self.tab_opened = Some((from, now));
        #[cfg(not(windows))]
        if let Ok(mut t) = self.flags.opened.lock() {
            *t = Some((from, now));
        }
        self.proxy.ad_page(url, &page)
            || last.is_some_and(|(id, at)| id == from && now.duration_since(at) < Duration::from_millis(1500) && !self.page_clicked.is_some_and(|c| c > at))
    }

    /// You open this yourself, so it may be an ad.
    fn ad_ok(&self, id: u32, url: &str) {
        if let Ok(mut r) = self.proxy.refused.lock() {
            r.clear();
        }
        if ads::paid_click(url) || self.proxy.ad_page(url, "https://bumpyerion.invalid/") {
            if let Ok(mut t) = self.flags.ad_ok.lock() {
                *t = Some((id, Instant::now()));
            }
        }
    }

    /// An ad wanted to take the place of a page. The page stays; a tab that was still `empty` goes.
    fn ad_page(&mut self, id: u32, url: &str, empty: bool) {
        let t = self.tabs.iter().find(|t| t.id == id);
        let host = t.and_then(|t| store::host_of(&t.url));
        if host.is_some_and(|h| !empty && self.may_open_tabs().contains(&h)) || empty && t.is_some_and(|t| !t.by_page) {
            self.ad_ok(id, url);
            if let Some(v) = self.page_view(id) {
                let _ = v.load_url(url);
            }
            return;
        }
        if empty && self.tabs.len() > 1 {
            self.close_tab(id);
        }
        if cfg!(target_os = "linux") && !empty {
            // WebKit also asks for boxes inside the page. Those are no news.
            self.set_status("Blocked an ad");
            return self.push_state();
        }
        self.junk_note(id, url);
    }

    /// Say that a tab was stopped, with a button to open it after all.
    fn junk_note(&mut self, from: u32, url: &str) {
        let host = store::host_of(url).unwrap_or_default();
        self.set_status(format!("Blocked an ad page: {host}"));
        self.push_state();
        // A private page must not end up in a normal tab, and other notes are not pushed away.
        let private = self.tabs.iter().any(|t| t.id == from && t.private);
        if private || self.hold || self.locked || !self.wants("popup") || self.toast_view.is_some() && self.toast_kind != "popup" {
            return;
        }
        self.show_toast(alerts::Note { title: "Blocked an ad page".into(), text: host, go: "Open it", no: "Close", act: alerts::Go::Page(url.into()), kind: "popup" });
    }

    /// The part that stops junk tabs. It also runs inside boxes from other sites, where video players live.
    fn junk_script(&self) -> String {
        JUNK_SCRIPT.replace("__POPOK__", &serde_json::to_string(&self.may_open_tabs()).unwrap_or_else(|_| "[]".into()))
    }

    fn pip_sites(&self) -> Value {
        pip::sites(self.settings.pip_all, self.settings.site_prefs.iter().filter(|(_, p)| p.pip_ok).map(|(h, _)| h.as_str()))
    }

    fn video_script(&self) -> String {
        let mut free: Vec<&str> = PLAYERS.to_vec();
        free.extend(self.settings.site_prefs.iter().filter(|(_, p)| p.play_ok).map(|(h, _)| h.as_str()));
        let auto = if ["all", "none"].contains(&self.settings.autoplay.as_str()) { self.settings.autoplay.as_str() } else { "sound" };
        VIDEO_SCRIPT.replace("__AUTO__", auto).replace("__FREE__", &serde_json::json!(free).to_string())
    }

    fn keys_json(&self) -> String {
        serde_json::to_string(&self.settings.custom_keys).unwrap_or_else(|_| "[]".into())
    }

    /// Notes where you are on a page, and goes back there when this tab is opened again.
    fn spot_script(&self, id: u32) -> String {
        if !self.settings.keep_spot {
            return String::new();
        }
        let want = self.tabs.iter().find(|t| t.id == id && t.spot != (0, 0)).map(|t| serde_json::json!({ "u": t.url, "t": t.spot.0, "y": t.spot.1, "at": store::now_secs() * 1000 }));
        include_str!("spot.js").replace("__WANT__", &want.map_or("null".to_string(), |w| w.to_string()))
    }

    /// The colour this site had last time.
    #[cfg(windows)]
    fn back_of(&self, url: &str) -> Option<(u8, u8, u8, u8)> {
        self.backs.get(&store::host_of(url)?).copied()
    }

    fn build_view(&self, id: u32, url: &str, private: bool) -> wry::Result<WebView> {
        let v = self.make_view(id, url, private, if cfg!(windows) { self.away_rect() } else { self.content_rect() })?;
        #[cfg(windows)]
        let _ = v.set_background_color(if private { self.own_back() } else { self.back_of(url).unwrap_or_else(|| self.own_back()) });
        Ok(v)
    }

    fn make_view(&self, id: u32, url: &str, private: bool, bounds: Rect) -> wry::Result<WebView> {
        let ev_nav = self.events.clone();
        let flags_nav = self.flags.clone();
        let ads_nav = self.proxy.clone();
        // The page that is there now.
        let here = Arc::new(std::sync::Mutex::new(String::new()));
        let here2 = here.clone();
        let flags_perm = self.flags.clone();
        let flags_dl = self.flags.clone();
        let ev_title = self.events.clone();
        let ev_load = self.events.clone();
        let ev_new = self.events.clone();
        #[cfg(windows)]
        let flags_new = self.flags.clone();
        let ev_ipc = self.events.clone();
        let ev_dl = self.events.clone();
        let ev_dl_done = self.events.clone();

        let mut b = new_view(self.ext)
            .with_bounds(bounds)
            .with_proxy_config(ProxyConfig::Http(ProxyEndpoint {
                host: "127.0.0.1".into(),
                port: self.proxy_port.to_string(),
            }))
            .with_incognito(private)
            .with_initialization_script_for_main_only(self.tab_script(is_side(id)), true)
            .with_initialization_script_for_main_only(if is_side(id) { "" } else { include_str!("here.js") }, true)
            .with_initialization_script_for_main_only(if self.settings.block_popups && !is_side(id) { self.junk_script() } else { String::new() }, false)
            .with_initialization_script_for_main_only(self.video_script(), false)
            .with_initialization_script_for_main_only(music::script(self.settings.music && !private), true)
            .with_initialization_script_for_main_only(if self.settings.pip_button { pip::button(&self.pip_sites()) } else { String::new() }, false)
            .with_initialization_script_for_main_only(if self.settings.hide_nags && self.settings.adblock { include_str!("nag.js") } else { "" }, false)
            // On Linux the engine hides them itself.
            .with_initialization_script_for_main_only(if cfg!(windows) && self.settings.adblock { include_str!("hide.js") } else { "" }, true)
            .with_initialization_script_for_main_only(include_str!("block.js"), true)
            .with_initialization_script_for_main_only(if private { String::new() } else { include_str!("type.js").replace("__CFG__", &self.type_cfg()).replace("__KEY__", &self.type_key) }, true)
            .with_initialization_script_for_main_only(if is_side(id) { String::new() } else { self.warn_script() }, true)
            .with_initialization_script_for_main_only(if private || is_side(id) { String::new() } else { self.spot_script(id) }, true)
            // HTTPS-only mode and tracking-parameter stripping: refuse the navigation
            // and load the cleaned-up address instead.
            .with_navigation_handler(move |u: String| {
                if let Some(what) = u.strip_prefix(tls::BUTTON) {
                    let _ = ev_nav.send_event(UserEvent::BadChoice(id, what.trim_end_matches('/').to_string()));
                    return false;
                }
                // It opened a tab and now goes somewhere else itself: the ad is in the place you don't look.
                let under = flags_nav.opened.lock().is_ok_and(|t| t.is_some_and(|t| t.0 == id && t.1.elapsed() < Duration::from_millis(1200)));
                if flags_nav.no_ad_pages.load(Ordering::Relaxed) && !flags_nav.ad_ok.lock().is_ok_and(|t| t.is_some_and(|t| t.0 == id && t.1.elapsed() < Duration::from_secs(10))) {
                    let page = here.lock().map(|h| h.clone()).unwrap_or_default();
                    if under && !page.is_empty() && ads_nav.other_site(&u, &page) || ads_nav.ad_page(&u, if page.is_empty() { "https://bumpyerion.invalid/" } else { &page }) {
                        if let Ok(mut r) = ads_nav.refused.lock() {
                            r.clone_from(&u);
                        }
                        let _ = ev_nav.send_event(UserEvent::AdPage(id, u, page.is_empty()));
                        return false;
                    }
                }
                if flags_nav.https_only.load(Ordering::Relaxed) {
                    let plain = store::host_of(&u).is_some_and(|h| tls::allowed(&flags_nav, private, &h, tls::PLAIN));
                    if let Some(better) = privacy::upgrade_https(&u).filter(|_| !plain) {
                        let _ = ev_nav.send_event(UserEvent::Load(id, better));
                        return false;
                    }
                }
                if flags_nav.strip_tracking.load(Ordering::Relaxed) {
                    if let Some(clean) = privacy::strip_tracking(&u) {
                        let _ = ev_nav.send_event(UserEvent::Load(id, clean));
                        return false;
                    }
                }
                true
            })
            // Sites that ask for camera, microphone, location or notifications are
            // refused when blocked in Settings; otherwise Windows asks as usual.
            .with_permission_handler(move |kind: PermissionKind| {
                let f = &flags_perm;
                let block = match kind {
                    PermissionKind::Camera => f.block_camera.load(Ordering::Relaxed),
                    PermissionKind::Microphone => f.block_mic.load(Ordering::Relaxed),
                    PermissionKind::Geolocation => f.block_location.load(Ordering::Relaxed),
                    PermissionKind::Notifications => f.block_notifications.load(Ordering::Relaxed),
                    _ => false,
                };
                if block { PermissionResponse::Deny } else { PermissionResponse::Default }
            })
            .with_ipc_handler(move |req| {
                let _ = ev_ipc.send_event(UserEvent::TabMsg(id, req.body().to_string()));
            })
            .with_document_title_changed_handler(move |t| {
                let _ = ev_title.send_event(UserEvent::Title(id, t));
            })
            .with_on_page_load_handler(move |evt: PageLoadEvent, u: String| {
                if let Ok(mut h) = here2.lock() {
                    *h = if is_real_url(&u) { u.clone() } else { String::new() };
                }
                let ev = match evt {
                    PageLoadEvent::Started => UserEvent::Url(id, u),
                    PageLoadEvent::Finished => UserEvent::Loaded(id, u),
                };
                let _ = ev_load.send_event(ev);
            })
            .with_download_started_handler(move |src: String, path: &mut PathBuf| {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(store::sanitize_filename)
                    .unwrap_or_else(|| store::filename_from_url(&src));
                let dir = store::download_folder(&flags_dl.download_dir.lock().map(|d| d.clone()).unwrap_or_default());
                let _ = std::fs::create_dir_all(&dir);
                // The engine picked its name for its own folder; find the real one, then look in ours.
                let base = path.parent().and_then(|p| store::same_name(p, &name, &src)).and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or(name);
                let old = store::same_name(&dir, &base, &src);
                *path = store::unique_path(&dir, old.as_ref().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or(&base));
                let _ = ev_dl.send_event(UserEvent::DlStart(id, src, path.clone(), old));
                true
            })
            .with_download_completed_handler(move |src, path, ok| {
                let _ = ev_dl_done.send_event(UserEvent::DlDone(src, path, ok));
            });

        #[cfg(not(target_os = "linux"))]
        {
            b = b.with_new_window_req_handler(move |u, f| {
                if is_popup(&u, f.size.is_some(), f.position.is_some()) && input_just_now() {
                    return NewWindowResponse::Allow; // a small window of its own that can answer the page
                }
                // Blank windows (e.g. a Document PiP request) must not become empty tabs.
                if !is_blank(&u) {
                    if let Ok(mut t) = flags_new.opened.lock() {
                        *t = Some((id, Instant::now()));
                    }
                    let _ = ev_new.send_event(UserEvent::OpenUrl(id, u));
                }
                NewWindowResponse::Deny
            });
        }
        b = if url.is_empty() {
            b.with_html(self.corner_html())
        } else {
            b.with_url(url)
        };
        let built = b.build_as_child(&self.window);
        #[cfg(windows)]
        if let Ok(v) = &built {
            dlop::watch(v);
            ads::watch(v, self.proxy.clone());
            watch_boxes(v, id, self.events.clone());
            watch_address(v, id, self.events.clone());
            tls::watch(v, id, self.events.clone(), self.flags.clone(), private);
            watch_fullscreen(v, id, self.events.clone());
            watch_icon(v, id, self.events.clone());
        }
        #[cfg(target_os = "linux")]
        if let Ok(v) = &built {
            linux_download_unshowable(v);
            ads::watch(v, self.proxy.clone());
            if self.settings.adblock && !store::host_of(url).is_some_and(|h| self.proxy.allows(&h)) {
                ads::rules::set(v, self.ad_rules);
            }
            watch_address(v, id, self.events.clone());
            tls::watch(v, id, self.events.clone(), self.flags.clone(), private);
            watch_fullscreen(v, id, self.events.clone());
            linux_popups(&wry::WebViewExtUnix::webview(v), id, ev_new);
        }
        self.restack(); // a new page starts out in front of everything
        built
    }

    fn push_tab(&mut self, title: &str, url: &str, awake: bool, private: bool) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let view = if awake { self.build_view(id, url, private).ok() } else { None };
        self.tabs.push(Tab {
            id,
            title: title.to_string(),
            url: url.to_string(),
            view,
            last_active: Instant::now(),
            zoom: 1.0,
            from: None,
            by_page: false,
            shown: false,
            private,
            pinned: false,
            group: 0,
            muted: false,
            audible: false,
            vol: 1.0,
            busy: (awake && !url.is_empty()).then(Instant::now),
            mem: 0,
            moved: false,
            spot: (0, 0),
            rest: Rest::default(),
        });
        id
    }

    fn new_tab(&mut self, url: &str) {
        self.open_tab(url, false);
    }

    fn open_tab(&mut self, url: &str, private: bool) {
        let host = store::host_of(url).map_or("Loading...".into(), |h| h.trim_start_matches("www.").to_string());
        let title = if private { "Private tab" } else if url.is_empty() { "Bumpy Corner" } else { &host };
        let from = self.active;
        self.ad_ok(self.next_id, url);
        let id = self.push_tab(title, url, true, private);
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id && !url.is_empty()) {
            t.from = from;
        }
        self.activate(id);
    }

    /// Rebuild a sleeping tab's page.
    fn wake(&mut self, id: u32) {
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else { return };
        if !self.tabs[idx].hibernated() {
            return;
        }
        let url = self.tabs[idx].url.clone();
        let private = self.tabs[idx].private;
        let view = self.build_view(id, &url, private).ok();
        self.tabs[idx].view = view;
        self.tabs[idx].busy = (!url.is_empty()).then(Instant::now);
        let z = self.tabs[idx].zoom;
        if z != 1.0 {
            if let Some(v) = &self.tabs[idx].view {
                let _ = v.zoom(z);
            }
        }
    }

    fn activate(&mut self, id: u32) {
        if self.cinema.is_some_and(|c| c.0 != id) {
            self.leave_cinema();
        }
        if self.side.is_some() && !self.settings.side_docked {
            // A floating panel closes when you switch tabs.
            self.stash_side();
        }
        if !self.tabs.iter().any(|t| t.id == id) {
            return;
        }
        // Clicking the other half of a split view swaps the two halves.
        if self.split == Some(id) {
            let old = self.active;
            self.split = old.filter(|a| *a != id && self.tabs.iter().any(|t| t.id == *a));
        }
        self.wake(id);
        if let Some(sid) = self.split {
            self.wake(sid);
        }
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
            t.last_active = Instant::now();
        }
        self.active = Some(id);
        self.rest_pages();
        if !self.cycling {
            self.cyc = None;
            self.mru.retain(|x| *x != id);
            self.mru.insert(0, id);
            self.mru.truncate(200);
        }
        let split = self.split;
        // On Windows a page that was hidden (or is new) has no picture yet. The old one stays until it has.
        let old = self.showing.filter(|o| *o != id && self.tabs.iter().any(|t| t.id == *o && t.view.is_some()));
        self.coming = cfg!(windows) && !self.locked && split.is_none() && self.cinema.is_none() && (old.is_some() || self.gone.is_some());
        self.page_seq += 1;
        for t in &self.tabs {
            if let Some(v) = &t.view {
                if t.id == id && self.coming {
                    put(v, self.away_rect());
                    let _ = v.set_visible(true);
                    let _ = v.focus();
                    // One that was made just now tells by itself (here.js).
                    if t.busy.is_none_or(|b| b.elapsed() > Duration::from_millis(300)) {
                        self.tell_drawn(v, self.page_seq);
                    }
                    continue;
                }
                let show = !self.locked && (t.id == id || Some(t.id) == split || self.coming && Some(t.id) == old);
                if t.id == id {
                    put(v, self.content_rect());
                } else if Some(t.id) == split {
                    put(v, self.split_rect());
                }
                let _ = v.set_visible(show);
                if t.id == id {
                    let _ = v.focus();
                }
            }
        }
        if self.coming {
            let busy = self.tabs.iter().any(|t| t.id == id && t.busy.is_some());
            let (ev, seq) = (self.events.clone(), self.page_seq);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(if busy { 650 } else { 200 }));
                let _ = ev.send_event(UserEvent::PageReady(seq));
            });
        } else {
            self.showing = Some(id);
            self.gone = None;
        }
        self.restack();
        self.push_state();
    }

    /// Ask a page that is there already to say when it has drawn itself again (two frames and a bit), and in which colour.
    fn tell_drawn(&self, v: &WebView, n: u32) {
        let tell = BACK_JS.replace("k:'KIND'", &format!("k:'here',n:{n}"));
        let _ = v.evaluate_script(&format!("requestAnimationFrame(function(){{requestAnimationFrame(function(){{var i=0;(function w(){{if(++i<40&&!performance.getEntriesByType('paint').length)return setTimeout(w,16);setTimeout(function(){{{tell}}},15)}})()}})}})"));
    }

    /// The new page is drawn: it moves in front, and only then the old one goes.
    fn page_ready(&mut self, seq: u32) {
        if seq != self.page_seq || !std::mem::take(&mut self.coming) {
            return;
        }
        if self.locked {
            return;
        }
        self.showing = self.active;
        if let Some(v) = self.active_view() {
            put(v, self.content_rect());
        }
        self.restack();
        for t in &self.tabs {
            if let Some(v) = t.view.as_ref().filter(|_| Some(t.id) != self.active && Some(t.id) != self.split) {
                let _ = v.set_visible(false);
            }
        }
        self.gone = None;
        self.relayout();
    }

    /// The page in front is about to go: keep its picture until the next one is there.
    fn keep_front(&mut self, id: u32, view: Option<WebView>) -> Option<WebView> {
        if !cfg!(windows) || self.showing != Some(id) || self.locked || self.gone.is_some() || view.is_none() {
            return view;
        }
        if let Some(v) = &view {
            mute_view(v, true);
        }
        self.gone = view;
        self.showing = None;
        None
    }

    /// Pages nobody sees use less memory. Called every second, and when another page is shown.
    fn rest_pages(&mut self) {
        let away = self.window.is_minimized();
        let (active, split) = (self.active, self.split);
        for t in self.tabs.iter_mut() {
            let hidden = !t.audible && (away || (Some(t.id) != active && Some(t.id) != split));
            match &t.view {
                Some(v) => if let Some(low) = t.rest.tick(hidden) { save_memory(v, low) },
                None => t.rest = Rest::default(),
            }
        }
        for s in self.side.iter_mut().chain(&mut self.low) {
            if let Some(low) = s.rest.tick(away) {
                save_memory(&s.view, low);
            }
        }
        // The last ones stay drawn: that needs their memory.
        let cold = if self.settings.warm_panels { self.kept.len().saturating_sub(WARM) } else { self.kept.len() };
        for k in self.kept[..cold].iter_mut() {
            if let Some(low) = k.rest.tick(true) {
                save_memory(&k.view, low);
            }
        }
    }

    /// A page that is closed while it still downloads something lives on, hidden and silent, until that is done.
    fn park(&mut self, id: u32, view: Option<WebView>) {
        if let Some(v) = view.filter(|_| self.downloads.iter().any(|d| !d.done && d.tab == id)) {
            let _ = v.set_visible(false);
            mute_view(&v, true);
            self.parked.push((id, v));
        }
    }

    fn close_tab(&mut self, id: u32) {
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else { return };
        let mut t = self.tabs.remove(idx);
        if self.downloads.iter().any(|d| !d.done && d.tab == id) || self.tabs.is_empty() {
            self.park(id, t.view.take());
        } else {
            t.view = self.keep_front(id, t.view.take());
        }
        if !t.private && is_real_url(&t.url) {
            self.closed.push(ClosedTab { url: t.url.clone(), title: t.title.clone(), pinned: t.pinned, group: t.group, win: 0 });
            if self.closed.len() > 20 {
                self.closed.remove(0);
            }
        }
        self.mru.retain(|m| *m != id);
        if self.split == Some(id) {
            self.split = None;
            self.relayout();
        }
        if self.active == Some(id) {
            self.active = None;
            // Back to the one you used before it. Off: the one beside it.
            let last = self.mru.iter().copied().find(|m| self.settings.close_to_last && self.tabs.iter().any(|t| t.id == *m));
            if let Some(nid) = last.or_else(|| self.tabs.get(idx.min(self.tabs.len().saturating_sub(1))).map(|t| t.id)) {
                self.activate(nid);
                return;
            }
        }
        if !self.tabs.is_empty() {
            self.push_state();
        } else if self.others.is_empty() {
            self.new_tab("");
        } else {
            self.closing.push(self.wid);
        }
    }

    /// Ctrl+Tab: step through tabs in the order you used them. Keep pressing to go further back.
    fn mru_cycle(&mut self, dir: isize) {
        let strip: Vec<u32> = self.tabs.iter().map(|t| t.id).collect();
        let going = self.cyc.as_ref().map_or(false, |c| c.last.elapsed() < Duration::from_millis(1400));
        let prev = if going { self.cyc.take().map(|c| (c.list, c.idx)) } else { None };
        let Some((snap, idx)) = mru_step(&self.mru, &strip, self.active, prev, dir) else { return };
        let id = snap[idx];
        self.cycling = true;
        self.activate(id);
        self.cycling = false;
        self.cyc = Some(Cycle { list: snap, idx, last: Instant::now() });
        if let Some(t) = self.tabs.iter().find(|t| t.id == id) {
            let title: String = t.title.chars().take(60).collect();
            self.set_status(title);
        }
    }

    fn switch_tab(&mut self, delta: isize) {
        if self.tabs.len() < 2 {
            return;
        }
        let cur = self
            .active
            .and_then(|id| self.tabs.iter().position(|t| t.id == id))
            .unwrap_or(0) as isize;
        let n = self.tabs.len() as isize;
        let next = (cur + delta).rem_euclid(n) as usize;
        let id = self.tabs[next].id;
        self.activate(id);
    }

    fn hibernate(&mut self, id: u32) -> bool {
        if self.active == Some(id) || self.split == Some(id) || self.showing == Some(id) {
            return false;
        }
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
            // A private tab can't be put to sleep: its contents would be lost.
            if t.private || t.audible || self.downloads.iter().any(|d| !d.done && d.tab == id) {
                return false;
            }
            if t.view.take().is_some() {
                return true;
            }
        }
        false
    }

    /// Hibernate the least-recently-used background tab that is still awake.
    /// True when the tab's site is on the keep-awake list.
    fn keeps_awake(&self, url: &str) -> bool {
        let h = store::host_of(url).unwrap_or_default();
        let h = h.trim_start_matches("www.");
        !h.is_empty() && self.settings.awake_sites.iter().any(|s| h == s || h.ends_with(&format!(".{s}")))
    }

    fn hibernate_lru(&mut self) -> bool {
        let victim = self
            .tabs
            .iter()
            .filter(|t| !t.hibernated() && !t.private && !t.audible && !self.keeps_awake(&t.url) && Some(t.id) != self.pip_tab && Some(t.id) != self.active && Some(t.id) != self.split)
            .min_by_key(|t| t.last_active)
            .map(|t| t.id);
        match victim {
            Some(id) => self.hibernate(id),
            None => false,
        }
    }

    /// Turns what was typed into an address: a search shortcut (`yt cats`), a web address, or a search.
    fn resolve_input(&self, text: &str) -> String {
        if let Some((tpl, q)) = control::match_search_shortcut(text, &self.settings.search_shortcuts) {
            return tpl.replace("%s", &percent_encode(&q));
        }
        normalize_input(text)
    }

    fn navigate(&mut self, text: &str) {
        let url = self.resolve_input(text);
        let Some(id) = self.active else { return };
        self.ad_ok(id, &url);
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else { return };
        self.tabs[idx].url = url.clone();
        self.tabs[idx].title = store::host_of(&url).map_or("Loading...".into(), |h| h.trim_start_matches("www.").to_string());
        if url.is_empty() {
            let front = self.tabs[idx].view.take();
            drop(self.keep_front(id, front));
            // The start page is an HTML string, so rebuild the view for it.
            let private = self.tabs[idx].private;
            let view = self.build_view(id, "", private).ok();
            self.tabs[idx].view = view;
            self.activate(id);
            return;
        }
        self.tabs[idx].busy = Some(Instant::now());
        if let Some(v) = &self.tabs[idx].view {
            let _ = v.load_url(&url);
        }
        self.push_state();
    }

    fn active_view(&self) -> Option<&WebView> {
        let id = self.active?;
        self.tabs.iter().find(|t| t.id == id)?.view.as_ref()
    }

    fn active_tab(&self) -> Option<&Tab> {
        let id = self.active?;
        self.tabs.iter().find(|t| t.id == id)
    }

    // ---- shortcuts / page actions ---------------------------------------

    /// Ask the chrome UI to do something (open a panel, focus the address bar...).
    fn chrome_cmd(&self, name: &str) {
        let _ = self.chrome.focus();
        let js = format!("window.ferrox && window.ferrox.cmd({});", Value::from(name));
        let _ = self.chrome.evaluate_script(&js);
    }

    /// One entry point for keyboard shortcuts, from the chrome and from pages.
    /// Only these fixed names are accepted, so a web page can't do more than this.
    fn handle_shortcut(&mut self, key: &str) {
        if self.locked {
            return;
        }
        if self.settings.habits && key.len() < 30 {
            self.habits.feature(key);
            self.habit_dirty = true;
        }
        match key {
            "newtab" => {
                self.new_tab("");
                self.chrome_cmd("focus_url");
            }
            "close" => {
                if let Some(id) = self.active {
                    self.close_tab(id);
                }
            }
            "focus_url" | "find" | "history" | "downloads" | "bookmarks" => self.chrome_cmd(key),
            "bookmark" => self.toggle_bookmark(),
            "private_tab" => {
                self.open_tab("", true);
                self.chrome_cmd("focus_url");
            }
            "new_window" => self.want.push(WantWindow::default()),
            "lock_app" => self.lock_app(),
            "reopen" => self.reopen_closed(),
            "home" => self.navigate(""),
            "split" => self.split_toggle(),
            "screenshot" => self.screenshot(),
            "screenshot_full" => self.screenshot_full(),
            "phone" => self.to_phone(""),
            "translate" => self.on_ipc(r#"{"cmd":"translate"}"#),
            "reader" => {
                if let Some(v) = self.active_view() {
                    let _ = v.evaluate_script("window.__ferReader && window.__ferReader()");
                }
            }
            "dark" => self.toggle_dark(),
            "reload" => {
                if let (Some(v), Some(t)) = (self.active_view(), self.active_tab()) {
                    let real = t.url.starts_with("http://") || t.url.starts_with("https://") || t.url.starts_with("file:");
                    if !real {
                        // The built-in Corner page has no address to reload; build it again.
                        let _ = v.load_html(&self.corner_html());
                    } else if t.title == "Loading..." || v.reload().is_err() {
                        // Stuck or failed page: ask for the address again.
                        let _ = v.load_url(&t.url);
                    }
                }
            }
            "back" => {
                if let Some(v) = self.active_view() {
                    let _ = v.evaluate_script("history.back()");
                }
            }
            "forward" => {
                if let Some(v) = self.active_view() {
                    let _ = v.evaluate_script("history.forward()");
                }
            }
            "zoom_in" => self.zoom_by(0.1),
            "zoom_out" => self.zoom_by(-0.1),
            "zoom_reset" => self.zoom_by(0.0),
            "next_tab" => {
                if self.settings.mru_tabs { self.mru_cycle(1) } else { self.switch_tab(1) }
            }
            "prev_tab" => {
                if self.settings.mru_tabs { self.mru_cycle(-1) } else { self.switch_tab(-1) }
            }
            "strip_next" => self.switch_tab(1),
            "strip_prev" => self.switch_tab(-1),
            "screenshot_area" => self.screenshot_area(),
            "mute_all" => self.mute_all(),
            "fullscreen" => self.toggle_fullscreen(),
            "print" => {
                if let Some(v) = self.active_view() {
                    let _ = v.print();
                }
            }
            "reading_add" => self.reading_add_current(),
            _ => {}
        }
    }

    fn set_tab_muted(&mut self, idx: usize, on: bool) {
        self.tabs[idx].muted = on;
        if let Some(v) = &self.tabs[idx].view {
            let _ = v.evaluate_script(&format!("window.__ferMute && window.__ferMute({on})"));
        }
    }

    /// Mutes every tab, or unmutes them all if everything is already muted.
    fn mute_all(&mut self) {
        let on = self.tabs.iter().any(|t| !t.muted);
        for i in 0..self.tabs.len() {
            if self.tabs[i].muted != on {
                self.set_tab_muted(i, on);
            }
        }
        self.set_status(if on { "Muted all tabs" } else { "Unmuted all tabs" });
        self.push_state();
    }

    fn site_is_muted(&self, url: &str) -> bool {
        store::host_of(url).map_or(false, |h| {
            let h = h.trim_start_matches("www.");
            self.settings.muted_sites.iter().any(|m| m == h)
        })
    }

    fn reading_add_current(&mut self) {
        let Some(t) = self.active_tab() else { return };
        let (url, title) = (t.url.clone(), t.title.clone());
        if store::reading_add(&mut self.reading, &url, &title, store::now_secs()) {
            store::save_json("reading.json", &self.reading);
            self.set_status("Added to your reading list");
            self.send_reading();
        } else {
            self.set_status("Only web pages can go on the reading list");
        }
        self.push_state();
    }

    fn send_reading(&self) {
        let items: Vec<Value> = self.reading.iter().map(|r| serde_json::json!({ "url": r.url, "title": r.title, "added": r.added, "read": r.read })).collect();
        let js = format!("window.ferrox && window.ferrox.readingBody({})", Value::from(items));
        self.ui_eval(&js);
    }

    fn zoom_by(&mut self, delta: f64) {
        let Some(id) = self.active else { return };
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else { return };
        let z = if delta == 0.0 {
            1.0
        } else {
            ((self.tabs[idx].zoom + delta) * 10.0).round().clamp(3.0, 40.0) / 10.0
        };
        self.tabs[idx].zoom = z;
        if let Some(v) = &self.tabs[idx].view {
            let _ = v.zoom(z);
        }
        // Remember the zoom for this site.
        if let Some(host) = store::host_of(&self.tabs[idx].url) {
            let p = self.settings.site_prefs.entry(host).or_default();
            p.zoom = if (z - 1.0).abs() < 0.01 { 0.0 } else { z };
            self.save_prefs();
        }
        self.set_status(format!("Zoom {}%", (z * 100.0).round() as i32));
        self.push_state();
    }

    fn toggle_bookmark(&mut self) {
        let Some(tab) = self.active_tab() else { return };
        if tab.url.is_empty() {
            self.set_status("The start page can't be bookmarked");
            self.push_state();
            return;
        }
        let url = tab.url.clone();
        let title = tab.title.clone();
        if let Some(pos) = self.bookmarks.iter().position(|b| b.url == url) {
            self.bookmarks.remove(pos);
            self.set_status("Bookmark removed");
        } else {
            self.bookmarks.push(Bookmark { title, url, folder: String::new(), icon: false });
            self.set_status("Bookmarked");
        }
        store::save_json("bookmarks.json", &self.bookmarks);
        self.push_state();
    }

    /// step: 0 = first match (or stay), 1 = next, -1 = previous.
    fn find_in_page(&self, text: &str, case: bool, all: bool, step: i32) {
        if text.is_empty() {
            self.clear_find();
            let _ = self.chrome.evaluate_script("window.ferrox && window.ferrox.findres(0,0)");
            return;
        }
        if let Some(v) = self.active_view() {
            let js = format!("window.__ferFind && window.__ferFind({}, {}, {}, {});", Value::from(text), case, all, step);
            let _ = v.evaluate_script(&js);
        }
    }

    fn clear_find(&self) {
        if let Some(v) = self.active_view() {
            let _ = v.evaluate_script("window.__ferFindClear && window.__ferFindClear();");
            let _ = v.focus();
        }
    }

    // ---- v3 features: closed tabs, split view, dial, site prefs ------------

    fn run_action(&mut self, a: &str) {
        if control::UI_ACTIONS.contains(&a) {
            self.chrome_cmd(a);
        } else {
            self.handle_shortcut(a);
        }
    }

    /// Give a tab a group, and put it beside the others of that group.
    fn join_group(&mut self, id: u32, g: u8) {
        let Some(at) = self.tabs.iter().position(|t| t.id == id) else { return };
        let mut t = self.tabs.remove(at);
        t.group = g;
        let to = self.tabs.iter().rposition(|x| g > 0 && x.group == g && x.pinned == t.pinned).map_or(at, |i| i + 1);
        self.tabs.insert(to, t);
    }

    fn group_do(&mut self, g: u8, what: &str, name: &str) {
        let ids: Vec<u32> = self.tabs.iter().filter(|t| t.group == g).map(|t| t.id).collect();
        match what {
            "name" => {
                self.settings.group_names.resize(6, String::new());
                self.settings.group_names[g as usize - 1] = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(24).collect();
                self.settings.save();
            }
            "add" => {
                if let Some(id) = self.active {
                    self.join_group(id, g);
                }
            }
            "clear" => self.tabs.iter_mut().filter(|t| t.group == g).for_each(|t| t.group = 0),
            "close" => ids.into_iter().for_each(|id| self.close_tab(id)),
            "save" => {
                let tabs: Vec<SessionTab> = self.tabs.iter().filter(|t| t.group == g && !t.private && is_real_url(&t.url)).map(|t| SessionTab { url: t.url.clone(), title: t.title.clone(), pinned: false, group: g, ..Default::default() }).collect();
                let name = if name.trim().is_empty() { "Group".to_string() } else { name.trim().chars().take(40).collect() };
                if tabs.is_empty() {
                    self.set_status("Open a page in this group first");
                } else {
                    self.workspaces.retain(|w| w.name != name);
                    self.workspaces.push(Workspace { name: name.clone(), tabs, group: g });
                    store::save_json("workspaces.json", &self.workspaces);
                    self.set_status(format!("Saved the group {name}. Find it in Menu, Tab groups"));
                }
            }
            _ => {}
        }
        self.push_state();
    }

    fn sort_pinned(&mut self) {
        self.tabs.sort_by_key(|t| !t.pinned); // stable: keeps the order inside each part
    }

    fn reopen_closed(&mut self) {
        let Some(c) = self.closed.pop() else {
            self.set_status("No recently closed tabs");
            self.push_state();
            return;
        };
        let id = self.push_tab(&c.title, &c.url, true, false);
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
            t.pinned = c.pinned;
            t.group = c.group;
        }
        self.sort_pinned();
        self.activate(id);
    }

    fn split_toggle(&mut self) {
        if self.split.is_some() {
            self.split_close();
            return;
        }
        let Some(active) = self.active else { return };
        let other = self
            .tabs
            .iter()
            .filter(|t| t.id != active)
            .max_by_key(|t| t.last_active)
            .map(|t| t.id);
        let other = match other {
            Some(o) => o,
            None => self.push_tab("Bumpy Corner", "", false, false),
        };
        self.split_with(other);
    }

    fn split_with(&mut self, id: u32) {
        let Some(active) = self.active else { return };
        if id == active || !self.tabs.iter().any(|t| t.id == id) {
            return;
        }
        self.split = Some(id);
        self.activate(active);
    }

    fn split_close(&mut self) {
        if let Some(old) = self.split.take() {
            if let Some(v) = self.tabs.iter().find(|t| t.id == old).and_then(|t| t.view.as_ref()) {
                let _ = v.set_visible(false);
            }
        }
        if let Some(a) = self.active {
            self.activate(a);
        }
    }

    /// Is this tab showing the built-in Corner page? (Only it may save settings or fetch feeds.)
    fn corner_html(&self) -> String {
        CORNER_HTML.replace("\"__EVENTS__\"", include_str!("../events.json")).replace("__TOKEN__", &self.corner_token).replace("\"__THEME__\"", &self.theme_json())
    }

    /// What the start page needs to draw the theme.
    fn theme_json(&self) -> String {
        // The event dates in the repo can be newer than the ones inside this version.
        let repo = self.settings.update_repo.trim();
        let events = if update::repo_ok(repo) { format!("https://raw.githubusercontent.com/{repo}/main/events.json") } else { String::new() };
        serde_json::json!({ "look": self.settings.look, "motion": self.settings.motion, "hold": self.hold, "events": events }).to_string()
    }

    /// Hands the theme's picture to a page of ours.
    fn pic_js(&self, call: &str) -> String {
        let id = self.settings.look.as_ref().map_or("", |l| l.pic.as_str());
        format!("{call}({}, {})", Value::from(id), Value::from(if id.is_empty() { String::new() } else { store::theme_pic(id) }))
    }

    /// The theme has another picture now: every window and start page gets it.
    fn push_pic(&mut self) {
        let (ui, corner) = (self.pic_js("window.ferrox && window.ferrox.themePic"), self.pic_js("window.__pic && window.__pic"));
        self.each_window(|a| {
            a.ui_eval(&ui);
            for v in a.tabs.iter().filter(|t| t.url.is_empty()).filter_map(|t| t.view.as_ref()) {
                let _ = v.evaluate_script(&corner);
            }
        });
    }

    /// Redraw open start pages after the theme, the animation setting or `hold` changed.
    fn push_theme(&self) {
        let js = format!("window.__theme && window.__theme({})", self.theme_json());
        for v in self.tabs.iter().filter(|t| t.url.is_empty()).filter_map(|t| t.view.as_ref()) {
            let _ = v.evaluate_script(&js);
        }
        let _ = self.chrome.evaluate_script(&format!("window.ferrox && window.ferrox.hold({})", self.hold));
    }

    /// Animations stop while Bumpyerion is minimised or another app (a game) is in front.
    fn update_hold(&mut self) {
        let hold = self.away || self.game.is_some() || self.window.is_minimized();
        if hold != self.hold {
            self.hold = hold;
            self.push_theme();
        }
    }

    fn is_corner(&self, id: u32) -> bool {
        self.tabs.iter().find(|t| t.id == id).map_or(false, |t| t.url.is_empty())
    }

    /// Download a feed for the Corner (news RSS, Steam specials). Cached for 15 minutes.
    fn corner_fetch(&mut self, id: u32, key: &str, url: &str) {
        if !feed_url_ok(url) {
            return;
        }
        if let Some((at, text)) = self.feed_cache.get(url) {
            if at.elapsed() < Duration::from_secs(900) {
                let _ = self.events.send_event(UserEvent::CornerFeed(id, key.to_string(), text.clone()));
                return;
            }
        }
        if self.feeds_busy.load(Ordering::Relaxed) >= 9 {
            let _ = self.events.send_event(UserEvent::CornerFeed(id, key.to_string(), String::new()));
            return;
        }
        self.feeds_busy.fetch_add(1, Ordering::Relaxed);
        let busy = self.feeds_busy.clone();
        let ev = self.events.clone();
        let (key, url) = (key.to_string(), url.to_string());
        std::thread::spawn(move || {
            let out = fetch_text(&url, 12);
            busy.fetch_sub(1, Ordering::Relaxed);
            let _ = ev.send_event(UserEvent::CornerFeed(id, format!("{key}\u{1}{url}"), out));
        });
    }

    /// The engine's own ad rules, for every page in this window.
    #[cfg(target_os = "linux")]
    fn ad_rules_all(&self) {
        let side = self.side.iter().chain(&self.low).chain(&self.kept).map(|s| (&s.url, &s.view));
        for (url, v) in self.tabs.iter().filter_map(|t| t.view.as_ref().map(|v| (&t.url, v))).chain(side) {
            let on = self.settings.adblock && self.settings.big_blocklist && !store::host_of(url).is_some_and(|h| self.proxy.allows(&h));
            ads::rules::set(v, self.ad_rules.filter(|_| on));
        }
    }

    /// Load the big ad list from disk, and download it when it is missing or a week old.
    fn load_blocklist(&self, force: bool) {
        if !self.settings.big_blocklist {
            self.proxy.set_extra(Default::default());
            self.proxy.set_engine(None);
            return;
        }
        let (proxy, ev) = (self.proxy.clone(), self.events.clone());
        std::thread::spawn(move || {
            let path = store::config_dir().join("blocklist.txt");
            let fresh = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .map_or(false, |age| age < Duration::from_secs(7 * 86_400));
            if let Ok(text) = std::fs::read_to_string(&path) {
                proxy.set_extra(proxy::parse_hosts(&text));
            }
            let mut ok = true;
            if force || !fresh {
                let text = fetch_text(BLOCKLIST_URL, 60);
                let list = proxy::parse_hosts(&text);
                // A short answer is an error page or a cut-off download: keep what we have.
                ok = list.len() > 10_000 && store::write_atomic(&path, text.as_bytes()).is_ok();
                if ok {
                    proxy.set_extra(list);
                }
            }
            let (good, _texts) = ads::load(&proxy, force, |u| fetch_text(u, 60));
            ok &= good;
            #[cfg(target_os = "linux")]
            if let Some(t) = _texts {
                let _ = ev.send_event(UserEvent::AdLists(t));
            }
            let _ = ev.send_event(UserEvent::Blocklist(!force || ok, force));
        });
    }

    /// Tiles for the start page: Speed Dial bookmarks (or all bookmarks), then most visited sites.
    fn send_dial(&self, id: u32) {
        let dial: Vec<&Bookmark> = self.bookmarks.iter().filter(|b| b.folder == "Speed Dial").collect();
        let src: Vec<&Bookmark> = if dial.is_empty() { self.bookmarks.iter().collect() } else { dial };
        let mut items: Vec<(String, String)> = src
            .iter()
            .take(16)
            .map(|b| (b.url.clone(), if b.title.is_empty() { b.url.clone() } else { b.title.clone() }))
            .collect();
        for (u, t) in store::frequent_sites(&self.history, 16) {
            if items.len() >= 16 {
                break;
            }
            if !items.iter().any(|i| store::host_of(&i.0) == store::host_of(&u)) {
                items.push((u, t));
            }
        }
        let list: Vec<Value> = items.iter().map(|(u, t)| serde_json::json!({ "url": u, "title": t })).collect();
        let bg = match self.settings.corner_bg.as_str() {
            "image" => std::fs::read_to_string(store::config_dir().join("corner_bg.txt")).unwrap_or_default(),
            c if control::valid_color(c) => c.to_string(),
            _ => String::new(),
        };
        let js = format!(
            "{}; window.__bg && window.__bg({}); window.__cfg && window.__cfg({}); window.__dial && window.__dial({});",
            self.pic_js("window.__pic && window.__pic"),
            Value::from(bg),
            Value::from(self.corner_cfg.clone()),
            Value::Array(list)
        );
        if let Some(v) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) {
            let _ = v.evaluate_script(&js);
        }
    }

    /// Tell open start pages which games are followed.
    fn push_followed(&self) {
        let js = format!("window.__followed && window.__followed({})", serde_json::json!(self.alerts.games));
        for t in self.tabs.iter().chain(self.others.iter().flat_map(|w| &w.tabs)).filter(|t| t.url.is_empty()) {
            if let Some(v) = &t.view {
                let _ = v.evaluate_script(&js);
            }
        }
    }

    /// Ask Steam for the wishlist of the account that used Steam last on this computer.
    fn wish_get(&mut self) {
        let Some(id) = steam::account() else {
            self.set_status("Steam was not found on this computer, or nobody signed in yet");
            self.push_state();
            return;
        };
        if std::mem::replace(&mut self.wish_busy, true) {
            return;
        }
        let ev = self.events.clone();
        std::thread::spawn(move || {
            let ids = steam::wishlist(&fetch_text(&steam::wish_url(id), 20));
            let games = ids.map(|ids| {
                let names: std::collections::HashMap<u32, String> = ids.chunks(50).flat_map(|c| steam::names(&fetch_text(&steam::names_url(c), 20))).collect();
                ids.into_iter().map(|i| (i, names.get(&i).cloned().unwrap_or_default())).collect()
            });
            let _ = ev.send_event(UserEvent::Wishlist(games));
        });
        self.set_status("Asking Steam for your wishlist...");
        self.push_state();
    }

    fn wish_got(&mut self, games: Option<Vec<(u32, String)>>) {
        self.wish_busy = false;
        match games {
            None => self.set_status("Steam did not answer. Try again later"),
            Some(g) if g.is_empty() => self.set_status("Your wishlist is empty or private. In Steam: Edit Profile, Privacy Settings, set Game details to Public"),
            Some(g) => {
                let (new, full) = self.alerts.follow_all(&g);
                self.save_alerts();
                self.set_status(format!("{new} games added from your wishlist{}", if full { ". The list is full now" } else { "" }));
                self.check_alerts();
            }
        }
        self.push_state();
    }

    fn save_alerts(&self) {
        store::save_json("alerts.json", &self.alerts);
        self.push_followed();
    }

    fn sync_allow(&self) {
        let hosts: Vec<String> = self
            .settings
            .site_prefs
            .iter()
            .filter(|(_, p)| p.adblock_off)
            .map(|(h, _)| h.clone())
            .chain(self.settings.allow_hosts.iter().cloned())
            .collect();
        self.proxy.set_allow(hosts);
        #[cfg(target_os = "linux")]
        self.ad_rules_all();
    }

    /// Let an address through the ad blocker, or stop that.
    fn allow_host(&mut self, host: &str, on: bool) {
        self.settings.allow_hosts.retain(|h| h != host);
        if on {
            self.settings.allow_hosts.push(host.into());
            let extra = self.settings.allow_hosts.len().saturating_sub(200);
            self.settings.allow_hosts.drain(..extra);
        }
        self.apply_settings();
        self.set_status(if on { format!("Allowed {host}. Bumpy Cleaner can undo it") } else { format!("{host} is blocked again") });
        self.push_state();
    }

    fn page_view(&self, id: u32) -> Option<&WebView> {
        self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()).or_else(|| self.side_by_id(id).map(|s| &s.view))
    }

    /// The notes on articles. Nothing at all when they are off.
    fn warn_script(&self) -> String {
        let s = &self.settings;
        if s.warn.is_empty() && s.warn_words.is_empty() {
            return String::new();
        }
        let off: Vec<&String> = s.site_prefs.iter().filter(|(_, p)| p.warn_off).map(|(h, _)| h).collect();
        let cfg = serde_json::json!({ "on": s.warn, "words": s.warn_words });
        let js = include_str!("warn.js").replace("__WARN__", &cfg.to_string()).replace("__KEY__", &self.type_key);
        format!("if({}.indexOf(location.hostname.replace(/^www\\./,''))<0&&{}.indexOf(location.hostname)<0){{{js}}}", serde_json::json!(off), serde_json::json!(off))
    }

    fn type_cfg(&self) -> String {
        let off: Vec<&String> = self.settings.site_prefs.iter().filter(|(_, p)| p.type_off).map(|(h, _)| h).collect();
        serde_json::json!({ "predict": self.settings.predict, "grammar": self.settings.grammar, "off": off }).to_string()
    }

    /// Every open page hears about a changed switch.
    fn type_tell(&self) {
        let js = format!("window.__bumpType && window.__bumpType('cfg', {})", self.type_cfg());
        for t in &self.tabs {
            self.run_in_page(t.id, &js);
        }
        for s in self.side.iter().chain(&self.low).chain(self.kept.iter()) {
            let _ = s.view.evaluate_script(&js);
        }
    }

    /// Typing help: the next word, the check, and what to learn from.
    fn on_typing(&mut self, id: u32, msg: &Value) {
        let (n, Some(s)) = (msg["n"].as_u64().unwrap_or(0), msg["s"].as_str().filter(|s| s.len() < 40_000)) else { return };
        match msg["w"].as_str() {
            Some("p") if self.settings.predict => {
                if let Some(rest) = self.words.next(s) {
                    self.run_in_page(id, &format!("window.__bumpType && window.__bumpType('p', {n}, {})", serde_json::json!(rest)));
                }
            }
            Some("l") if self.settings.predict => {
                if self.words.learn(s) {
                    store::save_json("words.json", &self.words.mine);
                }
            }
            Some("ok") if s.chars().count() <= 40 => {
                self.words.mine.ok.insert(s.to_lowercase());
                store::save_json("words.json", &self.words.mine);
            }
            Some("g") if self.settings.grammar => {
                let ev = self.events.clone();
                let tx = self.checker.get_or_insert_with(|| {
                    let (tx, rx) = std::sync::mpsc::channel::<(u32, u64, String)>();
                    std::thread::spawn(move || {
                        let mut c = typing::Checker::new();
                        while let Ok(mut job) = rx.recv() {
                            while let Ok(newer) = rx.try_recv() {
                                job = newer; // you typed on: the old text doesn't matter any more
                            }
                            let _ = ev.send_event(UserEvent::Checked(job.0, job.1, c.check(&job.2)));
                        }
                    });
                    tx
                });
                if tx.send((id, n, s.to_string())).is_err() {
                    self.checker = None; // it stopped: a new one next time
                }
            }
            _ => {}
        }
    }

    /// A site gave its icon. Private tabs leave nothing behind.
    fn got_icon(&mut self, id: u32, src: String) {
        let url = match self.tabs.iter().find(|t| t.id == id) {
            Some(t) if t.private => return,
            Some(t) => t.url.clone(),
            None => match self.side_by_id(id) {
                Some(s) => s.url.clone(),
                None => return,
            },
        };
        let Some(o) = origin_of(&url).filter(|o| self.icons.get(o) != Some(&src)) else { return };
        if self.icons.len() >= 300 {
            self.icons.pop_first();
        }
        self.icons.insert(o.clone(), src.clone());
        self.icons_new = true;
        let js = format!("window.ferrox && window.ferrox.icons({})", serde_json::json!({ o: src }));
        self.each_window(|a| a.ui_eval(&js));
    }

    fn run_in_page(&self, id: u32, js: &str) {
        if let Some(v) = self.page_view(id) {
            let _ = v.evaluate_script(js);
        }
    }

    /// What to hide on the page that is there now. The address comes from the engine, not from the page.
    fn tell_boxes(&self, id: u32) {
        let Some(host) = self.page_view(id).and_then(|v| v.url().ok()).and_then(|u| store::host_of(&u)) else { return };
        let none = Vec::new();
        let list = self.settings.site_prefs.get(&host).map_or(&none, |p| &p.blocks);
        let media = self.settings.media_ads && self.settings.adblock && !self.proxy.allows(&host);
        if media || !list.is_empty() {
            self.tell_page(id, "boxes", serde_json::json!(list), media.into());
        }
    }

    /// Every open page of this site hides the boxes it should, and shows the others again.
    fn boxes_changed(&self, host: &str) {
        let none = Vec::new();
        let list = self.settings.site_prefs.get(host).map_or(&none, |p| &p.blocks);
        let (list, media) = (serde_json::json!(list), self.settings.media_ads && self.settings.adblock && !self.proxy.allows(host));
        let sides = self.side.iter().chain(&self.low).chain(&self.kept).map(|s| (s.id, &s.url));
        for (id, _) in self.tabs.iter().filter(|t| !t.private).map(|t| (t.id, &t.url)).chain(sides).filter(|(_, u)| store::host_of(u).as_deref() == Some(host)) {
            self.tell_page(id, "boxes", list.clone(), media.into());
        }
    }

    /// The box you picked with "Block this". Without `sel`: undo the last one.
    fn block_box(&mut self, id: u32, sel: Option<&str>) {
        let Some(host) = self.page_view(id).and_then(|v| v.url().ok()).and_then(|u| store::host_of(&u)) else { return };
        if let Some(s) = sel {
            if self.block_want.take() != Some(id) || !control::valid_block(s) {
                return;
            }
            // Nothing about private pages is kept: only this page hides it.
            if self.tabs.iter().any(|t| t.id == id && t.private) {
                self.tell_page(id, "boxes", serde_json::json!([s]), (self.settings.media_ads && self.settings.adblock).into());
                self.block_last = Some((id, String::new(), String::new()));
                self.set_status("Blocked until you leave this private page");
                return self.push_state();
            }
            let p = self.settings.site_prefs.entry(host.clone()).or_default();
            if p.blocks.len() >= control::BLOCKS_MAX {
                self.set_status("That's a lot of boxes for one site. Show some again first");
                return self.push_state();
            }
            if !p.blocks.iter().any(|b| b == s) {
                p.blocks.push(s.to_string());
            }
            self.block_last = Some((id, host.clone(), s.to_string()));
            self.set_status(format!("Blocked on {host}"));
        } else {
            let Some((_, h, s)) = self.block_last.take().filter(|b| b.0 == id) else { return };
            if h.is_empty() {
                return self.tell_page(id, "boxes", serde_json::json!([]), false.into());
            }
            if h != host {
                return;
            }
            if let Some(p) = self.settings.site_prefs.get_mut(&host) {
                p.blocks.retain(|b| *b != s);
            }
            self.set_status("It's back");
        }
        self.boxes_changed(&host);
        self.save_prefs();
        self.push_state();
    }

    /// Something for `hide.js` or `block.js`. On Windows as a message: a script from outside counts as a click there, and a
    /// video that waits for one would start.
    fn tell_page(&self, id: u32, what: &str, a: Value, b: Value) {
        let Some(v) = self.page_view(id) else { return };
        #[cfg(windows)]
        {
            use wry::WebViewExtWindows;
            let m = windows_core::HSTRING::from(serde_json::json!({ "bump": what, "a": a, "b": b }).to_string());
            let _ = unsafe { v.webview().PostWebMessageAsJson(&m) };
        }
        #[cfg(not(windows))]
        let _ = v.evaluate_script(&format!("(window.{0})&&window.{0}({a},{b})", if what == "hide" { "__bumpHide" } else { "__bumpBoxes" }));
    }

    /// Get a picture the page itself may not read.
    /// The toolbar can read every kind of picture (JPEG, WebP, ...) and gives a PNG back as `pic_png`.
    fn pic_to_png(&mut self, b: &[u8]) {
        if b.is_empty() || b.len() > 25_000_000 {
            self.set_status(if b.is_empty() { "This site didn't give the image. Shift+right-click shows the usual menu, try it there" } else { "This image is too big to copy" });
            self.push_state();
            return;
        }
        let kind = if b.trim_ascii_start().starts_with(b"<") { "svg+xml" } else { "png" };
        let _ = self.chrome.evaluate_script(&format!("window.ferrox && window.ferrox.picPng('data:image/{kind};base64,{}')", store::b64_encode(b)));
    }

    fn save_picture(&mut self, url: &str) {
        let dir = store::download_folder(&self.settings.download_dir);
        let mut name = store::filename_from_url(url);
        if !name.contains('.') {
            name.push_str(".jpg");
        }
        let (path, url, ev) = (store::unique_path(&dir, &name), url.to_string(), self.events.clone());
        self.set_status("Saving the picture...");
        self.push_state();
        std::thread::spawn(move || {
            let _ = std::fs::create_dir_all(&dir);
            let ok = !store::is_risky_ext(&path) && curl_file(&url, &path);
            let _ = ev.send_event(UserEvent::PicSaved(ok.then_some(path)));
        });
    }

    /// A box inside a page did not load: tell the page why, so it can show that in place of a white screen.
    fn box_failed(&mut self, id: u32, url: &str, last: &str, kind: &str) {
        let Some(host) = box_host(last) else { return };
        let kind = if self.proxy.is_blocked(&host) { "ads" } else { kind };
        if kind == "ads" && !self.dead_boxes.contains(&(id, host.clone())) {
            self.dead_boxes.push((id, host.clone()));
            let extra = self.dead_boxes.len().saturating_sub(200);
            self.dead_boxes.drain(..extra);
        }
        self.run_in_page(id, &format!("window.__ferBox && window.__ferBox({}, {}, {})", Value::from(url), Value::from(kind), Value::from(host)));
    }

    /// A page has no good certificate: note it, our own page comes when the engine is done with it.
    fn bad_cert(&mut self, id: u32, mut b: tls::Bad) {
        let host = store::host_of(&b.url).unwrap_or_default();
        if b.kind == "tls" {
            b.tried = self.plain_try.get(&host).is_some_and(|t| t.elapsed() < Duration::from_secs(20));
            let known = self.settings.site_prefs.get(&host).is_some_and(|p| p.cert_ok == tls::PLAIN);
            if let Some(u) = tls::plain(&b.url).filter(|_| known && !b.tried) {
                self.plain_try.insert(host, Instant::now());
                if let Some(v) = self.page_view(id) {
                    let _ = v.load_url(&u);
                }
                return;
            }
            b.tried |= tls::plain(&b.url).is_none();
        }
        let now = b.step == 2;
        // The answer took a moment: only when the tab still wants this page.
        if now && !self.tabs.iter().any(|t| t.id == id && t.url == b.url) && !is_side(id) {
            return;
        }
        self.bad.insert(id, b);
        if now {
            self.bad_show(id);
            self.push_state();
        }
    }

    fn bad_show(&self, id: u32) {
        if let (Some(b), Some(v)) = (self.bad.get(&id), self.page_view(id)) {
            tls::show(v, &b.url, &tls::page(b, self.head_vars["accent"].as_str().unwrap_or("")));
        }
    }

    /// True: this load ended on our "Not secure" page, so it is no visit.
    fn bad_loaded(&mut self, id: u32) -> bool {
        let Some(b) = self.bad.get_mut(&id) else { return false };
        match b.step {
            0 => {
                // On Linux our page is a load of its own.
                b.step = if cfg!(target_os = "linux") { 1 } else { 2 };
                let url = b.url.clone();
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                    t.url = url;
                    t.title = "Not secure".into();
                    t.shown = true;
                }
                self.bad_show(id);
                true
            }
            1 => {
                b.step = 2;
                true
            }
            _ => {
                self.bad.remove(&id);
                false
            }
        }
    }

    fn bad_choice(&mut self, id: u32, what: &str) {
        // Any page can ask for that address: it only counts while our own page is there.
        let Some(b) = self.bad.get(&id).filter(|b| b.step > 0).cloned() else { return };
        if what != "go" {
            self.bad.remove(&id);
            let back = self.page_view(id).is_some_and(|v| can_go(v).0);
            if back {
                self.run_in_page(id, "history.back()");
            } else if self.active == Some(id) {
                self.navigate("");
            }
            return;
        }
        let Some(host) = store::host_of(&b.url).filter(|_| !b.tried) else { return };
        self.bad.remove(&id);
        if self.tabs.iter().any(|t| t.id == id && t.private) {
            if let Ok(mut m) = self.flags.cert_private.lock() {
                m.insert(host.clone(), b.cert.clone());
            }
        } else {
            self.settings.site_prefs.entry(host.clone()).or_default().cert_ok = b.cert.clone();
            self.save_prefs();
        }
        let url = if b.kind == "tls" { tls::plain(&b.url).unwrap_or_default() } else { b.url };
        if b.kind == "tls" {
            self.plain_try.insert(host, Instant::now());
        }
        if let Some(v) = self.page_view(id).filter(|_| !url.is_empty()) {
            let _ = v.load_url(&url);
        }
    }

    /// You continued to this page although its certificate is not good, or it is our "Not secure" page.
    fn bad_site(&self, t: &Tab) -> bool {
        let host = store::host_of(&t.url).unwrap_or_default();
        let private = t.private && self.flags.cert_private.lock().is_ok_and(|m| m.contains_key(&host));
        self.bad.get(&t.id).is_some_and(|b| b.step > 0 && b.url == t.url) || t.url.starts_with("https://") && (private || self.settings.site_prefs.get(&host).is_some_and(|p| p.cert_ok.len() == 64))
    }

    /// Ask again for sites you continued to.
    fn certs_forget(&mut self) {
        if let Some(v) = self.tabs.iter().find_map(|t| t.view.as_ref().filter(|_| !t.private)) {
            tls::forget(v);
        }
    }

    fn save_prefs(&mut self) {
        let m = std::mem::take(&mut self.settings.site_prefs);
        self.settings.site_prefs = control::clean_prefs(m);
        self.apply_settings();
    }

    fn toggle_dark(&mut self) {
        let Some(host) = self.active_tab().and_then(|t| store::host_of(&t.url)) else {
            self.set_status("Dark mode works on web pages");
            self.push_state();
            return;
        };
        let on = !self.settings.site_prefs.get(&host).map_or(false, |p| p.dark);
        self.settings.site_prefs.entry(host).or_default().dark = on;
        self.save_prefs();
        if let Some(v) = self.active_view() {
            let _ = v.evaluate_script(&format!("window.__ferDark && window.__ferDark({on})"));
        }
        self.push_state();
    }

    /// Page finished loading: apply this site's saved zoom and dark look, and keep mute.
    /// Run the matching page scripts for a page that just finished loading.
    fn run_scripts(&self, id: u32, url: &str) {
        if self.locked || is_side(id) {
            return;
        }
        let Some(host) = store::host_of(url) else { return };
        let Some(view) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) else { return };
        for sc in self.scripts.iter().filter(|s| s.enabled && script_matches(&s.matches, &host)) {
            if !sc.css.is_empty() {
                let js = format!(
                    "(function(c,i){{try{{var s=document.createElement('style');s.setAttribute('data-ferrox-script',i);s.textContent=c;(document.head||document.documentElement).appendChild(s)}}catch(e){{}}}})({},{});",
                    Value::from(sc.css.clone()),
                    Value::from(sc.name.clone())
                );
                let _ = view.evaluate_script(&js);
            }
            if !sc.js.is_empty() {
                let js = format!(
                    "(function(){{try{{\n{}\n}}catch(e){{console.error('Bumpyerion script error in', {}, e)}}}})();",
                    sc.js,
                    Value::from(sc.name.clone())
                );
                let _ = view.evaluate_script(&js);
            }
        }
    }

    fn screenshot_area(&mut self) {
        #[cfg(windows)]
        {
            self.close_menu(false);
            self.close_shot();
            let scale = self.window.scale_factor();
            let Ok(pos) = self.window.inner_position() else { return };
            let (x, y, w, h) = self.page_geom();
            let (px, py) = (pos.x + (x * scale).round() as i32, pos.y + (y * scale).round() as i32);
            let (pw, ph) = ((w * scale).round() as i32, (h * scale).round() as i32);
            let file = std::env::temp_dir().join(format!("ferrox-area-{}.png", store::now_secs()));
            let script = "$ErrorActionPreference='Stop'; Start-Sleep -Milliseconds 350; \
                Add-Type -AssemblyName System.Drawing; \
                Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public class FerDpi2 { [DllImport(\"user32.dll\")] public static extern bool SetProcessDPIAware(); }'; \
                [void][FerDpi2]::SetProcessDPIAware(); \
                $b = New-Object System.Drawing.Bitmap __W__, __H__; \
                $g = [System.Drawing.Graphics]::FromImage($b); \
                $g.CopyFromScreen(__X__, __Y__, 0, 0, $b.Size); \
                $b.Save('__P__', [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $b.Dispose()"
                .replace("__W__", &pw.max(1).to_string())
                .replace("__H__", &ph.max(1).to_string())
                .replace("__X__", &px.to_string())
                .replace("__Y__", &py.to_string())
                .replace("__P__", &file.to_string_lossy().replace('\'', "''"));
            let encoded = store::ps_encoded(&script);
            let ev = self.events.clone();
            std::thread::spawn(move || {
                use std::os::windows::process::CommandExt;
                let ok = std::process::Command::new("powershell")
                    .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-EncodedCommand", encoded.as_str()])
                    .creation_flags(0x0800_0000)
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                let _ = ev.send_event(UserEvent::AreaShot(file, ok));
            });
            self.set_status("Preparing the area screenshot...");
            self.push_state();
        }
        #[cfg(not(windows))]
        {
            self.close_menu(false);
            self.close_shot();
            let scale = self.window.scale_factor();
            let Ok(pos) = self.window.inner_position() else { return };
            let (x, y, w, h) = self.page_geom();
            let (px, py) = (pos.x + (x * scale).round() as i32, pos.y + (y * scale).round() as i32);
            let (pw, ph) = ((w * scale).round() as i32, (h * scale).round() as i32);
            let file = std::env::temp_dir().join(format!("ferrox-area-{}.png", store::now_secs()));
            let ev = self.events.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(350));
                let ok = capture_region(px, py, pw.max(1), ph.max(1), &file);
                let _ = ev.send_event(UserEvent::AreaShot(file, ok));
            });
            self.set_status("Preparing the area screenshot...");
            self.push_state();
        }
    }

    fn close_shot(&mut self) {
        self.shot_view = None;
        self.focused.clear();
    }

    fn open_shot_overlay(&mut self, path: &std::path::Path) {
        let bytes = std::fs::read(path).ok().filter(|b| b.len() < 40_000_000);
        let _ = std::fs::remove_file(path);
        let Some(bytes) = bytes else {
            self.set_status("The screenshot couldn't be read");
            self.push_state();
            return;
        };
        let data = format!("data:image/png;base64,{}", store::b64_encode(&bytes));
        let (x, y, w, h) = self.page_geom();
        let ev = self.events.clone();
        let view = new_view(self.ext)
            .with_bounds(Self::mk_rect(x, y, w, h))
            .with_proxy_config(ProxyConfig::Http(ProxyEndpoint { host: "127.0.0.1".into(), port: self.proxy_port.to_string() }))
            .with_html(SHOT_HTML)
            .with_initialization_script_for_main_only(format!("window.__shot = {};", Value::from(data)), true)
            .with_ipc_handler(move |req| {
                let _ = ev.send_event(UserEvent::ShotMsg(req.body().to_string()));
            })
            .build_as_child(&self.window);
        self.shot_view = view.ok();
        self.relayout();
        self.focus_view("shot");
        self.set_status("");
        self.push_state();
    }

    fn on_shot_msg(&mut self, raw: &str) {
        let Ok(m) = serde_json::from_str::<Value>(raw) else { return };
        match m["k"].as_str() {
            Some("cancel") => self.close_shot(),
            Some("crop") => {
                let d = m["data"].as_str().unwrap_or("");
                let bytes = d
                    .strip_prefix("data:image/png;base64,")
                    .filter(|b| b.len() < 60_000_000)
                    .and_then(store::b64_decode)
                    .filter(|b| b.starts_with(&[0x89, b'P', b'N', b'G']));
                self.close_shot();
                let Some(bytes) = bytes else {
                    self.set_status("The selection couldn't be saved");
                    self.push_state();
                    return;
                };
                let (save, copy) = (m["save"].as_bool().unwrap_or(false), m["copy"].as_bool().unwrap_or(false));
                let mut msg = Vec::new();
                if save {
                    let dir = home_dir()
                        .map(|p| PathBuf::from(p).join("Pictures").join("Bumpyerion"))
                        .unwrap_or_else(|| store::config_dir().join("screenshots"));
                    let _ = std::fs::create_dir_all(&dir);
                    let f = dir.join(format!("Bumpyerion-area-{}.png", store::now_secs()));
                    if std::fs::write(&f, &bytes).is_ok() {
                        msg.push(if cfg!(windows) { "saved in Pictures\\Bumpyerion" } else { "saved in Pictures/Bumpyerion" });
                    }
                }
                if copy {
                    let tmp = std::env::temp_dir().join(format!("ferrox-clip-{}.png", store::now_secs()));
                    if std::fs::write(&tmp, &bytes).is_ok() {
                        #[cfg(windows)]
                        {
                            let script = "Add-Type -AssemblyName System.Windows.Forms; Add-Type -AssemblyName System.Drawing; \
                                $i = [System.Drawing.Image]::FromFile('__P__'); [System.Windows.Forms.Clipboard]::SetImage($i); $i.Dispose(); Remove-Item -LiteralPath '__P__'"
                                .replace("__P__", &tmp.to_string_lossy().replace('\'', "''"));
                            let encoded = store::ps_encoded(&script);
                            std::thread::spawn(move || {
                                use std::os::windows::process::CommandExt;
                                let _ = std::process::Command::new("powershell")
                                    .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-EncodedCommand", encoded.as_str()])
                                    .creation_flags(0x0800_0000)
                                    .status();
                            });
                            msg.push("copied to the clipboard");
                        }
                        #[cfg(not(windows))]
                        {
                            // wl-copy on Wayland, xclip on X11 (whichever exists); the tool keeps serving the clipboard.
                            let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
                            let t = tmp.to_string_lossy().to_string();
                            let tried = if wayland {
                                std::process::Command::new("sh").args(["-c", "wl-copy -t image/png < \"$1\"", "sh", &t]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().is_ok()
                            } else {
                                std::process::Command::new("xclip").args(["-selection", "clipboard", "-t", "image/png", "-i", &t]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().is_ok()
                            };
                            if tried {
                                msg.push("copied to the clipboard (needs xclip or wl-clipboard)");
                            } else {
                                msg.push("not copied: install xclip or wl-clipboard");
                            }
                        }
                    }
                }
                self.set_status(if msg.is_empty() { "Nothing was saved".to_string() } else { format!("Screenshot {}", msg.join(" and ")) });
                self.push_state();
            }
            _ => {}
        }
    }

    fn habit_host(&self, id: u32) -> Option<String> {
        if !self.settings.habits || self.locked || is_side(id) {
            return None;
        }
        let t = self.tabs.iter().find(|t| t.id == id)?;
        if t.private || !is_real_url(&t.url) {
            return None;
        }
        let h = store::host_of(&t.url)?;
        if self.settings.habits_skip.iter().any(|s| h == *s || h.ends_with(&format!(".{s}"))) {
            return None;
        }
        Some(h)
    }

    fn local_hour(&self) -> usize {
        (((store::now_secs() as i64 + self.tz_min * 60).rem_euclid(86_400)) / 3600) as usize
    }

    fn habit_ctx(&self) -> habits::Ctx {
        habits::Ctx {
            sidebar_hosts: self.settings.sidebar_sites.iter().filter_map(|s| store::host_of(&s.url)).collect(),
            cookie_banners: self.settings.cookie_banners,
            mru_tabs: self.settings.mru_tabs,
            workspaces: self.workspaces.len(),
        }
    }

    /// Bumpy Notes: count a page load (only when the site changed in this tab) and active time.
    fn habit_note_load(&mut self, id: u32) {
        let Some(h) = self.habit_host(id) else { return };
        if self.habit_hosts.get(&id) != Some(&h) {
            self.habit_hosts.insert(id, h.clone());
            let hour = self.local_hour();
            self.habits.visit(&h, hour, store::now_secs());
            self.habit_dirty = true;
        }
    }

    fn habit_flush(&mut self) {
        if self.habit_last.elapsed() < Duration::from_secs(20) {
            return;
        }
        let el = self.habit_last.elapsed().as_secs().min(30);
        self.habit_last = Instant::now();
        if let Some(h) = self.active.and_then(|id| self.habit_host(id)) {
            self.habits.add_time(&h, el);
            self.habit_dirty = true;
        }
        if self.habit_dirty {
            self.habit_dirty = false;
            store::save_json("habits.json", &self.habits);
        }
    }

    fn habits_body(&self) -> Value {
        let now = store::now_secs();
        let mut top: Vec<(&String, &habits::SiteStat)> = self.habits.sites.iter().collect();
        top.sort_by(|a, b| b.1.visits.cmp(&a.1.visits).then(a.0.cmp(b.0)));
        serde_json::json!({
            "enabled": self.settings.habits,
            "days": self.habits.days_tracked(now),
            "visits": self.habits.total_visits(),
            "lines": self.habits.summary_lines(now),
            "top": top.iter().take(8).map(|(h, s)| serde_json::json!({ "host": h, "visits": s.visits, "time": habits::fmt_dur(s.secs) })).collect::<Vec<_>>(),
            "sugg": self.habits.suggestions(&self.habit_ctx()),
            "digest": self.habits.digest(now),
        })
    }

    fn on_loaded(&mut self, id: u32, url: &str) {
        self.habit_note_load(id);
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else { return };
        if !self.tabs[idx].muted && self.site_is_muted(url) {
            self.tabs[idx].muted = true;
        }
        if let Some(host) = store::host_of(url) {
            let pref = self.settings.site_prefs.get(&host).cloned().unwrap_or_default();
            let want = if pref.zoom > 0.0 { pref.zoom } else { 1.0 };
            if (self.tabs[idx].zoom - want).abs() > 0.001 {
                self.tabs[idx].zoom = want;
                if let Some(v) = &self.tabs[idx].view {
                    let _ = v.zoom(want);
                }
            }
            if pref.dark {
                if let Some(v) = &self.tabs[idx].view {
                    let _ = v.evaluate_script("window.__ferDark && window.__ferDark(true)");
                }
            }
        }
        // The list may have changed since this tab was made.
        self.pip_tell(id, serde_json::json!({ "sites": self.pip_sites() }));
        if self.tabs[idx].muted {
            if let Some(v) = &self.tabs[idx].view {
                let _ = v.evaluate_script("window.__ferMute && window.__ferMute(true)");
            }
        }
        if self.tabs[idx].vol < 1.0 {
            self.apply_vol(idx);
        }
    }

    fn apply_vol(&self, idx: usize) {
        if let Some(v) = &self.tabs[idx].view {
            let _ = v.evaluate_script(&format!("window.__ferVol && window.__ferVol({:.2})", self.tabs[idx].vol));
        }
    }

    fn push_keys(&self) {
        let js = format!("window.__ferKeys = {};", self.keys_json());
        for t in &self.tabs {
            if let Some(v) = &t.view {
                let _ = v.evaluate_script(&js);
            }
        }
    }

    /// Save the visible page area as a PNG in Pictures\Bumpyerion (Windows, via PowerShell).
    fn screenshot(&mut self) {
        #[cfg(windows)]
        {
            let scale = self.window.scale_factor();
            let Ok(pos) = self.window.inner_position() else { return };
            let (x, y, w, h) = self.page_geom();
            let (px, py) = (pos.x + (x * scale).round() as i32, pos.y + (y * scale).round() as i32);
            let (pw, ph) = ((w * scale).round() as i32, (h * scale).round() as i32);
            let Ok(profile) = std::env::var("USERPROFILE") else { return };
            let dir = PathBuf::from(profile).join("Pictures").join("Bumpyerion");
            if std::fs::create_dir_all(&dir).is_err() {
                self.set_status("Couldn't create the Pictures\\Bumpyerion folder");
                return;
            }
            let file = dir.join(format!("Bumpyerion-{}.png", store::now_secs()));
            let script = "$ErrorActionPreference='Stop'; Start-Sleep -Milliseconds 700; \
                Add-Type -AssemblyName System.Drawing; \
                Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public class FerDpi { [DllImport(\"user32.dll\")] public static extern bool SetProcessDPIAware(); }'; \
                [void][FerDpi]::SetProcessDPIAware(); \
                $b = New-Object System.Drawing.Bitmap __W__, __H__; \
                $g = [System.Drawing.Graphics]::FromImage($b); \
                $g.CopyFromScreen(__X__, __Y__, 0, 0, $b.Size); \
                $b.Save('__P__', [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $b.Dispose()"
                .replace("__W__", &pw.max(1).to_string())
                .replace("__H__", &ph.max(1).to_string())
                .replace("__X__", &px.to_string())
                .replace("__Y__", &py.to_string())
                .replace("__P__", &file.to_string_lossy().replace('\'', "''"));
            let encoded = store::ps_encoded(&script);
            let ev = self.events.clone();
            std::thread::spawn(move || {
                use std::os::windows::process::CommandExt;
                let ok = std::process::Command::new("powershell")
                    .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-EncodedCommand", encoded.as_str()])
                    .creation_flags(0x0800_0000)
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                let _ = ev.send_event(UserEvent::Shot(file, ok));
            });
            self.set_status("Taking screenshot...");
            self.push_state();
        }
        #[cfg(not(windows))]
        {
            let scale = self.window.scale_factor();
            let Ok(pos) = self.window.inner_position() else { return };
            let (x, y, w, h) = self.page_geom();
            let (px, py) = (pos.x + (x * scale).round() as i32, pos.y + (y * scale).round() as i32);
            let (pw, ph) = ((w * scale).round() as i32, (h * scale).round() as i32);
            let Some(home) = home_dir() else { return };
            let dir = home.join("Pictures").join("Bumpyerion");
            if std::fs::create_dir_all(&dir).is_err() {
                self.set_status("Couldn't create the Pictures/Bumpyerion folder");
                return;
            }
            let file = dir.join(format!("Bumpyerion-{}.png", store::now_secs()));
            let ev = self.events.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(700));
                let ok = capture_region(px, py, pw.max(1), ph.max(1), &file);
                let _ = ev.send_event(UserEvent::Shot(file, ok));
            });
            self.set_status("Taking screenshot...");
            self.push_state();
        }
    }

    /// The whole page in one picture, also the part below the screen.
    fn screenshot_full(&mut self) {
        let Some(dir) = home_dir().map(|h| h.join("Pictures").join("Bumpyerion")) else { return };
        let Some(v) = self.active_view() else { return };
        if std::fs::create_dir_all(&dir).is_err() {
            self.set_status("Couldn't create the Pictures folder");
        } else {
            full_page(v, dir.join(format!("Bumpyerion-page-{}.png", store::now_secs())), self.events.clone());
            self.set_status("Taking a picture of the whole page...");
        }
        self.push_state();
    }

    /// A QR code with an address, for the camera of a phone. It is made here, nothing is sent anywhere.
    fn to_phone(&mut self, url: &str) {
        let url = if url.is_empty() { self.active_tab().map(|t| t.url.clone()).unwrap_or_default() } else { url.to_string() };
        self.qr = qr(&url);
        if self.qr.is_null() {
            self.set_status(if url.len() > 1000 { "This address is too long for a QR code" } else { "Open a website first" });
            return self.push_state();
        }
        self.push_state();
        self.show_panel("phone");
    }

    /// Look for a new release in the background, and download it when allowed.
    /// `asked`: the user pressed the button, so say what happened and download even in "ask" mode.
    /// Look for a new version: a light look when nobody asked, the full question when somebody did or when there is news.
    fn update_check(&mut self, asked: bool, download: bool) {
        if ["checking", "loading"].contains(&self.upd.st) {
            return;
        }
        let repo = self.settings.update_repo.trim().to_string();
        let (ev, had) = (self.events.clone(), self.upd.clone());
        self.upd_look = Some(Instant::now());
        // A download that failed is tried again, but not every minute.
        let wait = self.upd_fail.is_some_and(|t| t.elapsed() < Duration::from_secs(300)) || self.settings.update_mode != "auto";
        let get = download || (self.settings.update_mode == "auto" && update::can_install());
        if asked {
            self.upd.st = "checking";
            self.push_state();
        }
        std::thread::spawn(move || {
            let send = |s: update::Status| {
                let _ = ev.send_event(UserEvent::Update(s, true));
            };
            let mut seen = None;
            if !asked {
                // A light look first. No internet: nothing changes on screen.
                let Some(v) = update::newest(&repo) else {
                    let _ = ev.send_event(UserEvent::Update(had, false));
                    return;
                };
                if let Some(s) = update::known(&v, &full_version(), &had, wait) {
                    return send(s);
                }
                seen = Some(v);
            }
            match update::check(&repo, &full_version()) {
                // The light look saw it, but GitHub gave no details: say so, and try again later.
                Err(()) => send(seen.map_or(update::Status::new("failed", "", ""), |v| update::Status::new("available", &v, &format!("https://github.com/{repo}/releases/tag/v{v}")))),
                Ok(None) => send(update::Status::new("latest", "", "")),
                Ok(Some(f)) => {
                    if update::ready(&full_version()).map_or(false, |r| r.version == f.version) {
                        send(update::Status::new("ready", &f.version, &f.url));
                    } else if !get || !update::can_install() || update::gave_up(&f.version) {
                        if download {
                            // This copy can't replace itself: hand over the file instead.
                            open_in_default_browser(&f.url);
                        }
                        send(update::Status::new("available", &f.version, &f.url));
                    } else {
                        send(update::Status::new("loading", &f.version, &f.url));
                        let st = if update::download(&f) { "ready" } else { "available" };
                        send(update::Status::new(st, &f.version, &f.url));
                    }
                }
            }
        });
    }

    /// Ask Steam for the prices of followed games, and look for new free games.
    fn check_alerts(&self) {
        let ids: Vec<u32> = self.alerts.games.iter().map(|g| g.id).collect();
        let free = !self.settings.free_alerts.is_empty() && self.alert_on("free");
        if ids.is_empty() && !free {
            return;
        }
        let ev = self.events.clone();
        std::thread::spawn(move || {
            let prices = ids.chunks(50).map(|c| fetch_text(&alerts::price_url(c), 20)).collect();
            let list = if free { fetch_text(alerts::FREE_FEED, 20) } else { String::new() };
            let _ = ev.send_event(UserEvent::Alerts(prices, list));
        });
    }

    /// Show the "new version" note once per version, but never over a game or while Bumpyerion isn't in front.
    fn maybe_toast(&mut self) {
        let ready = self.upd.st == "ready";
        let key = format!("{} {}", self.upd.st, self.upd.version);
        if !(ready || self.upd.st == "available") || self.toast_for == key || self.hold || self.locked || !self.wants("update") {
            return;
        }
        self.toast_for = key;
        let note = alerts::Note {
            title: format!("Bumpyerion v{} is {}", self.upd.version, if ready { "ready" } else { "here" }),
            text: if !ready { "You can download and install it now." } else if self.settings.update_mode == "auto" { "Your tabs come back. Later: it installs when you close Bumpyerion." } else { "Your tabs come back." }.into(),
            go: if ready { "Restart now" } else { "Update now" },
            no: "Later",
            act: alerts::Go::Update,
            kind: "update",
        };
        self.show_toast(note);
    }

    fn show_panel(&mut self, name: &str) {
        self.on_ipc(&serde_json::json!({ "cmd": "panel", "open": true, "name": name }).to_string());
    }

    /// May this kind of alert pop up?
    fn wants(&self, kind: &str) -> bool {
        kind.is_empty() || !self.settings.alerts_quiet && self.alert_on(kind)
    }

    fn alert_on(&self, kind: &str) -> bool {
        !self.settings.alerts_off.iter().any(|k| k == kind)
    }

    /// Switch a kind of alert on or off.
    fn set_alert(&mut self, kind: &str, on: bool) {
        self.settings.alerts_off.retain(|k| k != kind);
        if !on && alerts::KINDS.contains(&kind) {
            self.settings.alerts_off.push(kind.into());
        }
        self.settings.save();
    }

    fn show_alerts(&mut self) {
        self.settings.set_cat = "Alerts".into();
        self.push_state();
        self.chrome_cmd("settings");
    }

    /// The next waiting note, when nothing else is on screen.
    fn next_note(&mut self) {
        if self.toast_view.is_none() && !self.notes.is_empty() && !self.hold && !self.locked {
            let n = self.notes.remove(0);
            if self.wants(n.kind) {
                self.show_toast(n);
            }
        }
    }

    fn show_toast(&mut self, note: alerts::Note) {
        let init = serde_json::json!({ "title": note.title, "text": note.text, "go": note.go, "no": note.no, "kind": note.kind, "look": self.settings.look });
        self.toast_act = Some(note.act);
        self.toast_kind = note.kind;
        let ev = self.events.clone();
        self.toast_view = new_view(self.ext)
            .with_background_color(self.own_back())
            .with_bounds(self.toast_rect())
            .with_proxy_config(ProxyConfig::Http(ProxyEndpoint { host: "127.0.0.1".into(), port: self.proxy_port.to_string() }))
            .with_html(TOAST_HTML)
            .with_initialization_script_for_main_only(format!("window.__init = {init};"), true)
            .with_ipc_handler(move |req| {
                let _ = ev.send_event(UserEvent::ToastMsg(req.body().to_string()));
            })
            .build_as_child(&self.window)
            .ok();
        self.restack(); // the menu stays on top
        self.relayout();
    }

    fn toast_rect(&self) -> Rect {
        let (x, y, w, h) = self.page_geom();
        let (tw, th) = (340.0_f64.min(w), 134.0_f64.min(h));
        Self::mk_rect((x + w - tw - 18.0).max(x), (y + h - th - 18.0).max(y), tw, th)
    }

    /// The game timer: starts, or stops and saves.
    fn game_time(&mut self, id: u32, name: &str) {
        self.playing = (id > 0).then(|| (id, name.to_string(), 0));
        store::save_json("play.json", &self.play);
    }

    /// Once a second while a game runs.
    fn play_tick(&mut self) {
        let Some((_, name, secs)) = &mut self.playing else { return };
        *secs += 1;
        let (now, every) = (*secs, self.settings.break_min * 60);
        self.play.add(name, 1, ((store::now_secs() as i64 + self.tz_min * 60) / 86_400).max(0) as u64);
        if now % 60 == 0 {
            store::save_json("play.json", &self.play);
        }
        if every > 0 && now % every == 0 {
            self.nudge = Some((format!("You've played for {}. Time for a short break?", habits::fmt_dur(now)), 12));
            self.window.request_user_attention(Some(tao::window::UserAttentionType::Informational));
        }
    }

    /// A game started or stopped: make room for it, then put things back. `name`: of a game that isn't from Steam.
    fn game_changed(&mut self, id: u32, mut name: String) {
        if name.is_empty() && id > 0 {
            if self.games.is_empty() {
                self.games = steam::games();
            }
            name = self.games.iter().find(|g| g.id == id).map_or("a Steam game".to_string(), |g| g.name.clone());
        }
        self.game_time(id, &name);
        if id > 0 && self.settings.game_mode {
            let mut slept = 0;
            self.each_window(|a| {
                let ids: Vec<u32> = a.tabs.iter().filter(|t| !a.keeps_awake(&t.url)).map(|t| t.id).collect();
                slept += ids.into_iter().filter(|t| a.hibernate(*t)).count();
            });
            self.toast_view = None;
            self.set_status(format!("Game mode: {name}. {slept} tab(s) put to sleep"));
            self.game = Some((id, name));
        } else if self.game.take().is_some() {
            games::back(&std::mem::take(&mut self.stepped));
            self.set_status("Game mode off. Everything is back to normal");
        } else {
            return;
        }
        self.proxy.limit_kbps.store(self.net_limit(), Ordering::Relaxed);
        self.update_hold();
        self.push_state();
    }

    /// The network cap in force: the game mode cap can only make it stricter. 0 = none.
    fn net_limit(&self) -> u64 {
        stricter(self.settings.net_limit_kbps, if self.game.is_some() { self.settings.game_net_kbps } else { 0 })
    }

    /// Everything is saved: put a waiting update in place as Bumpyerion closes.
    fn finish_update(&self, restart: bool) {
        if self.upd.st == "ready" && (restart || self.settings.update_mode == "auto") {
            update::install(&full_version(), restart);
        }
    }

    // ---- music and pictures of tabs -----------------------------------------

    /// A page by its number, in any window.
    fn any_view(&self, id: u32) -> Option<&WebView> {
        let one = |tabs: &'_ [Tab]| tabs.iter().position(|t| t.id == id);
        if let Some(i) = one(&self.tabs) {
            return self.tabs[i].view.as_ref();
        }
        if let Some(s) = self.side_by_id(id) {
            return Some(&s.view);
        }
        self.others.iter().find_map(|w| {
            w.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref())
                .or_else(|| w.side.iter().chain(&w.low).chain(&w.kept).find(|s| s.id == id).map(|s| &s.view))
        })
    }

    fn music_list(&mut self) -> Value {
        let gone: Vec<u32> = self.music_tabs.keys().copied().filter(|id| self.any_view(*id).is_none()).collect();
        for id in gone {
            self.music_tabs.remove(&id);
        }
        if self.settings.music {
            let mut tabs: Vec<_> = self.music_tabs.values().cloned().collect();
            tabs.sort_by(|a, b| a.src.cmp(&b.src));
            let mut ours = Vec::new();
            for t in self.tabs.iter().chain(self.others.iter().flat_map(|w| &w.tabs)) {
                ours.push(t.title.clone());
            }
            for s in self.side.iter().chain(&self.low).chain(&self.kept).chain(self.others.iter().flat_map(|w| w.side.iter().chain(&w.low).chain(&w.kept))) {
                ours.push(s.title.clone());
            }
            music::list(tabs, &self.music_apps, &ours, &self.settings.music_yes, &self.settings.music_no)
        } else {
            Value::Array(vec![])
        }
    }

    fn push_music(&mut self) {
        let list = self.music_list();
        let js = format!("window.ferrox && window.ferrox.music({list})");
        self.each_window(|a| {
            let _ = a.chrome.evaluate_script(&js);
            if let Some(p) = a.panel_view.as_ref().filter(|_| a.panel_name == "music") {
                let _ = p.evaluate_script(&js);
            }
        });
    }

    /// Once a second: music stops while a website plays with sound, and goes on afterwards.
    fn auto_pause(&mut self) {
        if !self.settings.music || !self.settings.music_pause {
            self.auto = Default::default();
            return;
        }
        let list = self.music_list();
        let songs: Vec<(String, bool)> = list.as_array().into_iter().flatten().filter(|s| s["music"] == true).map(|s| (s["src"].as_str().unwrap_or("").to_string(), s["on"] == true)).collect();
        // Nothing to pause: don't even look at the pages.
        let site = !songs.is_empty() && (self.pip_loud || {
            let quiet = &self.settings.muted_panels;
            let tab = |t: &Tab| !t.muted && !music::site(&t.url) && t.view.as_ref().is_some_and(makes_sound);
            let side = |s: &SideState| !quiet.contains(&s.site) && !music::site(&s.url) && makes_sound(&s.view);
            self.tabs.iter().any(tab) || self.side.iter().chain(&self.low).chain(&self.kept).any(side)
                || self.others.iter().any(|w| w.tabs.iter().any(tab) || w.side.iter().chain(&w.low).chain(&w.kept).any(side))
        });
        for (src, what) in self.auto.step(site, &songs) {
            let what = match what {
                "pause" if self.settings.music_fade => "fade_pause",
                "play" if self.settings.music_fade => "fade_play",
                w => w,
            };
            self.music_do(&src, what);
        }
    }

    fn music_do(&self, src: &str, what: &str) {
        if let Some(id) = src.strip_prefix("app:") {
            #[cfg(windows)]
            let _ = self.music_todo.send((id.to_string(), what.to_string()));
            #[cfg(not(windows))]
            let _ = id;
        } else if let Some(v) = src.strip_prefix("tab:").and_then(|n| n.parse().ok()).and_then(|id| self.any_view(id)) {
            let _ = v.evaluate_script(&format!("window.__bumpMusic && window.__bumpMusic('{}', {})", what.trim_start_matches("fade_"), what.starts_with("fade_")));
        }
    }

    /// A picture of the tab in front, for the little preview. Never of a private tab.
    fn thumb_take(&mut self) {
        let Some(t) = self.active_tab().filter(|t| self.settings.tab_pics && !t.private && !self.locked) else { return };
        if let Some(v) = &t.view {
            take_thumb(v, t.id, self.events.clone());
        }
    }

    // ---- mini player --------------------------------------------------------

    fn pip_start(&mut self, target: &EventLoopWindowTarget<(u32, UserEvent)>, id: u32, m: &Value) -> Option<pip::Pip> {
        let page = m["url"].as_str().unwrap_or("");
        let url = pip::page(page, m["t"].as_f64().unwrap_or(0.0))?;
        let near = self.window.outer_position().map_or((0, 0), |p| (p.x + 100, p.y + 100));
        let r = pip::first_place(self.settings.pip_place.as_ref(), self.window.scale_factor(), near, work_area).unwrap_or((60, 60, 480, 270));
        let b = WindowBuilder::new()
            .with_title("Bumpyerion PiP")
            .with_decorations(false)
            .with_maximizable(false)
            .with_background_color((0, 0, 0, 255))
            .with_inner_size(tao::dpi::PhysicalSize::new(r.2, r.3))
            .with_min_inner_size(LogicalSize::new(240.0, 100.0))
            .with_position(tao::dpi::PhysicalPosition::new(r.0, r.1))
            .with_always_on_top(true);
        // A shadow comes with an 8 pixel border that can't be seen, but takes the mouse and shifts the window.
        #[cfg(windows)]
        let b = {
            use tao::platform::windows::WindowBuilderExtWindows;
            b.with_skip_taskbar(true).with_undecorated_shadow(false)
        };
        #[cfg(target_os = "linux")]
        let b = tao::platform::unix::WindowBuilderExtUnix::with_skip_taskbar(b, true);
        let win = b.build(target).ok()?;
        let ev = self.events.clone();
        let b = new_view(self.ext)
            .with_proxy_config(ProxyConfig::Http(ProxyEndpoint { host: "127.0.0.1".into(), port: self.proxy_port.to_string() }))
            .with_incognito(self.tabs.iter().any(|t| t.id == id && t.private))
            .with_background_color((0, 0, 0, 255))
            .with_url(&url)
            .with_initialization_script_for_main_only(pip::script(m, self.settings.pip_opacity), false)
            .with_new_window_req_handler(|_u, _f| NewWindowResponse::Deny)
            .with_ipc_handler(move |req| {
                let _ = ev.send_event(UserEvent::PipMsg(req.body().to_string()));
            });
        #[cfg(not(target_os = "linux"))]
        let view = b.build(&win).ok()?;
        #[cfg(target_os = "linux")]
        let view = {
            use tao::platform::unix::WindowExtUnix;
            use wry::WebViewBuilderExtUnix;
            b.build_gtk(win.default_vbox()?).ok()?
        };
        // Stop the video in the tab, so the sound isn't doubled.
        self.pip_tell(id, serde_json::json!({ "pause": 1 }));
        self.pip_tab = Some(id);
        let p = pip::Pip::new(win, view, id, page.to_string());
        p.square();
        if self.settings.pip_opacity < 1.0 {
            p.see_through(self.settings.pip_opacity);
        }
        Some(p)
    }

    fn pip_tell(&self, id: u32, what: Value) {
        let v = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()).or_else(|| self.side_by_id(id).map(|s| &s.view));
        if let Some(v) = v {
            let _ = v.evaluate_script(&format!("window.__bumpPip&&window.__bumpPip({what})"));
        }
    }

    /// The mini player goes away and the video in the tab goes on from there. `show`: also go to that tab.
    fn pip_end(&mut self, p: Option<pip::Pip>, show: bool) {
        let Some(p) = p else { return };
        self.pip_tab = None;
        p.win.set_visible(false);
        let Some(w) = self.window_of(p.tab) else {
            if show {
                self.new_tab(&p.url);
                self.window.set_focus();
            }
            return;
        };
        self.enter(w);
        if show {
            if self.tabs.iter().any(|t| t.id == p.tab) && self.active != Some(p.tab) {
                self.activate(p.tab);
            }
            self.window.set_minimized(false);
            self.window.set_focus();
        }
        self.pip_tell(p.tab, serde_json::json!({ "back": 1, "t": p.at.0, "play": p.at.1 }));
    }

    // ---- side panel --------------------------------------------------------

    /// Take the open side panel away: keep it loaded (hidden) or drop it, per the setting.
    fn stash_side(&mut self) {
        self.side_left();
        self.close_one();
        if let Some(sp) = self.low.take() {
            self.low_head = None;
            self.put_away(sp);
        }
        // Keyboard focus was in the closed panel: give it back to the page.
        self.focused.clear();
        if let Some(id) = self.active {
            self.focus_view(&format!("t{id}"));
        }
    }

    /// Do something with the lower panel, as if it was the upper one.
    fn with_low(&mut self, f: impl FnOnce(&mut App)) {
        self.side_left();
        self.flip();
        f(self);
        self.side_left();
        self.flip();
        self.one_side();
        self.relayout();
        self.push_state();
    }

    fn flip(&mut self) {
        std::mem::swap(&mut self.side, &mut self.low);
        std::mem::swap(&mut self.head_view, &mut self.low_head);
        self.flipped = !self.flipped;
    }

    /// The upper panel is gone: the lower one takes its place.
    fn one_side(&mut self) {
        if self.side.is_none() && self.low.is_some() {
            self.side = self.low.take();
            self.head_view = self.low_head.take();
            self.side_in = true;
        }
        if self.low.is_none() {
            self.low_head = None;
        }
    }

    /// Open a site under the panel that is open now.
    fn open_low(&mut self, name: &str, url: &str) {
        if self.side.as_ref().is_none_or(|s| s.site == url) {
            return self.open_side(name, url);
        }
        if let Some(old) = self.low.take() {
            self.low_head = None;
            self.put_away(old);
        }
        self.with_low(|a| a.open_side(name, url));
        self.restack();
    }

    /// The next panel has loaded (or it takes too long). It goes behind the one before it, to draw itself there.
    fn side_loaded(&mut self) {
        if std::mem::replace(&mut self.side_in, true) {
            return;
        }
        self.relayout();
        if self.leaving.is_none() {
            self.restack();
            return;
        }
        self.restack();
        let (ev, seq) = (self.events.clone(), self.side_seq);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(180));
            let _ = ev.send_event(UserEvent::SideReady(seq, true));
        });
    }

    /// A panel that stayed loaded has drawn itself outside the window: swap at once. If it first waited behind the old one,
    /// Windows would throw its picture away again and show an empty white page.
    /// A pinned panel opens: the page first moves over, and gets smaller a moment later.
    fn settle_soon(&mut self) {
        self.settle = self.settings.side_docked && self.split.is_none();
        let (ev, seq) = (self.events.clone(), self.side_seq);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(80));
            let _ = ev.send_event(UserEvent::SideReady(seq, true));
        });
    }

    fn side_drawn(&mut self) {
        if !std::mem::replace(&mut self.side_in, true) {
            // The panel and its bar first, then the page makes room: no gap in between.
            if let Some(h) = &self.head_view {
                let _ = h.set_bounds(self.head_rect());
            }
            if let Some(s) = &self.side {
                let _ = s.view.set_bounds(self.side_rect());
            }
            self.restack();
            self.push_head();
            if self.leaving.is_none() {
                self.settle_soon();
            }
            self.relayout();
            if self.leaving.is_some() {
                self.side_left();
            }
        }
    }

    /// The panel before this one may go now.
    fn side_left(&mut self) {
        if std::mem::take(&mut self.settle) {
            self.relayout();
        }
        if let Some(sp) = self.leaving.take() {
            match &self.side {
                Some(s) => { let _ = s.view.set_bounds(self.side_rect()); },
                None => self.relayout(),
            }
            self.restack();
            self.push_head();
            self.put_away(sp);
        }
    }

    fn close_one(&mut self) {
        let Some(sp) = self.side.take() else { return };
        if self.settings.side_docked && self.low.is_none() && !self.flipped && self.split.is_none() && self.side_in && !self.locked {
            // The page first draws itself at its new width, with the panel still there. Then the panel goes: no gap.
            self.leaving = Some(sp);
            self.side_seq += 1;
            let (ev, seq) = (self.events.clone(), self.side_seq);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(80));
                let _ = ev.send_event(UserEvent::SideReady(seq, true));
            });
            return;
        }
        self.relayout();
        self.put_away(sp);
    }

    /// Does this panel go on when it is closed?
    fn stays_awake(&self, site: &str) -> bool {
        self.settings.awake_panels && !self.settings.nap_sites.iter().any(|x| x == site)
    }

    /// A closed panel stays awake, or goes to sleep.
    fn put_away(&mut self, sp: SideState) {
        if !self.stays_awake(&sp.site) {
            return self.to_sleep(sp);
        }
        self.kept.retain(|k| k.site != sp.site);
        if self.warm() {
            // Outside the window, still drawn: it only has to move back.
            let mut r = self.side_rect();
            r.position = LogicalPosition::new(-5000.0, 0.0).into();
            let _ = sp.view.set_bounds(r);
            if let Some(old) = self.kept.len().checked_sub(WARM - 1).and_then(|i| self.kept.get(i)) {
                let _ = old.view.set_visible(false);
            }
        } else {
            let _ = sp.view.set_visible(false);
        }
        self.kept.push(sp);
        if self.kept.len() > 20 {
            let old = self.kept.remove(0);
            self.to_sleep(old);
        }
    }

    fn warm(&self) -> bool {
        self.settings.warm_panels && std::env::var("FERROX_KEPT").as_deref() != Ok("0")
    }

    /// The panel stops completely. Its page is remembered, so it wakes up there.
    fn to_sleep(&mut self, sp: SideState) {
        let same = store::host_of(&sp.url).is_some_and(|h| Some(h) == store::host_of(&sp.site));
        self.slept.insert(sp.site, if same { sp.url } else { String::new() });
        self.park(sp.id, Some(sp.view));
    }

    /// Put a panel to sleep in every window, also when it is open. None: all of them.
    fn side_sleep(&mut self, site: Option<&str>) {
        let is = |s: &SideState| site.is_none_or(|x| x == s.site);
        self.each_window(|a| {
            a.side_left();
            if a.low.as_ref().is_some_and(is) {
                a.with_low(|a| a.close_side());
            }
            if a.side.as_ref().is_some_and(is) {
                a.close_side();
                a.side_left();
            }
            while let Some(i) = a.kept.iter().position(is) {
                let sp = a.kept.remove(i);
                a.to_sleep(sp);
            }
        });
        self.push_state();
    }

    fn side_by_id(&self, id: u32) -> Option<&SideState> {
        self.side.iter().chain(&self.low).chain(self.kept.iter()).find(|s| s.id == id)
    }

    fn side_by_id_mut(&mut self, id: u32) -> Option<&mut SideState> {
        if self.side.as_ref().map_or(false, |s| s.id == id) {
            self.side.as_mut()
        } else if self.low.as_ref().is_some_and(|s| s.id == id) {
            self.low.as_mut()
        } else {
            self.kept.iter_mut().find(|s| s.id == id)
        }
    }

    fn open_side(&mut self, name: &str, url: &str) {
        // The panel that is open stays in front until the new one has something to show.
        if self.side.is_none() {
            // Nothing is open, or the last one is just going.
        } else if self.side_in {
            self.side_left();
            self.leaving = self.side.take();
        } else if let Some(sp) = self.side.take() {
            self.put_away(sp); // clicked on before it was there: nobody saw it
        }
        if self.leaving.as_ref().is_some_and(|s| s.site == url) {
            // Back to the one that is still in front.
            self.side = self.leaving.take();
            self.side_in = true;
            self.side_seq += 1;
            self.relayout();
            self.push_state();
            return;
        }
        self.side_in = self.leaving.is_none();
        let (ev, seq) = (self.events.clone(), self.side_seq + 1);
        let wait = |ms: u64, ev: Events| {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(ms));
                let _ = ev.send_event(UserEvent::SideReady(seq, false));
            });
        };
        if let Some(pos) = self.kept.iter().position(|k| k.site == url) {
            // Bring a kept panel back exactly as you left it.
            self.side_in = false;
            let mut sp = self.kept.remove(pos);
            let _ = sp.view.set_bounds(self.side_place());
            sp.rest = Rest::default();
            if let Some(h) = self.head_view.as_ref().filter(|_| self.leaving.is_none()) {
                // It waited outside the window too, and may have no picture any more.
                let _ = h.evaluate_script("window.__wake && window.__wake()");
            }
            save_memory(&sp.view, false);
            let _ = sp.view.set_visible(true);
            // Two frames and a bit: then it is really there.
            let _ = sp.view.evaluate_script(&format!("requestAnimationFrame(function(){{requestAnimationFrame(function(){{setTimeout(function(){{{}}},50)}})}})", BACK_JS.replace("KIND", "drawn")));
            let _ = sp.view.focus();
            self.side = Some(sp);
            self.side_seq += 1;
            wait(800, ev); // in case the page never answers
            self.rest_pages();
            self.restack(); // pages opened since then are in front of it
            if self.head_view.is_none() {
                self.make_head();
            }
            self.relayout();
            self.push_state();
            return;
        }
        self.side_seq += 1;
        let id = SIDE_BASE + self.side_seq;
        // Where it was when it went to sleep.
        let start = self.slept.remove(url).filter(|u| is_real_url(u)).unwrap_or_else(|| url.to_string());
        match self.make_view(id, &start, false, self.side_place()) {
            Ok(v) => {
                let _ = v.set_background_color(self.backs.get(url).copied().unwrap_or_else(|| self.own_back()));
                if self.settings.muted_panels.iter().any(|x| x == url) {
                    mute_view(&v, true);
                }
                let _ = v.focus();
                self.side = Some(SideState {
                    view: v,
                    id,
                    title: String::new(),
                    site: url.to_string(),
                    name: name.to_string(),
                    url: start,
                    rest: Rest::default(),
                });
                wait(1500, ev);
                if self.leaving.is_none() {
                    self.settle_soon();
                }
                self.restack();
                if self.head_view.is_none() {
                    self.make_head();
                }
                self.relayout();
            }
            Err(_) => {
                self.side_left();
                self.head_view = None;
                self.set_status("Couldn't open the side panel")
            }
        }
        self.push_state();
    }

    /// Close one panel; the other one stays.
    fn close_side(&mut self) {
        self.side_left();
        self.close_one();
        if !self.flipped {
            self.one_side();
        }
        self.focused.clear();
        self.relayout();
        if let Some(v) = self.active_view() {
            let _ = v.focus();
        }
        self.push_state();
    }

    /// While the divider is being dragged the page views are hidden, so the browser
    /// UI underneath receives the mouse movements.
    fn side_drag(&mut self, on: bool) {
        self.set_pages_visible(!on);
    }

    fn side_width(&mut self, w: f64, fin: bool) {
        let scale = self.window.scale_factor();
        let total = self.window.inner_size().to_logical::<f64>(scale).width;
        let max = (total * 0.7 - self.side_w()).max(320.0);
        self.settings.side_panel_w = w.clamp(280.0, max) as u64;
        self.relayout();
        let _ = self.chrome.evaluate_script(&format!(
            "document.documentElement.style.setProperty('--spW','{}px')",
            self.settings.side_panel_w
        ));
        if fin {
            self.settings.save();
            self.push_state();
        }
    }

    // ---- app lock ----------------------------------------------------------

    fn lock_app(&mut self) {
        if !(self.settings.app_lock && self.vault.exists()) {
            self.set_status("Turn on App lock in Privacy settings to use this");
            self.push_state();
            return;
        }
        self.vault.lock();
        self.locked = true;
        self.ghost_end();
        self.each_window(|a| {
            a.panel_view = None;
            a.panel_open = false;
            // Nothing may float over the lock screen.
            a.close_menu(true);
            a.shot_view = None;
            a.toast_view = None;
            a.toast_act = None;
            a.gone = None;
            a.coming = false;
            a.showing = None;
            for h in a.head_view.iter().chain(&a.low_head) {
                let _ = h.set_visible(false);
            }
            for t in &a.tabs {
                if let Some(v) = &t.view {
                    let _ = v.set_visible(false);
                }
            }
            for s in a.side.iter().chain(&a.low) {
                let _ = s.view.set_visible(false);
            }
        });
        self.focus_lock();
        self.push_state();
    }

    fn focus_lock(&mut self) {
        self.focused.clear();
        self.focus_view("chrome");
    }

    /// Show the box of Windows. It answers with `UserEvent::Hello`.
    fn hello_ask(&mut self, text: [u8; 32], setup: bool, save: bool) {
        if std::mem::replace(&mut self.hello_busy, true) {
            return;
        }
        let ev = self.events.clone();
        std::thread::spawn(move || {
            let r = hello::sign(&text, setup);
            let _ = ev.send_event(UserEvent::Hello(if setup { hello::Reply::Setup(text, r) } else { hello::Reply::Unlock(save, r) }));
        });
    }

    fn hello_reply(&mut self, r: hello::Reply) {
        match r {
            hello::Reply::Can(can) => {
                self.hello_can = can;
                step(if can { "hello: yes" } else { "hello: no" });
                self.push_state();
                return;
            }
            hello::Reply::Setup(text, r) => {
                let done = r.and_then(|a| self.vault.hello_wrap(&text, &a.0)).and_then(|f| store::write_atomic(&hello::file(), f.as_bytes()).map_err(|e| e.to_string()));
                self.hello_on = done.is_ok();
                if self.hello_on {
                    self.set_status("Done. Windows can unlock your passwords now");
                } else if let Err(e) = done {
                    hello::off(); // the key in Windows was replaced, so an older file no longer fits
                    self.set_status(e);
                }
                self.push_state();
            }
            hello::Reply::Unlock(save, r) => {
                let done = r.and_then(|a| {
                    let f = std::fs::read_to_string(hello::file()).map_err(|e| e.to_string())?;
                    self.vault.hello_unlock(&f, &a.0)
                });
                match done {
                    Ok(()) => self.set_status("Unlocked"),
                    Err(e) => self.set_status(e),
                }
                self.after_unlock(save);
            }
        }
        self.hello_busy = false;
    }

    /// The vault may be open now: save what waits, and open the locked app.
    fn after_unlock(&mut self, save: bool) {
        if self.vault.unlocked() {
            if save {
                self.save_pending();
            }
            if self.locked {
                self.unlock_app();
            }
        }
        self.push_state();
    }

    fn unlock_app(&mut self) {
        self.locked = false;
        if self.tabs.is_empty() {
            let session = self.saved_session.clone();
            if self.settings.restore_tabs && !session.tabs.is_empty() {
                self.restore(&session);
            } else {
                self.new_tab("");
            }
        }
        self.each_window(|a| {
            if let Some(id) = a.active {
                a.activate(id);
            }
            for s in a.side.iter().chain(&a.low) {
                let _ = s.view.set_visible(true);
            }
            for h in a.head_view.iter().chain(&a.low_head) {
                let _ = h.set_visible(true);
            }
        });
    }

    // ---- passwords ---------------------------------------------------------

    /// A page reported a sign-in. Work out the site from the tab itself (never from
    /// the page's own claims) and queue a "save password?" prompt.
    fn on_credentials(&mut self, tab_id: u32, username: &str, password: &str) {
        if !self.settings.pw_offer || password.is_empty() || password.len() > 1024 || username.len() > 256 {
            return;
        }
        let (url, private) = if is_side(tab_id) {
            match self.side_by_id(tab_id) {
                Some(s) => (s.url.clone(), false),
                None => return,
            }
        } else {
            match self.tabs.iter().find(|t| t.id == tab_id) {
                Some(t) => (t.url.clone(), t.private),
                None => return,
            }
        };
        if private {
            return; // never offer to save passwords typed in a private tab
        }
        let Some(origin) = vault::origin_of(&url) else { return };
        if !vault::is_secure_origin(&origin) || self.pw_never.contains(&origin) {
            return;
        }
        let first = self.first_step.take().filter(|(o, _, at)| *o == origin && at.elapsed() < Duration::from_secs(600));
        let username = if username.is_empty() { first.as_ref().map_or("", |f| f.1.as_str()) } else { username };
        let mut update = false;
        if self.vault.unlocked() {
            match self.vault.find(&origin, username) {
                Some(e) if e.password == password => return, // already saved
                Some(_) => update = true,
                None => {}
            }
        }
        self.pending = Some(Pending {
            origin,
            username: username.to_string(),
            password: password.to_string(),
            update,
            at: Instant::now(),
        });
        self.push_state();
        self.chrome_cmd("pwbox");
    }

    /// The page moved on after a button was pressed: that was a sign-in.
    fn page_moved(&mut self, id: u32) {
        if self.maybe.as_ref().is_some_and(|m| m.0 == id) {
            let (_, u, p, at) = self.maybe.take().unwrap();
            if at.elapsed() < Duration::from_secs(60) {
                self.on_credentials(id, &u, &p);
            }
        }
    }

    /// The saved logins of this site, right under the box that was clicked.
    fn login_menu(&mut self, id: u32, msg: &Value) {
        let Some(t) = self.tabs.iter().find(|t| t.id == id) else { return };
        let Some(origin) = vault::origin_of(&t.url).filter(|o| vault::is_secure_origin(o)) else { return };
        // Not where the site may be somebody else.
        if self.bad_site(t) {
            return;
        }
        let list: Vec<Value> = self.vault.for_origin(&origin).iter().map(|e| serde_json::json!({ "id": e.id, "u": e.username })).collect();
        if !self.vault.exists() || self.vault.unlocked() && list.is_empty() {
            return;
        }
        let zoom = t.zoom;
        let (px, py, pw, ph) = self.page_geom();
        let n = |k: &str| msg[k].as_f64().unwrap_or(0.0) * zoom;
        let (x, y) = (px + n("x").clamp(0.0, (pw - 60.0).max(0.0)), py + n("y").clamp(0.0, (ph - 40.0).max(0.0)) + 3.0);
        let js = format!("window.ferrox && window.ferrox.loginMenu({})", serde_json::json!({ "x": x, "y": y, "w": n("w").clamp(240.0, 420.0), "list": list, "locked": !self.vault.unlocked() }));
        let _ = self.chrome.evaluate_script(&js);
    }

    fn save_pending(&mut self) {
        let Some(p) = self.pending.take() else { return };
        match self.vault.upsert(&p.origin, &p.username, &p.password) {
            Ok(vault::Upsert::Added) => self.set_status("Password saved"),
            Ok(vault::Upsert::Updated) => self.set_status("Password updated"),
            Ok(vault::Upsert::Unchanged) => self.set_status("Already saved"),
            Err(e) => {
                // Locked: keep the prompt so the user can unlock and try again.
                self.set_status(e);
                self.pending = Some(p);
            }
        }
        self.push_state();
    }

    /// Fill a saved login into the active tab, only if it belongs to that exact site.
    fn fill_login(&mut self, id: u64) {
        let Some(entry) = self.vault.get(id).cloned() else { return };
        let site = self.active_tab().and_then(|t| vault::origin_of(&t.url));
        if site.as_deref() != Some(entry.origin.as_str()) || !vault::is_secure_origin(&entry.origin) {
            self.set_status("That login belongs to a different site");
            self.push_state();
            return;
        }
        self.vault.touch();
        let args = format!("({}, {}, {})", Value::from(entry.origin.as_str()), Value::from(entry.username.as_str()), Value::from(entry.password.as_str()));
        let js = FILL_SCRIPT.replace("(__O__, __U__, __P__)", &args);
        if let Some(v) = self.active_view() {
            let _ = v.evaluate_script(&js);
            let _ = v.focus();
        }
        self.set_status("Filled sign-in");
        self.push_state();
    }

    // ---- downloads -------------------------------------------------------

    /// The list stays after a restart. Not from private tabs, and never what is still running.
    fn save_downloads(&self) {
        let list: Vec<OldDownload> = self
            .downloads
            .iter()
            .filter(|d| d.done && !d.private && d.url.len() < 4000)
            .map(|d| OldDownload { url: if d.url.starts_with("http") { d.url.clone() } else { String::new() }, name: d.name.clone(), path: d.path.clone(), ok: d.ok, cancelled: d.cancelled, size: d.size, at: d.at, from: d.from.clone() })
            .collect();
        store::save_json("downloads.json", &list[list.len().saturating_sub(500)..].to_vec());
    }

    fn download_path(&self, id: u32) -> Option<PathBuf> {
        self.downloads.iter().find(|d| d.id == id && d.done && d.ok).map(|d| d.path.clone())
    }

    fn open_download(&mut self, id: u32) {
        let Some(path) = self.download_path(id) else { return };
        if store::is_risky_ext(&path) {
            self.set_status("That file type can't be opened from here. Use Show in folder.");
            self.push_state();
            return;
        }
        launch_path(&path);
    }

    fn reveal_download(&self, id: u32) {
        let Some(d) = self.downloads.iter().find(|d| d.id == id) else { return };
        reveal_path(&d.path);
    }

    // ---- history / session ----------------------------------------------

    /// The newest 500 visits that contain `q` (everything when it is empty).
    fn send_history(&self, q: &str) {
        let q = q.to_lowercase();
        let recent: Vec<&HistoryItem> = self
            .history
            .iter()
            .rev()
            .filter(|h| q.is_empty() || h.title.to_lowercase().contains(&q) || h.url.to_lowercase().contains(&q))
            .take(500)
            .collect();
        let js = format!(
            "window.ferrox && window.ferrox.history({});",
            serde_json::to_string(&recent).unwrap_or_else(|_| "[]".into())
        );
        self.ui_eval(&js);
    }

    fn current_session(&self) -> Session {
        let kept: Vec<&Tab> = self.tabs.iter().filter(|t| !t.private).collect();
        Session {
            tabs: kept
                .iter()
                .map(|t| SessionTab { url: t.url.clone(), title: t.title.clone(), pinned: t.pinned, group: t.group, at: t.spot.0, down: t.spot.1 })
                .collect(),
            active: self
                .active
                .and_then(|id| kept.iter().position(|t| t.id == id))
                .unwrap_or(0),
            more: Vec::new(),
            place: self.place,
        }
    }

    /// The tabs of all windows. The first window is where older versions look, the rest is in `more`.
    fn full_session(&mut self) -> Session {
        let mut all = Vec::new();
        self.each_window(|a| all.push((a.wid, a.current_session())));
        all.sort_by_key(|w| w.0);
        let mut all = all.into_iter().map(|w| w.1).filter(|s| !s.tabs.is_empty());
        let mut first = all.next().unwrap_or_default();
        first.more = all.collect();
        first
    }

    fn save_session_if_changed(&mut self) {
        if self.locked || self.tabs.is_empty() {
            return;
        }
        let s = self.full_session();
        // Only the place on a page changed: that can wait, or a video would write every few seconds.
        let same = |a: &Session, b: &Session| {
            let bare = |s: &Session| {
                let mut s = s.clone();
                for t in s.tabs.iter_mut().chain(s.more.iter_mut().flat_map(|m| &mut m.tabs)) {
                    (t.at, t.down) = (0, 0);
                }
                s
            };
            bare(a) == bare(b)
        };
        if s != self.saved_session && (self.saved_at.elapsed() > Duration::from_secs(30) || !same(&s, &self.saved_session)) {
            self.saved_at = Instant::now();
            store::save_json("session.json", &s);
            self.saved_session = s;
        }
    }

    /// Reopen last time's tabs. Only the active one is loaded; the rest wait asleep.
    fn restore(&mut self, session: &Session) {
        self.want.extend(session.more.iter().take(20).map(|s| WantWindow { session: Some(s.clone()), ..Default::default() }));
        let mut active_id = None;
        for (i, st) in session.tabs.iter().enumerate() {
            let is_active = i == session.active;
            let title = if st.title.is_empty() { "Tab" } else { st.title.as_str() };
            // Asleep, also the active one: `activate` wakes it, when its place is known.
            let id = self.push_tab(title, &st.url, false, false);
            if let Some(t) = self.tabs.last_mut() {
                t.pinned = st.pinned;
                t.group = st.group.min(6);
                t.spot = (st.at, st.down);
            }
            if is_active {
                active_id = Some(id);
            }
        }
        self.tabs.sort_by_key(|t| !t.pinned);
        let id = active_id.or_else(|| self.tabs.first().map(|t| t.id));
        match id {
            Some(id) => self.activate(id),
            None => self.new_tab(""),
        }
    }

    fn shutdown(&mut self) {
        if self.settings.clear_on_exit {
            // History and the saved session are wiped here; cookies and cache are
            // cleared at the next start (Windows clears them in the background, which
            // an exiting app can't wait for).
            self.history.clear();
            self.history_dirty = true;
            self.downloads.clear();
            self.save_downloads();
            self.icons.clear();
            self.icons_new = true;
            store::save_json("session.json", &Session::default());
            self.saved_session = Session::default();
            self.locked = true; // stops the session saver below from writing tabs again
        }
        self.saved_at = self.saved_at.checked_sub(Duration::from_secs(60)).unwrap_or(self.saved_at);
        self.save_session_if_changed();
        #[cfg(windows)]
        music::finish();
        if self.history_dirty {
            store::save_json("history.json", &self.history);
            self.history_dirty = false;
        }
        if std::mem::take(&mut self.icons_new) {
            store::save_json("icons.json", &self.icons);
        }
        let used: Vec<&str> = self.settings.look.iter().chain(self.settings.my_themes.iter().map(|t| &t.look)).map(|l| l.pic.as_str()).collect();
        store::drop_theme_pics(&used);
        self.settings.save();
        problems::closed();
    }

    // ---- state sync -----------------------------------------------------

    fn state_value(&self) -> Value {
        let tabs: Vec<TabInfo> = self
            .tabs
            .iter()
            .map(|t| TabInfo {
                id: t.id,
                title: &t.title,
                url: &t.url,
                active: Some(t.id) == self.active,
                hibernated: t.hibernated(),
                can_back: t.view.as_ref().map_or(false, |v| can_go(v).0),
                can_forward: t.view.as_ref().map_or(false, |v| can_go(v).1),
                private: t.private,
                zoom: t.zoom,
                pinned: t.pinned,
                group: t.group,
                muted: t.muted,
                audible: t.audible,
                keep: self.keeps_awake(&t.url),
                loading: t.view.is_some() && t.busy.is_some_and(|b| b.elapsed() < Duration::from_secs(40)),
                bad: self.bad_site(t),
                vol: t.vol,
                mem: if t.hibernated() { 0 } else { t.mem },
            })
            .collect();
        let downloads: Vec<DownloadInfo> = self
            .downloads
            .iter()
            .rev()
            .take(if self.panel_name == "downloads" { 500 } else { 12 })
            .map(|d| DownloadInfo {
                id: d.id,
                name: &d.name,
                done: d.done,
                ok: d.ok,
                retry: d.url.starts_with("http://") || d.url.starts_with("https://"),
                size: d.size,
                total: d.total,
                speed: d.speed,
                cancelled: d.cancelled,
                paused: d.paused,
                pause: !d.done && !d.cancelled && dlop::known(&d.path),
                gone: d.gone(),
                same: d.old.as_ref().filter(|_| d.replace.is_none()).and_then(|o| o.file_name()).map(|n| n.to_string_lossy().to_string()),
                risky: store::is_risky_ext(&d.path),
                at: d.at,
                from: &d.from,
                after: d.after,
            })
            .collect();
        let logins: Vec<Value> = self
            .vault
            .entries()
            .iter()
            .map(|e| serde_json::json!({ "id": e.id, "origin": e.origin, "username": e.username }))
            .collect();
        serde_json::json!({
            "tabs": tabs,
            "settings": self.settings,
            "stats": self.stats,
            "play": { "now": self.playing.as_ref().map(|p| (&p.1, p.2)), "days": self.play.days(((store::now_secs() as i64 + self.tz_min * 60) / 86_400).max(0) as u64) },
            "wish_busy": self.wish_busy,
            "started_ms": STEPS.lock().ok().and_then(|s| s.iter().find(|x| x.0 == "toolbar ready").map(|x| x.1 as u64)),
            "blocklist_n": self.proxy.extra_len(),
            "ad_rules": self.proxy.engine.read().is_ok_and(|e| e.is_some()),
            "blocked": self.proxy.blocked.load(Ordering::Relaxed),
            "awake": self.tabs.iter().filter(|t| !t.hibernated()).count(),
            "status": self.status,
            "version": env!("CARGO_PKG_VERSION"),
            "platform": std::env::consts::OS,
            "revision": revision(),
            "bookmarks": self.bookmarks,
            "downloads": downloads,
            "dl_active": self.downloads.iter().filter(|d| !d.done).count(),
            "scripts": self.scripts.iter().map(|x| serde_json::json!({ "id": x.id, "name": x.name, "matches": x.matches, "enabled": x.enabled, "css_n": x.css.len(), "js_n": x.js.len() })).collect::<Vec<_>>(),
            "workspaces": self.workspaces.iter().map(|w| serde_json::json!({ "name": w.name, "n": w.tabs.len(), "g": w.group })).collect::<Vec<_>>(),
            "vault": {
                "exists": self.vault.exists(),
                "unlocked": self.vault.unlocked(),
                "hello": self.hello_on,
                "hello_can": self.hello_can,
                "site_origin": self.active_tab().and_then(|t| vault::origin_of(&t.url)),
            },
            "logins": logins,
            "locked": self.locked,
            "ext_on": self.ext,
            "upd": self.upd,
            "upd_time": self.upd_time,
            "followed": self.alerts.games,
            "past_alerts": self.alerts.past,
            "qr": self.qr,
            "news_from": self.news_from,
            "game": self.game.as_ref().map(|g| &g.1),
            "split": self.split,
            "closed_n": self.closed.len(),
            "closed": self.closed.iter().rev().map(|c| serde_json::json!({ "title": c.title, "url": c.url, "win": c.win })).collect::<Vec<_>>(),
            "side": self.side.as_ref().map(|s| serde_json::json!({
                "name": s.name, "site": s.site, "url": s.url,
                "unread": store::unread_count(&s.title),
            })),
            "low": self.low.as_ref().map(|s| serde_json::json!({ "site": s.site, "unread": store::unread_count(&s.title) })),
            "kept": self.kept.iter().map(|k| serde_json::json!({
                "site": k.site, "unread": store::unread_count(&k.title),
            })).collect::<Vec<_>>(),
            "slept": self.slept.keys().collect::<Vec<_>>(),
            "pending": self.pending.as_ref().map(|p| serde_json::json!({
                "origin": p.origin, "username": p.username, "update": p.update,
            })),
        })
    }

    fn push_state(&self) {
        self.stale.set(true);
        self.push_head();
        let js = format!("window.ferrox && window.ferrox.state({});", self.state_value());
        self.ui_eval(&js);
    }

    /// Run a script in the browser UI and in the floating panel (if one is open).
    fn ui_eval(&self, js: &str) {
        let _ = self.chrome.evaluate_script(js);
        if let Some(p) = &self.panel_view {
            let _ = p.evaluate_script(js);
        }
    }

    /// Closes the right-hand panel if it is not pinned. Used for clicks on the page, on the top bar,
    /// and when the window loses focus, so the app (not the page script) decides.
    fn close_unpinned_panel(&mut self) {
        if self.panel_name == "welcome" {
            return; // only its own buttons close the tour, not a stray click
        }
        if self.panel_open && !self.panel_local && (!self.settings.panel_pinned || self.never_docks()) {
            self.panel_open = false;
            self.settings.set_cat.clear();
            self.panel_view = None;
            self.focused.clear();
            let _ = self.chrome.evaluate_script("window.ferrox && window.ferrox.panelSet(null, null)");
            self.relayout();
        }
    }

    fn resync_after_focus(&mut self) {
        self.push_state();
        if self.panel_open && !self.panel_local && !self.panel_name.is_empty() {
            let js = format!("window.ferrox && window.ferrox.panelSet({}, null)", Value::from(self.panel_name.clone()));
            let _ = self.chrome.evaluate_script(&js);
        }
    }

    /// Floats over the page, also when panels are pinned.
    fn never_docks(&self) -> bool {
        self.big_panel() || SMALL_BOXES.contains(&self.panel_name.as_str())
    }

    fn big_panel(&self) -> bool {
        BIG_PANELS.contains(&self.panel_name.as_str())
    }

    fn panel_rect(&self) -> Rect {
        if self.big_panel() {
            let (x, y, w, h) = self.page_geom();
            if self.panel_name == "downloads" {
                return Self::mk_rect(x, y, w, h); // a page of its own
            }
            let tall = if self.panel_name == "welcome" { 420.0_f64 } else { 600.0 };
            let (cw, ch) = (640.0_f64.min(w - 24.0), tall.min(h - 24.0));
            return Self::mk_rect(x + (w - cw) / 2.0, y + (h - ch) / 2.0, cw, ch);
        }
        let scale = self.window.scale_factor();
        let size = self.window.inner_size().to_logical::<f64>(scale);
        let top = self.top_h();
        if SMALL_BOXES.contains(&self.panel_name.as_str()) {
            let w = 360.0_f64.min(size.width);
            if self.panel_name == "music" {
                return Self::mk_rect(self.side_w() + 4.0, top + 4.0, w, self.box_h.min(size.height - top - 16.0).max(60.0)); // beside its button
            }
            return Self::mk_rect((size.width - w - 10.0).max(0.0), top + 4.0, w, self.box_h.min(size.height - top - 16.0).max(60.0));
        }
        Self::mk_rect((size.width - PANEL_W).max(0.0), top, PANEL_W.min(size.width), (size.height - top).max(1.0))
    }

    /// Open (or re-point) the floating panel. It is the same UI page in a small overlay webview.
    fn open_panel_view(&mut self, name: &str, ask: Option<&str>) {
        if let Some(p) = &self.panel_view {
            let js = format!("window.ferrox && window.ferrox.panelSet({}, {})", Value::from(name), ask.map_or(Value::Null, Value::from));
            let _ = p.evaluate_script(&js);
            self.relayout();
            return;
        }
        let ev = self.events.clone();
        let init = format!(
            "window.__ov = true; window.__ovPanel = {}; window.__ovAsk = {}; window.__ovState = {};",
            Value::from(name),
            ask.map_or(Value::Null, Value::from),
            self.state_value()
        );
        let view = new_view(self.ext)
            .with_background_color(self.own_back())
            .with_bounds(self.panel_rect())
            .with_proxy_config(ProxyConfig::Http(ProxyEndpoint { host: "127.0.0.1".into(), port: self.proxy_port.to_string() }))
            .with_html(ui_html())
            .with_initialization_script_for_main_only(init, true)
            .with_ipc_handler(move |req| {
                let _ = ev.send_event(UserEvent::Ipc(req.body().to_string()));
            })
            .build_as_child(&self.window);
        self.panel_view = view.ok();
        self.relayout();
        self.focus_view("panel");
    }

    fn apply_settings(&mut self) {
        sync_flags(&self.flags, &self.settings);
        self.sync_allow();
        self.proxy.adblock.store(self.settings.adblock, Ordering::Relaxed);
        #[cfg(target_os = "linux")]
        self.ad_rules_all();
        self.proxy.limit_kbps.store(self.net_limit(), Ordering::Relaxed);
        self.settings.save();
    }

    // ---- IPC from tabs --------------------------------------------------

    fn on_tab_msg(&mut self, id: u32, raw: &str) {
        let Ok(msg) = serde_json::from_str::<Value>(raw) else { return };
        let Some(k) = msg["k"].as_str() else { return };
        if k == "shown" {
            if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                t.shown = true;
            }
            return;
        }
        if k == "here" {
            if let Some(v) = self.tabs.iter().find(|t| t.id == id && !t.url.is_empty()).and_then(|t| t.view.as_ref()) {
                // A page without a colour of its own counts on white.
                let _ = v.set_background_color(msg["c"].as_str().and_then(solid).unwrap_or((255, 255, 255, 255)));
            }
            if self.active == Some(id) {
                // Without a number: a page that was just made.
                self.page_ready(msg["n"].as_u64().map_or(self.page_seq, |n| n as u32));
            }
            return;
        }
        if k == "icon" {
            if let Some(u) = msg["u"].as_str().filter(|u| u.starts_with("https://") && u.len() < 600) {
                self.got_icon(id, u.to_string());
            }
            return;
        }
        if let (true, Some(i)) = (k == "back", self.tabs.iter().position(|t| t.id == id && !t.private && !t.url.is_empty())) {
            // The same for a tab.
            if let (Some(c), Some(h), Some(v)) = (msg["c"].as_str().and_then(solid), store::host_of(&self.tabs[i].url), &self.tabs[i].view) {
                let _ = v.set_background_color(c);
                if self.backs.len() > 300 {
                    self.backs.clear();
                }
                self.backs.insert(h, c);
            }
            return;
        }
        if k == "drawn" || k == "back" {
            // While Windows has no picture of a panel, it shows this colour: the page's own, so nothing blinks.
            if let (Some(c), Some(s)) = (msg["c"].as_str().and_then(solid), self.side_by_id(id)) {
                let _ = s.view.set_background_color(c);
                let site = s.site.clone();
                self.backs.insert(site, c);
            }
            if k == "drawn" && self.side.as_ref().is_some_and(|s| s.id == id) {
                self.side_drawn();
            }
            return;
        }
        if k == "music" {
            // The address decides, not the message.
            let ok = self.tabs.iter().any(|t| t.id == id && !t.private && music::site(&t.url)) || self.side_by_id(id).is_some_and(|s| music::site(&s.url));
            match music::from_page(id, &msg).filter(|_| ok) {
                Some(s) => drop(self.music_tabs.insert(id, s)),
                None if self.music_tabs.remove(&id).is_none() => return,
                None => {}
            }
            self.push_music();
            return;
        }
        if k == "hide" {
            let page = msg["u"].as_str().filter(|u| u.len() < 8000).unwrap_or("");
            let names = |k: &str| msg[k].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).take(8000).collect::<Vec<_>>());
            let css = self.proxy.hides(page, names("c").map(|c| (c, names("i").unwrap_or_default())));
            if !css.is_empty() {
                self.tell_page(id, "hide", css.into(), Value::Null);
            }
            return;
        }
        if k == "spot" {
            let n = |k: &str| msg[k].as_u64().unwrap_or(0).min(10_000_000) as u32;
            if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id && !t.private && msg["u"] == t.url.as_str()) {
                t.spot = (n("t"), n("y"));
            }
            return;
        }
        if k == "nav" {
            self.page_moved(id);
            if self.active == Some(id) {
                self.push_state();
            }
            return;
        }
        // The bell on Steam game pages. The game comes from the tab's own address, never from the message.
        if k == "follow" || k == "follow_ask" {
            let Some((url, title)) = self.tabs.iter().find(|t| t.id == id).map(|t| (t.url.clone(), t.title.clone())) else { return };
            let Some(app) = alerts::app_of(&url) else { return };
            if k == "follow" {
                let name = msg["n"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or(&title).to_string();
                let on = self.alerts.toggle(app, &name);
                self.save_alerts();
                self.set_status(if on { "You'll hear about it when this game goes on sale" } else { "Sale alert off for this game" });
                self.push_state();
                if on {
                    self.check_alerts();
                }
            }
            if let Some(v) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) {
                let _ = v.evaluate_script(&format!("window.__ferBell && window.__ferBell({})", self.alerts.follows(app)));
            }
            return;
        }
        if k == "side_resize" {
            if is_side(id) {
                let w = msg["w"].as_f64().unwrap_or(0.0);
                if w.is_finite() && self.side.iter().chain(&self.low).any(|s| s.id == id) {
                    self.side_width(w, msg["f"].as_bool().unwrap_or(false));
                }
            }
            return;
        }
        if k == "find_res" {
            if self.active == Some(id) {
                let n = msg["n"].as_u64().unwrap_or(0);
                let i = msg["i"].as_u64().unwrap_or(0);
                let _ = self.chrome.evaluate_script(&format!("window.ferrox && window.ferrox.findres({n},{i})"));
            }
            return;
        }
        if k == "open_bg" {
            if let Some(u) = msg["url"].as_str().filter(|u| (u.starts_with("https://") || u.starts_with("http://")) && u.len() < 4000) {
                if self.active == Some(id) && !self.locked {
                    if !allow_bg_open(&mut self.bg_opens, Instant::now()) {
                        self.set_status("Stopped a page from opening too many tabs");
                        self.push_state();
                        return;
                    }
                    let private = self.tabs.iter().find(|t| t.id == id).map_or(false, |t| t.private);
                    let nid = self.push_tab("Loading...", u, true, private);
                    // It loads in the background, hidden behind the current tab.
                    if let Some(v) = self.tabs.iter().find(|t| t.id == nid).and_then(|t| t.view.as_ref()) {
                        let _ = v.set_visible(false);
                    }
                    self.set_status("Opened in a background tab");
                    self.push_state();
                }
            }
            return;
        }
        if k == "pip_open" {
            let _ = self.events.send_event(UserEvent::Pip(id, raw.to_string()));
            return;
        }
        if k == "mem" {
            if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                t.mem = msg["mb"].as_u64().unwrap_or(0).min(65_536);
            }
            return;
        }
        if k == "warn_off" {
            let host = self.tabs.iter().find(|t| t.id == id).and_then(|t| store::host_of(&t.url));
            if let Some(h) = host.filter(|_| msg["t"].as_str() == Some(self.type_key.as_str())) {
                self.settings.site_prefs.entry(h.clone()).or_default().warn_off = true;
                self.save_prefs();
                self.set_status(format!("No more warnings on {h}. The shield can turn them back on"));
                self.push_state();
            }
            return;
        }
        if k == "type" {
            // Any page can send this message; only our own script knows the key.
            if msg["t"].as_str() == Some(self.type_key.as_str()) {
                self.on_typing(id, &msg);
            }
            return;
        }
        if k == "audio" {
            let on = msg["on"].as_bool().unwrap_or(false);
            if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                if t.audible != on {
                    t.audible = on;
                    self.push_state();
                }
            }
            return;
        }
        if k == "corner_save" {
            if self.is_corner(id) {
                if let Some(c) = msg["cfg"].as_str().filter(|c| c.len() < 60_000 && serde_json::from_str::<Value>(c).is_ok()) {
                    self.corner_cfg = c.to_string();
                    let _ = store::write_atomic(&store::config_dir().join("corner.json"), c.as_bytes());
                }
            }
            return;
        }
        if k == "corner_fetch" {
            if self.is_corner(id) {
                let key: String = msg["key"].as_str().unwrap_or("").chars().take(60).collect();
                self.corner_fetch(id, &key, msg["url"].as_str().unwrap_or(""));
            }
            return;
        }
        if k == "dial_get" {
            // Any page can send this message; only the start page knows the token.
            if msg["t"].as_str() == Some(self.corner_token.as_str()) {
                self.send_dial(id);
                self.push_followed();
                let ev = self.events.clone();
                std::thread::spawn(move || {
                    let _ = ev.send_event(UserEvent::Games(id, steam::games()));
                });
            }
            return;
        }
        if k == "unfollow" {
            if self.is_corner(id) && msg["t"].as_str() == Some(self.corner_token.as_str()) {
                self.on_ipc(&serde_json::json!({ "cmd": "unfollow", "id": msg["id"] }).to_string());
            }
            return;
        }
        if k == "reader_fail" {
            self.set_status("Reader mode couldn't find an article on this page");
            self.push_state();
            return;
        }
        if k == "page_click" {
            self.page_clicked = Some(Instant::now());
            if self.active == Some(id) || self.split == Some(id) || is_side(id) {
                self.close_menu(true); // a click beside it, in a page or a panel
            }
            if self.active == Some(id) && self.side.is_some() && !self.settings.side_docked {
                self.stash_side();
                self.relayout();
                self.push_state();
            }
            // An unlocked floating panel closes when you click the page.
            self.close_unpinned_panel();
            self.focused.clear();
            self.focus_view(&format!("t{id}"));
            return;
        }
        if k == "swipe" {
            let d = msg["d"].as_str().unwrap_or("");
            if self.settings.gestures && !self.locked && self.active == Some(id) && input_just_now() && ["back", "forward", "reload", "newtab", "close"].contains(&d) {
                self.handle_shortcut(d);
            }
            return;
        }
        if k == "boxes" {
            self.tell_boxes(id);
            return;
        }
        if k == "block" || k == "block_undo" {
            self.block_box(id, if k == "block" { msg["s"].as_str() } else { None });
            return;
        }
        if k == "ctx" {
            let part = self.side.iter().map(|s| (s.id, self.flipped)).chain(self.low.iter().map(|s| (s.id, true))).find(|p| p.0 == id);
            if self.locked || !input_just_now() || self.active != Some(id) && self.split != Some(id) && part.is_none() {
                return;
            }
            let (left, top) = match part {
                Some((_, lower)) => (self.side_w(), self.side_part(lower).0 + SIDE_HEAD_H),
                None if self.split == Some(id) => {
                    let p = self.split_rect().position.to_logical::<f64>(self.window.scale_factor());
                    (p.x, p.y)
                }
                None => (self.page_geom().0, self.page_geom().1),
            };
            let zoom = self.tabs.iter().find(|t| t.id == id).map_or(1.0, |t| t.zoom);
            let n = |k: &str| msg[k].as_f64().unwrap_or(0.0) * zoom;
            let text = |k: &str, max: usize| msg[k].as_str().unwrap_or("").chars().take(max).collect::<String>();
            self.ctx_page = id;
            let info = serde_json::json!({ "x": left + n("x"), "y": top + n("y"), "link": text("link", 4000), "img": text("img", 4000), "sel": text("sel", 2000), "side": part.is_some(), "block": true });
            let _ = self.chrome.evaluate_script(&format!("window.ferrox && window.ferrox.ctxMenu({info})"));
            return;
        }
        if k == "pic" {
            // Only right after "Save picture" was chosen for this page.
            if let Some(u) = msg["url"].as_str().filter(|u| self.pic_want.take().is_some_and(|(p, w)| p == id && w == **u) && store::host_of(u).is_some()) {
                if self.pic_copy {
                    let (u, ev) = (u.to_string(), self.events.clone());
                    std::thread::spawn(move || {
                        let f = std::env::temp_dir().join(format!("bumpyerion-pic-{}-{}", std::process::id(), store::now_secs()));
                        let b = curl_file(&u, &f).then(|| std::fs::read(&f).ok()).flatten().unwrap_or_default();
                        let _ = std::fs::remove_file(&f);
                        let _ = ev.send_event(UserEvent::PicData(b));
                    });
                } else {
                    self.save_picture(u);
                }
            }
            return;
        }
        if k == "pic_data" {
            // The page read the picture itself, for "Copy image".
            if let Some(b) = msg["d"].as_str().filter(|_| self.pic_copy && self.pic_want.take().is_some_and(|w| w.0 == id)).and_then(|d| store::b64_decode(d.split_once(";base64,")?.1)) {
                self.pic_to_png(&b);
            }
            return;
        }
        if k == "box" {
            if let Some(u) = msg["url"].as_str().filter(|u| u.len() < 4000) {
                if box_host(u).is_some_and(|h| self.proxy.is_blocked(&h)) {
                    self.box_failed(id, u, u, "ads");
                }
            }
            return;
        }
        if k == "box_allow" {
            // Only a box this page really showed, right after a click on the page.
            let host = msg["url"].as_str().and_then(box_host).filter(|h| self.dead_boxes.contains(&(id, h.clone())));
            if let Some(h) = host.filter(|_| self.active == Some(id) && self.page_clicked.is_some_and(|c| c.elapsed() < Duration::from_secs(3)) && input_just_now()) {
                self.allow_host(&h, true);
                self.run_in_page(id, &format!("window.__ferBoxAgain && window.__ferBoxAgain({})", Value::from(h.as_str())));
            }
            return;
        }
        if k == "junk_tab" {
            let Some(u) = msg["url"].as_str().filter(|u| u.len() < 4000 && store::host_of(u).is_some()) else { return };
            if self.active != Some(id) {
                return;
            }
            let host = self.tabs.iter().find(|t| t.id == id).and_then(|t| store::host_of(&t.url));
            if host.is_some_and(|h| self.may_open_tabs().contains(&h)) {
                let _ = self.events.send_event(UserEvent::OpenUrl(id, u.into())); // allowed since the page was opened
            } else {
                self.junk_note(id, u);
            }
            return;
        }
        if k == "popup_blocked" {
            self.set_status("Blocked a pop-up");
            self.push_state();
            return;
        }
        if k == "cred" {
            let (u, p) = (msg["u"].as_str().unwrap_or(""), msg["p"].as_str().unwrap_or(""));
            if msg["sure"] == true {
                self.maybe = None;
                self.on_credentials(id, u, p);
            } else if u.len() <= 256 && p.len() <= 1024 {
                self.maybe = Some((id, u.into(), p.into(), Instant::now()));
            }
            return;
        }
        if k == "cred_name" {
            if let Some(o) = self.tabs.iter().find(|t| t.id == id && !t.private).and_then(|t| vault::origin_of(&t.url)) {
                self.first_step = Some((o, msg["u"].as_str().unwrap_or("").chars().take(256).collect(), Instant::now()));
            }
            return;
        }
        if k == "login_at" {
            if self.active == Some(id) && !self.locked && input_just_now() {
                self.login_menu(id, &msg);
            }
            return;
        }
        if k == "login_off" {
            if self.menu_quiet {
                self.close_menu(true);
            }
            return;
        }
        // Shortcuts are only honoured from the tab the user is looking at, and
        // rate-limited so a hostile page can't spam them via window.ipc.
        let in_low = self.low.as_ref().is_some_and(|s| s.id == id);
        let in_side = in_low || self.side.as_ref().map_or(false, |s| s.id == id);
        if (self.active == Some(id) || in_side && SIDE_KEYS.contains(&k)) && self.last_tab_shortcut.elapsed() > Duration::from_millis(120) {
            self.last_tab_shortcut = Instant::now();
            if in_low && k == "close" {
                return self.with_low(|a| a.close_side());
            }
            if in_side && k == "close" {
                return self.close_side();
            }
            self.run_action(k);
        }
    }

    // ---- IPC from the chrome UI -----------------------------------------

    fn on_ipc(&mut self, raw: &str) {
        let Ok(msg) = serde_json::from_str::<Value>(raw) else { return };
        let cmd = msg["cmd"].as_str().unwrap_or("");
        let id = msg["id"].as_u64().map(|v| v as u32);
        if self.locked {
            // The lock screen needs the keyboard (Linux only gives it when asked).
            if cmd == "ready" || cmd == "focus_view" {
                self.focus_lock();
            }
            if cmd != "ready" && cmd != "vault_unlock" {
                return;
            }
        }
        match cmd {
            "ready" => {
                step("toolbar ready");
                self.push_state()
            }
            "new_tab" => {
                let url = msg["url"].as_str().unwrap_or("");
                let u = self.resolve_input(url);
                self.new_tab(&u);
            }
            "close_tab" => {
                if let Some(id) = id {
                    self.close_tab(id)
                }
            }
            "activate" => {
                if let Some(id) = id {
                    self.activate(id)
                }
            }
            "navigate" => self.navigate(msg["text"].as_str().unwrap_or("")),
            "shortcut" => self.handle_shortcut(msg["k"].as_str().unwrap_or("")),
            "nav_list" => {
                if let (Some(id), Some(v)) = (self.active, self.active_view()) {
                    nav_list(v, id, if msg["dir"].as_i64() == Some(1) { 1 } else { -1 }, self.events.clone());
                }
            }
            "nav_go" => {
                if let (Some(n), Some(v)) = (msg["n"].as_i64().filter(|n| *n != 0 && n.abs() <= 10), self.active_view()) {
                    let _ = v.evaluate_script(&format!("history.go({n})"));
                }
            }
            "reload" => self.run_action("reload"),
            "find" => self.find_in_page(
                msg["text"].as_str().unwrap_or(""),
                msg["case"].as_bool().unwrap_or(false),
                msg["all"].as_bool().unwrap_or(true),
                msg["step"].as_i64().unwrap_or(0).clamp(-1, 1) as i32,
            ),
            "find_clear" => self.clear_find(),
            "box_h" => {
                self.box_h = msg["h"].as_f64().unwrap_or(200.0).clamp(60.0, 700.0);
                self.relayout();
            }
            "panel" => {
                let open = msg["open"].as_bool().unwrap_or(false);
                let name: String = msg["name"].as_str().unwrap_or("").chars().filter(|c| c.is_ascii_lowercase() || *c == '_').take(24).collect();
                let local = msg["local"].as_bool().unwrap_or(false);
                let ask = msg["ask"].as_str().map(|a| a.chars().take(2000).collect::<String>());
                self.panel_open = open;
                self.panel_local = open && local;
                if !open || name != "settings" {
                    self.settings.set_cat.clear(); // Settings opens on its first page next time
                }
                if open && !local && !name.is_empty() && !self.locked {
                    self.panel_name = name.clone();
                    self.open_panel_view(&name, ask.as_deref());
                } else {
                    self.panel_view = None;
                    self.focused.clear();
                }
                let js = format!("window.ferrox && window.ferrox.panelSet({}, null)", if open { Value::from(name) } else { Value::Null });
                let _ = self.chrome.evaluate_script(&js);
                self.relayout();
            }
            "outside_click" => self.close_unpinned_panel(),
            "focus_view" => {
                let v = msg["v"].as_str().unwrap_or("");
                if v == "chrome" || v == "panel" {
                    self.focused.clear(); // a real click: a page may have taken the focus since
                    self.focus_view(v);
                }
            }
            "get_history" => self.send_history(msg["q"].as_str().unwrap_or("")),
            "side_toggle" => {
                let url = msg["url"].as_str().unwrap_or("").to_string();
                let name = msg["name"].as_str().unwrap_or("").to_string();
                if url.starts_with("https://") || url.starts_with("http://") {
                    if self.side.as_ref().map_or(false, |s| s.site == url) {
                        self.close_side();
                    } else if self.low.as_ref().is_some_and(|s| s.site == url) {
                        self.with_low(|a| a.close_side());
                    } else if msg["low"] == true {
                        self.open_low(&name, &url);
                    } else {
                        self.open_side(&name, &url);
                    }
                }
            }
            "side_close" => self.close_side(),
            "tab_pin" => {
                if let Some(id) = id {
                    let p = msg["pinned"].as_bool().unwrap_or(false);
                    if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                        t.pinned = p;
                    }
                    self.sort_pinned();
                    self.push_state();
                }
            }
            "tab_group" => {
                if let Some(id) = id {
                    let g = msg["group"].as_u64().unwrap_or(0).min(6) as u8;
                    self.join_group(id, g);
                    self.push_state();
                }
            }
            "group" => {
                let g = msg["g"].as_u64().unwrap_or(0).min(6) as u8;
                if g > 0 {
                    self.group_do(g, msg["do"].as_str().unwrap_or(""), msg["name"].as_str().unwrap_or(""));
                }
            }
            "site_mute" => {
                let host = msg["host"].as_str().unwrap_or("").to_string();
                let host = control::clean_hosts(vec![host]).into_iter().next();
                if let Some(h) = host {
                    let on = !self.settings.muted_sites.contains(&h);
                    if on {
                        self.settings.muted_sites.push(h.clone());
                        self.settings.muted_sites = control::clean_hosts(std::mem::take(&mut self.settings.muted_sites));
                    } else {
                        self.settings.muted_sites.retain(|x| x != &h);
                    }
                    let idxs: Vec<usize> = (0..self.tabs.len())
                        .filter(|&i| store::host_of(&self.tabs[i].url).map_or(false, |x| x.trim_start_matches("www.") == h))
                        .collect();
                    for i in idxs {
                        self.set_tab_muted(i, on);
                    }
                    self.settings.save();
                    self.push_state();
                }
            }
            "reading_get" => self.send_reading(),
            "reading_open" => {
                let url = msg["url"].as_str().unwrap_or("").to_string();
                if let Some(r) = self.reading.iter_mut().find(|r| r.url == url) {
                    r.read = true;
                    store::save_json("reading.json", &self.reading);
                    self.new_tab(&url);
                    self.send_reading();
                }
            }
            "reading_read" => {
                let url = msg["url"].as_str().unwrap_or("");
                if let Some(r) = self.reading.iter_mut().find(|r| r.url == url) {
                    r.read = !r.read;
                    store::save_json("reading.json", &self.reading);
                    self.send_reading();
                }
            }
            "reading_del" => {
                let url = msg["url"].as_str().unwrap_or("").to_string();
                self.reading.retain(|r| r.url != url);
                store::save_json("reading.json", &self.reading);
                self.send_reading();
            }
            "reading_clear_read" => {
                self.reading.retain(|r| !r.read);
                store::save_json("reading.json", &self.reading);
                self.send_reading();
            }
            "tab_mute" => {
                if let Some(id) = id {
                    if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                        t.muted = !t.muted;
                        if let Some(v) = &t.view {
                            let _ = v.evaluate_script(&format!("window.__ferMute && window.__ferMute({})", t.muted));
                        }
                    }
                    self.push_state();
                }
            }
            "tab_vol" => {
                if let Some(i) = id.and_then(|id| self.tabs.iter().position(|t| t.id == id)) {
                    self.tabs[i].vol = msg["v"].as_f64().unwrap_or(1.0).clamp(0.0, 1.0);
                    self.apply_vol(i);
                }
            }
            "tab_sleep" => {
                if id.map_or(false, |id| self.hibernate(id)) {
                    self.push_state();
                }
            }
            "tab_dup" => {
                if let Some(t) = id.and_then(|id| self.tabs.iter().find(|t| t.id == id)) {
                    let (u, private) = (t.url.clone(), t.private);
                    self.open_tab(&u, private);
                }
            }
            "split_with" => {
                if let Some(id) = id {
                    self.split_with(id);
                }
            }
            "split_close" => self.split_close(),
            "bm_folder" => {
                let url = msg["url"].as_str().unwrap_or("");
                let folder: String = msg["folder"].as_str().unwrap_or("").trim().chars().take(60).collect();
                if let Some(b) = self.bookmarks.iter_mut().find(|b| b.url == url) {
                    b.folder = folder;
                    store::save_json("bookmarks.json", &self.bookmarks);
                    self.push_state();
                }
            }
            "bm_import" => {
                if let Ok(list) = serde_json::from_value::<Vec<Bookmark>>(msg["items"].clone()) {
                    let n = store::merge_bookmarks(&mut self.bookmarks, store::clean_bookmarks(list), 5000);
                    store::save_json("bookmarks.json", &self.bookmarks);
                    self.set_status(format!("Imported {n} bookmarks"));
                    self.push_state();
                }
            }
            "pw_import" => {
                if !self.vault.unlocked() {
                    self.set_status("Unlock your password vault first");
                } else if let Some(arr) = msg["items"].as_array() {
                    let mut n = 0;
                    for it in arr.iter().take(2000) {
                        let (u, user, pw) = (it["url"].as_str().unwrap_or(""), it["username"].as_str().unwrap_or(""), it["password"].as_str().unwrap_or(""));
                        if pw.is_empty() || pw.len() > 1024 || user.len() > 256 {
                            continue;
                        }
                        if let Some(origin) = vault::origin_of(u) {
                            if vault::is_secure_origin(&origin) && self.vault.upsert(&origin, user, pw).is_ok() {
                                n += 1;
                            }
                        }
                    }
                    self.set_status(format!("Imported {n} passwords. Delete the CSV file now: it holds them in plain text"));
                }
                self.push_state();
            }
            "site_pref" => {
                if let Some(host) = self.active_tab().and_then(|t| store::host_of(&t.url)) {
                    if let Some(z) = msg["zoom"].as_f64() {
                        let z = if z <= 0.0 { 0.0 } else { z.clamp(0.3, 4.0) };
                        self.settings.site_prefs.entry(host.clone()).or_default().zoom = if (z - 1.0).abs() < 0.01 { 0.0 } else { z };
                        let zz = if z == 0.0 { 1.0 } else { z };
                        if let Some(t) = self.active.and_then(|id| self.tabs.iter_mut().find(|t| t.id == id)) {
                            t.zoom = zz;
                            if let Some(v) = &t.view {
                                let _ = v.zoom(zz);
                            }
                        }
                    }
                    if let Some(b) = msg["adblock_off"].as_bool() {
                        self.settings.site_prefs.entry(host.clone()).or_default().adblock_off = b;
                    }
                    if let Some(b) = msg["play_ok"].as_bool() {
                        self.settings.site_prefs.entry(host.clone()).or_default().play_ok = b;
                    }
                    if let Some(b) = msg["pip_ok"].as_bool() {
                        self.settings.site_prefs.entry(host.clone()).or_default().pip_ok = b;
                        if let Some(id) = self.active {
                            self.pip_tell(id, serde_json::json!({ "sites": self.pip_sites() }));
                        }
                    }
                    if msg["cert_ok"] == false {
                        self.settings.site_prefs.entry(host.clone()).or_default().cert_ok.clear();
                        if let Ok(mut m) = self.flags.cert_private.lock() {
                            m.remove(&host);
                        }
                        self.set_status(if cfg!(windows) { "Bumpyerion asks again when you open this site" } else { "Bumpyerion asks again after a restart" });
                        self.certs_forget();
                        if let Some(v) = self.active_view() {
                            tls::forget(v);
                        }
                    }
                    if let Some(b) = msg["tabs_ok"].as_bool() {
                        self.settings.site_prefs.entry(host.clone()).or_default().tabs_ok = b;
                    }
                    if let Some(b) = msg["warn_off"].as_bool() {
                        self.settings.site_prefs.entry(host.clone()).or_default().warn_off = b;
                    }
                    if msg["blocks"] == false {
                        self.settings.site_prefs.entry(host.clone()).or_default().blocks.clear();
                        self.boxes_changed(&host);
                    }
                    if let Some(b) = msg["type_off"].as_bool() {
                        self.settings.site_prefs.entry(host.clone()).or_default().type_off = b;
                        self.type_tell();
                    }
                    if let Some(b) = msg["dark"].as_bool() {
                        self.settings.site_prefs.entry(host).or_default().dark = b;
                        if let Some(v) = self.active_view() {
                            let _ = v.evaluate_script(&format!("window.__ferDark && window.__ferDark({b})"));
                        }
                    }
                    self.save_prefs();
                    self.push_state();
                }
            }
            "wish_get" => self.wish_get(),
            "unfollow_all" => {
                self.alerts.games.clear();
                self.save_alerts();
                self.push_state();
            }
            "play_clear" => {
                self.play = Default::default();
                store::save_json("play.json", &self.play);
                self.push_state();
            }
            "unallow" => {
                if let Some(h) = msg["host"].as_str() {
                    self.allow_host(h, false);
                }
            }
            "keys_set" => {
                if let Ok(list) = serde_json::from_value::<Vec<control::KeyBind>>(msg["keys"].clone()) {
                    self.settings.custom_keys = control::clean_keys(list);
                    self.apply_settings();
                    self.push_keys();
                    self.push_state();
                }
            }
            "side_unload_all" => {
                self.side_sleep(None);
                self.set_status("All side panels are asleep");
                self.push_state();
            }
            "side_sleep" => {
                if let Some(u) = msg["url"].as_str() {
                    self.side_sleep(Some(u));
                    self.set_status("Asleep: no sound, no memory. Click its icon to wake it up");
                    self.push_state();
                }
            }
            "side_nap" => {
                let u = msg["url"].as_str().unwrap_or("").to_string();
                if self.settings.sidebar_sites.iter().any(|s| s.url == u) {
                    let list = &mut self.settings.nap_sites;
                    let on = !list.contains(&u);
                    list.retain(|x| *x != u);
                    if on {
                        list.push(u);
                        let extra = list.len().saturating_sub(50);
                        list.drain(..extra);
                    }
                    self.settings.save();
                    self.each_window(|a| while let Some(i) = a.kept.iter().position(|k| !a.stays_awake(&k.site)) {
                        let sp = a.kept.remove(i);
                        a.to_sleep(sp);
                    });
                    self.set_status(if on { "This panel sleeps when you close it" } else { "This panel stays awake when you close it" });
                    self.push_state();
                }
            }
            "exit" => {
                let _ = self.events.send_event(UserEvent::Quit);
            }
            "update_check" => self.update_check(true, false),
            "update_get" => self.update_check(true, true),
            "update_back" => {
                if !update::can_install() {
                    self.set_status("Only an installed Bumpyerion can go back a version");
                    self.push_state();
                } else if !["checking", "loading"].contains(&self.upd.st) {
                    self.upd = update::Status::new("loading", "", "");
                    self.set_status("Getting the version before this one...");
                    self.push_state();
                    let (ev, repo) = (self.events.clone(), self.settings.update_repo.trim().to_string());
                    std::thread::spawn(move || {
                        let _ = ev.send_event(UserEvent::Back(update::go_back(&repo, &full_version())));
                    });
                }
            }
            "report" => {
                let s = &self.settings;
                let about = format!(
                    "Tabs: {} open, {} awake\nTheme: {}, animations {}\nUpdates: {}\nAd blocker: {}, big list: {}\nExtensions: {}\nUpdate check: {}",
                    self.tabs.len(), self.tabs.iter().filter(|t| t.view.is_some()).count(), s.theme, s.motion, s.update_mode, s.adblock, s.big_blocklist, self.ext, self.upd.st
                );
                let path = store::unique_path(&store::downloads_dir(), "Bumpyerion-report.txt");
                match store::write_atomic(&path, problems::report(&about).as_bytes()) {
                    Ok(()) => {
                        self.set_status("Problem report saved in Downloads");
                        reveal_path(&path);
                    }
                    Err(e) => self.set_status(format!("Couldn't save the report: {e}")),
                }
                self.push_state();
            }
            "alert_kind" => {
                let (kind, on) = (msg["k"].as_str().unwrap_or(""), msg["on"] == true);
                self.set_alert(kind, on);
                self.push_state();
            }
            "alert_open" => {
                if let Some(p) = msg["i"].as_u64().and_then(|i| self.alerts.past.get(i as usize)) {
                    let url = p.url.clone();
                    self.open_tab(&url, false);
                }
            }
            "alerts_clear" => {
                self.alerts.past.clear();
                self.save_alerts();
                self.push_state();
            }
            "unfollow" => {
                let id = msg["id"].as_u64().unwrap_or(0) as u32;
                self.alerts.games.retain(|g| g.id != id);
                self.save_alerts();
                self.push_state();
            }
            "update_restart" => {
                self.upd_restart = true;
                let _ = self.events.send_event(UserEvent::Quit);
            }
            "action" => {
                let a = msg["name"].as_str().unwrap_or("");
                if control::ACTIONS.contains(&a) && a != "palette" {
                    self.run_action(a);
                }
            }
            "side_dock" => {
                self.settings.side_docked = msg["docked"].as_bool().unwrap_or(false);
                self.settings.save();
                self.relayout();
                self.push_state();
            }
            "side_reload" => {
                if let Some(s) = &self.side {
                    let _ = s.view.reload();
                }
            }
            "side_to_tab" => {
                if let Some(u) = self.side.as_ref().map(|s| s.url.clone()) {
                    self.close_side();
                    self.navigate(&u);
                }
            }
            "side_to_newtab" => {
                if let Some(u) = self.side.as_ref().map(|s| s.url.clone()) {
                    self.close_side();
                    self.new_tab(&u);
                }
            }
            "side_head_vars" => {
                if let Some(v) = msg.get("vars").filter(|v| v.is_object()) {
                    self.head_vars = v.clone();
                    let _ = self.chrome.set_background_color(self.own_back());
                    if self.low_head.is_some() {
                        self.with_low(|a| a.make_head());
                    }
                    if self.head_view.is_some() {
                        self.make_head();
                    }
                }
            }
            "side_drag" => self.side_drag(msg["on"].as_bool().unwrap_or(false)),
            "side_width" => self.side_width(
                msg["w"].as_f64().unwrap_or(440.0),
                msg["final"].as_bool().unwrap_or(false),
            ),
            "sites_set" => {
                if let Ok(list) = serde_json::from_value::<Vec<SideSite>>(msg["sites"].clone()) {
                    self.settings.sidebar_sites = control::clean_sites(list);
                    let gone = |s: &SideState| !self.settings.sidebar_sites.iter().any(|x| x.url == s.site);
                    let (up, low) = (self.side.as_ref().is_some_and(gone), self.low.as_ref().is_some_and(gone));
                    if low {
                        self.with_low(|a| a.close_side());
                    }
                    if up {
                        self.close_side();
                        self.side_left();
                    }
                    let sites = self.settings.sidebar_sites.clone();
                    self.each_window(|a| a.kept.retain(|k| sites.iter().any(|x| x.url == k.site)));
                    self.apply_settings();
                    self.push_state();
                }
            }
            "vault_create" => {
                let master = msg["master"].as_str().unwrap_or("");
                match self.vault.create(master) {
                    Ok(()) => self.set_status("Password vault created and unlocked"),
                    Err(e) => self.set_status(e),
                }
                if msg["save"] == true && self.vault.unlocked() {
                    self.save_pending();
                }
                self.push_state();
            }
            "vault_unlock" => {
                let master = msg["master"].as_str().unwrap_or("");
                match self.vault.unlock(master) {
                    Ok(()) => self.set_status("Password vault unlocked"),
                    Err(e) => self.set_status(e),
                }
                self.after_unlock(msg["save"] == true);
            }
            "hello_unlock" => {
                let text = std::fs::read_to_string(hello::file()).ok().and_then(|f| vault::hello_text(&f));
                match text {
                    Some(t) if self.hello_on => self.hello_ask(t, false, msg["save"] == true),
                    _ => {
                        self.hello_on = false;
                        self.set_status("Use your master password, then turn on the Windows PIN again");
                        self.push_state();
                    }
                }
            }
            "hello_set" => {
                if msg["on"] == true {
                    if self.vault.unlocked() {
                        self.hello_ask(vault::random_bytes(), true, false);
                    } else {
                        self.set_status("Unlock your passwords first, then turn this on");
                        self.push_state();
                    }
                } else {
                    hello::off();
                    self.hello_on = false;
                    self.set_status("Off. Your master password opens your passwords");
                    self.push_state();
                }
            }
            "vault_lock" => {
                self.vault.lock();
                self.set_status("Password vault locked");
                self.push_state();
            }
            "vault_name" => {
                // The name was corrected before saving.
                if let (Some(p), Some(u)) = (self.pending.as_mut(), msg["u"].as_str().filter(|u| u.len() <= 256)) {
                    p.username = u.trim().to_string();
                    p.update = self.vault.find(&p.origin, &p.username).is_some();
                }
            }
            "vault_save" => self.save_pending(),
            "vault_show" => {
                // Only the one asked for, only to the open panel.
                let js = msg["id"].as_u64().and_then(|id| self.vault.get(id)).map(|e| format!("window.ferrox && window.ferrox.pwShow({}, {}, {})", e.id, Value::from(e.password.as_str()), msg["copy"] == true));
                if let (Some(js), Some(p)) = (js, &self.panel_view) {
                    let _ = p.evaluate_script(&js);
                    self.vault.touch();
                }
            }
            "vault_edit" => {
                let (u, p) = (msg["u"].as_str().unwrap_or("").trim(), msg["p"].as_str().unwrap_or(""));
                let r = if u.len() > 256 || p.len() > 1024 { Err("That is too long".into()) } else if let Some(id) = msg["id"].as_u64() {
                    self.vault.edit(id, u, p).map(|_| "Login changed")
                } else {
                    let site = msg["site"].as_str().unwrap_or("").trim();
                    let site = if site.contains("://") { site.to_string() } else { format!("https://{site}") };
                    match vault::origin_of(&site).filter(|o| vault::is_secure_origin(o) && o.contains('.')) {
                        None => Err("Type a website, like discord.com".to_string()),
                        Some(_) if p.is_empty() => Err("Type a password".into()),
                        Some(o) if self.vault.find(&o, u).is_some() => Err("You already have a login with that name for this site".into()),
                        Some(o) => self.vault.upsert(&o, u, p).map(|_| "Login added"),
                    }
                };
                match r {
                    Ok(t) => self.set_status(t),
                    Err(e) => self.set_status(e),
                }
                self.push_state();
            }
            "win_passkeys" => {
                #[cfg(windows)]
                let _ = std::process::Command::new("explorer").arg("ms-settings:savedpasskeys").spawn();
            }
            "vault_never" => {
                if let Some(p) = self.pending.take() {
                    if !self.pw_never.contains(&p.origin) {
                        self.pw_never.push(p.origin);
                        store::save_json("pw_never.json", &self.pw_never);
                    }
                }
                self.push_state();
            }
            "vault_dismiss" => {
                self.pending = None;
                self.push_state();
            }
            "vault_fill" => {
                if let Some(id) = msg["id"].as_u64() {
                    self.fill_login(id);
                }
            }
            "vault_delete" => {
                if let Some(id) = msg["id"].as_u64() {
                    match self.vault.delete(id) {
                        Ok(()) => self.set_status("Login deleted"),
                        Err(e) => self.set_status(e),
                    }
                    self.push_state();
                }
            }
            "vault_reset" => {
                self.vault.reset();
                hello::off();
                self.hello_on = false;
                self.pending = None;
                self.set_status("Password vault deleted");
                self.push_state();
            }
            "web_suggest" => {
                let (Some(q), lang) = (msg["q"].as_str().filter(|q| self.settings.suggest_web && !q.trim().is_empty() && q.len() <= 300), msg["l"].as_str().unwrap_or("en")) else { return };
                let (ev, q, lang) = (self.events.clone(), q.to_string(), lang.to_string());
                let agent = msg["a"].as_str().unwrap_or("").to_string();
                std::thread::spawn(move || {
                    let list = suggest::ask(&q, &lang, &agent);
                    let _ = ev.send_event(UserEvent::WebSuggest(q, list));
                });
            }
            "sug_show" => self.pop_show(0, &msg),
            "sug_hide" => self.pop_hide(0),
            "tip_show" => self.pop_show(1, &msg),
            "tip_hide" => self.pop_hide(1),
            "thumb_take" => self.thumb_take(),
            "music_get" => self.push_music(),
            "music_do" => {
                let what = msg["what"].as_str().filter(|w| ["next", "prev"].contains(w)).unwrap_or("toggle");
                self.music_do(msg["src"].as_str().unwrap_or(""), what);
            }
            "music_tab" => {
                if let Some(id) = msg["src"].as_str().and_then(|s| s.strip_prefix("tab:")?.parse().ok()).filter(|id| !is_side(*id)) {
                    if let Some(w) = self.window_of(id) {
                        self.enter(w);
                        self.activate(id);
                        self.window.set_minimized(false);
                        self.window.set_focus();
                    }
                }
            }
            "music_app" => {
                // Count an app as music, or not any more.
                if let Some(id) = msg["src"].as_str().and_then(|s| s.strip_prefix("app:")).filter(|s| !s.is_empty() && s.len() < 400).map(str::to_string) {
                    let on = msg["on"] == true;
                    let s = &mut self.settings;
                    s.music_yes.retain(|x| *x != id);
                    s.music_no.retain(|x| *x != id);
                    let list = if on { &mut s.music_yes } else { &mut s.music_no };
                    list.push(id);
                    let extra = list.len().saturating_sub(50);
                    list.drain(..extra);
                    s.save();
                    self.push_music();
                }
            }
            "get_omni" => {
                let list = Value::from(store::pages(&self.history, 1500));
                let _ = self.chrome.evaluate_script(&format!("window.ferrox && window.ferrox.omni({list})"));
                // Ready before the first letter.
                if cfg!(windows) && self.pops[0].view.is_none() && self.settings.suggest_enabled {
                    self.pop_make(0, &serde_json::json!({ "items": [] }), false);
                }
            }
            "history_del" => {
                let gone: Vec<&str> = msg["urls"].as_array().into_iter().flatten().filter_map(|u| u.as_str()).take(500).collect();
                self.history.retain(|h| !gone.contains(&h.url.as_str()));
                store::save_json("history.json", &self.history);
            }
            "suggest_open" => {
                // The command palette is drawn by the chrome webview, which sits
                // underneath the page views, so hide the page while it is showing.
                let open = msg["open"].as_bool().unwrap_or(false);
                self.set_pages_visible(!open);
            }
            "ai_usage" => {
                let tin = msg["in"].as_u64().unwrap_or(0).min(10_000_000);
                let tout = msg["out"].as_u64().unwrap_or(0).min(10_000_000);
                self.settings.record_ai_usage(store::now_secs(), tin, tout);
                self.settings.save();
                self.push_state();
            }
            "bm_move" => {
                // Reorder: put the bookmark in front of `before` (empty = at the end).
                let url = msg["url"].as_str().unwrap_or("");
                let before = msg["before"].as_str().unwrap_or("");
                if before != url {
                    if let Some(pos) = self.bookmarks.iter().position(|b| b.url == url) {
                        let mut b = self.bookmarks.remove(pos);
                        if let Some(f) = msg["folder"].as_str() {
                            b.folder = f.trim().chars().take(60).collect();
                        }
                        let at = if before.is_empty() {
                            self.bookmarks.len()
                        } else {
                            self.bookmarks.iter().position(|x| x.url == before).unwrap_or(self.bookmarks.len())
                        };
                        self.bookmarks.insert(at, b);
                        store::save_json("bookmarks.json", &self.bookmarks);
                        self.push_state();
                    }
                }
            }
            "tab_drag" => {
                self.ghost_want = Some(msg.clone());
                // Esc must reach the toolbar, which runs the drag.
                self.focused.clear();
                self.focus_view("chrome");
                let _ = self.chrome.focus();
            }
            "tab_drag_move" => self.ghost_move(),
            "tab_drag_end" => self.ghost_end(),
            "tab_drag_cancel" => {
                let _ = self.chrome.evaluate_script("document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))");
            }
            "tab_out" | "tab_window" => {
                let ids: Vec<u32> = msg["ids"].as_array().into_iter().flatten().filter_map(|v| v.as_u64()).map(|v| v as u32).collect();
                if cmd == "tab_out" {
                    self.tab_out(&ids);
                } else {
                    self.tabs_to_window(&ids, None);
                }
            }
            "tab_move" => {
                // Reorder a tab: put it in front of tab `before` (0 = at the end).
                if let Some(id) = id {
                    let before = msg["before"].as_u64().unwrap_or(0) as u32;
                    if before != id {
                        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
                            let t = self.tabs.remove(pos);
                            let at = if before == 0 {
                                self.tabs.len()
                            } else {
                                self.tabs.iter().position(|x| x.id == before).unwrap_or(self.tabs.len())
                            };
                            let g = self.tabs.get(at).map(|x| x.group).filter(|g| *g != 0);
                            self.tabs.insert(at, t);
                            if let Some(g) = g {
                                self.tabs[at].group = g;
                            }
                            self.sort_pinned();
                            self.push_state();
                        }
                    }
                }
            }
            "ws_save" => {
                let name: String = msg["name"].as_str().unwrap_or("").trim().chars().take(40).collect();
                let tabs: Vec<SessionTab> = self
                    .tabs
                    .iter()
                    .filter(|t| !t.private && is_real_url(&t.url))
                    .map(|t| SessionTab { url: t.url.clone(), title: t.title.clone(), pinned: t.pinned, group: t.group, ..Default::default() })
                    .collect();
                if name.is_empty() || tabs.is_empty() {
                    self.set_status("Give the workspace a name and open at least one page");
                } else {
                    self.workspaces.retain(|w| w.name != name);
                    self.workspaces.push(Workspace { name: name.clone(), tabs, group: 0 });
                    self.workspaces.truncate(30);
                    store::save_json("workspaces.json", &self.workspaces);
                    self.set_status(format!("Saved workspace {name}"));
                }
                self.push_state();
            }
            "ws_open" => {
                let name = msg["name"].as_str().unwrap_or("");
                if let Some(w) = self.workspaces.iter().find(|w| w.name == name).cloned() {
                    if msg["replace"].as_bool().unwrap_or(false) {
                        self.tabs.retain(|t| t.private);
                        self.active = None;
                        self.split = None;
                    }
                    self.restore(&Session { tabs: w.tabs, active: 0, ..Default::default() });
                    self.relayout();
                }
            }
            "ws_delete" => {
                let name = msg["name"].as_str().unwrap_or("").to_string();
                self.workspaces.retain(|w| w.name != name);
                store::save_json("workspaces.json", &self.workspaces);
                self.push_state();
            }
            "awake_toggle" => {
                let host = control::clean_hosts(vec![msg["host"].as_str().unwrap_or("").to_string()]);
                if let Some(h) = host.first() {
                    if let Some(p) = self.settings.awake_sites.iter().position(|x| x == h) {
                        self.settings.awake_sites.remove(p);
                    } else {
                        self.settings.awake_sites.push(h.clone());
                    }
                    self.settings.awake_sites = control::clean_hosts(std::mem::take(&mut self.settings.awake_sites));
                    self.settings.save();
                    self.push_state();
                }
            }
            "tab_to_side" => {
                if let Some(id) = id {
                    if let Some(t) = self.tabs.iter().find(|t| t.id == id) {
                        let (u, title) = (t.url.clone(), t.title.clone());
                        if u.starts_with("https://") || u.starts_with("http://") {
                            let name: String = title.chars().take(30).collect();
                            self.open_side(&name, &u);
                            self.close_tab(id);
                        } else {
                            self.set_status("Only web pages can go in the side panel");
                        }
                    }
                }
            }
            "dl_retry" => {
                let did = msg["id"].as_u64().unwrap_or(0) as u32;
                let url = self.downloads.iter().find(|d| d.id == did).map(|d| d.url.clone());
                match (url, self.active_view()) {
                    (Some(u), Some(v)) if u.starts_with("https://") || u.starts_with("http://") => {
                        let js = format!(
                            "(function(u){{var f=document.createElement('iframe');f.style.display='none';f.src=u;document.documentElement.appendChild(f);setTimeout(function(){{f.remove()}},60000)}})({});",
                            Value::from(u)
                        );
                        let _ = v.evaluate_script(&js);
                        self.set_status("Trying the download again");
                    }
                    _ => self.set_status("This download can't be retried"),
                }
                self.push_state();
            }
            "pw_health" => {
                if self.vault.unlocked() {
                    let h = self.vault.health();
                    let n = self.vault.entries().len();
                    let js = format!(
                        "window.ferrox && window.ferrox.pwHealth({});",
                        serde_json::json!({ "total": n, "items": h })
                    );
                    self.ui_eval(&js);
                } else {
                    self.set_status("Unlock your vault first");
                    self.push_state();
                }
            }
            "history_clear_range" => {
                let secs: u64 = match msg["range"].as_str().unwrap_or("all") {
                    "hour" => 3600,
                    "day" => 86_400,
                    "week" => 604_800,
                    _ => 0,
                };
                if secs == 0 {
                    self.history.clear();
                    self.downloads.retain(|d| !d.done);
                    self.save_downloads();
                    self.icons.clear();
                    self.icons_new = true;
                } else {
                    let cut = store::now_secs().saturating_sub(secs);
                    self.history.retain(|h| h.time < cut);
                }
                self.history_dirty = true;
                store::save_json("history.json", &self.history);
                self.send_history("");
                self.set_status("History cleared");
                self.push_state();
            }
            "site_reset" => {
                let host = msg["host"].as_str().unwrap_or("").to_string();
                self.settings.site_prefs.remove(&host);
                self.boxes_changed(&host);
                self.save_prefs();
                self.type_tell();
                self.certs_forget();
            }
            "site_reset_all" => {
                let hosts: Vec<String> = self.settings.site_prefs.drain().filter(|(_, p)| !p.blocks.is_empty()).map(|(h, _)| h).collect();
                hosts.iter().for_each(|h| self.boxes_changed(h));
                self.save_prefs();
                self.type_tell();
                self.certs_forget();
            }
            "bg_set" => {
                let d = msg["data"].as_str().unwrap_or("");
                let ok = d.starts_with("data:image/jpeg;base64,")
                    && d.len() < 4_000_000
                    && d[23..].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=');
                if ok {
                    let dir = store::config_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::fs::write(dir.join("corner_bg.txt"), d);
                    self.settings.corner_bg = "image".into();
                    self.settings.save();
                } else {
                    self.set_status("That image didn't work. Try a smaller picture");
                }
                self.push_state();
            }
            "bg_clear" => {
                let _ = std::fs::remove_file(store::config_dir().join("corner_bg.txt"));
                self.settings.corner_bg = String::new();
                self.settings.save();
                self.push_state();
            }
            "imp_detect" => {
                let list: Vec<Value> = store::browser_bookmark_files()
                    .iter()
                    .enumerate()
                    .map(|(i, (name, path))| {
                        let n = std::fs::read_to_string(path).map(|t| store::parse_chromium_bookmarks(&t).len()).unwrap_or(0);
                        serde_json::json!({ "i": i, "name": name, "n": n })
                    })
                    .collect();
                self.ui_eval(&format!("window.ferrox && window.ferrox.impList({})", Value::Array(list)));
            }
            "imp_run" => {
                let i = msg["i"].as_u64().unwrap_or(u64::MAX) as usize;
                let files = store::browser_bookmark_files();
                if let Some((name, path)) = files.get(i) {
                    let text = std::fs::read_to_string(path).ok().filter(|t| t.len() < 30_000_000).unwrap_or_default();
                    let found = store::parse_chromium_bookmarks(&text);
                    let n = store::merge_bookmarks(&mut self.bookmarks, found, 5000);
                    store::save_json("bookmarks.json", &self.bookmarks);
                    self.set_status(format!("Imported {n} new bookmarks from {name}"));
                } else {
                    self.set_status("That browser wasn't found");
                }
                self.push_state();
            }
            "us_save" => {
                let name: String = msg["name"].as_str().unwrap_or("").trim().chars().take(60).collect();
                let matches: String = msg["matches"].as_str().unwrap_or("").trim().chars().take(200).collect();
                let css: String = msg["css"].as_str().unwrap_or("").chars().take(40_000).collect();
                let js: String = msg["js"].as_str().unwrap_or("").chars().take(40_000).collect();
                if name.is_empty() || matches.is_empty() || (css.trim().is_empty() && js.trim().is_empty()) {
                    self.set_status("A script needs a name, at least one site, and some CSS or JavaScript");
                } else {
                    let enabled = msg["enabled"].as_bool().unwrap_or(true);
                    let want = msg["id"].as_u64().unwrap_or(0) as u32;
                    if let Some(sc) = self.scripts.iter_mut().find(|x| x.id == want && want != 0) {
                        sc.name = name;
                        sc.matches = matches;
                        sc.css = css;
                        sc.js = js;
                        sc.enabled = enabled;
                    } else if self.scripts.len() < 50 {
                        let id = self.scripts.iter().map(|x| x.id).max().unwrap_or(0) + 1;
                        self.scripts.push(UserScript { id, name, matches, css, js, enabled });
                    } else {
                        self.set_status("You can keep up to 50 scripts");
                    }
                    store::save_json("userscripts.json", &self.scripts);
                }
                self.push_state();
            }
            "tz" => {
                if let Some(m) = msg["min"].as_i64().filter(|m| m.abs() <= 14 * 60) {
                    self.tz_min = m;
                }
            }
            "habits_get" => {
                if let Some(m) = msg["tz"].as_i64().filter(|m| m.abs() <= 14 * 60) {
                    self.tz_min = m;
                }
                self.ui_eval(&format!("window.ferrox && window.ferrox.habitsBody({})", self.habits_body()));
            }
            "habits_dismiss" => {
                if let Some(id) = msg["id"].as_str() {
                    self.habits.dismiss(id);
                    store::save_json("habits.json", &self.habits);
                }
                self.ui_eval(&format!("window.ferrox && window.ferrox.habitsBody({})", self.habits_body()));
            }
            "habits_apply" => {
                let (id, action, arg) = (msg["id"].as_str().unwrap_or(""), msg["action"].as_str().unwrap_or(""), msg["arg"].as_str().unwrap_or(""));
                let known = self.habits.suggestions(&self.habit_ctx()).into_iter().find(|s| s.id == id && s.action == action && s.arg == arg);
                if let Some(sg) = known {
                    match sg.action.as_str() {
                        "add_site" => {
                            let host = sg.arg.clone();
                            if self.settings.sidebar_sites.len() < 40 {
                                let name = host.split('.').next().unwrap_or(&host);
                                let name: String = name.chars().enumerate().map(|(i, c)| if i == 0 { c.to_ascii_uppercase() } else { c }).collect();
                                self.settings.sidebar_sites.push(SideSite { name, url: format!("https://{host}/"), mode: String::new() });
                                self.settings.sidebar_sites = control::clean_sites(std::mem::take(&mut self.settings.sidebar_sites));
                                self.settings.save();
                                self.set_status(format!("Added {host} to your sidebar"));
                            }
                        }
                        "set" => {
                            match sg.arg.as_str() {
                                "cookie_banners" => self.settings.cookie_banners = true,
                                "mru_tabs" => self.settings.mru_tabs = true,
                                _ => {}
                            }
                            self.settings.save();
                        }
                        _ => {}
                    }
                    self.habits.dismiss(id);
                    store::save_json("habits.json", &self.habits);
                    self.push_state();
                }
                self.ui_eval(&format!("window.ferrox && window.ferrox.habitsBody({})", self.habits_body()));
            }
            "habits_skip" => {
                if let Some(h) = msg["host"].as_str() {
                    let h = h.to_ascii_lowercase();
                    self.habits.forget_site(&h);
                    self.settings.habits_skip.push(h);
                    self.settings.habits_skip = control::clean_hosts(std::mem::take(&mut self.settings.habits_skip));
                    self.settings.save();
                    store::save_json("habits.json", &self.habits);
                }
                self.ui_eval(&format!("window.ferrox && window.ferrox.habitsBody({})", self.habits_body()));
            }
            "theme_pic" => {
                // A picture for the theme that is on now, or (with a name) a theme from a friend.
                let look = serde_json::from_value::<control::Look>(msg["look"].clone()).unwrap_or_default();
                let id = msg["data"].as_str().filter(|d| !d.is_empty()).map(store::save_theme_pic);
                if id == Some(None) {
                    self.set_status("That picture didn't work. Try a JPG, PNG or a smaller GIF");
                    self.push_state();
                    return;
                }
                let look = control::Look { pic: id.flatten().unwrap_or_default(), ..look }.clean();
                match msg["name"].as_str().map(str::trim).filter(|n| !n.is_empty()) {
                    Some(n) => {
                        let name: String = n.chars().take(30).collect();
                        let mut list = self.settings.my_themes.clone();
                        list.push(control::MyTheme { name: name.clone(), look: look.clone() });
                        let set = serde_json::json!({ "cmd": "set", "theme": format!("my:{name}"), "look": look, "my_themes": control::clean_themes(list) });
                        self.on_ipc(&set.to_string());
                    }
                    None => self.on_ipc(&serde_json::json!({ "cmd": "set", "theme": "custom", "look": look }).to_string()),
                }
            }
            "icons" => {
                let _ = self.chrome.evaluate_script(&self.pic_js("window.ferrox && window.ferrox.themePic"));
                if let Some(p) = &self.panel_view {
                    let _ = p.evaluate_script(&self.pic_js("window.ferrox && window.ferrox.themePic"));
                }
                let js = format!("window.ferrox && window.ferrox.icons({})", serde_json::json!(self.icons));
                self.ui_eval(&js);
            }
            "words_clear" => {
                self.words.mine = typing::Mine::default();
                store::save_json("words.json", &self.words.mine);
                self.set_status("Bumpyerion forgot the words you type");
                self.push_state();
            }
            "habits_clear" => {
                self.habits = habits::Habits::default();
                self.habit_hosts.clear();
                store::save_json("habits.json", &self.habits);
                self.set_status("Bumpy Notes forgot everything it learned");
                self.push_state();
                self.ui_eval(&format!("window.ferrox && window.ferrox.habitsBody({})", self.habits_body()));
            }
            "habits_export" => {
                let dir = home_dir().map(|p| p.join("Downloads")).unwrap_or_else(store::config_dir);
                let f = dir.join("bumpyerion-habits.json");
                let ok = serde_json::to_string_pretty(&self.habits).ok().map_or(false, |j| std::fs::write(&f, j).is_ok());
                self.set_status(if ok { "Saved bumpyerion-habits.json in Downloads" } else { "Couldn't save the file" });
                self.push_state();
            }
            "us_toggle" => {
                let want = msg["id"].as_u64().unwrap_or(0) as u32;
                if let Some(sc) = self.scripts.iter_mut().find(|x| x.id == want) {
                    sc.enabled = !sc.enabled;
                    store::save_json("userscripts.json", &self.scripts);
                }
                self.push_state();
            }
            "us_delete" => {
                let want = msg["id"].as_u64().unwrap_or(0) as u32;
                self.scripts.retain(|x| x.id != want);
                store::save_json("userscripts.json", &self.scripts);
                self.push_state();
            }
            "us_get" => {
                let want = msg["id"].as_u64().unwrap_or(0) as u32;
                if let Some(sc) = self.scripts.iter().find(|x| x.id == want) {
                    let body = serde_json::json!({ "id": sc.id, "name": sc.name, "matches": sc.matches, "css": sc.css, "js": sc.js, "enabled": sc.enabled });
                    self.ui_eval(&format!("window.ferrox && window.ferrox.usBody({})", body));
                }
            }
            "menu_open" => {
                self.close_menu(false);
                let n = |k: &str| msg["at"][k].as_f64().filter(|v| (0.0..20_000.0).contains(v));
                self.menu_at = n("x").zip(n("y")).zip(n("w").zip(n("h"))).map(|((x, y), (w, h))| (x, y, w, h));
                self.menu_quiet = msg["quiet"] == true;
                self.open_menu(&msg["items"], &msg["vars"]);
            }
            "menu_close" => self.close_menu(false),
            "sub_open" => self.open_sub(&msg),
            "copy_text" => {
                if let Some(t) = msg["t"].as_str() {
                    copy_text(t);
                    self.set_status("Copied");
                    self.push_state();
                }
            }
            "translate" => {
                if let Some(to) = msg["to"].as_str() {
                    self.settings.translate_to = to.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(8).collect();
                    self.settings.translate_ok = msg["keep"] == true;
                    self.settings.save();
                }
                let Some((id, url)) = self.active_tab().map(|t| (t.id, t.url.clone())) else { return };
                let to = if let Some(back) = privacy::original(&url) {
                    back
                } else if let Some(u) = privacy::translated(&url, if self.settings.translate_to.is_empty() { "en" } else { &self.settings.translate_to }) {
                    if msg["to"].is_null() && !self.settings.translate_ok {
                        return self.show_panel("translate"); // the first time: what goes where
                    }
                    u
                } else {
                    self.set_status("This page can't be translated");
                    return self.push_state();
                };
                let _ = self.events.send_event(UserEvent::Load(id, to));
                self.push_state();
            }
            "pw_leaks" => {
                if !self.vault.unlocked() {
                    self.set_status("Unlock your vault first");
                    return self.push_state();
                }
                let (list, ev) = (self.vault.for_leaks(), self.events.clone());
                std::thread::spawn(move || {
                    let n = list.len();
                    let got = vault::leaked(list, |start| fetch_text(&format!("https://api.pwnedpasswords.com/range/{start}"), 12));
                    let _ = ev.send_event(UserEvent::UiCall("pwLeaks", got.map_or(Value::Null, |l| serde_json::json!({ "total": n, "items": l }))));
                });
            }
            // Theme files in the folder `gallery` of the GitHub page.
            "gallery_get" => {
                let (repo, ev, want) = (self.settings.update_repo.trim().to_string(), self.events.clone(), msg["name"].as_str().map(str::to_string));
                if !update::repo_ok(&repo) {
                    return;
                }
                std::thread::spawn(move || {
                    let list: Vec<Value> = serde_json::from_str(&fetch_text(&format!("https://api.github.com/repos/{repo}/contents/gallery"), 15)).unwrap_or_default();
                    let files: Vec<(&str, &str)> = list.iter().filter_map(|f| Some((f["name"].as_str()?, f["download_url"].as_str()?)))
                        .filter(|(n, u)| n.ends_with(".json") && u.starts_with("https://raw.githubusercontent.com/") && !u.contains(['\'', '"', ' '])).take(60).collect();
                    let call = match &want {
                        Some(w) => UserEvent::UiCall("themeFile", files.iter().find(|f| f.0 == w).map_or(String::new(), |f| fetch_text(f.1, 40)).into()),
                        None => UserEvent::UiCall("gallery", if list.is_empty() { Value::Null } else { files.iter().map(|f| f.0).collect::<Vec<_>>().into() }),
                    };
                    let _ = ev.send_event(call);
                });
            }
            "to_phone" => self.to_phone(msg["url"].as_str().unwrap_or("")),
            // From the right-click menu: that box. From the privacy card: pick one.
            "block_this" => {
                if let Some(id) = if msg["pick"] == true { self.active } else { Some(self.ctx_page) } {
                    self.block_want = Some(id);
                    if let Some(v) = self.page_view(id) {
                        let _ = v.evaluate_script(&format!("window.__bumpPick && window.__bumpPick({})", msg["pick"] != true));
                        let _ = v.focus();
                    }
                }
            }
            "ctx_copy" => {
                if let Some(v) = self.page_view(self.ctx_page) {
                    edit_view(v, "copy");
                }
            }
            "ctx_pic" => {
                if let Some(u) = msg["url"].as_str() {
                    self.pic_want = Some((self.ctx_page, u.to_string()));
                    self.pic_copy = msg["copy"] == true;
                    self.run_in_page(self.ctx_page, &format!("window.__ferPic && window.__ferPic({}, {})", Value::from(u), self.pic_copy));
                }
            }
            "pic_png" => {
                // The toolbar turned the picture into a PNG: any kind can be copied that way.
                let png = msg["d"].as_str().and_then(|d| d.strip_prefix("data:image/png;base64,")).and_then(store::b64_decode).filter(|b| b.starts_with(&[0x89, b'P', b'N', b'G']));
                self.set_status(if png.is_some_and(|b| copy_picture(b)) { "Image copied" } else { "This image can't be copied" });
                self.push_state();
            }
            "search_tab" => {
                if let Some(q) = msg["q"].as_str() {
                    self.new_tab(&format!("https://www.google.com/search?q={}", percent_encode(q.trim())));
                }
            }
            "private_url" => {
                if let Some(u) = msg["url"].as_str().filter(|u| store::host_of(u).is_some()) {
                    self.open_tab(u, true);
                }
            }
            "edit_page" => self.edit_page(msg["what"].as_str().unwrap_or("")),
            "theme_export" => {
                let name = msg["name"].as_str().unwrap_or("");
                if let Some(t) = self.settings.my_themes.iter().find(|t| t.name == name) {
                    let file = store::sanitize_filename(&format!("{}.bumpyerion-theme.json", t.name));
                    let path = store::unique_path(&store::downloads_dir(), &file);
                    let text = serde_json::json!({ "ferrox_theme": 1, "name": t.name, "look": t.look, "pic": store::theme_pic(&t.look.pic) }).to_string();
                    if store::write_atomic(&path, text.as_bytes()).is_ok() {
                        self.set_status("Theme saved in Downloads. Send that file to a friend");
                        reveal_path(&path);
                    } else {
                        self.set_status("Couldn't save the theme file");
                    }
                    self.push_state();
                }
            }
            "blocklist_update" => {
                self.load_blocklist(msg["force"].as_bool().unwrap_or(false));
            }
            "backup" => {
                let path = store::unique_path(&store::downloads_dir(), "Bumpyerion-backup.json");
                self.settings.save();
                match store::write_atomic(&path, store::make_backup().as_bytes()) {
                    Ok(()) => {
                        self.set_status("Backup saved in Downloads");
                        reveal_path(&path);
                    }
                    Err(e) => self.set_status(format!("Couldn't save the backup: {e}")),
                }
                self.push_state();
            }
            "restore" => {
                let ok = store::queue_restore(msg["data"].as_str().unwrap_or(""));
                self.set_status(if ok { "Backup ready. Close and reopen Bumpyerion to finish" } else { "That isn't a Bumpyerion backup file" });
                self.push_state();
            }
            "ext_folder" => {
                let dir = store::config_dir().join("extensions");
                let _ = std::fs::create_dir_all(&dir);
                launch_path(&dir);
            }
            "default_browser" => {
                #[cfg(windows)]
                {
                    let _ = std::process::Command::new("explorer").arg("ms-settings:defaultapps?registeredAppUser=Ferrox").spawn();
                }
                #[cfg(windows)]
                self.set_status("Choose Bumpyerion in the Windows list (web browser, and http/https links)");
                #[cfg(not(windows))]
                {
                    let ok = std::process::Command::new("xdg-settings")
                        .args(["set", "default-web-browser", "ferrox.desktop"])
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false);
                    self.set_status(if ok { "Bumpyerion is now your default browser" } else { "Couldn't set it. Run ./install.sh first, or pick Bumpyerion in your desktop's Default Applications" });
                }
            }
            "bm_icon" => {
                let url = msg["url"].as_str().unwrap_or("");
                if let Some(b) = self.bookmarks.iter_mut().find(|b| b.url == url) {
                    b.icon = !b.icon;
                    store::save_json("bookmarks.json", &self.bookmarks);
                    self.push_state();
                }
            }
            "bm_rename" => {
                let url = msg["url"].as_str().unwrap_or("");
                let title: String = msg["title"].as_str().unwrap_or("").trim().chars().take(200).collect();
                if !title.is_empty() {
                    if let Some(b) = self.bookmarks.iter_mut().find(|b| b.url == url) {
                        b.title = title;
                        store::save_json("bookmarks.json", &self.bookmarks);
                        self.push_state();
                    }
                }
            }
            "folder_rename" => {
                let from = msg["from"].as_str().unwrap_or("");
                let to: String = msg["to"].as_str().unwrap_or("").trim().chars().take(60).collect();
                if !to.is_empty() && from != "Speed Dial" && from != to {
                    for b in self.bookmarks.iter_mut().filter(|b| b.folder == from) {
                        b.folder = to.clone();
                    }
                    store::save_json("bookmarks.json", &self.bookmarks);
                    self.push_state();
                }
            }
            "folder_delete" => {
                let name = msg["name"].as_str().unwrap_or("").to_string();
                if !name.is_empty() {
                    if msg["remove"].as_bool().unwrap_or(false) {
                        self.bookmarks.retain(|b| b.folder != name);
                    } else {
                        for b in self.bookmarks.iter_mut().filter(|b| b.folder == name) {
                            b.folder = String::new();
                        }
                    }
                    store::save_json("bookmarks.json", &self.bookmarks);
                    self.push_state();
                }
            }
            "del_bookmark" => {
                if let Some(u) = msg["url"].as_str() {
                    self.bookmarks.retain(|b| b.url != u);
                    store::save_json("bookmarks.json", &self.bookmarks);
                    self.push_state();
                }
            }
            "open_download" => {
                if let Some(id) = id {
                    self.open_download(id)
                }
            }
            "show_download" => {
                if let Some(id) = id {
                    self.reveal_download(id)
                }
            }
            "dl_cancel" => {
                if let Some(id) = id {
                    let proxy = self.proxy.clone();
                    if let Some(d) = self.downloads.iter_mut().find(|d| d.id == id && !d.done && !d.cancelled) {
                        let min = (d.size / 6).max(64 * 1024);
                        proxy.cancel_transfers(&d.snap, min);
                        dlop::cancel(&d.path);
                        d.paused = false;
                        d.cancelled = true;
                        d.cancelled_at = Some(Instant::now());
                        d.speed = 0;
                        let name = d.name.clone();
                        self.set_status(format!("Cancelled {name}"));
                    }
                    self.push_state();
                }
            }
            "dl_pause" => {
                let on = msg["on"] == true;
                if let Some(d) = id.and_then(|id| self.downloads.iter_mut().find(|d| d.id == id && !d.done && !d.cancelled && d.paused != on)) {
                    if dlop::pause(&d.path, on) {
                        d.paused = on;
                        d.speed = 0;
                        d.last_at = Instant::now();
                        d.idle_since = Instant::now();
                    } else {
                        let what = if on { "paused" } else { "continued. Cancel it and try again" };
                        let text = format!("{} can't be {what}", d.name);
                        self.set_status(text);
                    }
                }
                self.push_state();
            }
            "dl_after" => {
                if let Some(d) = id.and_then(|id| self.downloads.iter_mut().find(|d| d.id == id && !store::is_risky_ext(&d.path))) {
                    d.after = msg["on"] == true;
                }
                self.push_state();
            }
            "dl_link" => {
                if let Some(d) = id.and_then(|id| self.downloads.iter().find(|d| d.id == id)) {
                    copy_text(&d.url);
                    self.set_status("Link copied");
                    self.push_state();
                }
            }
            "dl_menu" => {
                // The menu belongs to the toolbar, the row was in the panel.
                if let (Some(id), Some(x), Some(y)) = (id, msg["x"].as_f64(), msg["y"].as_f64()) {
                    let p = self.panel_rect().position.to_logical::<f64>(self.window.scale_factor());
                    let _ = self.chrome.evaluate_script(&format!("window.ferrox && window.ferrox.dlMenu({id}, {}, {})", x + p.x, y + p.y));
                }
            }
            "dl_drag" => {
                if let Some(p) = id.and_then(|id| self.download_path(id)).filter(|p| p.exists()) {
                    drag_file(&self.window, &p);
                }
            }
            "dl_open_dir" => launch_path(&store::download_folder(&self.settings.download_dir)),
            "dl_trash" => {
                if let Some(p) = id.and_then(|id| self.download_path(id)) {
                    let ok = to_trash(&p);
                    if let Some(d) = self.downloads.iter().find(|d| Some(d.id) == id) {
                        d.missing.set(None);
                    }
                    let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                    self.set_status(if ok { format!("{name} is in the trash") } else { format!("Couldn't delete {name}. Is it open?") });
                    self.push_state();
                }
            }
            "dl_pics" => {
                let want: Vec<u32> = msg["ids"].as_array().into_iter().flatten().filter_map(|i| i.as_u64()).map(|i| i as u32).take(40).collect();
                let files: Vec<(u32, PathBuf)> = self.downloads.iter().filter(|d| want.contains(&d.id) && d.done && d.ok).map(|d| (d.id, d.path.clone())).collect();
                let ev = self.events.clone();
                std::thread::spawn(move || {
                    let list = file_pics(&files);
                    if !list.is_empty() {
                        let _ = ev.send_event(UserEvent::DlPics(Value::Object(list)));
                    }
                });
            }
            "dl_folder" => self.pick_folder(None),
            "dl_same" => {
                if let Some(id) = id {
                    self.dl_same(id, msg["replace"].as_bool().unwrap_or(false));
                }
            }
            "dl_remove" => {
                if let Some(id) = id {
                    self.downloads.retain(|d| !(d.id == id && d.done));
                    self.save_downloads();
                    self.push_state();
                }
            }
            "clear_downloads" => {
                self.downloads.retain(|d| !d.done);
                self.save_downloads();
                self.push_state();
            }
            "open_url" => {
                // Used by the updater: open the download page in the default browser.
                if let Some(u) = msg["url"].as_str() {
                    open_in_default_browser(u);
                }
            }
            "set" => {
                let old_pic = self.settings.look.as_ref().map(|l| l.pic.clone()).unwrap_or_default();
                let s = &mut self.settings;
                if let Some(v) = msg["theme"].as_str() {
                    s.theme = v.chars().take(40).collect();
                }
                if let Ok(v) = serde_json::from_value::<control::Look>(msg["look"].clone()) {
                    s.look = Some(v.clean());
                }
                if let Some(v) = msg["motion"].as_str().filter(|v| ["off", "calm", "full"].contains(v)) {
                    s.motion = v.to_string();
                }
                if let Some(v) = msg["glow"].as_bool() {
                    s.glow = v;
                }
                if let Ok(v) = serde_json::from_value::<Vec<control::MyTheme>>(msg["my_themes"].clone()) {
                    s.my_themes = control::clean_themes(v);
                }
                if let Some(arr) = msg["search_shortcuts"].as_array() {
                    let list: Vec<control::SearchShortcut> = arr
                        .iter()
                        .filter_map(|x| Some(control::SearchShortcut { key: x["key"].as_str()?.to_string(), url: x["url"].as_str()?.to_string() }))
                        .collect();
                    s.search_shortcuts = control::clean_search_shortcuts(list);
                }
                if let Some(v) = msg["panel_pinned"].as_bool() {
                    s.panel_pinned = v;
                }
                if let Some(v) = msg["habits"].as_bool() {
                    s.habits = v;
                }
                if let Some(v) = msg["dl_popup"].as_bool() {
                    s.dl_popup = v;
                }
                if let Some(v) = msg["close_to_last"].as_bool() {
                    s.close_to_last = v;
                }
                if let Some(v) = msg["tab_spinner"].as_bool() {
                    s.tab_spinner = v;
                }
                if let Some(v) = msg["mru_tabs"].as_bool() {
                    s.mru_tabs = v;
                }
                if let Some(v) = msg["seen_rev"].as_u64() {
                    s.seen_rev = v as u32;
                }
                if let Some(v) = msg["extensions"].as_bool() {
                    s.extensions = v;
                }
                if let Some(v) = msg["big_blocklist"].as_bool() {
                    s.big_blocklist = v;
                }
                if let Some(v) = msg["music"].as_bool() {
                    s.music = v;
                    self.music_on.store(v, Ordering::Relaxed);
                }
                if let Some(v) = msg["tab_pics"].as_bool() {
                    s.tab_pics = v;
                }
                if let Some(k) = msg["warn"].as_str().filter(|k| control::WARNINGS.contains(k)) {
                    if s.warn.iter().any(|x| x == k) {
                        s.warn.retain(|x| x != k);
                    } else {
                        s.warn.push(k.to_string());
                    }
                }
                if let Some(v) = msg["warn_words"].as_str() {
                    s.warn_words.clear();
                    for w in v.split([',', '\n']).map(|w| w.trim().to_lowercase()).filter(|w| (2..=40).contains(&w.chars().count())).take(100) {
                        if !s.warn_words.contains(&w) {
                            s.warn_words.push(w);
                        }
                    }
                }
                if let Some(v) = msg["predict"].as_bool() {
                    s.predict = v;
                }
                if let Some(v) = msg["grammar"].as_bool() {
                    s.grammar = v;
                }
                if let Some(v) = msg["media_ads"].as_bool() {
                    s.media_ads = v;
                }
                if let Some(v) = msg["backup_weekly"].as_bool() {
                    s.backup_weekly = v;
                }
                if let Some(v) = msg["hide_nags"].as_bool() {
                    s.hide_nags = v;
                }
                if let Some(v) = msg["cookie_banners"].as_bool() {
                    s.cookie_banners = v;
                }
                if let Some(v) = msg["appearance"].as_str() {
                    if ["dark", "light", "windows", "time"].contains(&v) {
                        s.appearance = v.to_string();
                    }
                }
                if let Some(v) = msg["corner_bg"].as_str() {
                    if control::valid_color(v) {
                        s.corner_bg = v.to_string();
                    }
                }
                if let Some(v) = msg["adblock"].as_bool() {
                    s.adblock = v;
                }
                if let Some(v) = msg["ram_limit_mb"].as_u64() {
                    s.ram_limit_mb = v;
                }
                if let Some(v) = msg["net_limit_kbps"].as_u64() {
                    s.net_limit_kbps = v;
                }
                if let Some(v) = msg["idle_minutes"].as_u64() {
                    s.idle_minutes = v;
                }
                if let Some(v) = msg["update_repo"].as_str() {
                    s.update_repo = v.trim().to_string();
                }
                if let Some(v) = msg["pw_button"].as_bool() {
                    s.pw_button = v;
                }
                if let Some(v) = msg["google_button"].as_bool() {
                    s.google_button = v;
                }
                if let Some(v) = msg["google_user"].as_u64() {
                    s.google_user = v.min(4);
                }
                if let Some(v) = msg["alerts_quiet"].as_bool() {
                    s.alerts_quiet = v;
                }
                if let Some(v) = msg["alert_hours"].as_u64() {
                    s.alert_hours = if [0, 3, 24].contains(&v) { v } else { 3 };
                }
                if let Some(v) = msg["free_alerts"].as_array() {
                    s.free_alerts = alerts::STORES.iter().map(|(k, _)| k.to_string()).filter(|k| v.iter().any(|x| x == k.as_str())).collect();
                }
                if msg["download_dir"].as_str() == Some("") {
                    s.download_dir.clear(); // a folder itself is only set by the folder window
                }
                if let Some(v) = msg["download_ask"].as_bool() {
                    s.download_ask = v;
                }
                if let Some(v) = msg["same_name"].as_str().filter(|v| ["ask", "replace", "keep"].contains(v)) {
                    s.same_name = v.to_string();
                }
                if let Some(v) = msg["set_cat"].as_str() {
                    s.set_cat = v.chars().take(40).collect();
                }
                if let Some(v) = msg["game_mode"].as_bool() {
                    s.game_mode = v;
                }
                if let Some(v) = msg["game_net_kbps"].as_u64() {
                    s.game_net_kbps = v;
                }
                if let Some(v) = msg["steam_tools"].as_bool() {
                    s.steam_tools = v;
                }
                if let Some(v) = msg["update_mode"].as_str().filter(|v| ["auto", "ask", "off"].contains(v)) {
                    s.update_mode = v.to_string();
                }
                if let Some(v) = msg["restore_tabs"].as_bool() {
                    s.restore_tabs = v;
                }
                if let Some(v) = msg["bookmarks_bar"].as_bool() {
                    s.bookmarks_bar = v;
                }
                if let Some(v) = msg["suggest_web"].as_bool() {
                    s.suggest_web = v;
                }
                if let Some(v) = msg["suggest_ghost"].as_bool() {
                    s.suggest_ghost = v;
                }
                if let Some(v) = msg["pw_offer"].as_bool() {
                    s.pw_offer = v;
                }
                if let Some(v) = msg["sidebar_open"].as_str() {
                    if ["panel", "tab", "newtab"].contains(&v) {
                        s.sidebar_open = v.to_string();
                    }
                }
                if let Some(v) = msg["https_only"].as_bool() {
                    s.https_only = v;
                }
                if let Some(v) = msg["strip_tracking"].as_bool() {
                    s.strip_tracking = v;
                }
                if let Some(v) = msg["gpc"].as_bool() {
                    s.gpc = v;
                }
                if let Some(v) = msg["block_popups"].as_bool() {
                    s.block_popups = v;
                }
                if let Some(v) = msg["block_camera"].as_bool() {
                    s.block_camera = v;
                }
                if let Some(v) = msg["block_mic"].as_bool() {
                    s.block_mic = v;
                }
                if let Some(v) = msg["block_location"].as_bool() {
                    s.block_location = v;
                }
                if let Some(v) = msg["block_notifications"].as_bool() {
                    s.block_notifications = v;
                }
                if let Some(v) = msg["clear_on_exit"].as_bool() {
                    s.clear_on_exit = v;
                }
                if let Some(o) = msg["pip_opacity"].as_f64() {
                    if o.is_finite() {
                        s.pip_opacity = (o.clamp(0.3, 1.0) * 100.0).round() / 100.0;
                    }
                }
                if let Some(v) = msg["toolbar_icons"].as_bool() {
                    s.toolbar_icons = v;
                }
                if let Some(v) = msg["translate"].as_bool() {
                    s.translate = v;
                }
                if let Some(v) = msg["translate_to"].as_str().filter(|v| v.len() <= 8) {
                    s.translate_to = v.to_string();
                }
                if let Some(v) = msg["translate_ok"].as_bool() {
                    s.translate_ok = v;
                }
                if let Some(v) = msg["gestures"].as_bool() {
                    s.gestures = v;
                }
                if let Some(v) = msg["own_ctx"].as_bool() {
                    s.own_ctx = v;
                }
                if let Some(v) = msg["autoplay"].as_str().filter(|v| ["all", "sound", "none"].contains(v)) {
                    s.autoplay = v.into();
                }
                if let Some(v) = msg["break_min"].as_u64() {
                    s.break_min = v.min(600);
                }
                if let Some(v) = msg["pip_all"].as_bool() {
                    s.pip_all = v;
                }
                if let Some(v) = msg["pip_button"].as_bool() {
                    s.pip_button = v;
                }
                if let Some(v) = msg["app_lock"].as_bool() {
                    // App lock needs the password vault, because the vault's master password is the key.
                    if v && !self.vault.exists() {
                        self.status = "Create your password vault first (the key button), then turn on App lock".into();
                        self.status_ttl = 6;
                    } else {
                        s.app_lock = v;
                    }
                }
                if let Some(v) = msg["vault_autolock_min"].as_u64() {
                    s.vault_autolock_min = v.min(1440);
                }
                if let Some(v) = msg["show_sidebar"].as_bool() {
                    s.show_sidebar = v;
                }
                if let Some(v) = msg["side_size"].as_u64() {
                    s.side_size = v.min(6) as u8;
                }
                if let Some(v) = msg["update_every"].as_u64().filter(|v| [1, 5, 10, 20].contains(v)) {
                    s.update_every = v;
                }
                if let Some(v) = msg["music_pause"].as_bool() {
                    s.music_pause = v;
                }
                if let Some(v) = msg["music_fade"].as_bool() {
                    s.music_fade = v;
                }
                if let Some(v) = msg["awake_panels"].as_bool() {
                    s.awake_panels = v;
                }
                if let Some(v) = msg["warm_panels"].as_bool() {
                    s.warm_panels = v;
                }
                if let Some(v) = msg["keep_spot"].as_bool() {
                    s.keep_spot = v;
                }
                if let Some(v) = msg["tab_size"].as_u64() {
                    s.tab_size = v.min(6) as u8;
                }
                if let Some(v) = msg["show_tabbar"].as_bool() {
                    s.show_tabbar = v;
                }
                if let Some(v) = msg["show_shield"].as_bool() {
                    s.show_shield = v;
                }
                if let Some(v) = msg["suggest_enabled"].as_bool() {
                    s.suggest_enabled = v;
                }
                if let Some(v) = msg["suggest_history"].as_bool() {
                    s.suggest_history = v;
                }
                if let Some(v) = msg["suggest_inline"].as_bool() {
                    s.suggest_inline = v;
                }
                if let Some(v) = msg["suggest_ai"].as_bool() {
                    s.suggest_ai = v;
                }
                if let Some(v) = msg["ai_enabled"].as_bool() {
                    s.ai_enabled = v;
                }
                if let Some(v) = msg["ai_key"].as_str() {
                    s.ai_key = v.trim().to_string();
                }
                if let Some(v) = msg["ai_model"].as_str() {
                    if control::AI_MODELS.contains(&v) {
                        s.ai_model = v.to_string();
                    }
                }
                if let Some(v) = msg["ai_daily_cap"].as_u64() {
                    s.ai_daily_cap = v.min(10_000);
                }
                self.apply_settings();
                let look = msg.get("look").is_some() || msg.get("motion").is_some();
                if self.settings.look.as_ref().is_some_and(|l| l.pic != old_pic) {
                    self.push_pic();
                }
                let typing = msg.get("predict").is_some() || msg.get("grammar").is_some();
                if !self.settings.grammar {
                    self.checker = None;
                }
                self.each_window(|a| {
                    a.relayout();
                    if typing {
                        a.type_tell();
                    }
                    if look {
                        a.push_theme();
                        set_icon(&a.window, a.settings.look.as_ref());
                    }
                });
                self.push_state();
            }
            "sleep_others" => {
                let mut n = 0;
                self.each_window(|a| {
                    let ids: Vec<u32> = a.tabs.iter().map(|t| t.id).collect();
                    n += ids.into_iter().filter(|id| a.hibernate(*id)).count();
                });
                self.set_status(format!("Put {n} background tab(s) to sleep"));
                self.push_state();
            }
            "clean" => {
                for t in &self.tabs {
                    if let Some(v) = &t.view {
                        let _ = v.clear_all_browsing_data();
                    }
                }
                self.proxy.blocked.store(0, Ordering::Relaxed);
                self.set_status("Cleaned cookies, cache and site data");
                self.push_state();
            }
            _ => {}
        }
    }

    // ---- housekeeping ---------------------------------------------------

    /// Ask the server how big a download is (best effort, used only for the progress bar).
    fn dl_probe_total(&self, id: u32, url: &str) {
        #[cfg(windows)]
        {
            if !(url.starts_with("https://") || url.starts_with("http://")) || url.len() > 1500 || url.contains(['\'', '`', '\n', '\r']) {
                return;
            }
            let ev = self.events.clone();
            let url = url.to_string();
            std::thread::spawn(move || {
                use std::os::windows::process::CommandExt;
                let script = format!(
                    "$ProgressPreference='SilentlyContinue'; try {{ $r = Invoke-WebRequest -UseBasicParsing -Method Head -Uri '{url}' -TimeoutSec 8 -MaximumRedirection 5 -UserAgent 'Mozilla/5.0 Bumpyerion'; \
                     [Console]::Out.Write($r.Headers['Content-Length']) }} catch {{ }}"
                );
                let encoded = store::ps_encoded(&script);
                let out = std::process::Command::new("powershell")
                    .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-EncodedCommand", encoded.as_str()])
                    .creation_flags(0x0800_0000)
                    .output()
                    .ok()
                    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                    .unwrap_or_default();
                if let Ok(n) = out.parse::<u64>() {
                    if n > 0 {
                        let _ = ev.send_event(UserEvent::DlTotal(id, n));
                    }
                }
            });
        }
        #[cfg(not(windows))]
        {
            if !(url.starts_with("https://") || url.starts_with("http://")) || url.len() > 1500 || url.contains(['\'', '`', '\n', '\r', ' ']) {
                return;
            }
            let ev = self.events.clone();
            let url = url.to_string();
            std::thread::spawn(move || {
                let head = curl_get(&url, true, 8).unwrap_or_default();
                // Several header blocks appear after redirects; the last Content-Length wins.
                let n = head
                    .lines()
                    .filter_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse::<u64>().ok()))
                    .last()
                    .unwrap_or(0);
                if n > 0 {
                    let _ = ev.send_event(UserEvent::DlTotal(id, n));
                }
            });
        }
    }

    /// Once a second: measure how far each running download has got, and rescue ones whose
    /// "finished" signal never arrived.
    /// A link that only started a download leaves an empty tab: go back to the page it came from.
    /// The page behind it stays, hidden, until the download is done, so that nothing cuts it off.
    fn leave_empty_tab(&mut self, tab: u32) {
        let Some(t) = self.tabs.iter().find(|t| t.id == tab && !t.shown) else { return };
        let Some(from) = t.from else { return };
        let front = self.active == Some(tab);
        self.close_tab(tab);
        self.closed.retain(|c| c.url != self.downloads.last().map_or("", |d| d.url.as_str()));
        if front && self.tabs.iter().any(|t| t.id == from) {
            self.activate(from);
        }
    }

    /// The answer to "replace the file with the same name?". It can come before or after the end.
    fn dl_same(&mut self, id: u32, replace: bool) {
        if let Some(d) = self.downloads.iter_mut().find(|d| d.id == id) {
            d.replace = Some(replace);
        }
        self.notes.retain(|n| n.act != alerts::Go::Replace(id));
        if self.toast_act == Some(alerts::Go::Replace(id)) {
            self.toast_act = None;
            self.toast_view = None;
        }
        self.dl_swap(id);
        self.push_state();
    }

    /// Show the system's folder window. The answer comes back as an event.
    fn pick_folder(&self, download: Option<u32>) {
        let ev = self.events.clone();
        let start = store::download_folder(&self.settings.download_dir);
        #[cfg(windows)]
        std::thread::spawn(move || {
            if let Some(dir) = rfd::FileDialog::new().set_title("Choose a folder for downloads").set_directory(start).pick_folder() {
                let _ = ev.send_event(UserEvent::Folder(download, dir));
            }
        });
        #[cfg(target_os = "linux")]
        {
            use gtk::prelude::*;
            let d = gtk::FileChooserDialog::new(Some("Choose a folder for downloads"), None::<&gtk::Window>, gtk::FileChooserAction::SelectFolder);
            d.add_button("Cancel", gtk::ResponseType::Cancel);
            d.add_button("Choose", gtk::ResponseType::Accept);
            d.set_current_folder(start);
            d.connect_response(move |d, r| {
                if let Some(dir) = d.filename().filter(|_| r == gtk::ResponseType::Accept) {
                    let _ = ev.send_event(UserEvent::Folder(download, dir));
                }
                d.close();
            });
            d.show_all();
        }
    }

    /// Move a complete download to the folder picked for it. In the background: it can be big.
    fn dl_move(&mut self, id: u32) {
        let Some(d) = self.downloads.iter_mut().find(|d| d.id == id && d.done && d.ok) else { return };
        let Some(dir) = d.to.take() else { return };
        d.old = None; // it leaves the folder where the older file is
        self.notes.retain(|n| n.act != alerts::Go::Replace(id));
        let (ev, file) = (self.events.clone(), d.path.clone());
        self.set_status("Moving the download...");
        std::thread::spawn(move || {
            let _ = ev.send_event(UserEvent::Moved(id, store::move_into(&file, &dir)));
        });
    }

    /// Put a complete download in the place of the older file, if that was the answer.
    fn dl_swap(&mut self, id: u32) {
        if self.downloads.iter().any(|d| d.id == id && d.done && d.ok && d.to.is_some()) {
            return self.dl_move(id);
        }
        let Some(d) = self.downloads.iter_mut().find(|d| d.id == id && d.done) else { return };
        if !d.ok {
            d.old = None; // failed or cancelled: the older file is untouched
            self.notes.retain(|n| n.act != alerts::Go::Replace(id));
            if self.toast_act == Some(alerts::Go::Replace(id)) {
                self.toast_act = None;
                self.toast_view = None;
            }
        } else if d.replace == Some(true) {
            let Some(old) = d.old.take() else { return };
            let name = old.file_name().unwrap_or_default().to_string_lossy().to_string();
            let msg = if store::replace_file(&d.path, &old) {
                d.path = old;
                d.name = name.clone();
                format!("Replaced {name}")
            } else {
                format!("Couldn't replace {name} (is it open?), so both are kept")
            };
            self.set_status(msg);
        }
    }

    fn track_downloads(&mut self) -> bool {
        let mut changed = false;
        for d in self.downloads.iter_mut().filter(|d| !d.done) {
            if d.cancelled {
                // Give the browser a moment to notice, then tidy up the half-written file.
                if d.cancelled_at.map_or(false, |t| t.elapsed() > Duration::from_secs(4)) {
                    d.done = true;
                    d.ok = false;
                    d.speed = 0;
                    remove_partial(&d.path);
                    changed = true;
                }
                continue;
            }
            if d.paused {
                d.idle_since = Instant::now(); // standing still is not being complete
                continue;
            }
            let (size, from_final) = download_size(&d.path);
            let dt = d.last_at.elapsed().as_secs_f64().max(0.2);
            let inst = (size.saturating_sub(d.last_size) as f64 / dt) as u64;
            d.speed = if d.speed == 0 { inst } else { (d.speed * 2 + inst) / 3 };
            if size > d.last_size {
                d.idle_since = Instant::now();
            } else {
                d.speed = d.speed / 2;
            }
            if size != d.size {
                d.size = size;
            }
            d.last_size = size;
            d.last_at = Instant::now();
            // The file is complete on disk, nothing is growing, and no temporary copy exists.
            if from_final && size > 0 && d.idle_since.elapsed() > Duration::from_secs(25) {
                d.done = true;
                d.ok = true;
                d.total = size;
                d.speed = 0;
            }
            changed = true;
        }
        changed
    }

    /// The part of the tick that each window has for itself. True when something changed.
    fn tick_window(&mut self) -> bool {
        self.update_hold();
        if self.cinema.is_some() && self.cinema_view().is_none() {
            self.leave_cinema(); // its tab or panel was closed
        }
        if self.window.is_minimized() || self.window.fullscreen().is_some() {
        } else if self.window.is_maximized() {
            self.place = Some(store::Place { max: true, ..self.place.unwrap_or(store::Place { x: 60, y: 60, w: 1280, h: 820, max: true }) });
        } else if let Ok(p) = self.window.outer_position() {
            let s = self.window.inner_size();
            self.place = Some(store::Place { x: p.x, y: p.y, w: s.width, h: s.height, max: false });
        }
        self.rest_pages();
        let mut changed = false;
        if self.cyc.as_ref().map_or(false, |c| c.last.elapsed() >= Duration::from_millis(1400)) {
            self.cyc = None;
            if let Some(a) = self.active {
                self.mru.retain(|x| *x != a);
                self.mru.insert(0, a);
            }
        }
        if self.status_ttl > 0 {
            self.status_ttl -= 1;
            if self.status_ttl == 0 {
                self.status.clear();
                changed = true;
            }
        }

        // Hot-tabs-killer style idle sleeper.
        let idle = self.settings.idle_minutes;
        if idle > 0 {
            let limit = Duration::from_secs(idle * 60);
            let stale: Vec<u32> = self
                .tabs
                .iter()
                .filter(|t| !t.hibernated() && !t.audible && !self.keeps_awake(&t.url) && Some(t.id) != self.active && Some(t.id) != self.split && t.last_active.elapsed() > limit)
                .map(|t| t.id)
                .collect();
            for id in stale {
                if self.hibernate(id) {
                    changed = true;
                }
            }
        }
        changed
    }

    fn on_tick(&mut self) {
        self.ticks += 1;
        self.play_tick();
        if let Some((_, left)) = &mut self.nudge {
            *left = left.saturating_sub(1);
        }
        self.auto_pause();
        // The last private tab is gone: its answers too.
        if !self.tabs.iter().chain(self.others.iter().flat_map(|w| &w.tabs)).any(|t| t.private) {
            if let Ok(mut m) = self.flags.cert_private.lock() {
                m.clear();
            }
        }
        // Shortly after starting, then every few minutes. Not during a game, but right after it.
        let due = self.upd_look.map_or(self.ticks >= 12, |t| t.elapsed() >= Duration::from_secs(self.settings.update_every.clamp(1, 60) * 60));
        if due && self.settings.update_mode != "off" && self.game.is_none() {
            self.update_check(false, false);
        }
        if self.stepped.is_empty() && self.game.is_some() || self.game.is_some() && self.ticks % 15 == 0 {
            self.stepped.extend(games::step_back());
        }
        if self.settings.backup_weekly && self.game.is_none() && self.ticks % 3600 == 60 {
            self.settings.save();
            let day = problems::when((store::now_secs() as i64 + self.tz_min * 60).max(0) as u64);
            std::thread::spawn(move || store::weekly_backup(&store::backups_dir(), &day[..10]));
        }
        self.maybe_toast();
        self.next_note();
        if self.tour && self.ticks >= 2 && !self.locked {
            self.tour = false;
            self.show_panel("welcome");
        }
        // Shortly after starting and then now and then: is it time to look again? Offline, it tries again in ten minutes.
        if self.ticks % 600 == 40 && self.game.is_none() && self.alerts.due(store::now_secs(), self.settings.alert_hours) {
            self.check_alerts();
        }
        if self.ext && self.ticks == 10 {
            let _ = std::fs::remove_file(store::config_dir().join("extensions-starting"));
        }
        let busy: Vec<u32> = self.downloads.iter().filter(|d| !d.done).map(|d| d.tab).collect();
        self.parked.retain(|(id, _)| busy.contains(id));
        let had = self.downloads.iter().filter(|d| d.done).count();
        let moved = self.track_downloads();
        if self.downloads.iter().filter(|d| d.done).count() != had {
            self.save_downloads();
        }
        if moved {
            let done: Vec<u32> = self.downloads.iter().filter(|d| d.done && (d.old.is_some() || d.to.is_some())).map(|d| d.id).collect();
            done.into_iter().for_each(|id| self.dl_swap(id));
            self.push_state();
        } else if self.panel_open && self.panel_name == "downloads" && self.ticks % 2 == 0 {
            // Notice files that were deleted (or brought back) in the file manager.
            let gone = self.downloads.iter().filter(|d| d.gone()).map(|d| d.id).collect();
            if gone != self.dl_gone {
                self.dl_gone = gone;
                self.push_state();
            }
        }
        if self.settings.habits {
            self.habit_flush();
        }
        self.settings.roll_ai_day(store::now_secs());
        let mut changed = false;
        self.each_window(|a| changed |= a.tick_window());

        // Scanning every process is the costly part; only do it when someone
        // is looking at the numbers or the RAM limiter needs them.
        let need_stats = self.panel_open || self.settings.ram_limit_mb > 0;
        if need_stats {
            self.stats = self.monitor.sample();
        }
        if self.panel_open && self.panel_name == "control" && self.ticks % 3 == 0 {
            for v in self.tabs.iter().filter_map(|t| t.view.as_ref()) {
                let _ = v.evaluate_script("window.__ferMem && window.__ferMem()");
            }
        }
        self.limiter_cooldown = self.limiter_cooldown.saturating_sub(1);

        // Bumpy Control: RAM limiter.
        let cap = self.settings.ram_limit_mb;
        if cap > 0 && self.stats.mem_mb > cap && self.limiter_cooldown == 0 {
            let mut freed = false;
            self.each_window(|a| if !freed && !a.kept.is_empty() {
                let sp = a.kept.remove(0);
                a.to_sleep(sp);
                freed = true;
            });
            if freed {
                self.limiter_cooldown = 4;
                self.set_status(format!("RAM limit ({cap} MB) hit - put a side panel to sleep"));
            } else if { let mut slept = false; self.each_window(|a| slept = slept || a.hibernate_lru()); slept } {
                self.limiter_cooldown = 4;
                self.set_status(format!("RAM limit ({cap} MB) hit - put a tab to sleep"));
            } else {
                self.limiter_cooldown = 4;
                self.set_status(format!("Over RAM limit ({cap} MB) but no tabs left to sleep"));
            }
            changed = true;
        }

        // Password vault: lock when idle, and drop stale save prompts.
        let lock_after = self.settings.vault_autolock_min;
        if self.vault.unlocked() && lock_after > 0
            && self.vault.last_used.elapsed() > Duration::from_secs(lock_after * 60)
        {
            self.vault.lock();
            self.set_status("Password vault locked after inactivity");
            changed = true;
        }
        if self.pending.as_ref().map_or(false, |p| p.at.elapsed() > Duration::from_secs(600)) {
            self.pending = None;
            changed = true;
        }

        // Persist history every few seconds and the session when it changes.
        if self.history_dirty && self.ticks % 5 == 0 {
            store::save_json("history.json", &self.history);
            self.history_dirty = false;
            if std::mem::take(&mut self.icons_new) {
                store::save_json("icons.json", &self.icons);
            }
        }
        self.save_session_if_changed();

        if need_stats || changed {
            self.push_state();
        }
    }
}

fn sync_flags(f: &privacy::Flags, s: &Settings) {
    f.https_only.store(s.https_only, Ordering::Relaxed);
    f.strip_tracking.store(s.strip_tracking, Ordering::Relaxed);
    f.block_camera.store(s.block_camera, Ordering::Relaxed);
    f.block_mic.store(s.block_mic, Ordering::Relaxed);
    f.block_location.store(s.block_location, Ordering::Relaxed);
    f.block_notifications.store(s.block_notifications, Ordering::Relaxed);
    f.no_ad_pages.store(s.block_popups, Ordering::Relaxed);
    if let Ok(mut m) = f.cert_ok.lock() {
        *m = s.site_prefs.iter().filter(|(_, p)| !p.cert_ok.is_empty()).map(|(h, p)| (h.clone(), p.cert_ok.clone())).collect();
    }
    if let Ok(mut d) = f.download_dir.lock() {
        d.clone_from(&s.download_dir);
    }
}

/// Turn whatever the user typed into a URL. Empty input means the start page.
fn normalize_input(text: &str) -> String {
    let t = text.trim();
    if t.is_empty() || t == "ferrox://corner" || t == "about:newtab" {
        return String::new();
    }
    if t.contains("://") {
        return t.to_string();
    }
    let looks_like_host = !t.contains(' ')
        && (t.contains('.') || t.starts_with("localhost"))
        && !t.ends_with('.');
    if looks_like_host {
        let local = privacy::is_local_host(privacy::host_of(t));
        return format!("{}://{}", if local { "http" } else { "https" }, t);
    }
    format!("https://www.google.com/search?q={}", percent_encode(t))
}

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// The web engine's own handle of each running download, to pause it. Windows only: WebKitGTK can't pause.
/// Tell when a page changes its address by itself, without loading a new page.
#[cfg(windows)]
fn watch_address(v: &WebView, id: u32, ev: Events) {
    use webview2_com::{take_pwstr, SourceChangedEventHandler};
    use wry::WebViewExtWindows;
    let mut token = Default::default();
    let h = SourceChangedEventHandler::create(Box::new(move |w, args| {
        if let (Some(w), Some(a)) = (w, args) {
            let (mut new, mut u) = (Default::default(), windows_core::PWSTR::null());
            unsafe {
                a.IsNewDocument(&mut new)?;
                w.Source(&mut u)?;
            }
            let u = take_pwstr(u);
            if !new.as_bool() {
                let _ = ev.send_event(UserEvent::InPage(id, u));
            }
        }
        Ok(())
    }));
    let _ = unsafe { v.webview().add_SourceChanged(&h, &mut token) };
}

#[cfg(target_os = "linux")]
fn watch_address(v: &WebView, id: u32, ev: Events) {
    use webkit2gtk::WebViewExt;
    wry::WebViewExtUnix::webview(v).connect_uri_notify(move |w| {
        if let Some(u) = w.uri().filter(|_| !w.is_loading()) {
            let _ = ev.send_event(UserEvent::InPage(id, u.to_string()));
        }
    });
}

/// Tell when a page wants the whole screen. By itself it only fills its own part of the window.
#[cfg(windows)]
fn watch_fullscreen(v: &WebView, id: u32, ev: Events) {
    use webview2_com::ContainsFullScreenElementChangedEventHandler;
    use wry::WebViewExtWindows;
    let mut token = Default::default();
    let h = ContainsFullScreenElementChangedEventHandler::create(Box::new(move |w, _| {
        if let Some(w) = w {
            let mut on = Default::default();
            unsafe { w.ContainsFullScreenElement(&mut on)? };
            let _ = ev.send_event(UserEvent::FillScreen(id, on.as_bool()));
        }
        Ok(())
    }));
    let _ = unsafe { v.webview().add_ContainsFullScreenElementChanged(&h, &mut token) };
}

#[cfg(target_os = "linux")]
fn watch_fullscreen(v: &WebView, id: u32, ev: Events) {
    use webkit2gtk::WebViewExt;
    let (w, ev2, ev3) = (wry::WebViewExtUnix::webview(v), ev.clone(), ev.clone());
    // true: we do it. WebKit would only grow the page's own little window.
    w.connect_enter_fullscreen(move |_| ev.send_event(UserEvent::FillScreen(id, true)).is_ok());
    w.connect_leave_fullscreen(move |_| ev2.send_event(UserEvent::FillScreen(id, false)).is_ok());
    // Because we do it, WebKit doesn't look for Esc itself.
    use gtk::prelude::WidgetExt;
    w.connect_key_press_event(move |_, k| {
        if k.keyval() == gtk::gdk::keys::constants::Escape {
            let _ = ev3.send_event(UserEvent::FillScreen(id, false));
        }
        gtk::glib::Propagation::Proceed
    });
}

/// Tells the colour behind a page.
const BACK_JS: &str = "(function(){var w=innerWidth,h=innerHeight,l=document.elementsFromPoint(w/2,h/2).concat(document.body||[],document.documentElement),c='';for(var i=0;i<l.length;i++){var r=l[i].getBoundingClientRect();if((r.width*r.height>w*h*.8||i>l.length-3)&&!/^rgba|transparent/.test(c=getComputedStyle(l[i]).backgroundColor))break}window.ipc.postMessage(JSON.stringify({k:'KIND',c:c}))})()";

/// "rgb(1, 2, 3)" as a colour. None: see-through, or something else.
fn solid(c: &str) -> Option<(u8, u8, u8, u8)> {
    let mut n = c.strip_prefix("rgb(")?.strip_suffix(')')?.split(',').map(|x| x.trim().parse::<u8>().ok());
    let c = (n.next()??, n.next()??, n.next()??, 255);
    n.next().is_none().then_some(c)
}

#[cfg(windows)]
mod dlop {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use webview2_com::{take_pwstr, DownloadStartingEventHandler, Microsoft::Web::WebView2::Win32::*};
    use windows_core::{Interface, PWSTR};
    use wry::{WebView, WebViewExtWindows};

    thread_local!(static OPS: RefCell<Vec<(PathBuf, ICoreWebView2DownloadOperation)>> = const { RefCell::new(Vec::new()) });

    /// Call after wry has added its own handler, which decides where the file goes.
    pub fn watch(v: &WebView) {
        let Ok(w) = v.webview().cast::<ICoreWebView2_4>() else { return };
        let mut token = Default::default();
        let h = DownloadStartingEventHandler::create(Box::new(|_, args| {
            if let Some(a) = args {
                unsafe {
                    let mut p = PWSTR::null();
                    a.ResultFilePath(&mut p)?;
                    let path = PathBuf::from(take_pwstr(p));
                    let op = a.DownloadOperation()?;
                    OPS.with_borrow_mut(|o| o.push((path, op)));
                }
            }
            Ok(())
        }));
        let _ = unsafe { w.add_DownloadStarting(&h, &mut token) };
    }

    fn find(path: &Path) -> Option<ICoreWebView2DownloadOperation> {
        OPS.with_borrow(|o| o.iter().rev().find(|(p, _)| p == path).map(|(_, op)| op.clone()))
    }

    pub fn known(path: &Path) -> bool {
        find(path).is_some()
    }

    /// Running, or only paused.
    pub fn alive(path: &Path) -> bool {
        let Some(op) = find(path) else { return false };
        let (mut state, mut why) = (Default::default(), Default::default());
        if unsafe { op.State(&mut state).and_then(|_| op.InterruptReason(&mut why)) }.is_err() {
            return false;
        }
        state == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS || state == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED && why == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED
    }

    pub fn pause(path: &Path, on: bool) -> bool {
        find(path).is_some_and(|op| unsafe { if on { op.Pause() } else { op.Resume() } }.is_ok())
    }

    pub fn cancel(path: &Path) {
        if let Some(op) = find(path) {
            let _ = unsafe { op.Cancel() };
        }
        forget(path);
    }

    pub fn forget(path: &Path) {
        OPS.with_borrow_mut(|o| o.retain(|(p, _)| p != path));
    }
}

#[cfg(not(windows))]
mod dlop {
    use std::path::Path;

    pub fn known(_: &Path) -> bool {
        false
    }

    pub fn alive(_: &Path) -> bool {
        false
    }

    pub fn pause(_: &Path, _: bool) -> bool {
        false
    }

    pub fn cancel(_: &Path) {}

    pub fn forget(_: &Path) {}
}

/// The plain host of an address, as the ad list has it (with "www.").
fn box_host(url: &str) -> Option<String> {
    let host = vault::origin_of(url)?.split("://").nth(1)?.to_string();
    let host = host.split(':').next().unwrap_or("").trim_end_matches('.').to_string();
    (!host.is_empty()).then_some(host)
}

/// Report boxes inside a page that did not load.
#[cfg(windows)]
fn watch_boxes(v: &WebView, id: u32, ev: Events) {
    use std::cell::RefCell;
    use std::rc::Rc;
    use webview2_com::{take_pwstr, Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler, NavigationStartingEventHandler};
    use windows_core::Interface;
    use wry::WebViewExtWindows;
    // Number, the address the page asked for, and where it ended up.
    let going: Rc<RefCell<Vec<(u64, String, String)>>> = Rc::default();
    let (start, w) = (going.clone(), v.webview());
    let mut token = Default::default();
    let h = NavigationStartingEventHandler::create(Box::new(move |_, args| {
        if let Some(a) = args {
            let (mut u, mut n) = (windows_core::PWSTR::null(), 0);
            unsafe {
                a.Uri(&mut u)?;
                a.NavigationId(&mut n)?;
            }
            let mut g = start.borrow_mut();
            let u = take_pwstr(u);
            if let Some(x) = g.iter_mut().find(|x| x.0 == n) {
                x.2 = u; // sent on to another address
                return Ok(());
            }
            if g.len() > 100 {
                g.remove(0);
            }
            g.push((n, u.clone(), u));
        }
        Ok(())
    }));
    let _ = unsafe { w.add_FrameNavigationStarting(&h, &mut token) };
    let h = NavigationCompletedEventHandler::create(Box::new(move |_, args| {
        if let Some(a) = args {
            let (mut n, mut ok, mut why) = (0, Default::default(), Default::default());
            unsafe {
                a.NavigationId(&mut n)?;
                a.IsSuccess(&mut ok)?;
                a.WebErrorStatus(&mut why)?;
            }
            // The site's own error page (a sign-in, "video removed") is an answer: leave it alone.
            let mut code = 0;
            if let Ok(a) = a.cast::<ICoreWebView2NavigationCompletedEventArgs2>() {
                let _ = unsafe { a.HttpStatusCode(&mut code) };
            }
            let mut g = going.borrow_mut();
            let Some(i) = g.iter().position(|x| x.0 == n) else { return Ok(()) };
            let (_, url, last) = g.remove(i);
            // Cancelled: the page moved on by itself.
            if !ok.as_bool() && code < 400 && why != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                let refused = why == COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN || why == COREWEBVIEW2_WEB_ERROR_STATUS_UNEXPECTED_ERROR;
                let _ = ev.send_event(UserEvent::BoxFailed(id, url, last, if refused { "refused" } else { "down" }));
            }
        }
        Ok(())
    }));
    let _ = unsafe { w.add_FrameNavigationCompleted(&h, &mut token) };
}

/// Ask the web engine to use less memory for a page (it keeps running), or as much as it likes.
#[cfg(windows)]
fn save_memory(v: &WebView, low: bool) {
    use wry::WebViewExtWindows;
    // Not in very old WebView2 versions: nothing happens there.
    let _ = v.set_memory_usage_level(if low { wry::MemoryUsageLevel::Low } else { wry::MemoryUsageLevel::Normal });
}

#[cfg(not(windows))]
fn save_memory(_v: &WebView, _low: bool) {}

/// Mute everything a webview plays, also sounds that are not on the page as a player (chat pings).
#[cfg(windows)]
fn mute_view(v: &WebView, on: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
    use windows_core::Interface;
    use wry::WebViewExtWindows;
    if let Ok(w) = v.webview().cast::<ICoreWebView2_8>() {
        let _ = unsafe { w.SetIsMuted(on) };
    }
}

#[cfg(target_os = "linux")]
fn mute_view(v: &WebView, on: bool) {
    use webkit2gtk::WebViewExt;
    wry::WebViewExtUnix::webview(v).set_is_muted(on);
}

#[cfg(not(any(windows, target_os = "linux")))]
fn mute_view(_v: &WebView, _on: bool) {}

/// Can this page go back and forward? The web engine knows, across all sites.
#[cfg(windows)]
fn can_go(v: &WebView) -> (bool, bool) {
    use wry::WebViewExtWindows;
    let (mut b, mut f) = (Default::default(), Default::default());
    unsafe {
        let _ = v.webview().CanGoBack(&mut b);
        let _ = v.webview().CanGoForward(&mut f);
    }
    (b.as_bool(), f.as_bool())
}

#[cfg(target_os = "linux")]
fn can_go(v: &WebView) -> (bool, bool) {
    use webkit2gtk::WebViewExt;
    let w = wry::WebViewExtUnix::webview(v);
    (w.can_go_back(), w.can_go_forward())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn can_go(_v: &WebView) -> (bool, bool) {
    (true, true)
}

/// The pages before and after this one: (steps from here, title, address), nearest first.
fn near(all: &[(String, String)], at: usize, dir: i64) -> Vec<Value> {
    (1..=10i64)
        .filter_map(|n| {
            let (title, url) = all.get(usize::try_from(at as i64 + n * dir).ok()?)?;
            // Bumpyerion's own pages are kept as their whole text.
            let web = url.starts_with("http://") || url.starts_with("https://");
            Some(serde_json::json!({ "n": n * dir, "title": title.chars().take(120).collect::<String>(), "url": if web { url.as_str() } else { "" } }))
        })
        .collect()
}

/// Ask the engine for the list behind Back and Forward; it comes as `UserEvent::NavList`.
#[cfg(windows)]
fn nav_list(v: &WebView, id: u32, dir: i64, ev: Events) {
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler as Done;
    use wry::WebViewExtWindows;
    let done = Done::create(Box::new(move |_, json| {
        let j: Value = serde_json::from_str(&json).unwrap_or_default();
        let s = |e: &Value, k: &str| e[k].as_str().unwrap_or("").to_string();
        let all: Vec<_> = j["entries"].as_array().into_iter().flatten().map(|e| (s(e, "title"), s(e, "url"))).collect();
        let _ = ev.send_event(UserEvent::NavList(id, near(&all, j["currentIndex"].as_u64().unwrap_or(0) as usize, dir)));
        Ok(())
    }));
    let _ = unsafe { v.webview().CallDevToolsProtocolMethod(windows_core::w!("Page.getNavigationHistory"), windows_core::w!("{}"), &done) };
}

#[cfg(target_os = "linux")]
fn nav_list(v: &WebView, id: u32, dir: i64, ev: Events) {
    use webkit2gtk::{BackForwardListExt, BackForwardListItemExt, WebViewExt};
    let Some(l) = wry::WebViewExtUnix::webview(v).back_forward_list() else { return };
    let mut all = vec![(String::new(), String::new())];
    for n in 1..=10 {
        let Some(i) = l.nth_item(n * dir as i32) else { break };
        all.push((i.title().map(|t| t.to_string()).unwrap_or_default(), i.uri().map(|t| t.to_string()).unwrap_or_default()));
    }
    let list = near(&all, 0, 1).into_iter().map(|mut x| { x["n"] = (x["n"].as_i64().unwrap_or(0) * dir).into(); x }).collect();
    let _ = ev.send_event(UserEvent::NavList(id, list));
}

#[cfg(not(any(windows, target_os = "linux")))]
fn nav_list(_v: &WebView, _id: u32, _dir: i64, _ev: Events) {}

/// Does this page make sound now? The web engine knows, for every kind of player and also in boxes.
#[cfg(windows)]
fn makes_sound(v: &WebView) -> bool {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
    use windows_core::Interface;
    use wry::WebViewExtWindows;
    let mut on = Default::default();
    v.webview().cast::<ICoreWebView2_8>().is_ok_and(|w| unsafe { w.IsDocumentPlayingAudio(&mut on) }.is_ok()) && on.as_bool()
}

#[cfg(target_os = "linux")]
fn makes_sound(v: &WebView) -> bool {
    use webkit2gtk::WebViewExt;
    wry::WebViewExtUnix::webview(v).is_playing_audio()
}

#[cfg(not(any(windows, target_os = "linux")))]
fn makes_sound(_v: &WebView) -> bool {
    false
}

/// A QR code: how many dots on a side, and every dot as 0 or 1.
fn qr(url: &str) -> Value {
    if url.len() > 1000 || store::host_of(url).is_none() {
        return Value::Null;
    }
    let Ok(q) = qrcodegen::QrCode::encode_text(url, qrcodegen::QrCodeEcc::Medium) else { return Value::Null };
    let bits: String = (0..q.size()).flat_map(|y| (0..q.size()).map(move |x| (x, y))).map(|(x, y)| if q.get_module(x, y) { '1' } else { '0' }).collect();
    serde_json::json!({ "url": url, "size": q.size(), "bits": bits })
}

/// A picture of the whole page. First it goes down the page once, so pictures that wait for that are there.
#[cfg(windows)]
fn full_page(v: &WebView, file: PathBuf, ev: Events) {
    use webview2_com::{CallDevToolsProtocolMethodCompletedHandler as Done, Microsoft::Web::WebView2::Win32::ICoreWebView2};
    use windows_core::{w, HSTRING};
    use wry::WebViewExtWindows;
    const DOWN: &str = "(async()=>{const y=scrollY,w=(n)=>new Promise(r=>setTimeout(r,n));for(let i=0;i<30&&i*innerHeight<document.documentElement.scrollHeight;i++){scrollTo(0,i*innerHeight);await w(70)}scrollTo(0,0);await w(300);return y})()";
    let one: ICoreWebView2 = v.webview();
    let (two, three, four) = (one.clone(), one.clone(), one.clone());
    let args = HSTRING::from(serde_json::json!({ "expression": DOWN, "awaitPromise": true, "returnByValue": true }).to_string());
    let fail = { let (ev, file) = (ev.clone(), file.clone()); move || drop(ev.send_event(UserEvent::Shot(file, false))) };
    // SAFETY: plain calls on the page's own thread; the engine keeps the handlers as long as it needs them.
    let went = unsafe { one.CallDevToolsProtocolMethod(w!("Runtime.evaluate"), &args, &Done::create(Box::new(move |_, back| {
        let y = serde_json::from_str::<Value>(&back).unwrap_or_default()["result"]["value"].as_f64().unwrap_or(0.0);
        two.CallDevToolsProtocolMethod(w!("Page.getLayoutMetrics"), w!("{}"), &Done::create(Box::new(move |_, m| {
            let m: Value = serde_json::from_str(&m).unwrap_or_default();
            let (w, h) = (m["cssContentSize"]["width"].as_f64().unwrap_or(0.0), m["cssContentSize"]["height"].as_f64().unwrap_or(0.0));
            // The engine can't draw pictures higher than this.
            let clip = serde_json::json!({ "format": "png", "captureBeyondViewport": true, "clip": { "x": 0, "y": 0, "width": w.clamp(1.0, 8000.0), "height": h.clamp(1.0, 16000.0), "scale": 1 } });
            three.CallDevToolsProtocolMethod(w!("Page.captureScreenshot"), &HSTRING::from(clip.to_string()), &Done::create(Box::new(move |_, pic| {
                let _ = four.ExecuteScript(&HSTRING::from(format!("scrollTo(0,{y})")), None);
                std::thread::spawn(move || {
                    let b = serde_json::from_str::<Value>(&pic).ok().and_then(|p| store::b64_decode(p["data"].as_str()?)).filter(|b| b.len() > 100);
                    let ok = b.is_some_and(|b| std::fs::write(&file, b).is_ok());
                    let _ = ev.send_event(UserEvent::Shot(file, ok));
                });
                Ok(())
            })))
        })))
    }))) };
    if went.is_err() {
        fail();
    }
}

#[cfg(target_os = "linux")]
fn full_page(v: &WebView, file: PathBuf, ev: Events) {
    use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};
    wry::WebViewExtUnix::webview(v).snapshot(SnapshotRegion::FullDocument, SnapshotOptions::NONE, None::<&gtk::gio::Cancellable>, move |r| {
        let ok = r.ok().and_then(|s| gtk::cairo::ImageSurface::try_from(s).ok())
            .and_then(|s| gtk::gdk::pixbuf_get_from_surface(&s, 0, 0, s.width(), s.height()))
            .is_some_and(|p| p.savev(&file, "png", &[]).is_ok());
        let _ = ev.send_event(UserEvent::Shot(file, ok));
    });
}

#[cfg(windows)]
fn take_thumb(v: &WebView, id: u32, ev: Events) {
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler as Done;
    use wry::WebViewExtWindows;
    let done = Done::create(Box::new(move |_, json| {
        let j: Value = serde_json::from_str(&json).unwrap_or_default();
        if let Some(d) = j["data"].as_str().filter(|d| !d.is_empty() && d.len() < 4_000_000) {
            let _ = ev.send_event(UserEvent::Thumb(id, format!("data:image/jpeg;base64,{d}")));
        }
        Ok(())
    }));
    let _ = unsafe { v.webview().CallDevToolsProtocolMethod(windows_core::w!("Page.captureScreenshot"), windows_core::w!("{\"format\":\"jpeg\",\"quality\":40}"), &done) };
}

#[cfg(target_os = "linux")]
fn take_thumb(v: &WebView, id: u32, ev: Events) {
    use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};
    wry::WebViewExtUnix::webview(v).snapshot(SnapshotRegion::Visible, SnapshotOptions::NONE, None::<&gtk::gio::Cancellable>, move |r| {
        let Ok(s) = r.and_then(|s| gtk::cairo::ImageSurface::try_from(s).map_err(|_| gtk::glib::Error::new(gtk::gio::IOErrorEnum::Failed, "no picture"))) else { return };
        let data = gtk::gdk::pixbuf_get_from_surface(&s, 0, 0, s.width(), s.height())
            .and_then(|p| p.scale_simple(480, (480 * s.height() / s.width().max(1)).max(1), gtk::gdk_pixbuf::InterpType::Bilinear))
            .and_then(|p| p.save_to_bufferv("jpeg", &[]).ok());
        if let Some(d) = data {
            let _ = ev.send_event(UserEvent::Thumb(id, format!("data:image/jpeg;base64,{}", store::b64_encode(&d))));
        }
    });
}

#[cfg(not(any(windows, target_os = "linux")))]
fn take_thumb(_v: &WebView, _id: u32, _ev: Events) {}

/// Cut, copy or paste in a page, with the engine's own command.
#[cfg(windows)]
fn edit_view(v: &WebView, what: &str) {
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler as Done;
    use wry::WebViewExtWindows;
    // Only the command, without a key: with Ctrl+V as well it would paste twice.
    let cmd = match what {
        "cut" => "cut",
        "copy" => "copy",
        _ => "paste",
    };
    for (kind, commands) in [("rawKeyDown", vec![cmd]), ("keyUp", vec![])] {
        let args = windows_core::HSTRING::from(serde_json::json!({ "type": kind, "commands": commands }).to_string());
        let done = Done::create(Box::new(|_, _| Ok(())));
        let _ = unsafe { v.webview().CallDevToolsProtocolMethod(windows_core::w!("Input.dispatchKeyEvent"), &args, &done) };
    }
}

#[cfg(target_os = "linux")]
fn edit_view(v: &WebView, what: &str) {
    use webkit2gtk::WebViewExt;
    wry::WebViewExtUnix::webview(v).execute_editing_command(match what {
        "cut" => "Cut",
        "copy" => "Copy",
        _ => "Paste",
    });
}

#[cfg(not(any(windows, target_os = "linux")))]
fn edit_view(_v: &WebView, _what: &str) {}

#[cfg(windows)]
fn copy_text(t: &str) {
    use windows::ApplicationModel::DataTransfer::{Clipboard, DataPackage};
    let _ = DataPackage::new().and_then(|d| {
        d.SetText(&windows_core::HSTRING::from(t))?;
        Clipboard::SetContent(&d)?;
        Clipboard::Flush() // it stays after Bumpyerion closes
    });
}

/// Put a PNG on the clipboard as a picture.
#[cfg(windows)]
fn copy_picture(png: Vec<u8>) -> bool {
    use windows::ApplicationModel::DataTransfer::{Clipboard, DataPackage};
    use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference};
    let put = || -> windows_core::Result<()> {
        let s = InMemoryRandomAccessStream::new()?;
        let w = DataWriter::CreateDataWriter(&s)?;
        w.WriteBytes(&png)?;
        w.StoreAsync()?.join()?;
        w.DetachStream()?;
        s.Seek(0)?;
        let d = DataPackage::new()?;
        d.SetBitmap(&RandomAccessStreamReference::CreateFromStream(&s)?)?;
        Clipboard::SetContent(&d)?;
        Clipboard::Flush() // it stays after Bumpyerion closes
    };
    put().is_ok()
}

#[cfg(target_os = "linux")]
fn copy_picture(png: Vec<u8>) -> bool {
    let l = gtk::gdk_pixbuf::PixbufLoader::new();
    use gtk::gdk_pixbuf::prelude::PixbufLoaderExt;
    if l.write(&png).is_err() || l.close().is_err() {
        return false;
    }
    let Some(p) = l.pixbuf() else { return false };
    let c = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
    c.set_image(&p);
    c.store();
    true
}

#[cfg(not(any(windows, target_os = "linux")))]
fn copy_picture(_png: Vec<u8>) -> bool {
    false
}

#[cfg(target_os = "linux")]
fn copy_text(t: &str) {
    let c = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
    c.set_text(t);
    c.store();
}

#[cfg(not(any(windows, target_os = "linux")))]
fn copy_text(_t: &str) {}

#[cfg(windows)]
fn notify_moved(v: &WebView) {
    use wry::WebViewExtWindows;
    let _ = unsafe { v.controller().NotifyParentWindowPositionChanged() };
}

#[cfg(not(windows))]
fn notify_moved(_v: &WebView) {}

/// Put a view at its place, unless it is there already: moving it makes Windows draw it again, and that can flicker.
fn put(v: &WebView, r: Rect) {
    #[cfg(windows)]
    {
        use wry::WebViewExtWindows;
        #[link(name = "user32")]
        extern "system" {
            fn GetDpiForWindow(h: isize) -> u32;
        }
        let mut h = Default::default();
        if let (true, Ok(now)) = (unsafe { v.controller().ParentWindow(&mut h) }.is_ok(), v.bounds()) {
            let k = unsafe { GetDpiForWindow(h.0 as isize) }.max(96) as f64 / 96.0;
            let (p, q) = (r.position.to_physical::<i32>(k), now.position.to_physical::<i32>(k));
            let (a, b) = (r.size.to_physical::<i32>(k), now.size.to_physical::<i32>(k));
            if p == q && a == b {
                return;
            }
        }
    }
    let _ = v.set_bounds(r);
}

/// `https://example.com` of an address.
fn origin_of(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://").filter(|(s, _)| *s == "https" || *s == "http")?;
    let host = rest.split(['/', '?', '#']).next()?.rsplit('@').next().filter(|h| !h.is_empty() && h.len() < 200)?;
    Some(format!("{scheme}://{}", host.to_lowercase()))
}

/// The icon a site shows for itself, also when it changes (unread messages).
#[cfg(windows)]
fn watch_icon(v: &WebView, id: u32, ev: Events) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2_15, COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG};
    use webview2_com::{FaviconChangedEventHandler, GetFaviconCompletedHandler};
    use windows_core::Interface;
    use wry::WebViewExtWindows;
    let Ok(w) = v.webview().cast::<ICoreWebView2_15>() else { return };
    let mut token = Default::default();
    let h = FaviconChangedEventHandler::create(Box::new(move |w, _| {
        let Some(w) = w.and_then(|w| w.cast::<ICoreWebView2_15>().ok()) else { return Ok(()) };
        let ev = ev.clone();
        let done = GetFaviconCompletedHandler::create(Box::new(move |_, s| {
            let Some(s) = s else { return Ok(()) };
            let (mut all, mut buf) = (Vec::new(), [0u8; 8192]);
            loop {
                let mut n = 0u32;
                let ok = unsafe { s.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut n)) }.is_ok();
                if !ok || n == 0 || all.len() > 60_000 {
                    break;
                }
                all.extend_from_slice(&buf[..n as usize]);
            }
            if all.starts_with(&[0x89, b'P', b'N', b'G']) && all.len() <= 60_000 {
                let _ = ev.send_event(UserEvent::Icon(id, format!("data:image/png;base64,{}", store::b64_encode(&all))));
            }
            Ok(())
        }));
        unsafe { w.GetFavicon(COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, &done) }
    }));
    let _ = unsafe { w.add_FaviconChanged(&h, &mut token) };
}

/// Move a webview in front of the others in the window, without giving it the keyboard.
#[cfg(windows)]
fn raise(v: &WebView) {
    raise_under(v, None);
}

/// Right behind `top`. None: in front of all.
#[cfg(windows)]
fn raise_under(v: &WebView, top: Option<&WebView>) {
    use wry::WebViewExtWindows;
    #[link(name = "user32")]
    extern "system" {
        fn SetWindowPos(h: isize, after: isize, x: i32, y: i32, w: i32, hh: i32, flags: u32) -> i32;
        fn GetWindow(h: isize, what: u32) -> isize;
    }
    let (mut h, mut after) = (Default::default(), Default::default());
    unsafe {
        if let Some(t) = top {
            let _ = t.controller().ParentWindow(&mut after);
        }
        if v.controller().ParentWindow(&mut h).is_ok() {
            if GetWindow(h.0 as isize, 3) == after.0 as isize {
                return; // it is right there already (3: the window in front of this one)
            }
            // 0 is HWND_TOP; keep size and place, don't activate.
            SetWindowPos(h.0 as isize, after.0 as isize, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010);
        }
    }
}

#[cfg(target_os = "linux")]
fn raise(v: &WebView) {
    raise_under(v, None);
}

#[cfg(target_os = "linux")]
fn raise_under(v: &WebView, top: Option<&WebView>) {
    use gtk::prelude::*;
    use wry::WebViewExtUnix;
    let win = |v: &WebView| v.webview().toplevel().and_then(|t| t.window());
    if let Some(w) = win(v) {
        match top.and_then(win) {
            Some(t) => w.restack(Some(&t), false),
            None => w.raise(),
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn raise(_v: &WebView) {}

#[cfg(not(any(windows, target_os = "linux")))]
fn raise_under(_v: &WebView, _top: Option<&WebView>) {}

/// Linux: give keyboard focus to one of the child webviews. Each webview is its own X11 child window,
/// and nothing moves the X input focus into it when you click, so typing would go nowhere.
#[cfg(target_os = "linux")]
fn focus_webview(v: &WebView) {
    use gtk::prelude::*;
    use wry::WebViewExtUnix;
    let wv = v.webview();
    wv.grab_focus();
    let Some(top) = wv.toplevel() else { return };
    let Some(win) = top.window() else { return };
    let Ok(x) = win.downcast::<gdkx11::X11Window>() else { return };
    let xid = x.xid();
    unsafe {
        if let Ok(xlib) = x11_dl::xlib::Xlib::open() {
            let d = gtk::gdk::Display::default()
                .and_then(|d| d.downcast::<gdkx11::X11Display>().ok())
                .map_or(std::ptr::null_mut(), |d| d.xdisplay() as *mut x11_dl::xlib::Display);
            if !d.is_null() {
                (xlib.XSetInputFocus)(d, xid, x11_dl::xlib::RevertToParent, x11_dl::xlib::CurrentTime);
                (xlib.XFlush)(d);
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn focus_webview(_v: &WebView) {}

/// Linux: a response WebKit cannot show (a zip, an installer, a plain octet-stream) is saved
/// as a download, the same way WebView2 does it on Windows.
#[cfg(target_os = "linux")]
fn linux_download_unshowable(v: &WebView) {
    use webkit2gtk::{PolicyDecisionExt, PolicyDecisionType, ResponsePolicyDecision, ResponsePolicyDecisionExt, URIResponseExt, WebViewExt};
    use wry::WebViewExtUnix;
    use gtk::prelude::Cast;
    v.webview().connect_decide_policy(|_w, decision, kind| {
        if kind != PolicyDecisionType::Response {
            return false;
        }
        if let Some(r) = decision.downcast_ref::<ResponsePolicyDecision>() {
            // An error answer (site unreachable) is not a file.
            let failed = r.response().map_or(false, |x| x.status_code() >= 400);
            if !failed && !r.is_mime_type_supported() {
                decision.download();
                return true;
            }
        }
        false
    });
}

fn is_blank(u: &str) -> bool {
    u.is_empty() || u.starts_with("about:")
}

/// Sites ask for a size when they want a popup (sign-in windows). Those must stay linked to the page,
/// or the sign-in can never report back. Anything else becomes a tab. A blank one also needs a
/// position: some sign-ins start blank, but so does a Document PiP request, which has no position.
#[cfg(any(test, not(target_os = "linux")))]
fn is_popup(u: &str, size: bool, position: bool) -> bool {
    size && (position || !is_blank(u))
}

/// Was a key or mouse button used in the last seconds? Pages must not open windows by themselves.
#[cfg(windows)]
fn input_just_now() -> bool {
    #[repr(C)]
    struct LastInput {
        size: u32,
        time: u32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetLastInputInfo(i: *mut LastInput) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetTickCount() -> u32;
    }
    let mut i = LastInput { size: 8, time: 0 };
    unsafe { GetLastInputInfo(&mut i) != 0 && GetTickCount().wrapping_sub(i.time) < 5000 }
}

#[cfg(not(windows))]
fn input_just_now() -> bool {
    true
}

/// Linux: the same as `is_popup`, but WebKit only tells what kind of window it is once it is ready.
/// Popups get a small window with the address on top; everything else is handed over to a tab.
#[cfg(target_os = "linux")]
fn linux_popups(page: &webkit2gtk::WebView, id: u32, ev: Events) {
    use gtk::prelude::*;
    use webkit2gtk::{NavigationType, URIRequestExt, WebViewExt, WindowPropertiesExt};
    page.connect_create(move |page, action| {
        let url = action.request().and_then(|r| r.uri()).map(|u| u.to_string()).unwrap_or_default();
        if action.navigation_type() == NavigationType::LinkClicked {
            if !is_blank(&url) {
                let _ = ev.send_event(UserEvent::OpenUrl(id, url));
            }
            return None;
        }
        if !action.is_user_gesture() {
            return None;
        }
        let view = webkit2gtk::WebView::with_related_view(page);
        if let Some(s) = WebViewExt::settings(page) {
            view.set_settings(&s);
        }
        linux_popups(&view, id, ev.clone());
        let win = gtk::Window::new(gtk::WindowType::Toplevel);
        let address = gtk::Label::new(None);
        address.set_ellipsize(gtk::pango::EllipsizeMode::End);
        address.set_margin(6);
        let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
        col.pack_start(&address, false, false, 0);
        col.pack_start(&view, true, true, 0);
        win.add(&col);
        view.connect_uri_notify(move |v| address.set_text(&v.uri().unwrap_or_default()));
        let w = win.clone();
        view.connect_title_notify(move |v| w.set_title(&v.title().unwrap_or_default()));
        let w = win.clone();
        view.connect_close(move |_| w.close());
        let ev = ev.clone();
        // WebKit reports the opener's own size when the page did not ask for one.
        let own = (page.allocated_width(), page.allocated_height());
        view.connect_ready_to_show(move |v| {
            let (w, h) = v.window_properties().map(|p| p.geometry()).map_or((0, 0), |g| (g.width(), g.height()));
            if w <= 0 || (w, h) == own {
                win.close();
                if !is_blank(&url) {
                    let _ = ev.send_event(UserEvent::OpenUrl(id, url.clone()));
                }
                return;
            }
            win.set_position(gtk::WindowPosition::Center);
            win.set_default_size(w.clamp(300, 1200), h.clamp(300, 1000));
            win.show_all();
        });
        Some(view.upcast())
    });
}

/// The user's home folder (USERPROFILE on Windows, HOME elsewhere).
fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from)
}

/// The big ad and tracker list (MIT licence): one "0.0.0.0 name" per line.
const BLOCKLIST_URL: &str = "https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts";

/// Download a text file. Empty when it fails. `url` must already be checked for quotes.
fn fetch_text(url: &str, secs: u32) -> String {
    // curl comes with Windows 10 and later, and starts far quicker than PowerShell.
    let quick = curl_get(url, false, secs);
    #[cfg(windows)]
    if quick.is_none() {
        return powershell_get(url, secs);
    }
    quick.unwrap_or_default()
}

#[cfg(windows)]
fn powershell_get(url: &str, secs: u32) -> String {
    {
        use std::os::windows::process::CommandExt;
        let script = format!(
            "$ProgressPreference='SilentlyContinue'; [Console]::OutputEncoding=[System.Text.Encoding]::UTF8; \
             try {{ $r = Invoke-WebRequest -UseBasicParsing -Uri '{url}' -TimeoutSec {secs} -MaximumRedirection 3 -UserAgent 'Mozilla/5.0 Bumpyerion'; \
             $c = $r.Content; if ($c -is [byte[]]) {{ $c = [System.Text.Encoding]::UTF8.GetString($c) }}; [Console]::Out.Write($c) }} catch {{ }}"
        );
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-EncodedCommand", store::ps_encoded(&script).as_str()])
            .creation_flags(0x0800_0000)
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).chars().take(8_000_000).collect())
            .unwrap_or_default()
    }
}

/// Download a file. `url` must already be checked for quotes.
fn fetch_file(url: &str, file: &std::path::Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let script = format!(
            "$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; Invoke-WebRequest -UseBasicParsing -Uri '{url}' -OutFile '{}' -TimeoutSec 600 -UserAgent 'Mozilla/5.0 Bumpyerion'",
            file.to_string_lossy().replace('\'', "''")
        );
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-EncodedCommand", store::ps_encoded(&script).as_str()])
            .creation_flags(0x0800_0000)
            .status()
            .map_or(false, |s| s.success())
    }
    #[cfg(not(windows))]
    std::process::Command::new("curl")
        .args(["-fsSL", "--max-time", "900", "--max-redirs", "5", "--proto", "=https,http", "-A", "Mozilla/5.0 Bumpyerion", "-o"])
        .arg(file)
        .arg("--")
        .arg(url)
        .status()
        .map_or(false, |s| s.success())
}

/// None when curl is missing or could not connect at all (PowerShell may still manage, for example
/// behind a company proxy). An error page or a timeout is an empty answer.
fn curl(secs: u32) -> std::process::Command {
    #[cfg(windows)]
    let mut c = {
        use std::os::windows::process::CommandExt;
        let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Windows"));
        let mut c = std::process::Command::new(root.join("System32").join("curl.exe"));
        c.creation_flags(0x0800_0000).arg("--ssl-revoke-best-effort");
        c
    };
    #[cfg(not(windows))]
    let mut c = std::process::Command::new("curl");
    c.args(["-fsSL", "--max-time", &secs.to_string(), "--max-redirs", "5", "--proto", "=https,http", "-A", "Mozilla/5.0 Bumpyerion"]);
    c
}

/// Save an address as a file (pictures). A failed one leaves nothing behind.
fn curl_file(url: &str, to: &std::path::Path) -> bool {
    let ok = curl(60).args(["--max-filesize", "100000000", "-o"]).arg(to).arg("--").arg(url).status().is_ok_and(|s| s.success());
    if !ok {
        let _ = std::fs::remove_file(to);
    }
    ok
}

fn curl_get(url: &str, head_only: bool, secs: u32) -> Option<String> {
    let mut c = curl(secs);
    if head_only {
        c.arg("-I");
    }
    c.arg("--").arg(url);
    let o = c.output().ok()?;
    if o.status.success() {
        return Some(String::from_utf8_lossy(&o.stdout).chars().take(8_000_000).collect());
    }
    matches!(o.status.code(), Some(22 | 28)).then(String::new)
}

/// Linux: save a rectangle of the screen as a PNG with whichever capture tool is installed.
#[cfg(not(windows))]
fn capture_region(x: i32, y: i32, w: i32, h: i32, file: &std::path::Path) -> bool {
    use std::process::Command;
    let f = file.to_string_lossy().to_string();
    let geo = format!("{w}x{h}+{x}+{y}");
    let tries: Vec<(&str, Vec<String>)> = vec![
        ("import", vec!["-window".into(), "root".into(), "-crop".into(), geo.clone(), "+repage".into(), f.clone()]),
        ("maim", vec!["-g".into(), geo.clone(), f.clone()]),
        ("scrot", vec!["-a".into(), format!("{x},{y},{w},{h}"), "-o".into(), f.clone()]),
    ];
    for (tool, args) in tries {
        if Command::new(tool).args(&args).status().map(|s| s.success()).unwrap_or(false) && file.is_file() {
            return true;
        }
    }
    false
}

/// Open an https URL in the user's default browser.
fn open_in_default_browser(url: &str) {
    if !url.starts_with("https://") || url.contains(char::is_whitespace) {
        return;
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(url).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

/// Open a file with its default app (callers must have vetted the path).
/// A small picture for each file: the picture itself, or (Windows) the icon Windows shows for it.
fn file_pics(files: &[(u32, PathBuf)]) -> serde_json::Map<String, Value> {
    let mut out = serde_json::Map::new();
    let mut rest = Vec::new();
    for (id, p) in files {
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let kind = match ext.as_str() {
            "png" => "png",
            "jpg" | "jpeg" => "jpeg",
            "gif" => "gif",
            "webp" => "webp",
            "bmp" => "bmp",
            _ => {
                rest.push((*id, p.clone()));
                continue;
            }
        };
        if let Some(b) = std::fs::metadata(p).ok().filter(|m| m.len() < 12_000_000).and_then(|_| std::fs::read(p).ok()) {
            out.insert(id.to_string(), format!("data:image/{kind};base64,{}", store::b64_encode(&b)).into());
        }
    }
    #[cfg(windows)]
    if !rest.is_empty() {
        use std::os::windows::process::CommandExt;
        // Names can hold anything, so they travel as base64.
        let names: Vec<String> = rest.iter().map(|(id, p)| format!("'{id}|{}'", store::b64_encode(p.to_string_lossy().as_bytes()))).collect();
        let script = format!(
            "$ProgressPreference='SilentlyContinue'; Add-Type -AssemblyName System.Drawing; foreach ($x in {}) {{ $a = $x.Split('|'); try {{ \
             $i = [System.Drawing.Icon]::ExtractAssociatedIcon([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($a[1]))); $m = New-Object IO.MemoryStream; \
             $i.ToBitmap().Save($m, [System.Drawing.Imaging.ImageFormat]::Png); [Console]::Out.WriteLine($a[0] + '|' + [Convert]::ToBase64String($m.ToArray())) }} catch {{ }} }}",
            names.join(",")
        );
        let encoded = store::ps_encoded(&script);
        if let Ok(o) = std::process::Command::new("powershell").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-EncodedCommand", encoded.as_str()]).creation_flags(0x0800_0000).output() {
            for (id, b) in String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.trim().split_once('|')) {
                if id.parse::<u32>().is_ok() && !b.is_empty() && b.bytes().all(|c| c.is_ascii_alphanumeric() || b"+/=".contains(&c)) {
                    out.insert(id.to_string(), format!("data:image/png;base64,{b}").into());
                }
            }
        }
    }
    let _ = rest;
    out
}

/// To the Recycle Bin, so it can come back.
#[cfg(windows)]
fn to_trash(path: &std::path::Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    #[repr(C)]
    struct Op {
        hwnd: isize,
        what: u32,
        from: *const u16,
        to: *const u16,
        flags: u16,
        aborted: i32,
        map: isize,
        title: *const u16,
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHFileOperationW(op: *mut Op) -> i32;
    }
    let from: Vec<u16> = path.as_os_str().encode_wide().chain([0, 0]).collect();
    // 3: delete. Undo possible, no questions, no windows.
    let mut op = Op { hwnd: 0, what: 3, from: from.as_ptr(), to: std::ptr::null(), flags: 0x40 | 0x10 | 0x4 | 0x400, aborted: 0, map: 0, title: std::ptr::null() };
    unsafe { SHFileOperationW(&mut op) == 0 && op.aborted == 0 }
}

#[cfg(not(windows))]
fn to_trash(path: &std::path::Path) -> bool {
    std::process::Command::new("gio").arg("trash").arg("--").arg(path).status().is_ok_and(|s| s.success())
}

fn launch_path(path: &std::path::Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

/// Asks the mouse itself, not our window, if the button is still down.
#[cfg(windows)]
#[windows_core::implement(windows::Win32::System::Ole::IDropSource)]
struct Dragging;

#[cfg(windows)]
impl windows::Win32::System::Ole::IDropSource_Impl for Dragging_Impl {
    fn QueryContinueDrag(&self, esc: windows_core::BOOL, _keys: windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS) -> windows_core::HRESULT {
        use windows::Win32::{Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, S_OK}, UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON}};
        // SAFETY: a plain question.
        let down = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } < 0;
        if esc.as_bool() { DRAGDROP_S_CANCEL } else if down { S_OK } else { DRAGDROP_S_DROP }
    }

    fn GiveFeedback(&self, _: windows::Win32::System::Ole::DROPEFFECT) -> windows_core::HRESULT {
        windows::Win32::Foundation::DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Drag a file out of the window, as if from its folder. The mouse button went down in the web engine's window, which is
/// another program, so our own window doesn't know about it (see `Dragging`).
#[cfg(windows)]
fn drag_file(window: &Window, path: &std::path::Path) {
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::{
        Foundation::HWND,
        System::{Com::IDataObject, Ole::{IDropSource, DROPEFFECT_COPY}},
        UI::Shell::{BHID_DataObject, IShellItem, SHCreateItemFromParsingName, SHDoDragDrop},
    };
    let name = windows_core::HSTRING::from(path.as_os_str());
    // SAFETY: normal shell calls on the window's own thread.
    unsafe {
        let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&name, None) else { return };
        let Ok(data) = item.BindToHandler::<_, IDataObject>(None, &BHID_DataObject) else { return };
        let source: IDropSource = Dragging.into();
        let _ = SHDoDragDrop(Some(HWND(window.hwnd() as _)), &data, &source, DROPEFFECT_COPY);
    }
}

#[cfg(not(windows))]
fn drag_file(_window: &Window, _path: &std::path::Path) {}

/// Show a file in File Explorer with it selected.
fn reveal_path(path: &std::path::Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn();
    }
    #[cfg(not(windows))]
    {
        if let Some(dir) = path.parent() {
            let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
        }
    }
}

/// A data URL/about page reported by the webview is not a real navigation.
/// Only plain https feed addresses on public hosts (no IPs, localhost or local names).
fn feed_url_ok(u: &str) -> bool {
    let Some(rest) = u.strip_prefix("https://") else { return false };
    if u.len() > 500 || !u.chars().all(|c| c.is_ascii_alphanumeric() || "-._~:/?#[]@!&()*+,;=%".contains(c)) {
        return false;
    }
    let host = rest.split(|c| c == '/' || c == '?' || c == '#').next().unwrap_or("");
    if host.is_empty() || host.contains('@') || host.contains(':') || host.contains('[') {
        return false;
    }
    let h = host.to_ascii_lowercase();
    if h == "localhost" || h.ends_with(".local") || h.ends_with(".internal") || h.ends_with(".lan") || h.ends_with(".home") || !h.contains('.') {
        return false;
    }
    if h.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return false;
    }
    true
}

fn is_real_url(u: &str) -> bool {
    u.starts_with("http://") || u.starts_with("https://")
}

/// Turn a command-line argument into something Bumpyerion can open (web address or local page).
fn arg_to_url(a: &str) -> Option<String> {
    let l = a.to_ascii_lowercase();
    if l.starts_with("http://") || l.starts_with("https://") {
        return Some(a.to_string());
    }
    let p = std::path::Path::new(a);
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if p.is_file() && ["html", "htm", "xhtml", "svg", "pdf", "txt"].contains(&ext.as_str()) {
        let full = p.canonicalize().ok()?;
        let s = full.to_string_lossy().replace("\\\\?\\", "").replace('\\', "/");
        let s = s.replace('%', "%25").replace(' ', "%20").replace('#', "%23").replace('?', "%3F");
        return Some(format!("file:///{}", s.trim_start_matches('/')));
    }
    None
}

const IPC_PORT: u16 = 47931;

/// If Bumpyerion is already running, hand it the link and return true (this launch then exits).
/// Holding the port means nobody else runs. Asking it first is quick; Windows takes long to say that nobody answers.
fn forward_to_running(url: &str, alone: bool) -> bool {
    use std::io::{BufRead, BufReader, Write};
    if alone {
        return false;
    }
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], IPC_PORT));
    let Ok(mut c) = std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)) else { return false };
    let _ = c.set_read_timeout(Some(Duration::from_millis(1500)));
    if c.write_all(format!("FERROX-OPEN {url}\n").as_bytes()).is_err() {
        return false;
    }
    let mut line = String::new();
    let _ = BufReader::new(c).read_line(&mut line);
    line.trim() == "FERROX-OK"
}

/// Listen for links from later launches (loopback only; one line, web addresses only).
fn listen_for_links(l: std::net::TcpListener, events: Events) {
    use std::io::{BufRead, BufReader, Read, Write};
    std::thread::spawn(move || {
        for conn in l.incoming().flatten() {
            let mut conn = conn;
            let _ = conn.set_read_timeout(Some(Duration::from_millis(1000)));
            let mut line = String::new();
            let Ok(c2) = conn.try_clone() else { continue };
            let mut r = BufReader::new(c2.take(4096));
            if r.read_line(&mut line).is_ok() {
                if let Some(rest) = line.trim().strip_prefix("FERROX-OPEN") {
                    let rest = rest.trim();
                    let okurl = rest.is_empty() || ["http://", "https://", "file:///"].iter().any(|p| rest.to_ascii_lowercase().starts_with(p));
                    if okurl {
                        let _ = events.send_event(UserEvent::External(rest.to_string()));
                        let _ = conn.write_all(b"FERROX-OK\n");
                    }
                }
            }
        }
    });
}

/// Linux: menus, panels and tabs are X11 windows of their own. GTK sometimes still asks about one that
/// just closed, and its answer to such an error is to end the whole program. Those errors are harmless,
/// so note them and carry on. (GTK puts its own handler back while it expects an error itself.)
#[cfg(target_os = "linux")]
fn survive_x_errors() {
    use x11_dl::xlib;
    unsafe extern "C" fn on_error(_d: *mut xlib::Display, e: *mut xlib::XErrorEvent) -> std::os::raw::c_int {
        static SEEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if !e.is_null() && SEEN.fetch_add(1, Ordering::Relaxed) < 5 {
            let t = format!("Ignored X11 error {} (request {}.{})", (*e).error_code, (*e).request_code, (*e).minor_code);
            eprintln!("Bumpyerion: {t}");
            problems::log(&t);
        }
        0
    }
    if let Ok(x) = xlib::Xlib::open() {
        unsafe { (x.XSetErrorHandler)(Some(on_error)) };
    }
}

/// Window and taskbar icon in the theme's colours. (Shortcuts keep the icon inside the exe.)
fn set_icon(window: &Window, look: Option<&control::Look>) {
    let rgba = control::themed_icon(include_bytes!("../assets/ferrox-64.rgba"), 64, look);
    if let Ok(icon) = tao::window::Icon::from_rgba(rgba, 64, 64) {
        #[cfg(windows)]
        {
            use tao::platform::windows::WindowExtWindows;
            window.set_taskbar_icon(Some(icon.clone()));
        }
        window.set_window_icon(Some(icon));
    }
}

/// All views share one browser process on Windows, so all of them must agree on extensions.
fn new_view<'a>(ext: bool) -> WebViewBuilder<'a> {
    let b = WebViewBuilder::new();
    #[cfg(windows)]
    {
        use wry::WebViewBuilderExtWindows;
        return b.with_browser_extensions_enabled(ext);
    }
    #[cfg(not(windows))]
    {
        let _ = ext;
        b
    }
}

/// The toolbar, tabs and sidebar of a window.
fn build_chrome(window: &Window, ext: bool, proxy_port: u16, events: Events) -> wry::Result<WebView> {
    let size = window.inner_size().to_logical::<f64>(window.scale_factor());
    let b = new_view(ext);
    #[cfg(windows)]
    let b = {
        use wry::WebViewBuilderExtWindows;
        if ext { b.with_extensions_path(store::config_dir().join("extensions")) } else { b }
    };
    b.with_bounds(Rect { position: LogicalPosition::new(0.0, 0.0).into(), size: WLogicalSize::new(size.width, size.height).into() })
        // Same proxy config as the tabs, so WebView2 can share one browser process.
        .with_proxy_config(ProxyConfig::Http(ProxyEndpoint { host: "127.0.0.1".into(), port: proxy_port.to_string() }))
        .with_background_color((20, 20, 28, 255))
        .with_html(ui_html())
        .with_ipc_handler(move |req| {
            let _ = events.send_event(UserEvent::Ipc(req.body().to_string()));
        })
        .build_as_child(window)
}

/// Where a window goes so that its first tab is under the mouse.
fn place_for(at: (i32, i32), scale: f64) -> tao::dpi::PhysicalPosition<i32> {
    tao::dpi::PhysicalPosition::new(at.0 - (130.0 * scale) as i32, (at.1 - (45.0 * scale) as i32).max(0))
}

/// All screens as (x, y, width, height).
fn screens(list: impl Iterator<Item = tao::monitor::MonitorHandle>) -> Vec<(i32, i32, i32, i32)> {
    list.map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32)).collect()
}

/// A window that opens where it was last time.
fn at_place(b: WindowBuilder, p: store::Place) -> WindowBuilder {
    b.with_position(tao::dpi::PhysicalPosition::new(p.x, p.y)).with_inner_size(tao::dpi::PhysicalSize::new(p.w, p.h)).with_maximized(p.max)
}

/// The half of the screen to fill when tabs are dropped at its left or right edge.
fn snap_at(at: (i32, i32), (x, y, w, h): (i32, i32, i32, i32)) -> Option<(i32, i32, i32, i32)> {
    if at.0 <= x + 6 {
        Some((x, y, w / 2, h))
    } else if at.0 >= x + w - 7 {
        Some((x + w / 2, y, w - w / 2, h))
    } else {
        None
    }
}

/// Make a window, frame included, fill a part of the screen.
fn fill(window: &Window, (x, y, w, h): (i32, i32, i32, i32)) {
    window.set_maximized(false);
    let (o, i) = (window.outer_size(), window.inner_size());
    // A window that was just made can still report sizes that don't belong together.
    let (fw, fh) = (o.width.saturating_sub(i.width), o.height.saturating_sub(i.height));
    let (fw, fh) = if fw > 60 || fh > 120 { (0, 0) } else { (fw, fh) };
    window.set_inner_size(tao::dpi::PhysicalSize::new((w as u32).saturating_sub(fw).max(300), (h as u32).saturating_sub(fh).max(200)));
    window.set_outer_position(tao::dpi::PhysicalPosition::new(x, y));
}

/// The screen at this point without the taskbar (x, y, width, height).
#[cfg(windows)]
fn work_area(at: (i32, i32)) -> Option<(i32, i32, i32, i32)> {
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Point(i32, i32);
    #[repr(C)]
    struct Info {
        size: u32,
        monitor: [i32; 4],
        work: [i32; 4],
        flags: u32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn MonitorFromPoint(p: Point, flags: u32) -> isize;
        fn GetMonitorInfoW(m: isize, i: *mut Info) -> i32;
    }
    let mut i = Info { size: 40, monitor: [0; 4], work: [0; 4], flags: 0 };
    let ok = unsafe { GetMonitorInfoW(MonitorFromPoint(Point(at.0, at.1), 2), &mut i) != 0 };
    ok.then(|| (i.work[0], i.work[1], i.work[2] - i.work[0], i.work[3] - i.work[1]))
}

#[cfg(target_os = "linux")]
fn work_area(at: (i32, i32)) -> Option<(i32, i32, i32, i32)> {
    use gtk::prelude::*;
    let d = gtk::gdk::Display::default()?;
    let s = d.primary_monitor().map_or(1, |m| m.scale_factor()).max(1);
    let r = d.monitor_at_point(at.0 / s, at.1 / s)?.workarea();
    Some((r.x() * s, r.y() * s, r.width() * s, r.height() * s))
}

#[cfg(not(any(windows, target_os = "linux")))]
fn work_area(_at: (i32, i32)) -> Option<(i32, i32, i32, i32)> {
    None
}

/// Move a live page to another window. False: it has to be loaded again there.
#[cfg(windows)]
fn move_view(v: &WebView, to: &Window) -> bool {
    use tao::platform::windows::WindowExtWindows;
    use wry::WebViewExtWindows;
    v.reparent(to.hwnd() as isize).is_ok()
}

#[cfg(not(windows))]
fn move_view(_v: &WebView, _to: &Window) -> bool {
    false
}

/// How long the start took so far, in steps.
static STEPS: std::sync::Mutex<Vec<(&str, u128)>> = std::sync::Mutex::new(Vec::new());
static BEGIN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

fn step(name: &'static str) {
    let ms = BEGIN.get_or_init(Instant::now).elapsed().as_millis();
    if let Ok(mut s) = STEPS.lock() {
        if !s.iter().any(|x| x.0 == name) {
            s.push((name, ms));
            eprintln!("step {name} {ms}");
        }
    }
}

fn main() -> wry::Result<()> {
    step("main");
    // The updater runs this to see whether a new version starts on this computer.
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("Ferrox {}", full_version()); // versions before v0.2.0.28 look for this name before they install an update
        return Ok(());
    }
    // The web engine names its folder after the program. It keeps the old name, or every login would be gone.
    #[cfg(windows)]
    if let (None, Ok(exe)) = (std::env::var_os("WEBVIEW2_USER_DATA_FOLDER"), std::env::current_exe()) {
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", exe.with_file_name("ferrox.exe.WebView2"));
    }
    // The name other programs see.
    #[cfg(target_os = "linux")]
    {
        gtk::glib::set_prgname(Some("bumpyerion"));
        gtk::glib::set_application_name("Bumpyerion");
    }
    // Linux: child webviews need X11 (XWayland works on Wayland desktops), and the DMA-BUF renderer
    // is a common cause of blank windows on some graphics drivers.
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("GDK_BACKEND").is_none() {
            std::env::set_var("GDK_BACKEND", "x11");
        }
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
    }
    // Opened from another program (default browser) or double-clicked while already running?
    let launch_url = std::env::args().skip(1).find_map(|a| arg_to_url(&a)).unwrap_or_default();
    let port = std::net::TcpListener::bind(("127.0.0.1", IPC_PORT)).ok();
    if forward_to_running(&launch_url, port.is_some()) {
        return Ok(());
    }
    step("alone");
    #[cfg(target_os = "linux")]
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        update::new_name(&home.join(".local/share"), gtk::glib::user_special_dir(gtk::glib::UserDirectory::Desktop).as_deref());
    }
    store::apply_restore();
    let crashed = problems::start();
    let first_run = !store::config_dir().join("settings.json").exists();
    let mut settings = Settings::load();
    if first_run {
        settings.seen_rev = seen_number(); // "What's new" is for people who update
    }
    let news_from = settings.seen_rev.min(seen_number());
    settings.seen_rev = seen_number();
    // Extensions can break the web engine. If the last start with them never finished, turn them off.
    let ext_mark = store::config_dir().join("extensions-starting");
    if ext_mark.exists() {
        settings.extensions = false;
        settings.save();
        let _ = std::fs::remove_file(&ext_mark);
    }
    let mut ext = cfg!(windows) && settings.extensions;
    if ext {
        let _ = std::fs::create_dir_all(store::config_dir().join("extensions"));
        let _ = std::fs::write(&ext_mark, "");
    }
    if settings.update_repo.trim().is_empty() {
        settings.update_repo = default_update_repo();
    }
    settings.set_cat.clear();
    settings.roll_ai_day(store::now_secs());

    // Start the filtering/throttling proxy before any webview exists.
    let proxy_state = ProxyState::new(settings.adblock, settings.net_limit_kbps);
    let proxy_port = proxy::start(proxy_state.clone()).expect("failed to start local proxy");

    step("settings");
    let event_loop = EventLoopBuilder::<(u32, UserEvent)>::with_user_event().build();
    let placed = store::load_json::<Session>("session.json").place.filter(|p| p.on_screen(&screens(event_loop.available_monitors())));
    let window = WindowBuilder::new()
        .with_title("Bumpyerion")
        .with_inner_size(LogicalSize::new(1280.0, 820.0))
        .with_min_inner_size(LogicalSize::new(640.0, 400.0));
    let window = placed.map_or(window.clone(), |p| at_place(window, p)).build(&event_loop).expect("failed to create window");

    set_icon(&window, settings.look.as_ref());
    #[cfg(target_os = "linux")]
    survive_x_errors();

    let events = Events { proxy: event_loop.create_proxy(), win: 0 };
    // The older one may have closed only just now (after an update).
    if let Some(l) = port.or_else(|| std::net::TcpListener::bind(("127.0.0.1", IPC_PORT)).ok()) {
        listen_for_links(l, events.clone());
    }

    step("window");
    let own = Events { win: 1, ..events.clone() };
    let chrome = build_chrome(&window, ext, proxy_port, own.clone()).or_else(|e| {
        if !ext {
            return Err(e);
        }
        ext = false;
        build_chrome(&window, false, proxy_port, own.clone())
    })?;

    step("toolbar made");
    #[cfg(windows)]
    fgwatch::spawn(events.clone());

    // 1 Hz tick for stats / limiter.
    {
        let tick = events.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(1));
            if tick.send_event(UserEvent::Tick).is_err() {
                break;
            }
        });
    }

    // Can Windows Hello unlock the passwords? Asked once, later: nobody waits for it.
    if cfg!(windows) {
        let ev = events.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(2));
            let _ = ev.send_event(UserEvent::Hello(hello::Reply::Can(hello::supported())));
        });
    }

    // Watch for games. On Linux only Steam's.
    if cfg!(windows) || steam::root().is_some() {
        let ev = events.clone();
        std::thread::spawn(move || {
            let (mut last, mut watch) = ((0, String::new()), games::Watch::default());
            loop {
                let now = watch.now();
                if now != last {
                    last = now.clone();
                    if ev.send_event(UserEvent::GameRunning(now)).is_err() {
                        break;
                    }
                }
                std::thread::sleep(Duration::from_secs(4));
            }
        });
    }

    if settings.clear_on_exit {
        // Wipe cookies and cache now, before any site loads (history and session were
        // already cleared on exit). The chrome view shares the browsing profile.
        let _ = chrome.clear_all_browsing_data();
        store::save_json("history.json", &Vec::<HistoryItem>::new());
        store::save_json("session.json", &Session::default());
    }
    let flags = Arc::new(privacy::Flags::default());
    sync_flags(&flags, &settings);
    let vault = Vault::open(store::config_dir().join("vault.json"));
    let locked = settings.app_lock && vault.exists();

    let session: Session = store::load_json("session.json");
    let music_on = Arc::new(AtomicBool::new(settings.music));
    #[cfg(windows)]
    let (music_todo, todo) = std::sync::mpsc::channel();
    #[cfg(windows)]
    {
        let ev = events.clone();
        music::spawn(music_on.clone(), todo, move |l| ev.send_event(UserEvent::Songs(l)).is_ok());
    }
    let mut app = App {
        box_h: 200.0,
        menu_quiet: false,
        ext,
        window,
        chrome,
        proxy_port,
        proxy: proxy_state,
        events: own,
        settings,
        monitor: Monitor::new(),
        stats: Stats::default(),
        tabs: Vec::new(),
        active: None,
        next_id: 1,
        panel_open: false,
        limiter_cooldown: 0,
        status: String::new(),
        status_ttl: 0,
        ticks: 0,
        bookmarks: store::load_json("bookmarks.json"),
        history: store::load_json("history.json"),
        history_dirty: false,
        reading: store::load_json("reading.json"),
        focused: String::new(),
        downloads: store::load_json::<Vec<OldDownload>>("downloads.json").into_iter().zip(1..).map(|(d, id)| d.back(id)).collect(),
        dl_gone: Vec::new(),
        parked: Vec::new(),
        next_download_id: 1000, // the ones of last time come before
        saved_session: session.clone(),
        last_tab_shortcut: Instant::now(),
        bg_opens: Vec::new(),
        tab_opened: None,
        page_clicked: None,
        dead_boxes: Vec::new(),
        hello_on: cfg!(windows) && hello::file().exists(),
        hello_can: false,
        hello_busy: false,
        side_in: false,
        settle: false,
        menu_up: false,
        menu_seq: 0,
        wish_busy: false,
        ctx_page: 0,
        pic_want: None,
        pic_copy: false,
        corner_token: vault::random_token(),
        type_key: vault::random_token(),
        words: typing::Words::new(store::load_json("words.json")),
        checker: None,
        away: false,
        hold: false,
        place: placed,
        upd_look: None,
        upd_time: 0,
        upd_fail: None,
        auto: Default::default(),
        #[cfg(target_os = "linux")]
        ad_rules: None,
        slept: HashMap::new(),
        backs: HashMap::new(),
        icons: store::load_json("icons.json"),
        icons_new: false,
        showing: None,
        coming: false,
        page_seq: 0,
        gone: None,
        bad: HashMap::new(),
        plain_try: HashMap::new(),
        saved_at: Instant::now(),
        pip_loud: false,
        upd: update::ready(&full_version()).map(|r| update::Status::new("ready", &r.version, "")).unwrap_or_default(),
        upd_restart: false,
        toast_view: None,
        toast_for: String::new(),
        toast_act: None,
        toast_kind: "",
        notes: {
            let mut n = Vec::new();
            if crashed {
                n.push(alerts::Note { title: "Bumpyerion crashed last time".into(), text: "Settings > Updates can make a problem report.".into(), go: "Open Settings", no: "Later", act: alerts::Go::Settings, kind: "" });
            }
            if news_from < seen_number() {
                n.push(alerts::Note { title: format!("Updated to v{}", full_version()), text: "Bumpyerion has something new for you.".into(), go: "See what's new", no: "Close", act: alerts::Go::WhatsNew, kind: "new" });
            }
            n
        },
        news_from,
        tour: first_run,
        alerts: store::load_json("alerts.json"),
        games: Vec::new(),
        game: None,
        stepped: Vec::new(),
        qr: Value::Null,
        block_want: None,
        block_last: None,
        menu_at: None,
        vault,
        pending: None,
        maybe: None,
        first_step: None,
        pw_never: store::load_json("pw_never.json"),
        flags,
        side: None,
        leaving: None,
        kept: Vec::new(),
        workspaces: store::load_json("workspaces.json"),
        habits: store::load_json("habits.json"),
        habit_hosts: std::collections::HashMap::new(),
        habit_last: Instant::now(),
        habit_dirty: false,
        tz_min: 0,
        menu_view: None,
        sub_view: None,
        pops: Default::default(),
        sub_at: (0.0, 200.0),
        shot_view: None,
        panel_view: None,
        corner_cfg: std::fs::read_to_string(store::config_dir().join("corner.json")).unwrap_or_default(),
        feed_cache: std::collections::HashMap::new(),
        feeds_busy: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        panel_name: String::new(),
        panel_local: false,
        head_view: None,
        low: None,
        low_head: None,
        cinema: None,
        flipped: false,
        head_vars: Value::Null,
        scripts: store::load_json("userscripts.json"),
        mru: Vec::new(),
        cyc: None,
        cycling: false,
        side_seq: 0,
        locked,
        closed: Vec::new(),
        split: None,
        wid: 1,
        others: Vec::new(),
        next_wid: 2,
        front: 1,
        want: Vec::new(),
        ghost: None,
        ghost_want: None,
        playing: None,
        play: store::load_json("play.json"),
        nudge: None,
        pip_tab: None,
        music_tabs: HashMap::new(),
        music_apps: Vec::new(),
        music_on: music_on.clone(),
        #[cfg(windows)]
        music_todo,
        thumbs: HashSet::new(),
        nudge_view: None,
        drop_on: 0,
        closing: Vec::new(),
        stale: std::cell::Cell::new(false),
    };
    step("files");
    app.sync_allow();
    app.load_blocklist(false);
    #[cfg(target_os = "linux")]
    if app.settings.big_blocklist {
        ads::rules::prepare(None, app.events.clone());
    }
    if app.locked {
        // Nothing is loaded until the vault's master password is entered.
        app.push_state();
    } else if app.settings.restore_tabs && !session.tabs.is_empty() {
        app.restore(&session);
    } else {
        app.new_tab("");
    }

    step("tab made");
    if !launch_url.is_empty() {
        let _ = app.events.send_event(UserEvent::External(launch_url.clone()));
    }
    let mut pip: Option<pip::Pip> = None;
    event_loop.run(move |event, target, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. }
                if pip.as_ref().map_or(false, |p| p.win.id() == window_id) =>
            {
                app.pip_end(pip.take(), false);
            }
            Event::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. } => {
                let Some(w) = app.window_by_id(window_id) else { return };
                if app.others.is_empty() {
                    app.shutdown();
                    app.finish_update(false);
                    *control_flow = ControlFlow::Exit;
                } else {
                    app.close_window(w);
                    app.settle(target);
                    app.each_window(|a| a.push_state()); // its tabs are in the "Recent tabs" of the others
                }
            }
            Event::WindowEvent { window_id, event: WindowEvent::Focused(true), .. } => {
                if let Some(w) = app.window_by_id(window_id) {
                    app.front = w;
                    app.enter(w);
                    app.focused.clear(); // the keyboard was in another window
                    #[cfg(target_os = "linux")]
                    if let Some(id) = app.active.filter(|_| !app.others.is_empty()) {
                        app.focus_view(&format!("t{id}"));
                    }
                }
            }
            Event::WindowEvent { window_id, event: WindowEvent::Moved(_), .. } => {
                if app.window_by_id(window_id).map_or(false, |w| app.enter(w)) {
                    app.tell_moved();
                }
            }
            Event::WindowEvent { window_id, event: WindowEvent::Resized(_), .. }
            | Event::WindowEvent { window_id, event: WindowEvent::ScaleFactorChanged { .. }, .. } => {
                if app.window_by_id(window_id).map_or(false, |w| app.enter(w)) {
                    app.relayout();
                    app.tell_moved();
                    if let Some(v) = app.cinema_view() {
                        // Growing the window takes the keyboard away from the page: Esc and space must work.
                        let _ = v.focus();
                        #[cfg(target_os = "linux")]
                        focus_webview(v);
                    }
                }
            }
            Event::UserEvent((from, ue)) => {
                // Work on the window it belongs to: where the page is now, else where it was sent from.
                let to = ue.page().and_then(|p| app.window_of(p)).unwrap_or(from);
                if !app.enter(to) {
                    if ue.from_ui() {
                        return;
                    }
                    let front = app.front;
                    app.enter(front);
                }
                match ue {
                UserEvent::Ipc(raw) => app.on_ipc(&raw),
                UserEvent::SubMsg(raw) => app.on_sub_msg(&raw),
                UserEvent::Songs(l) => {
                    app.music_apps = l;
                    app.push_music();
                }
                UserEvent::Thumb(id, data) => {
                    let _ = app.chrome.evaluate_script(&format!("window.ferrox && window.ferrox.thumb({id}, {})", Value::from(data)));
                }
                UserEvent::ThumbSoon(id) => {
                    if app.active == Some(id) && app.thumbs.insert(id) {
                        app.thumb_take();
                    }
                }
                UserEvent::PopMsg(n, raw) => app.on_pop_msg(n, &raw),
                UserEvent::MenuMsg(raw) => app.on_menu_msg(&raw),
                UserEvent::HeadMsg(raw, lower) => {
                    // The lower panel may have moved up since its header was made.
                    if lower && app.low.is_some() { app.with_low(|a| a.on_head_msg(&raw)) } else { app.on_head_msg(&raw) }
                }
                // Clicking another app closes an unlocked panel.
                UserEvent::FgBlur => {
                    app.away = true;
                    app.each_window(|a| {
                        a.close_unpinned_panel();
                        a.update_hold();
                    });
                }
                // Coming back: re-send the state so every view agrees on what is open.
                UserEvent::FgBack => {
                    app.away = false;
                    // Coming back after a while: look for a new version right away.
                    if app.settings.update_mode != "off" && app.game.is_none() && app.upd_look.is_some_and(|t| t.elapsed() > Duration::from_secs(180)) {
                        app.update_check(false, false);
                    }
                    app.each_window(|a| {
                        a.resync_after_focus();
                        a.update_hold();
                    });
                }
                UserEvent::Blocklist(ok, asked) => {
                    if asked {
                        app.set_status(if ok { "Ad lists updated" } else { "Couldn't download the ad lists. The old ones are still in use" });
                    }
                    app.push_state();
                }
                UserEvent::CornerFeed(id, key, text) => {
                    // The key may carry the url after a \u{1} (fresh downloads) so the result can be cached.
                    let (key, url) = match key.split_once('\u{1}') {
                        Some((k, u)) => (k.to_string(), Some(u.to_string())),
                        None => (key, None),
                    };
                    if let Some(u) = url {
                        if !text.is_empty() {
                            app.feed_cache.insert(u, (Instant::now(), text.clone()));
                            if app.feed_cache.len() > 60 {
                                app.feed_cache.clear();
                            }
                        }
                    }
                    if app.is_corner(id) {
                        if let Some(v) = app.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) {
                            let _ = v.evaluate_script(&format!("window.__feed && window.__feed({}, {})", Value::from(key), Value::from(text)));
                        }
                    }
                }
                UserEvent::ShotMsg(raw) => app.on_shot_msg(&raw),
                UserEvent::AreaShot(path, ok) => {
                    if ok {
                        app.open_shot_overlay(&path);
                    } else {
                        app.set_status("The screenshot failed");
                        app.push_state();
                    }
                }
                UserEvent::Pip(id, raw) => {
                    if pip.is_some() {
                        app.pip_end(pip.take(), false); // the same button closes it
                    } else if let Ok(m) = serde_json::from_str::<Value>(&raw) {
                        pip = app.pip_start(target, id, &m);
                    }
                }
                UserEvent::PipMsg(raw) => {
                    let (Some(p), Ok(m)) = (&mut pip, serde_json::from_str::<Value>(&raw)) else { return };
                    let mut place = None;
                    match m["k"].as_str() {
                        Some("pip_close") => app.pip_end(pip.take(), false),
                        Some("pip_tab") => app.pip_end(pip.take(), true),
                        Some("pip_at") => p.at = (m["t"].as_f64().unwrap_or(-1.0), m["play"] == true),
                        Some("pip_ratio") => place = p.shape(m["r"].as_f64().unwrap_or(0.0), work_area),
                        // Already let go: the window would stick to the mouse.
                        Some(k @ ("pip_drag" | "pip_size")) if pip::held() => {
                            if k == "pip_drag" { p.drag() } else { p.resize(m["d"].as_str().unwrap_or("")) }
                            // Windows does not say when it is over. Linux: the page sees the mouse again.
                            #[cfg(windows)]
                            {
                                let ev = app.events.clone();
                                std::thread::spawn(move || {
                                    while pip::held() { std::thread::sleep(Duration::from_millis(30)); }
                                    std::thread::sleep(Duration::from_millis(60));
                                    let _ = ev.send_event(UserEvent::PipMsg(r#"{"k":"pip_drop"}"#.into()));
                                });
                            }
                        }
                        Some("pip_drop") if cfg!(not(windows)) || !pip::held() => place = p.drop(work_area),
                        Some("pip_opacity") => {
                            if let Some(o) = m["v"].as_f64().filter(|o| o.is_finite()) {
                                app.settings.pip_opacity = (o.clamp(0.3, 1.0) * 100.0).round() / 100.0;
                                app.settings.save();
                                p.see_through(o);
                            }
                        }
                        _ => {}
                    }
                    if place.is_some() && place != app.settings.pip_place {
                        app.settings.pip_place = place;
                        app.settings.save();
                    }
                }
                UserEvent::TabMsg(id, raw) => app.on_tab_msg(id, &raw),
                UserEvent::DlPics(v) => app.ui_eval(&format!("window.ferrox && window.ferrox.dlPics({v})")),
                UserEvent::PageReady(seq) => app.page_ready(seq),
                UserEvent::Icon(id, src) => app.got_icon(id, src),
                UserEvent::Checked(id, n, found) => {
                    let list = app.words.sift(found);
                    app.run_in_page(id, &format!("window.__bumpType && window.__bumpType('g', {n}, {list})"));
                }
                UserEvent::WebSuggest(q, list) => {
                    let _ = app.chrome.evaluate_script(&format!("window.ferrox && window.ferrox.gotWeb({}, {}, {})", serde_json::json!(q), Value::Array(list), serde_json::json!(app.words.finish(&q))));
                }
                UserEvent::Title(id, title) if is_side(id) => {
                    if let Some(sp) = app.side_by_id_mut(id) {
                        sp.title = title;
                    }
                    app.push_state();
                }
                UserEvent::Url(id, url) if is_side(id) => {
                    if let Some(s) = app.side_by_id(id) {
                        let same = store::host_of(&url).is_some_and(|h| Some(h) == store::host_of(&s.site));
                        // Another site, another colour.
                        let _ = s.view.set_background_color(app.backs.get(&s.site).copied().filter(|_| same).unwrap_or((255, 255, 255, 255)));
                    }
                    app.page_moved(id); // before the address changes: the login belongs to the old one
                    if is_real_url(&url) {
                        if let Some(sp) = app.side_by_id_mut(id) {
                            sp.url = url;
                        }
                        app.push_state();
                    }
                }
                UserEvent::Loaded(id, _) if is_side(id) => {
                    let back = BACK_JS.replace("KIND", "back");
                    // Again later: pages like Messenger are white first and dark once their script runs.
                    app.run_in_page(id, &format!("{back};setTimeout(function(){{{back}}},3000)"));
                    if app.leaving.is_some() && app.side.as_ref().is_some_and(|s| s.id == id) {
                        app.side_loaded();
                    }
                }
                UserEvent::SideReady(seq, drawn) => {
                    if app.side_seq == seq {
                        if drawn { app.side_left() } else { app.side_loaded() }
                    }
                }
                UserEvent::Loaded(id, _) if { step("page loaded"); if let Some(t) = app.tabs.iter_mut().find(|t| t.id == id) { t.busy = None; } false } => {}
                UserEvent::Load(id, url) if is_side(id) => {
                    if let Some(sp) = app.side_by_id(id) {
                        let _ = sp.view.load_url(&url);
                    }
                }
                UserEvent::Load(id, url) => {
                    if let Some(v) = app.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) {
                        let _ = v.load_url(&url);
                    }
                }
                UserEvent::Title(id, title) => {
                    if let Some(t) = app.tabs.iter_mut().find(|t| t.id == id) {
                        if !title.is_empty() {
                            t.title = title.clone();
                        }
                        // Pages often set their title after the load finished.
                        let url = t.url.clone();
                        if std::mem::take(&mut t.moved) && !t.private {
                            store::add_history(&mut app.history, &url, &t.title, store::now_secs(), HISTORY_CAP);
                            app.history_dirty = true;
                        }
                        if let Some(h) = app.history.iter_mut().rev().take(5).find(|h| h.url == url) {
                            if !title.is_empty() && h.title != title {
                                h.title = title;
                                app.history_dirty = true;
                            }
                        }
                    }
                    app.push_state();
                }
                UserEvent::FillScreen(id, true) => app.set_cinema(id, true),
                UserEvent::FillScreen(id, false) => {
                    if app.cinema.is_some_and(|c| c.0 == id) {
                        app.leave_cinema();
                    }
                }
                UserEvent::BadCert(id, b) => app.bad_cert(id, b),
                UserEvent::BadChoice(id, what) => app.bad_choice(id, &what),
                UserEvent::PageFailed(id, url) => {
                    let ev = app.events.clone();
                    tls::check_tls(url, move |b| {
                        let _ = ev.send_event(UserEvent::BadCert(id, b));
                    });
                }
                UserEvent::Loaded(id, _) if app.bad_loaded(id) => app.push_state(),
                UserEvent::InPage(id, url) => {
                    if let Some(t) = app.tabs.iter_mut().find(|t| t.id == id && t.url != url && is_real_url(&t.url) && is_real_url(&url)) {
                        t.url = url;
                        t.moved = true;
                        t.spot = (0, 0);
                        app.push_state();
                    } else if let Some(sp) = app.side_by_id_mut(id).filter(|_| is_real_url(&url)) {
                        sp.url = url;
                    }
                }
                UserEvent::Url(id, url) => {
                    app.page_moved(id);
                    if is_real_url(&url) {
                        if let Some(t) = app.tabs.iter_mut().find(|t| t.id == id) {
                            t.busy.get_or_insert_with(Instant::now);
                        }
                    }
                    if is_real_url(&url) {
                        if let Some(t) = app.tabs.iter_mut().find(|t| t.id == id) {
                            if t.url != url {
                                t.spot = (0, 0);
                            }
                            t.url = url;
                            t.moved = false;
                        }
                        app.push_state();
                    }
                }
                // Back to the very beginning: the start page has no address, so build it again.
                UserEvent::Loaded(id, url)
                    if (is_blank(&url) || url.starts_with("data:")) && app.tabs.iter().any(|t| t.id == id && t.shown && !t.url.is_empty()) =>
                {
                    let private = app.tabs.iter().any(|t| t.id == id && t.private);
                    let view = app.build_view(id, "", private).ok();
                    if let Some(t) = app.tabs.iter_mut().find(|t| t.id == id) {
                        t.url.clear();
                        t.title = "Bumpy Corner".into();
                        t.shown = false;
                        t.view = view;
                    }
                    match app.active {
                        Some(a) => app.activate(a),
                        None => app.push_state(),
                    }
                }
                UserEvent::Loaded(id, url) => {
                    if is_real_url(&url) {
                        #[cfg(target_os = "linux")]
                        app.run_in_page(id, "(function(){var l=document.querySelectorAll('link[rel~=icon]'),e=l[l.length-1];if(e&&e.href)window.ipc.postMessage(JSON.stringify({k:'icon',u:e.href}))})()");
                    }
                    if app.settings.tab_pics && app.active == Some(id) && !app.thumbs.contains(&id) {
                        let ev = app.events.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(1500));
                            let _ = ev.send_event(UserEvent::ThumbSoon(id));
                        });
                    }
                    app.on_loaded(id, &url);
                    app.run_scripts(id, &url);
                    let private = app.tabs.iter().find(|t| t.id == id).map_or(false, |t| t.private);
                    if is_real_url(&url) && !private {
                        let title = app
                            .tabs
                            .iter()
                            .find(|t| t.id == id)
                            .map(|t| t.title.clone())
                            .unwrap_or_default();
                        let title = if title == "Loading..." { String::new() } else { title };
                        store::add_history(&mut app.history, &url, &title, store::now_secs(), HISTORY_CAP);
                        app.history_dirty = true;
                    }
                }
                UserEvent::Hello(r) => app.hello_reply(r),
                UserEvent::NavList(id, list) => {
                    if app.active == Some(id) && !app.locked && !list.is_empty() {
                        let _ = app.chrome.evaluate_script(&format!("window.ferrox.navMenu({})", Value::from(list)));
                    }
                }
                UserEvent::BoxFailed(id, url, last, kind) => app.box_failed(id, &url, &last, kind),
                UserEvent::OpenUrl(id, url) => {
                    if app.is_junk_tab(id, &url) {
                        app.junk_note(id, &url);
                    } else {
                        app.new_tab(&url);
                        if let Some(t) = app.active.and_then(|id| app.tabs.iter_mut().find(|t| t.id == id)) {
                            t.by_page = true;
                        }
                    }
                }
                UserEvent::AdPage(id, url, empty) => app.ad_page(id, &url, empty),
                #[cfg(target_os = "linux")]
                UserEvent::AdLists(texts) => {
                    let ev = app.events.clone();
                    ads::rules::prepare(ads::rules::json(&texts), ev);
                }
                #[cfg(target_os = "linux")]
                UserEvent::AdRules(r) => {
                    app.ad_rules = Some(r);
                    app.each_window(|a| a.ad_rules_all());
                }
                UserEvent::External(url) => {
                    app.window.set_minimized(false);
                    app.window.set_focus();
                    if !url.is_empty() && !app.locked {
                        app.new_tab(&url);
                    }
                }
                UserEvent::Folder(None, dir) => {
                    app.settings.download_dir = dir.to_string_lossy().to_string();
                    app.apply_settings();
                    app.set_status(format!("Downloads now go to {}", dir.display()));
                    app.push_state();
                }
                UserEvent::Folder(Some(id), dir) => {
                    if let Some(d) = app.downloads.iter_mut().find(|d| d.id == id) {
                        d.to = Some(dir);
                    }
                    app.dl_move(id);
                    app.push_state();
                }
                UserEvent::Moved(id, to) => {
                    let msg = match (app.downloads.iter_mut().find(|d| d.id == id), to) {
                        (Some(d), Some(p)) => {
                            d.name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                            d.path = p;
                            format!("Saved {} to {}", d.name, d.path.parent().unwrap_or(&d.path).display())
                        }
                        (Some(d), None) => format!("Couldn't move {}. It is still in {}", d.name, d.path.parent().unwrap_or(&d.path).display()),
                        _ => String::new(),
                    };
                    app.set_status(msg);
                    app.push_state();
                }
                UserEvent::DlStart(tab, url, path, old) => {
                    // Another download that is still running is not an older file.
                    let old = old.filter(|o| !app.downloads.iter().any(|d| !d.done && d.path == *o));
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("download")
                        .to_string();
                    let page = app.tabs.iter().find(|t| t.id == tab).map(|t| (t.url.clone(), t.private));
                    let from = page.as_ref().and_then(|p| store::host_of(&p.0)).or_else(|| store::host_of(&url)).unwrap_or_default().trim_start_matches("www.").to_string();
                    let id = app.next_download_id;
                    app.next_download_id += 1;
                    let fetch_url = url.clone();
                    let snap = app.proxy.snapshot();
                    app.downloads.push(Download {
                        id,
                        tab,
                        url,
                        name: name.clone(),
                        path,
                        done: false,
                        ok: false,
                        paused: false,
                        size: 0,
                        total: 0,
                        speed: 0,
                        last_size: 0,
                        last_at: Instant::now(),
                        idle_since: Instant::now(),
                        snap,
                        cancelled: false,
                        cancelled_at: None,
                        old: old.clone(),
                        replace: match app.settings.same_name.as_str() {
                            "replace" => Some(true),
                            "keep" => Some(false),
                            _ => None,
                        },
                        to: None,
                        at: store::now_secs(),
                        from,
                        private: page.is_some_and(|p| p.1),
                        after: false,
                        missing: Default::default(),
                    });
                    if app.settings.download_ask {
                        let folder = app.downloads.last().and_then(|d| d.path.parent()).and_then(|p| p.file_name()).map_or("Downloads".into(), |n| n.to_string_lossy().to_string());
                        app.notes.insert(0, alerts::Note {
                            title: "Where should this go?".into(),
                            text: format!("{name}  \u{2192}  {folder}"),
                            go: "Choose folder...",
                            no: "Keep it there",
                            act: alerts::Go::Folder(id),
                            kind: "",
                        });
                    }
                    if let Some(o) = old.filter(|_| app.settings.same_name != "replace" && app.settings.same_name != "keep") {
                        app.notes.insert(0, alerts::Note {
                            title: "You already have this file".into(),
                            text: o.file_name().unwrap_or_default().to_string_lossy().to_string(),
                            go: "Replace",
                            no: "Keep both",
                            act: alerts::Go::Replace(id),
                            kind: "",
                        });
                    }
                    app.dl_probe_total(id, &fetch_url);
                    app.leave_empty_tab(tab);
                    app.set_status(format!("Downloading {name}"));
                    app.push_state();
                    if app.settings.dl_popup {
                        app.chrome_cmd("dlbox");
                    }
                }
                UserEvent::DlTotal(id, n) => {
                    if let Some(d) = app.downloads.iter_mut().find(|d| d.id == id) {
                        d.total = n;
                    }
                    app.push_state();
                }
                UserEvent::DlDone(url, path, ok) => {
                    // The web engine also reports a paused download as stopped.
                    if let Some(d) = app.downloads.iter_mut().rev().find(|d| !d.done && d.url == url && (ok || !dlop::alive(&d.path))) {
                        dlop::forget(&d.path);
                        let was_cancelled = d.cancelled && !ok;
                        d.done = true;
                        d.ok = ok;
                        if let Some(p) = path {
                            d.path = p;
                        }
                        if ok {
                            d.size = std::fs::metadata(&d.path).map(|m| m.len()).unwrap_or(d.size);
                            d.total = d.size;
                            d.speed = 0;
                        }
                        if was_cancelled {
                            remove_partial(&d.path);
                        }
                        let msg = if d.cancelled && !ok { format!("Cancelled {}", d.name) } else if ok { format!("Downloaded {}", d.name) } else { format!("Download failed: {}", d.name) };
                        let id = d.id;
                        app.set_status(msg);
                        app.dl_swap(id);
                        if app.downloads.iter().any(|d| d.id == id && d.ok && d.after) {
                            app.open_download(id);
                        }
                        app.save_downloads();
                    }
                    app.push_state();
                }
                UserEvent::Shot(path, ok) => {
                    if ok {
                        app.set_status(if cfg!(windows) { "Screenshot saved in Pictures\\Bumpyerion" } else { "Screenshot saved in Pictures/Bumpyerion" });
                        reveal_path(&path);
                    } else {
                        app.set_status("Screenshot failed");
                    }
                    app.push_state();
                }
                UserEvent::Games(id, list) => {
                    if app.is_corner(id) {
                        if let Some(v) = app.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) {
                            let _ = v.evaluate_script(&format!("window.__games && window.__games({})", serde_json::json!(list)));
                        }
                    }
                    app.games = list;
                }
                UserEvent::PicData(b) => app.pic_to_png(&b),
                UserEvent::PicSaved(p) => {
                    app.set_status(p.map_or("This site didn't give the picture. Shift+right-click shows the usual menu, try it there".into(), |p| format!("Saved {}", p.display())));
                    app.push_state();
                }
                UserEvent::Wishlist(g) => app.wish_got(g),
                UserEvent::UiCall(f, v) => app.ui_eval(&format!("window.ferrox && window.ferrox.{f}({v})")),
                UserEvent::GameRunning((id, name)) => app.game_changed(id, name),
                UserEvent::ToastMsg(what) => {
                    app.toast_view = None;
                    let yes = what == "go";
                    if what == "off" && !app.toast_kind.is_empty() {
                        let kind = app.toast_kind;
                        app.set_alert(kind, false);
                        app.set_status("Switched off. Settings > Alerts brings it back");
                        app.push_state();
                    }
                    match app.toast_act.take() {
                        Some(alerts::Go::Replace(id)) => app.dl_same(id, yes),
                        Some(alerts::Go::Page(url)) if yes => app.open_tab(&url, false),
                        Some(alerts::Go::Settings) if yes => {
                            app.settings.set_cat = "Updates".into();
                            app.push_state();
                            app.chrome_cmd("settings");
                        }
                        Some(alerts::Go::Past) if yes => app.show_alerts(),
                        Some(alerts::Go::Folder(id)) if yes => app.pick_folder(Some(id)),
                        Some(alerts::Go::WhatsNew) if yes => app.show_panel("whatsnew"),
                        Some(alerts::Go::Update) if yes => {
                            let cmd = if app.upd.st == "ready" { "update_restart" } else { "update_get" };
                            app.on_ipc(&serde_json::json!({ "cmd": cmd }).to_string());
                        }
                        _ => {}
                    }
                }
                UserEvent::Update(s, ok) => {
                    if s.st == "available" && app.upd_fail.is_none_or(|t| t.elapsed() >= Duration::from_secs(300)) {
                        app.upd_fail = Some(Instant::now());
                    }
                    if ok && s.st != "failed" {
                        app.upd_time = store::now_secs();
                    }
                    // Asked by hand in the meantime: that answer is still coming.
                    if ok || app.upd.st != "checking" {
                        app.upd = s;
                    }
                    app.push_state();
                }
                UserEvent::Alerts(prices, free) => {
                    if !free.is_empty() || prices.iter().any(|p| !p.is_empty()) {
                        app.alerts.checked = store::now_secs();
                    }
                    let found: Vec<_> = prices.iter().flat_map(|j| app.alerts.prices(j)).collect();
                    app.notes.extend(found);
                    let stores = app.settings.free_alerts.clone();
                    if app.alert_on("free") && !stores.is_empty() {
                        app.notes.extend(app.alerts.free(&free, &stores));
                    } else {
                        app.alerts.forget_free();
                    }
                    app.notes.truncate(5);
                    app.save_alerts();
                    app.push_state();
                }
                UserEvent::Back(Some(v)) => {
                    // The older version would update itself again at once, so ask first from now on.
                    app.settings.update_mode = "ask".into();
                    app.upd = update::Status::new("ready", &v, "");
                    app.on_ipc(r#"{"cmd":"update_restart"}"#);
                }
                UserEvent::Back(None) => {
                    app.upd = update::Status::default();
                    app.set_status("Couldn't get the version before this one");
                    app.push_state();
                }
                UserEvent::Quit => {
                    app.shutdown();
                    app.finish_update(app.upd_restart);
                    *control_flow = ControlFlow::Exit;
                }
                UserEvent::Tick => {
                    app.pip_loud = pip.as_ref().is_some_and(|p| makes_sound(&p.view));
                    app.on_tick()
                }
                }
                app.settle(target);
            }
            _ => {}
        }
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn colour_behind_a_page() {
        assert_eq!(solid("rgb(10, 150, 50)"), Some((10, 150, 50, 255)));
        assert!(solid("rgba(0, 0, 0, 0)").is_none() && solid("rgb(1, 2)").is_none() && solid("rgb(1, 2, 3, 4)").is_none() && solid("").is_none());
    }

    #[test]
    fn hidden_pages_save_memory_once() {
        let mut r = Rest::default();
        assert_eq!(r.tick(false), None);
        let said: Vec<bool> = (0..60).filter_map(|_| r.tick(true)).collect();
        assert_eq!(said, [true]);
        assert_eq!(r.tick(false), Some(false));
        assert_eq!(r.tick(false), None);
        // Seen again in time: nothing was asked, so nothing is taken back.
        r.tick(true);
        assert_eq!(r.tick(false), None);
    }

    #[test]
    fn pages_before_and_after() {
        let all: Vec<_> = ["data:text/html,start", "https://a.com/", "https://b.com/", "https://c.com/"].iter().map(|u| (format!("T {u}"), u.to_string())).collect();
        let back = near(&all, 2, -1);
        assert!(back.len() == 2 && back[0]["n"] == -1 && back[0]["url"] == "https://a.com/" && back[1]["url"] == "", "nearest first");
        assert!(near(&all, 2, 1).len() == 1 && near(&all, 3, 1).is_empty() && near(&[], 0, -1).is_empty());
    }

    #[test]
    fn events_find_their_window() {
        assert_eq!(UserEvent::OpenUrl(7, String::new()).page(), Some(7));
        assert_eq!(UserEvent::DlStart(8, String::new(), PathBuf::new(), None).page(), Some(8));
        assert!(UserEvent::Tick.page().is_none() && !UserEvent::Tick.from_ui() && UserEvent::Ipc(String::new()).from_ui());
        let p = place_for((500, 20), 1.0);
        assert!(p.x == 370 && p.y == 0, "never above the screen, or the window can't be grabbed");
    }

    #[test]
    fn floating_tab_data_is_not_markup() {
        let d = serde_json::json!({ "title": "</script><b>x" }).to_string().replace('<', "\\u003c");
        assert!(!d.contains('<') && d.contains("\\u003c/script>"));
    }

    #[test]
    fn snaps_only_at_the_edges() {
        let wa = (1920, 0, 1000, 700);
        assert_eq!(snap_at((1921, 300), wa), Some((1920, 0, 500, 700)));
        assert_eq!(snap_at((2919, 300), wa), Some((2420, 0, 500, 700)));
        assert_eq!(snap_at((2400, 300), wa), None);
    }

    #[test]
    fn sessions_of_older_versions() {
        let one: Session = serde_json::from_str(r#"{"tabs":[{"url":"https://a.com"}],"active":0}"#).unwrap();
        assert!(one.tabs.len() == 1 && one.more.is_empty());
        assert!(!serde_json::to_string(&one).unwrap().contains("more"), "one window looks the same as before");
        let two = Session { more: vec![one.clone()], ..one.clone() };
        assert_eq!(serde_json::from_str::<Session>(&serde_json::to_string(&two).unwrap()).unwrap(), two);
    }

    #[test]
    fn popups_and_tabs() {
        let g = "https://accounts.google.com/gsi/transform";
        assert!(super::is_popup(g, true, false) && super::is_popup("about:blank", true, true));
        assert!(!super::is_popup(g, false, false) && !super::is_popup("about:blank", true, false) && !super::is_popup("", true, false));
    }

    use super::*;

    #[test]
    fn game_cap_only_tightens() {
        assert_eq!([stricter(0, 0), stricter(0, 1024), stricter(512, 1024), stricter(2048, 1024), stricter(512, 0)], [0, 1024, 512, 1024, 512]);
    }

    #[test]
    fn typed_addresses() {
        assert_eq!(normalize_input("10.0.0.1/admin"), "http://10.0.0.1/admin");
        assert_eq!(normalize_input("192.168.1.1:8080"), "http://192.168.1.1:8080");
        assert_eq!(normalize_input("localhost:3000"), "http://localhost:3000");
        assert_eq!(normalize_input("printer.local"), "http://printer.local");
        assert_eq!(normalize_input("example.com"), "https://example.com");
        assert_eq!(normalize_input("10.example.com"), "https://10.example.com");
        assert!(normalize_input("two words").starts_with("https://www.google.com/search?q="));
    }

    #[test]
    fn background_tabs_are_limited() {
        let (mut v, t) = (Vec::new(), Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        assert!(allow_bg_open(&mut v, at(0)));
        assert!(!allow_bg_open(&mut v, at(10)));
        assert_eq!((1..100).filter(|i| allow_bg_open(&mut v, at(i * 400))).count(), 19);
        assert!(allow_bg_open(&mut v, at(61_000)));
    }
}

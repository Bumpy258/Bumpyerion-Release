// The PiP button in pages, and the mini player that shows only the video.
const { part } = require("./parts"), { JSDOM } = require("jsdom"), ok = (c, m) => console.log(c ? "ok  " : "FAIL", m), wait = (n) => new Promise((r) => setTimeout(r, n));
const page = (html, url, script, size = { left: 0, top: 0, right: 600, bottom: 400, width: 600, height: 400 }) => {
  const w = new JSDOM(html, { runScripts: "outside-only", url, pretendToBeVisual: true }).window, sent = [], v = w.document.querySelector("video"); let playing = false;
  w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; const P = w.HTMLMediaElement.prototype;
  if (v) { v.getBoundingClientRect = () => size; for (const [k, x] of Object.entries({ readyState: 4, duration: 100, videoWidth: 640, videoHeight: 360 })) Object.defineProperty(v, k, { value: x, configurable: true }); }
  Object.defineProperty(P, "paused", { get: () => !playing }); P.play = () => { playing = true; return Promise.resolve(); }; P.pause = () => { playing = false; };
  if (v) { let t = 12.5; Object.defineProperty(v, "currentTime", { get: () => t, set: (x) => { t = x; } }); }
  w.eval(script); const last = (k) => sent.filter((x) => x.k === k).pop(); return { w, d: w.document, v, sent, last, playing: () => playing };
};
const key = (w, k, o = {}) => w.dispatchEvent(new w.KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...o }));
(async () => {
  let p = page("<video></video>", "https://example.com/watch?v=1", part("pip_button.js")); p.v.play();
  key(p.w, "p", { altKey: true }); let m = p.last("pip_open"); ok(m.url === "https://example.com/watch?v=1" && m.t === 12.5 && m.paused === false, "Alt+P asks for the mini player");
  p.w.__bumpPip({ pause: 1 }); ok(!p.playing(), "the video in the tab stops"); p.w.__bumpPip({ back: 1, t: 50, play: true }); ok(p.playing() && p.v.currentTime === 50, "and goes on from the same spot");
  p.w.__bumpPip({ back: 1, t: -1, play: false }); ok(p.v.currentTime === 50, "unknown spot: stays"); p.w.history.pushState({}, "", "/watch?v=2"); p.w.__bumpPip({ back: 1, t: 9, play: true }); ok(p.v.currentTime === 50, "another video by now: left alone");
  const n = p.sent.length; p.v.dispatchEvent(new p.w.MouseEvent("mousemove", { bubbles: true, composed: true, clientX: 50, clientY: 50 })); const b = p.d.querySelector("body > div"); ok(b && b.style.display === "block", "button on the video"); b.click(); ok(p.sent.length === n + 1 && b.style.display === "none", "click on it");
  const ask = () => { const e = new p.w.MessageEvent("message", { data: { __bumpAsk: { t: 7 } } }); p.w.dispatchEvent(e); }; p.w.navigator.userActivation = { isActive: false }; ask(); ok(p.sent.length === n + 1, "a box without a click gets nothing");
  p.w.navigator.userActivation.isActive = true; ask(); ask(); ok(p.sent.length === n + 2 && p.last("pip_open").box && p.last("pip_open").t === 7, "a box with a video, once");

  const shows = (url, sites, tell) => { const q = page("<video></video>", url, part("pip_button.js", sites)); if (tell) q.w.__bumpPip(tell); q.v.dispatchEvent(new q.w.MouseEvent("mousemove", { bubbles: true, composed: true, clientX: 50, clientY: 50 })); const e = q.d.querySelector("body > div"); key(q.w, "p", { altKey: true }); return [!!e, !!q.last("pip_open")].join(); };
  ok(shows("https://www.facebook.com/", ["youtube.com"]) === "false,true" && shows("https://notyoutube.com/", ["youtube.com"]) === "false,true", "no button on other sites, Alt+P works"); ok(shows("https://www.youtube.com/watch", ["youtube.com"]) === "true,true" && shows("https://a.com/", null) === "true,true", "button on video sites, or on all");
  ok(shows("https://www.amazon.com/gp/video/detail/1", ["youtube.com"]) === "true,true" && shows("https://www.amazon.com/dp/1", ["youtube.com"]) === "false,true", "Prime Video, not the shop"); ok(shows("https://a.com/", ["youtube.com"], { sites: ["a.com"] }) === "true,true", "added with the shield: right away");

  p = page('<div id="a"><video controls></video></div><p>x</p>', "https://example.org/a", part("pip_script.js")); const ui = () => p.d.documentElement.lastElementChild.shadowRoot, btn = (t) => [...ui().querySelectorAll("button,input")].find((x) => x.title.startsWith(t));
  ok(p.v.classList.contains("__bpv") && p.d.getElementById("a").classList.contains("__bpa") && p.d.documentElement.classList.contains("__bp"), "only the video shows");
  ok(p.v.currentTime === 42 && p.playing() && !p.v.controls && p.last("pip_ratio").r === 640 / 360 && !ui().querySelector(".cover"), "same spot, plays, says its shape");
  btn("Forward").click(); btn("Back 10").click(); btn("Back 10").click(); ok(p.v.currentTime === 32, "10 seconds back and forward"); key(p.w, "ArrowLeft"); ok(p.v.currentTime === 22, "arrow keys");
  btn("Time").value = 500; btn("Time").oninput(); ok(p.v.currentTime === 50, "time bar"); btn("Volume").value = 30; btn("Volume").oninput(); ok(Math.abs(p.v.volume - 0.3) < 0.01, "volume"); btn("Sound").click(); ok(p.v.muted, "sound off");
  btn("See-through").click(); ok(p.last("pip_opacity").v === 0.75 && btn("See-through").textContent === "75%", "see-through"); ok(btn("Captions").hidden, "no captions, no button");
  const mouse = (t, x, buttons) => p.v.dispatchEvent(new p.w.MouseEvent(t, { bubbles: true, composed: true, cancelable: true, screenX: x, screenY: 9, buttons, button: 0 }));
  mouse("mousedown", 10, 1); mouse("mouseup", 10, 0); mouse("click", 10, 0); ok(!p.playing(), "a click pauses"); mouse("click", 10, 0); ok(p.playing(), "and plays");
  mouse("mousedown", 10, 1); mouse("mousemove", 12, 1); ok(!p.last("pip_drag"), "a small shake is not a drag"); mouse("mousemove", 40, 1); mouse("click", 40, 0); ok(p.last("pip_drag") && p.playing(), "hold and move drags, and is not a click"); mouse("mousemove", 40, 0); ok(p.last("pip_drop"), "let go");
  ui().querySelector(".e").onmousedown({ button: 0, preventDefault() {} }); ok(p.last("pip_size").d === "n", "edges change the size");
  const box = ui().querySelector(".b").parentNode, rest = (e) => e.dispatchEvent(new p.w.MouseEvent("mousemove", { bubbles: true, composed: true })); rest(btn("See-through")); await wait(2400); ok(box.className === "on", "controls stay under the mouse"); rest(p.v); await wait(2400); ok(box.className === "", "and hide over the video");
  p.w.history.pushState({}, "", "/b"); btn("Back to tab").click(); ok(p.last("pip_tab") && p.last("pip_at").t === -1, "back to tab; another video: no spot"); key(p.w, "Escape"); ok(p.last("pip_close"), "Esc closes");
  p = page("<video></video>", "https://example.org/a", part("pip_script.js", { PAUSED: true })); ok(!p.playing() && p.v.currentTime === 42, "was paused: stays paused");
  p = page('<div id="movie_player"><video></video><button class="ytp-subtitles-button" aria-pressed="false"></button></div>', "https://www.youtube.com/watch?v=1", part("pip_script.js")); ok(p.d.getElementById("movie_player").classList.contains("__bpv") && p.v.currentTime === 12.5 && !btn("Captions").hidden, "YouTube: the whole player, its own time and captions");
  p.d.getElementById("movie_player").classList.add("ad-showing"); await wait(700); ok(btn("Time").hidden && p.last("pip_at").t === -1, "no skipping in an ad");

  p = page("<iframe></iframe>", "https://example.org/a", part("pip_script.js", { BOX: true })); ok(ui().querySelector(".cover") && btn("Close"), "waits for the box, can be closed");
  const f = p.d.querySelector("iframe"); f.getBoundingClientRect = () => ({ width: 500, height: 300 }); let told = null; f.contentWindow.postMessage = (x) => { told = x; };
  p.w.dispatchEvent(new p.w.MessageEvent("message", { data: { __bumpHere: 1 }, source: f.contentWindow })); await wait(700); ok(f.classList.contains("__bpv") && told && told.__bumpGo && p.d.documentElement.lastElementChild.style.display === "none", "box with a video: fills the window and has the controls");
  p.w.dispatchEvent(new p.w.MessageEvent("message", { data: { __bumpMsg: { k: "pip_close" } }, source: f.contentWindow })); ok(p.last("pip_close"), "its buttons work");
  process.exit(0);
})();

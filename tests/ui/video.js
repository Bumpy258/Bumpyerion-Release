// The bar on videos, and videos that want to start by themselves.
const { embedded } = require("./parts"), { JSDOM } = require("jsdom"), ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const page = (auto, url = "https://news.com/") => {
  const w = new JSDOM('<div><video id="v"></video></div>', { runScripts: "outside-only", url, pretendToBeVisual: true }).window, P = w.HTMLMediaElement.prototype; let playing = 0;
  P.play = function () { playing++; Object.defineProperty(this, "paused", { value: false, configurable: true }); return Promise.resolve(); }; P.pause = function () { playing--; };
  w.navigator.userActivation = { hasBeenActive: false, isActive: false };
  w.eval(embedded("VIDEO_SCRIPT").replace("__TOOLS__", "true").replace("__AUTO__", auto).replace("__FREE__", '["youtube.com"]'));
  const v = w.document.getElementById("v"); v.getBoundingClientRect = () => ({ left: 0, top: 0, right: 640, bottom: 360, width: 640, height: 360 }); return { w, v, n: () => playing };
};
(async () => {
  let p = page("sound"), err = ""; await p.v.play().catch((e) => { err = e.name; }); ok(!p.n() && err === "NotAllowedError", "with sound: waits, and tells the page the usual way");
  p.v.muted = true; await p.v.play(); ok(p.n() === 1, "silent: may play"); p.v.muted = false; p.v.dispatchEvent(new p.w.Event("volumechange")); ok(p.n() === 0, "but not turn its sound on by itself");
  p = page("sound"); p.w.navigator.userActivation.hasBeenActive = true; await p.v.play(); ok(p.n() === 1, "after a click it plays");
  p = page("none"); p.v.muted = true; await p.v.play().catch(() => {}); ok(!p.n(), "never: silent ones wait too");
  p = page("none", "https://music.youtube.com/"); await p.v.play(); ok(p.n() === 1, "video sites may"); p = page("all"); await p.v.play(); ok(p.n() === 1, "always: nothing is stopped"); p = page("sound", "https://notyoutube.com/"); await p.v.play().catch(() => {}); ok(!p.n(), "a name that only looks like one may not");
  p = page("sound"); const d = p.w.document, bar = () => [...d.querySelectorAll("body > div")].pop(), b = (t) => [...bar().querySelectorAll("button")].find((x) => x.title.startsWith(t)), move = () => p.v.dispatchEvent(new p.w.MouseEvent("mousemove", { bubbles: true, composed: true, clientX: 50, clientY: 50 }));
  Object.defineProperty(p.v, "duration", { value: 100, configurable: true }); let t = 50; Object.defineProperty(p.v, "currentTime", { get: () => t, set: (x) => { t = x; }, configurable: true });
  move(); ok(bar().style.display === "flex" && b("Louder").style.display === "none", "bar shows; louder is off when it could make the sound stop");
  let under = 0; d.body.addEventListener("click", () => under++); b("Forward").click(); b("Forward").click(); b("Back").click(); ok(t === 60 && !under, "skips, and the player does not get the click"); t = 95; b("Forward").click(); ok(t === 100, "not past the end");
  b("Faster").click(); ok(p.v.playbackRate === 1.25 && b("Faster").textContent === "1.25x", "faster"); b("Faster").dispatchEvent(new p.w.MouseEvent("contextmenu", { bubbles: true, cancelable: true })); ok(p.v.playbackRate === 1, "right-click: slower");
  for (let i = 0; i < 6; i++) b("Faster").click(); ok(p.v.playbackRate === 3, "up to 3x"); p.v.playbackRate = 1; p.v.dispatchEvent(new p.w.Event("loadeddata")); ok(p.v.playbackRate === 3, "the next video keeps the speed");
  b("Play it again").click(); ok(p.v.loop === true, "loop"); Object.defineProperty(p.v, "duration", { value: Infinity, configurable: true }); move(); ok(b("Forward").style.display === "none", "live: nothing to skip");
  process.exit(0);
})();

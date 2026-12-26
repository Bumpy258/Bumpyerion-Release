// Videos that want to start by themselves.
const { embedded } = require("./parts"), { JSDOM } = require("jsdom"), ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const page = (auto, url = "https://news.com/") => {
  const w = new JSDOM('<div><video id="v"></video></div>', { runScripts: "outside-only", url, pretendToBeVisual: true }).window, P = w.HTMLMediaElement.prototype; let playing = 0;
  P.play = function () { playing++; Object.defineProperty(this, "paused", { value: false, configurable: true }); return Promise.resolve(); }; P.pause = function () { playing--; };
  w.navigator.userActivation = { hasBeenActive: false, isActive: false };
  w.eval(embedded("VIDEO_SCRIPT").replace("__AUTO__", auto).replace("__FREE__", '["youtube.com"]'));
  const v = w.document.getElementById("v"); v.getBoundingClientRect = () => ({ left: 0, top: 0, right: 640, bottom: 360, width: 640, height: 360 }); return { w, v, n: () => playing };
};
(async () => {
  let p = page("sound"), err = ""; await p.v.play().catch((e) => { err = e.name; }); ok(!p.n() && err === "NotAllowedError", "with sound: waits, and tells the page the usual way");
  p.v.muted = true; await p.v.play(); ok(p.n() === 1, "silent: may play"); p.v.muted = false; p.v.dispatchEvent(new p.w.Event("volumechange")); ok(p.n() === 0, "but not turn its sound on by itself");
  p = page("sound"); p.w.navigator.userActivation.hasBeenActive = true; await p.v.play(); ok(p.n() === 1, "after a click it plays");
  p = page("none"); p.v.muted = true; await p.v.play().catch(() => {}); ok(!p.n(), "never: silent ones wait too");
  p = page("none", "https://music.youtube.com/"); await p.v.play(); ok(p.n() === 1, "video sites may"); p = page("all"); await p.v.play(); ok(p.n() === 1, "always: nothing is stopped"); p = page("sound", "https://notyoutube.com/"); await p.v.play().catch(() => {}); ok(!p.n(), "a name that only looks like one may not");
  process.exit(0);
})();

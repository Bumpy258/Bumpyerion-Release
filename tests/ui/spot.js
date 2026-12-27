// The place on a page: what spot.js tells, and what it does after a restart. And the "Not secure" page.
const { src } = require("./parts"), { JSDOM } = require("jsdom"), ok = (c, m) => console.log(c ? "ok  " : "FAIL", m), wait = (n) => new Promise((r) => setTimeout(r, n));
const page = (want, url = "https://a.com/v") => {
  const sent = [], w = new JSDOM("<video></video>", { runScripts: "outside-only", url, pretendToBeVisual: true }).window, v = w.document.querySelector("video"), st = { on: false, y: 0, h: 300, plays: 0 };
  w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; Object.defineProperties(v, { duration: { get: () => 600 }, readyState: { get: () => 4 }, paused: { get: () => !st.on }, currentTime: { value: 0, writable: true } });
  v.getBoundingClientRect = () => ({ width: 600, height: 300 }); v.pause = () => { st.on = false; }; v.play = () => { st.on = true; v.dispatchEvent(new w.Event("play")); };
  Object.defineProperty(w, "scrollY", { get: () => st.y }); w.scrollTo = (x, y) => { st.y = y; }; Object.defineProperty(w.document.documentElement, "scrollHeight", { get: () => 9000 }); st.active = false; Object.defineProperty(w.navigator, "userActivation", { value: { get hasBeenActive() { return st.active; } } });
  w.eval(src("spot.js").replace("__WANT__", JSON.stringify(want))); return { w, v, st, sent, tell: () => { w.dispatchEvent(new w.Event("pagehide")); return sent[sent.length - 1]; } };
};
(async () => {
  const at = Date.now();
  { const p = page(null); p.v.currentTime = 5; ok(p.tell().t === 0, "the first seconds don't count"); p.v.currentTime = 123.7; p.st.y = 800; const m = p.tell(); ok(m.t === 123 && m.y === 800 && m.u === "https://a.com/v", "time and place"); const n = p.sent.length; p.tell(); ok(p.sent.length === n, "says it once"); p.v.currentTime = 595; ok(p.tell().t === 0, "the end: from the start again"); }
  { const p = page({ u: "https://a.com/v", t: 300, y: 1200, at }); p.v.play(); ok(!p.st.on, "quiet"); await wait(400); ok(p.v.currentTime === 300 && !p.st.on, "same second"); ok(p.tell().t === 300, "remembers it meanwhile"); await wait(200); ok(p.st.y === 1200, "same place"); p.st.active = true; p.v.play(); ok(p.st.on, "your press plays it"); }
  { const p = page({ u: "https://a.com/other", t: 300, y: 1200, at }); p.v.play(); await wait(500); ok(p.st.on && p.v.currentTime === 0 && p.st.y === 0, "another page is left alone"); }
  { const p = page({ u: "https://a.com/v", t: 0, y: 1200, at: at - 999999 }); await wait(500); ok(p.st.y === 0, "and a later visit"); }
  { const p = page({ u: "https://a.com/v", t: 0, y: 1200, at }); p.w.dispatchEvent(new p.w.Event("wheel")); await wait(500); ok(p.st.y === 0, "you scroll: yours counts"); }
  { const w = new JSDOM("<p>old</p>", { runScripts: "outside-only", url: "https://b.com/" }).window, D = { host: "<b>b.com</b>", title: "T", why: "W", tip: "X", go: true, check: false, back: "#111111", accent: "#ff0000", on: "#fff" }, run = (o) => w.eval(src("badpage.js").replace("__DATA__", JSON.stringify({ ...D, ...o })));
    run({ check: true }); ok(w.document.querySelector("p").textContent === "old", "the page works after all: left alone"); run({}); const b = [...w.document.querySelectorAll("button")].map((x) => x.textContent); ok(b.join() === "Go back,Continue anyway" && !w.document.querySelector("b") && w.document.body.textContent.includes("<b>b.com</b>"), "two buttons, the name is text"); run({ go: false }); ok(w.document.querySelectorAll("button").length === 1, "nothing to continue to"); }
  process.exit(0);
})();

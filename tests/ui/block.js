// "Block this", and the picture, GIF and video ads that the lists miss.
const { src, part } = require("./parts"), { JSDOM } = require("jsdom"), ok = (c, m) => console.log(c ? "ok  " : "FAIL", m), wait = (n) => new Promise((r) => setTimeout(r, n));
const open = (html, url = "https://www.news.com/a") => {
  const sent = [], w = new JSDOM(html, { runScripts: "outside-only", url }).window, d = w.document;
  w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; w.CSS = { escape: (s) => s }; d.adoptedStyleSheets = [];
  const size = (e) => (e.getAttribute("size") || "0x0").split("x").map(Number);
  Object.defineProperty(w.HTMLImageElement.prototype, "naturalWidth", { get() { return size(this)[0]; } }); Object.defineProperty(w.HTMLImageElement.prototype, "naturalHeight", { get() { return size(this)[1]; } });
  w.Element.prototype.getBoundingClientRect = function () { const [width, height] = size(this); return { left: 0, top: 0, width, height }; };
  w.HTMLMediaElement.prototype.pause = w.HTMLMediaElement.prototype.load = function () {};
  w.eval(src("block.js").replace(/if \(e\.isTrusted\) (last|f)/g, (m, k) => (k === "last" ? "last" : "f"))); return { w, d, sent, gone: (s) => { for (let e = d.querySelector(s); e; e = e.parentElement) if (w.getComputedStyle(e).display === "none") return true; return false; } };
};
const PAGE = `<main><h1>Story</h1><div><a id=ad href="https://casino.example/"><img size=728x90></a></div><div><a id=big href="https://casino.example/"><img size=600x500></a></div>
<div id=lab><b>Advertisement</b><img size=500x200></div><div><a id=count href="/out?x"><img size=300x250></a></div><div><a id=film href="https://casino.example/"><video size=300x250 src=x></video></a></div>
<div id=stick style="position:fixed"><a href="https://bet.example/"><img size=200x220></a></div>
<a id=own href="/next"><img size=728x90></a><img id=photo size=300x250><a id=friend href="https://friend.example/"><img size=301x200></a><a id=shop href="https://shop.example/"><img size=300x250>A very nice thing to buy for $30 today</a>
<a id=plain target=_blank size=200x50 style="position:fixed;background:#8f8" href="https://other.example/">Real link</a><div id=chat style="position:fixed"><a href="https://discord.gg/x"><img size=40x40></a></div><header style="position:fixed"><a id=logo href="https://group.example/"><img size=200x60></a></header></main>`;
(async () => {
  const p = open(PAGE); ok(p.sent.length === 1 && p.sent[0].k === "boxes", "asks what to hide"); await wait(300); ok(!p.gone("#ad"), "nothing before the app says so");
  p.w.__bumpBoxes([], true); await wait(300);
  for (const [s, m] of [["#ad", "a banner"], ["#big", "a sharp one (twice the size)"], ["#lab", "marked Advertisement"], ["#count", "by a counting page"], ["#film", "a video"], ["#stick", "stuck to the screen"]]) ok(p.gone(s), "gone: " + m);
  for (const [s, m] of [["#own", "the site's own picture"], ["#photo", "a picture without a link"], ["#friend", "a picture link of a normal size"], ["#shop", "a product with a text"], ["#chat", "a small button"], ["#logo", "a logo in the header"], ["h1", "the story"], ["#plain", "a link with a colour"]]) ok(!p.gone(s), "stays: " + m);
  ok(!p.d.querySelector("video").hasAttribute("src"), "the video ad stops"); const late = p.d.createElement("div"); late.innerHTML = '<a id=late href="https://casino.example/"><img size=160x600></a>'; p.d.querySelector("main").append(late); await wait(300); ok(p.gone("#late"), "also one that comes later");
  const g = open(PAGE, "https://www.google.com/search"); g.w.__bumpBoxes([], true); await wait(300); ok(!g.gone("#ad"), "picture search results stay");
  const b = open('<main><div class="promo box">x</div><div class="a7f3 k9"><i>y</i></div></main>'), rules = () => [...b.d.adoptedStyleSheets].flatMap((s) => [...s.cssRules]).map((r) => r.selectorText);
  b.w.__bumpBoxes([".promo", "#x"], false); ok(rules().sort().join() === "#x,.promo", "your boxes are hidden"); b.w.__bumpBoxes([], false); ok(!rules().length, "and shown again");
  const q = open("", "about:blank"); ok(!q.w.__bumpBoxes, "not on the start page");
  // Junk: a link that changes when you press it, and a hidden form.
  {
    const sent = [], w = new JSDOM('<a id=a href="https://good.example/x">x</a><form id=f target=_blank action="https://ads.example/"></form>', { runScripts: "outside-only", url: "https://a.com/" }).window; w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) };
    w.eval(part("junk_script.js").replace(/e\.isTrusted/g, "true")); const a = w.document.getElementById("a"), press = (to) => { a.href = "https://good.example/x"; a.dispatchEvent(new w.MouseEvent("pointerdown", { bubbles: true })); a.href = to; a.dispatchEvent(new w.MouseEvent("click", { bubbles: true, cancelable: true })); return a.href; };
    ok(press("https://ads.example/") === "https://good.example/x", "a link that changes under your finger goes where it said"); ok(press("https://a.com/out") === "https://a.com/out", "to the site's own page is fine");
    w.document.getElementById("f").submit(); ok(sent.some((m) => m.k === "junk_tab" && /ads\.example/.test(m.url)), "a form can't open an ad");
    const n = sent.length, l = w.document.createElement("a"); l.target = "_blank"; l.href = "https://ads.example/2"; l.dispatchEvent(new w.MouseEvent("click")); ok(sent.length === n + 1, "nor a link that isn't on the page");
  }
  // The toolbar side.
  {
    const sent = [], w = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; } }).window, d = w.document;
    w.ferrox.state({ tabs: [{ id: 1, title: "A", url: "https://a.com/", active: true }], settings: { site_prefs: { "a.com": { blocks: [".x", ".y"] } } }, stats: {}, blocked: 0, version: "0.2.1", revision: 1, downloads: [], vault: {}, logins: [], workspaces: [], scripts: [], kept: [], bookmarks: [] });
    w.ferrox.ctxMenu({ x: 5, y: 5, link: "", img: "", sel: "", side: false, block: true }); const items = sent.filter((m) => m.cmd === "menu_open").pop().items; w.ferrox.menuPick(items.findIndex((i) => i.l === "Block this"), ""); ok(sent.some((m) => m.cmd === "block_this" && !m.pick), "in the right-click menu");
    w.ferrox.cmd("privacy"); ok(/You blocked 2 here/.test(d.querySelector("#panel").textContent) && d.querySelector('[data-flag="media_ads"]'), "the privacy card counts them"); d.querySelector("#showbox").onclick(); ok(sent.some((m) => m.cmd === "site_pref" && m.blocks === false), "show again"); d.querySelector("#pickbox").onclick(); ok(sent.some((m) => m.cmd === "block_this" && m.pick), "pick a box");
  }
  process.exit(0);
})();

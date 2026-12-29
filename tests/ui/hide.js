// The ad boxes: what a page tells about itself, and the style it gets back.
const { src } = require("./parts"), { JSDOM } = require("jsdom"), ok = (c, m) => console.log(c ? "ok  " : "FAIL", m), wait = (n) => new Promise((r) => setTimeout(r, n));
(async () => {
  const sent = [], w = new JSDOM("", { runScripts: "outside-only", url: "https://a.com/x" }).window, d = w.document;
  w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) };
  w.eval(src("hide.js")); ok(sent.length === 1 && !sent[0].c && sent[0].u === "https://a.com/x", "asks for this site first");
  d.body.innerHTML = '<div id="ad_top" class="box ad"><p class="ad">x</p></div>'; await wait(120);
  ok(sent.length === 2 && sent[1].c.join() === "box,ad" && sent[1].i.join() === "ad_top", "tells every name once");
  d.body.appendChild(d.createElement("div")).className = "ad late"; await wait(120); ok(sent.length === 3 && sent[2].c.join() === "late", "only the new ones later");
  w.__bumpHide(".ad{display:none!important}\n.bad!{x}\n#ad_top{display:none!important}\n"); const has = () => { const s = d.adoptedStyleSheets; return s.length === 1 && [...s[0].cssRules].filter((r) => /^(\.ad|#ad_top)$/.test(r.selectorText)).length === 2; };
  ok(has(), "one bad rule doesn't spoil the others"); d.adoptedStyleSheets = []; d.body.appendChild(d.createElement("p")); await wait(120); ok(has(), "it stays when the site sets its own styles");
  const p = new JSDOM("", { runScripts: "outside-only", url: "about:blank" }).window; p.eval(src("hide.js")); ok(!p.__bumpHide, "not on the start page"); process.exit(0);
})();

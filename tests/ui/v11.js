// v0.2.0.11: volume, suggested passwords, history search, what's new, backup, ad list, heaviest tabs.
const { src, part } = require("./parts"), { JSDOM } = require("jsdom"), { webcrypto } = require("crypto");
const ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const page = (html) => {
  const sent = [], d = new JSDOM(html, { runScripts: "outside-only", pretendToBeVisual: true, url: "https://shop.example/" }), w = d.window;
  w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) };
  Object.defineProperty(w, "crypto", { value: webcrypto, configurable: true });
  // jsdom has no real media player: a plain volume store stands in for it.
  const real = new WeakMap();
  Object.defineProperty(w.HTMLMediaElement.prototype, "volume", { configurable: true, get() { return real.has(this) ? real.get(this) : 1; }, set(v) { if (v < 0 || v > 1) throw new Error("range"); real.set(this, v); setTimeout(() => this.dispatchEvent(new w.Event("volumechange"))); } });
  w.HTMLMediaElement.prototype.play = function () { return Promise.resolve(); };
  w.eval(part("tab_script.js"));
  return { w, d: w.document, sent, real, setReal: (v, x) => { real.set(v, x); v.dispatchEvent(new w.Event("volumechange")); } };
};
{
  const { w, d, real, setReal } = page("<video></video>"), v = d.querySelector("video");
  w.__ferVol(1); v.volume = 0.8; ok(real.get(v) === 0.8, "volume untouched at 100%");
  w.__ferVol(0.5); ok(Math.abs(real.get(v) - 0.4) < 0.001 && v.volume === 0.8, "tab at 50%: plays at half, page still sees its own value");
  v.volume = 1; ok(Math.abs(real.get(v) - 0.5) < 0.001, "page can't go louder than the tab");
  setReal(v, 0.3); ok(Math.abs(real.get(v) - 0.15) < 0.001 && Math.abs(v.volume - 0.3) < 0.001, "the player's own slider still works");
  const a = new w.Audio(); a.play(); ok(Math.abs(real.get(a) - 0.5) < 0.001, "new sounds follow the tab volume");
  w.__ferVol(1); ok(Math.abs(real.get(v) - 0.3) < 0.001, "back to 100%");
}
{
  const { w, d } = page('<form id="up"><input type="email"><input id="a" type="password"><input id="b" type="password"></form><form><input id="in" type="password"></form><form><input id="cur" type="password" autocomplete="current-password"><input id="n" type="password" autocomplete="new-password" maxlength="12"></form>');
  const focus = (id) => { d.activeElement.blur(); d.getElementById(id).focus(); return [...d.querySelectorAll("button")].find((b) => /Suggest/.test(b.textContent)); };
  ok(!focus("in"), "no suggestion on a sign-in form");
  let b = focus("a"); ok(b, "suggestion on a sign-up form"); b.click();
  const pw = d.getElementById("a").value;
  ok(pw.length === 18 && /[a-z]/.test(pw) && /[A-Z]/.test(pw) && /\d/.test(pw) && /[^\w]/.test(pw), "strong password: " + pw.length + " characters, all kinds");
  ok(d.getElementById("b").value === pw && !d.getElementById("in").value && !d.getElementById("cur").value, "fills both boxes, nothing else");
  ok(!focus("cur"), "not on the current password"); b = focus("n"); b.click();
  ok(d.getElementById("n").value.length === 12 && !d.getElementById("cur").value, "respects the site's maximum length");
}
const base = { tabs: [{ id: 1, title: "A", url: "https://a.com/", active: true, mem: 40, vol: 0.5 }, { id: 2, title: "Greedy", url: "https://b.com/", mem: 300, vol: 1 }], settings: { sidebar_sites: [], big_blocklist: true, seen_rev: 11, pw_offer: true }, stats: {}, blocked: 0, blocklist_n: 91974, version: "0.2.0", revision: 11, platform: "windows", ext_on: false, downloads: [], vault: {}, logins: [], workspaces: [], scripts: [], kept: [], bookmarks: [] };
const ui = (st = {}, se = {}, ov) => {
  const sent = [], d = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; if (ov) Object.assign(w, { __ov: true, __ovPanel: ov, __ovState: base }); } });
  d.window.ferrox.state({ ...base, ...st, settings: { ...base.settings, ...se } });
  return { w: d.window, d: d.window.document, sent, p: () => d.window.document.querySelector("#panel") };
};
(async () => {
  { const { p, sent, w } = ui({}, { seen_rev: 10 }); ok(/What's new/.test(p().textContent) && sent.some((m) => m.seen_rev === 11), "what's new opens after an update");
    w.ferrox.cmd("settings"); ok(/Backup and restore/.test(p().textContent), "settings opens from there"); }
  { const { p } = ui(); ok(!p().classList.contains("open"), "and not a second time"); }
  { const { p } = ui({ locked: true }, { seen_rev: 10 }); ok(!/What's new/.test(p().textContent), "nor while locked"); }
  { const { w, d, sent, p } = ui({}, {}, "history"); const q = d.querySelector("#hq"); q.focus();  q.value = "cats"; q.oninput({ target: q });
    await new Promise((r) => setTimeout(r, 200)); ok(sent.some((m) => m.cmd === "get_history" && m.q === "cats"), "history search asks the app");
    w.ferrox.history([{ title: "Cats", url: "https://cats.com/" }]); ok(/Cats/.test(p().textContent) && d.activeElement === q, "results show while you keep typing");
    w.ferrox.panelSet("control"); ok(/Fer Control/.test(p().textContent), "another panel opens even while the search box is focused"); }
  { const { w, d, sent, p } = ui(); w.ferrox.cmd("control"); ok(/Greedy[^]*300 MB[^]*40 MB/.test(p().textContent), "heaviest tab first");
    d.querySelector("[data-sleep]").onclick(); ok(sent.some((m) => m.cmd === "tab_sleep" && m.id === 2), "sleep button"); }
  { const { w, d, sent, p } = ui(); w.ferrox.cmd("cleaner"); ok(/91,974/.test(p().textContent), "ad list size"); d.querySelector("#bigsw").onclick(); ok(sent.some((m) => m.big_blocklist === false), "ad list switch"); }
  { const { w, d, sent } = ui(); w.ferrox.cmd("settings"); d.querySelector("#backup").onclick(); d.querySelector("#extsw").onclick(); ok(sent.some((m) => m.cmd === "backup") && sent.some((m) => m.extensions === true), "backup and extensions buttons"); }
  { const { w, d } = ui({ platform: "linux" }); w.ferrox.cmd("settings"); ok(!d.querySelector("#extsw"), "no extensions switch on Linux"); }
  process.exit(0);
})();

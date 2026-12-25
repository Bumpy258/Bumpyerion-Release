// Steam events and game news on the start page, helper buttons on store pages, and game mode.
const { src, part } = require("./parts"), { JSDOM } = require("jsdom"), main = src("main.rs");
const ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const corner = (when, cfg, feeds, theme) => {
  const asked = [], w = new JSDOM(src("corner.html").replace('"__THEME__"', () => JSON.stringify(theme || {})).replace(/__TOKEN__/g, "tok"), { runScripts: "dangerously", beforeParse(w) {
    const D = w.Date, at = D.parse(when); w.Date = class extends D { constructor(...a) { a.length ? super(...a) : super(at); } static now() { return at; } };
    w.ipc = { postMessage: (m) => { m = JSON.parse(m); if (m.k === "corner_fetch") { if (/feeds\/news|events\.json|pcgamer|gamespot/.test(m.url)) asked.push(m.url); setTimeout(() => w.__feed(m.key, (feeds || (() => ""))(m.url)), 0); } } }; w.fetch = () => new Promise(() => {}); w.HTMLCanvasElement.prototype.getContext = () => null; } }).window;
  if (cfg) w.__cfg(JSON.stringify(cfg));
  return { w, d: w.document, asked, order: () => [...w.document.querySelectorAll("section[data-id]")].map((x) => x.dataset.id) };
};
const wait = () => new Promise((r) => setTimeout(r, 60));
const rss = (...t) => "<rss><channel>" + t.map((x, i) => `<item><title>${x}</title><link>https://store.steampowered.com/n/${encodeURIComponent(x)}</link><pubDate>Thu, ${20 - i} Dec 2026 10:00:00 GMT</pubDate></item>`).join("") + "</channel></rss>";
(async () => {
{
  const ev = (when) => corner(when).d.querySelector(".ev"), txt = (when) => ev(when).textContent;
  ok(/Steam Winter Sale is on now/.test(txt("2026-12-24T21:00:00Z")) && /10days left/.test(txt("2026-12-24T21:00:00Z")) && ev("2026-12-24T21:00:00Z").classList.contains("winter"), "Winter Sale with days left");
  ok(/1hour left/.test(txt("2027-01-04T17:10:00Z")) && /Next on Steam: Desktop Companion Fest/.test(txt("2027-01-04T18:01:00Z")), "ends at 10 am Pacific, then the next one");
  ok(/Spring Sale is on now/.test(txt("2027-03-18T17:01:00Z")) && /Next on Steam: Steam Spring Sale/.test(txt("2027-03-18T16:59:00Z")), "summer time is counted");
  ok(/Next Fest is on now/.test(txt("2027-02-24T12:00:00Z")) && /Witch Fest is on now/.test(txt("2027-04-23T12:00:00Z")), "fests");
  ok(!ev("2028-01-01T00:00:00Z") && corner("2028-01-01T00:00:00Z").d.querySelector(".meme"), "no dates left: no banner, no crash");
  const off = corner("2026-12-24T21:00:00Z", { v: 3, memes: false }); ok(off.d.querySelector(".ev") && !off.d.querySelector(".meme"), "memes can be switched off");
  const m = corner("2026-12-24T21:00:00Z", { v: 3, myMemes: ["mine <b>1</b>", "", 5] }).d.querySelector(".meme"); ok(/Pray to Gabe/.test(m.textContent), "Gabe first during a big sale");
  const all = new Set(); for (let i = 0; i < 600; i++) { const b = m.textContent; m.click(); if (m.textContent === b) all.add("SAME"); all.add(m.textContent); } ok(all.size === 16 && !all.has("SAME") && all.has("mine <b>1</b>"), "a click shows another one, your own too: " + all.size);
  const c1 = corner("2027-10-29T12:00:00Z", null, (u) => /events\.json/.test(u) ? '{"events":[{"name":"<b>Scream</b>","from":"2027-10-28","to":"2027-11-04","look":"spooky"},{"name":"Bad","from":"soon","to":"2027-11-04"},{"name":"Odd","from":"2027-12-01","to":"2027-12-02","look":"constructor"}]}' : "", { events: "https://raw.githubusercontent.com/a/b/main/events.json" });
  ok(!c1.d.querySelector(".ev"), "nothing built in for that day"); await wait(); ok(/<b>Scream<\/b> is on now/.test(c1.d.querySelector(".ev").textContent) && c1.d.querySelector(".ev.spooky") && !/Bad/.test(c1.d.body.textContent), "newer dates from the repo, bad ones skipped");
  const c2 = corner("2026-12-24T21:00:00Z", null, () => "<html>not json", { events: "https://raw.githubusercontent.com/a/b/main/events.json" }); await wait(); ok(/Winter Sale/.test(c2.d.querySelector(".ev").textContent), "a broken answer changes nothing");
}
{
  const c = corner("2026-12-24T21:00:00Z"); ok(c.order().slice(0, 4).join() === "events,dial,gamenews,specials" && !c.order().includes("followed"), "new order, no games list");
  ok(!c.asked.length, "waits to hear which games are here");
  const p = corner("2026-12-24T21:00:00Z", { v: 3, gamenews: { sources: ["mygames"], count: 12, block: ["war", "big sale"] } }, (u) => /\/10\//.test(u) ? rss("Patch 1", "Studio hit by lawsuit", "Warframe crossover", "War begins", "Big SALE!", "Patch 2", "Patch 3") : rss("Other " + (u.match(/app\/(\d+)/) || [])[1]));
  p.w.__games(Array.from({ length: 9 }, (_, i) => ({ id: 10 + i, name: "G" + i, last: 0 }))); await wait();
  const got = [...p.d.querySelectorAll('[data-id="gamenews"] .nw b')].map((x) => x.textContent);
  ok(p.asked.length === 4 && p.asked.every((u) => /^https:\/\/store\.steampowered\.com\/feeds\/news\/app\/1[0-3]\//.test(u)), "official news of the four games played last");
  ok(got.includes("Patch 1") && got.includes("Warframe crossover") && got.includes("Other 11") && !got.some((x) => /lawsuit|War begins|SALE/.test(x)), "drama and blocked words are left out, whole words only: " + got.join("; "));
  ok(got.filter((x) => /Patch|Warframe/.test(x)).length === 3, "one game cannot fill the list");
  const n = corner("2026-12-24T21:00:00Z"); n.w.__games([]); ok(n.asked.length === 4 && n.asked[0].includes("/730/"), "popular games without Steam");
  const old = corner("2026-12-24T21:00:00Z", { v: 2, order: ["sound", "stores", "dial", "games", "specials", "giveaways", "news", "gamenews"], off: ["news", "gamenews", "sound"], gamenews: { sources: ["pcgamer"], count: 4 } });
  ok(old.order().join() === "events,stores,dial,gamenews,specials,giveaways", "an older setup is brought over once: " + old.order()); old.w.__games([]); ok(!old.asked.some((u) => /pcgamer/.test(u)), "other sites start off");
  const f = corner("2026-12-24T21:00:00Z", { v: 3, order: ["dial", "events"] }); f.w.__followed([{ id: 440, name: "<b>Team</b>", price: "$4.99", percent: 50 }]);
  ok(f.order().slice(0, 3).join() === "dial,followed,events" && /<b>Team<\/b>-50%\$4\.99/.test(f.d.querySelector('[data-id="followed"]').textContent) && f.d.querySelector('[data-id="followed"] a').href.endsWith("/app/440/"), "followed games right after Speed Dial, as plain text"); f.w.__followed([]); ok(!f.order().includes("followed"), "gone when nothing is followed");
  const own = corner("2026-12-24T21:00:00Z", { v: 3, order: ["stores", "dial"], off: ["events"] }); ok(own.order()[0] === "stores" && !own.order().includes("events"), "after that your own order stays");
}
{
  const page = (url, o) => { const w = new JSDOM("<body></body>", { runScripts: "outside-only", url }).window; w.ipc = { postMessage() {} }; let js = part("tab_script.js"); if (o) js = js.replace("steam: true", "steam: false"); w.eval(js); w.document.dispatchEvent(new w.Event("DOMContentLoaded")); return w.document; };
  const l = [...page("https://store.steampowered.com/app/440/Team/").querySelectorAll("#__fersteam a")];
  { const got = [], w = new JSDOM("<body><div id=appHubAppName>Team</div></body>", { runScripts: "outside-only", url: "https://store.steampowered.com/app/440/Team/" }).window; w.ipc = { postMessage: (m) => got.push(JSON.parse(m)) }; w.eval(part("tab_script.js")); w.document.dispatchEvent(new w.Event("DOMContentLoaded")); const b = w.document.querySelector("#__ferbell");
    ok(b.style.display === "none" && got.some((m) => m.k === "follow_ask"), "the bell waits for Bumpyerion"); w.__ferBell(false); ok(/Tell me/.test(b.textContent) && b.style.display !== "none", "bell off"); w.__ferBell(true); ok(/Alert is on/.test(b.textContent), "bell on");
    b.click(); ok(!got.some((m) => m.k === "follow"), "a page cannot press it"); b.onclick({ isTrusted: true }); ok(got.some((m) => m.k === "follow" && m.n === "Team"), "you can"); }
  ok(/let Some\(app\) = alerts::app_of\(&url\)/.test(main), "the game comes from the tab's address");
  ok(l.length === 5 && l.every((a) => /440/.test(a.href) && a.target === "_blank" && /^https:/.test(a.href)), "five helper links on a game page");
  ok(!page("https://store.steampowered.com/").querySelector("#__fersteam") && !page("https://evil.com/app/440").querySelector("#__fersteam") && !page("https://store.steampowered.com/app/440", true).querySelector("#__fersteam"), "not elsewhere, and can be turned off");
}
{
  const sent = [], w = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; } }).window, d = w.document;
  const S = { tabs: [{ id: 1, title: "A", url: "https://a.com/", active: true }], settings: { sidebar_sites: [] }, stats: {}, blocked: 0, version: "0.2.0", revision: 0, platform: "windows", downloads: [], vault: {}, logins: [], workspaces: [], scripts: [], kept: [], bookmarks: [], game: "Hades" };
  w.ferrox.state(S); w.ferrox.cmd("settings");
  const shown = () => [...d.querySelectorAll("#panel .card")].filter((c) => c.style.display !== "none").map((c) => c.querySelector("h3").firstChild.textContent);
  w.ferrox.state({ ...S, settings: { sidebar_sites: [], set_cat: "Updates" } }); w.ferrox.panelSet(null); w.ferrox.panelSet("settings"); ok(shown().includes("Updates") && !shown().includes("Themes"), "Settings opens on the stored group");
  const N = (x) => { w.ferrox.panelSet(null); w.ferrox.state({ ...S, ...x }); if (d.querySelector("#menubtn").classList.contains("badge") !== null) d.querySelector("#menubtn").click(); const m = sent.filter((m) => m.cmd === "menu_open").pop().items; d.querySelector("#menubtn").click(); return m.filter((i) => i.d).map((i) => i.l.replace(/\s*\u203A$/, "")); };
  const badge = () => d.querySelector("#menubtn").classList.contains("badge");
  ok(!N({}).length && !badge(), "nothing new: no dots");
  ok(N({ pending: { origin: "https://a.com", username: "me" } }).join() === "Passwords" && badge(), "password dot");
ok(!N({}).length && !badge(), "gone once saved or dismissed");
  ok(N({ dl_active: 1 }).join() === "Downloads" && N({ downloads: [{ id: 3, name: "a.zip", done: true, ok: true, size: 1, total: 1 }] }).join() === "Downloads", "download dot while running and when finished");
  ok(N({ upd: { st: "ready", version: "0.2.0.17" } }).includes("Restart to update") && badge(), "update dot");
  sent.length = 0; N({ upd: { st: "available", version: "0.2.0.17" } }); const it = sent.filter((m) => m.cmd === "menu_open").pop().items; d.querySelector("#menubtn").click(); w.ferrox.menuPick(it.findIndex((i) => /^Update/.test(i.l))); ok(sent.some((m) => m.cmd === "set" && m.set_cat === "Updates") && sent.some((m) => m.cmd === "panel" && m.name === "settings"), "Updates asks for the Updates group");
  sent.length = 0;
  w.ferrox.panelSet("control"); w.ferrox.cmd("control"); ok(/On now: Hades/.test(d.querySelector("#panel").textContent), "game mode shows the game"); d.querySelector('[data-flag="game_mode"]').onclick(); ok(sent.some((m) => m.game_mode === false), "game mode switch");
}
process.exit(0);
})();

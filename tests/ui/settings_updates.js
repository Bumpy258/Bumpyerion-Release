// Grouped settings and the update pop-up.
const { src } = require("./parts"), { JSDOM } = require("jsdom"), main = src("main.rs");
const ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
{
  const sent = [], w = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; } }).window, d = w.document;
  const S = { tabs: [{ id: 1, title: "A", url: "https://a.com/", active: true }], settings: { sidebar_sites: [] }, stats: {}, blocked: 0, version: "0.2.0", revision: 0, platform: "windows", downloads: [], vault: {}, logins: [], workspaces: [], scripts: [], kept: [], bookmarks: [] };
  w.ferrox.state(S); w.ferrox.cmd("settings");
  const $ = (q) => d.querySelector("#panel " + q), all = (q) => [...d.querySelectorAll("#panel " + q)], shown = () => all(".card").filter((c) => c.style.display !== "none").map((c) => c.querySelector("h3").firstChild.textContent), seen = new Set();
  ok(!shown().length && $("#sethome").style.display === "" && !$("#setback") && all(".gh").map((g) => g.textContent).join() === "Your Bumpyerion,Browsing,Safety,About" && all(".srow svg").length === all(".srow").length, "a first page with groups and icons");
  $('[data-bool="adblock"]').onclick(); ok(sent[sent.length - 1].adblock === true, "quick switch");
  const names = all("[data-setcat]").map((c) => c.dataset.setcat), open = (k) => { w.ferrox.state({ ...S, settings: { ...S.settings, set_cat: k } }); };
  for (const k of names) { $(`[data-setcat="${k}"]`).onclick(); if (sent[sent.length - 1].set_cat !== k) ok(false, k); open(k); if (!shown().length) ok(false, "empty page " + k); shown().forEach((t) => seen.add(t)); }
  const cards = all(".card"); ok(names.length === 12 && seen.size === cards.length, "every settings card is on a page: " + cards.map((c) => c.querySelector("h3").firstChild.textContent).filter((t) => !seen.has(t)).join());
  open("Look"); ok(shown().join() === "Theme,Start page background,Layout" && $("#sethome").style.display === "none", "one page at a time"); $("#setback").onclick(); ok(sent[sent.length - 1].set_cat === "", "back to the first page");
  const h = $(".help"), qm = $(".qm"); ok(h.style.display === "none", "help is hidden"); qm.onclick({ stopPropagation() {} }); ok(h.style.display === "block", "until ? is pressed");
  open("Import and backup"); ok(all(".keep").some((k) => /plain text/.test(k.textContent) && k.style.display !== "none"), "warnings stay in sight");
  open(""); const q = $("#setq"); q.value = "backup"; q.oninput({ target: q }); ok(shown().includes("Backup and restore") && shown().length < 5 && $("#sethome").style.display === "none", "search looks everywhere"); q.value = "zzzz"; q.oninput({ target: q }); ok(!shown().length && $("#setnone").style.display === "", "nothing found: says so");
}
{
  const html = main.split('const TOAST_HTML: &str = r#"')[1].split('"#;')[0], got = [], t = (init) => new JSDOM(html, { runScripts: "dangerously", beforeParse(w) { w.__init = init; w.ipc = { postMessage: (m) => got.push(m) }; } }).window.document;
  const d = t({ title: "New Bumpyerion version: v0.2.0.15", text: "<b>x</b>", go: "Restart to update", look: { accent: "#223388" } }); ok(/v0\.2\.0\.15/.test(d.body.textContent) && d.getElementById("s").textContent === "<b>x</b>" && !d.querySelector("#s b") && d.getElementById("go").textContent === "Restart to update", "pop-up: any note, as plain text"); d.getElementById("go").click(); d.getElementById("no").click(); ok(got.join() === "go,no", "its buttons answer");
}
{
  const sent = [], w = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; } }).window, d = w.document;
  const S = { tabs: [{ id: 1, title: "A", url: "https://a.com/", active: true }], settings: { sidebar_sites: [], free_alerts: ["steam", "gog"] }, followed: [{ id: 440, name: "<i>Team</i>", price: "$4.99", percent: 50 }], stats: {}, blocked: 0, version: "0.2.0", revision: 0, platform: "windows", downloads: [], vault: {}, logins: [], workspaces: [], scripts: [], kept: [], bookmarks: [] };
  w.ferrox.state(S); w.ferrox.cmd("settings");
  const click = (s) => { sent.length = 0; const e = d.querySelector(s); e.onclick({ target: e }); return sent.slice(); };
  ok(/<i>Team<\/i> \$4\.99 \(-50%\)/.test(d.querySelector("#panel").textContent), "followed game with its price, as plain text");
  ok(click('[data-unfollow="440"]').some((m) => m.cmd === "unfollow" && m.id === 440), "stop following");
  ok(click('[data-free="epic"]')[0].free_alerts.join() === "steam,gog,epic" && click('[data-free="steam"]')[0].free_alerts.join() === "gog", "pick stores for free games");
  ok(click('[data-alert="sale"]')[0].on === false && click('[data-bool="alerts_quiet"]')[0].alerts_quiet === true, "alerts can be switched off, one kind or all");
  w.ferrox.panelSet(null); w.ferrox.state({ ...S, settings: { ...S.settings, alerts_off: ["sale"], alert_hours: 0 }, past_alerts: [{ t: 1798000000, title: "<b>Hades</b>", text: "Free to keep (GOG)", url: "https://x.com/a" }, { t: 1, title: "Odd", text: "", url: "javascript:1" }] }); w.ferrox.panelSet("settings");
  ok(click('[data-alert="sale"]')[0].on === true && d.querySelector("#alerthrs").value === "0" && /<b>Hades<\/b> Free to keep \(GOG\)/.test(d.querySelector("#panel").textContent), "past alerts as plain text");
  ok(d.querySelectorAll("[data-past]").length === 1 && click('[data-past="0"]')[0].i === 0 && click("#pastclear")[0].cmd === "alerts_clear", "open a past alert, or clear the list");
  ok(!click("#goback").length && click("#goback")[0].cmd === "update_back", "going back asks twice");
  ok(click("#report")[0].cmd === "report", "problem report");
  ok(click("#dldir")[0].cmd === "dl_folder" && !d.querySelector("#dldef") && click('[data-bool="download_ask"]')[0].download_ask === true, "choose a download folder, or ask each time");
  w.ferrox.state({ ...S, settings: { ...S.settings, download_dir: "D:\\Games\\<b>Mods</b>" } }); w.ferrox.panelSet(null); w.ferrox.panelSet("settings"); ok(/D:\\Games\\<b>Mods<\/b>/.test(d.querySelector("#panel").textContent) && click("#dldef")[0].download_dir === "", "shows the folder, and back to Downloads");
}
{
  const html = main.split('const TOAST_HTML: &str = r#"')[1].split('"#;')[0], got = [], t = (init) => new JSDOM(html, { runScripts: "dangerously", beforeParse(w) { w.__init = init; w.ipc = { postMessage: (m) => got.push(m) }; } }).window.document;
  const a = t({ title: "A", text: "b", go: "Get it", no: "Later", kind: "free" }); a.querySelector("#off").click(); ok(got.join() === "off" && /Bumpyerion alert/.test(a.body.textContent), "says it is from Bumpyerion, and can be turned off");
  ok(!t({ title: "A", text: "b", go: "Replace", no: "Keep both", kind: "" }).querySelector("#off"), "questions about downloads stay");
}
process.exit(0);

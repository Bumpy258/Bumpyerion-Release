// Grouped settings and the update pop-up.
const { src } = require("./parts"), { JSDOM } = require("jsdom"), main = src("main.rs");
const ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
{
  const sent = [], w = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; } }).window, d = w.document;
  const S = { tabs: [{ id: 1, title: "A", url: "https://a.com/", active: true }], settings: { sidebar_sites: [] }, stats: {}, blocked: 0, version: "0.2.0", revision: 0, platform: "windows", downloads: [], vault: {}, logins: [], workspaces: [], scripts: [], kept: [], bookmarks: [] };
  w.ferrox.state(S); w.ferrox.cmd("settings");
  const cards = [...d.querySelectorAll("#panel .card")], shown = () => cards.filter((c) => c.style.display !== "none").map((c) => c.querySelector("h3").textContent), seen = new Set();
  const chips = [...d.querySelectorAll("[data-setcat]")]; chips.forEach((c) => { c.onclick(); shown().forEach((t) => seen.add(t)); });
  ok(seen.size === cards.length, "every settings card is in a group: " + cards.map((c) => c.querySelector("h3").textContent).filter((t) => !seen.has(t)).join());
  chips[0].onclick(); ok(shown().join() === "Theme,Start page background,Layout", "one group at a time"); const q = d.querySelector("#setq"); q.value = "backup"; q.oninput({ target: q }); ok(shown().includes("Backup and restore") && shown().length < 5, "search looks everywhere");
}
{
  const html = main.split('const TOAST_HTML: &str = r#"')[1].split('"#;')[0], got = [], t = (init) => new JSDOM(html, { runScripts: "dangerously", beforeParse(w) { w.__init = init; w.ipc = { postMessage: (m) => got.push(m) }; } }).window.document;
  const d = t({ version: "0.2.0.15", ready: true, look: { accent: "#223388" } }); ok(/v0\.2\.0\.15/.test(d.body.textContent) && d.getElementById("go").textContent === "Restart to update", "pop-up: ready"); d.getElementById("go").click(); d.getElementById("no").click(); ok(got.join() === "go,no", "its buttons");
  ok(t({ version: "1", ready: false }).getElementById("go").textContent === "Update now", "pop-up: available");
}
process.exit(0);

// What's new (sorted by version) and the welcome tour.
const { src, top } = require("./parts"), { JSDOM } = require("jsdom"), main = src("main.rs"), news = JSON.parse(top("news.json"));
const ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const seen = (v) => { const n = v.split(".").map(Number); return n[2] * 1000 + n[3]; }, rev = +top("revision.txt"), base = { tabs: [{ id: 1, title: "A", url: "https://a.com/", active: true }], settings: { sidebar_sites: [{ name: "Discord", url: "https://discord.com/app", mode: "" }], theme: "crimson" }, stats: {}, blocked: 0, version: news[0].v.split(".").slice(0, 3).join("."), revision: rev, news_from: seen(news[2].v), platform: "windows", downloads: [], vault: {}, logins: [], workspaces: [], scripts: [], kept: [], bookmarks: [] };
const open = (panel, st = {}) => {
  const sent = [], S = { ...base, ...st }, w = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; Object.assign(w, { __ov: true, __ovPanel: panel, __ovState: S }); } }).window;
  const d = w.document; return { w, d, S, sent, p: d.querySelector("#panel"), click: (s) => { const e = d.querySelector(s); e.onclick({ target: e }); } };
};
const num = (v) => v.split(".").map(Number).reduce((a, n) => a * 1000 + n, 0);
{
  const cargo = top("Cargo.toml").match(/^version = "([^"]+)"/m)[1];
  ok(news[0].v === cargo + "." + top("revision.txt").trim(), "news.json starts with this version");
  ok(news.every((v, i) => !i || num(v.v) < num(news[i - 1].v)), "newest first");
  ok(news.every((v) => v.date && v.items.length && v.items.every((x) => ["new", "better", "fixed"].includes(x[0]) && x[1] && x[2] && x[3])), "every line has a label, an icon, a title and a text");
  const cats = src("ui.html").match(/const SET_GROUPS = \[([^]+?)\n  \];/)[1], html = src("ui.html");
  ok(news.flatMap((v) => v.items).filter((x) => x[4]).every((x) => { const [p, c] = x[4].split(":"); return html.includes(`panel === "${p}"`) && (!c || cats.includes(`["${c}", "`)); }), "every Try it button leads somewhere");
}
{
  const { p, sent, click, d } = open("whatsnew"), v = [...p.querySelectorAll("details")];
  ok(v.length === news.length && v[0].open && v[1].open && !v[2].open, "versions you missed are open, older ones folded");
  ok(p.querySelectorAll("summary .tag").length === 2 && p.classList.contains("bigp") && !d.querySelector("#ppin"), "marked new for you; a card without a pin");
  click('[data-goto="settings:Browsing"]'); ok(sent.some((m) => m.set_cat === "Browsing") && sent.some((m) => m.cmd === "panel" && m.name === "settings"), "Try it opens the right settings");
  const n = open("whatsnew", { news_from: seen(news[0].v) }).p; ok(n.querySelector("details").open && !n.querySelector("summary .tag"), "nothing missed: only the newest is open");
}
{
  const { p, sent, click, w, S, d } = open("welcome"); ok(/Welcome to Bumpyerion/.test(p.textContent) && p.querySelectorAll(".dots i").length === 4, "tour starts with the look");
  click('[data-tourth="neon"]'); ok(sent.some((m) => m.theme === "neon" && m.look && m.look.bg), "pick a theme");
  click("#tournext"); click("#impfind"); ok(sent.some((m) => m.cmd === "imp_detect"), "look for browsers"); w.ferrox.impList([{ i: 0, name: "<b>Opera</b>", n: 5 }]); ok(/<b>Opera<\/b>/.test(p.textContent) && d.querySelector("[data-imp]"), "import from one");
  click("#tournext"); const on = d.querySelector(".tourbody .chip.on"); ok(on.textContent === "Discord", "apps you have are marked");
  on.onclick(); ok(sent.filter((m) => m.cmd === "sites_set").pop().sites.length === 0, "remove an app"); [...d.querySelectorAll(".tourbody .chip")].find((c) => c.textContent === "Reddit").onclick(); ok(sent.filter((m) => m.cmd === "sites_set").pop().sites.map((s) => s.name).join() === "Discord,Reddit", "add an app");
  click("#tourback"); ok(/bookmarks/.test(p.textContent), "back"); click("#tournext"); click("#tournext"); ok(d.querySelector("#defbrowser") && d.querySelector("#tournext").textContent === "Done", "last step"); click("#tournext"); ok(sent.some((m) => m.cmd === "panel" && m.open === false), "done closes it");
}
ok(/tour: first_run/.test(main) && /news_from < seen_number\(\)/.test(main), "tour only on the very first start, pop-up only after an update");
process.exit(0);

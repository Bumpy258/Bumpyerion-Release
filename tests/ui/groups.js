// Tab groups with names, the game timer and the Steam wishlist.
const { src } = require("./parts"), { JSDOM } = require("jsdom"), ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const mk = (name, S, ask) => { const sent = [], w = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; if (name) { w.__ov = true; w.__ovPanel = name; w.__ovAsk = ask || null; w.__ovState = S; } } }).window; if (!name) w.ferrox.state(S); return { w, sent, d: w.document, p: w.document.querySelector("#panel"), last: (c) => sent.filter((m) => m.cmd === c).pop() }; };
const tab = (id, group, active) => ({ id, title: "T" + id, url: `https://t${id}.com/`, group, active: !!active });
const base = { tabs: [tab(1, 0, true), tab(2, 2), tab(3, 2)], settings: { sidebar_sites: [], group_names: ["", "<b>School</b>"] }, stats: {}, blocked: 0, version: "0.2.0", revision: 0, platform: "windows", downloads: [], workspaces: [{ name: "Old", n: 2, g: 3 }, { name: "Set", n: 1, g: 0 }], scripts: [], kept: [], bookmarks: [], logins: [], vault: {} };
{
  const b = mk(null, base), rows = () => b.last("sub_open").items, names = () => rows().filter((i) => i.l || i.h).map((i) => i.h || i.l), pick = (l) => b.w.ferrox.subPick(rows().findIndex((i) => i.l && i.l.startsWith(l)), "");
  ok(b.d.querySelector(".gchip").textContent.startsWith("<b>School</b>") && !b.d.querySelector(".gchip b"), "the group has its own name, as plain text");
  b.d.querySelector("#menubtn").click(); b.w.ferrox.menuSub(b.last("menu_open").items.findIndex((i) => /^Tab groups/.test(i.l)), 0);
  ok(names().join("|") === "New group with this tab|Open now|<b>School</b>  \u203A|Kept for later|Old  \u203A" && rows().some((i) => i.c === "#ffb020"), "open and kept groups, with their colour");
  pick("<b>School"); ok(names().includes("T2") && names().includes("Close 2 tabs"), "one step in: its tabs"); pick("Add this tab"); ok(b.last("group").g === 2 && b.last("group").do === "add", "add this tab");
  b.d.querySelector("#menubtn").click(); b.w.ferrox.menuSub(b.last("menu_open").items.findIndex((i) => /^Tab groups/.test(i.l)), 0); pick("Old"); pick("Open 2"); ok(b.last("ws_open").name === "Old" && b.last("ws_open").replace === false, "a kept group opens beside the rest");
  b.d.querySelector("#menubtn").click(); b.w.ferrox.menuSub(b.last("menu_open").items.findIndex((i) => /^Tab groups/.test(i.l)), 0); pick("New group"); const g = b.sent.filter((m) => m.cmd === "group").slice(-1)[0]; ok(g.g === 1 && g.do === "add" && b.last("panel").name === "tabmenu", "new group takes a free colour and asks for a name");
}
{
  const b = mk("tabmenu", base, JSON.stringify({ t: 2 })), q = (s) => b.p.querySelector(s); q("#gpname").value = "Games"; q("#gpsave").click(); ok(b.last("group").do === "name" && b.last("group").name === "Games" && b.last("group").g === 2, "rename"); q("#gpkeep").click(); ok(b.last("group").do === "save", "keep for later");
  ok(!/Old/.test(mk("workspaces", base).p.textContent) && /Set/.test(mk("workspaces", base).p.textContent), "workspaces and groups are not mixed up");
}
{
  const b = mk("control", { ...base, play: { now: ["Hades", 4000], days: [[["Hades", 4000], ["<i>x</i>", 120]], [["Hades", 9000]]] } }), t = b.p.textContent; ok(/Playing now: Hades/.test(t) && /1h 06m/.test(t) && /1h 08m/.test(t) && /2h 30m/.test(t) && !b.p.querySelector(".row i:not(.sw)"), "game timer: now, today and the week"); const s = b.p.querySelector("#breakmin"); s.value = "60"; s.onchange({ target: s }); ok(b.last("set").break_min === 60, "break reminder");
  const st = mk("settings", { ...base, settings: { sidebar_sites: [], set_cat: "Alerts" }, followed: [{ id: 1, name: "a", price: "" }, { id: 2, name: "b", price: "" }, { id: 3, name: "c", price: "" }, { id: 4, name: "d", price: "" }] }); st.p.querySelector("#wishget").click(); ok(st.last("wish_get"), "wishlist"); st.p.querySelector("#unfall").click(); ok(!st.last("unfollow_all"), "remove all asks first"); st.p.querySelector("#unfall").click(); ok(st.last("unfollow_all"), "then does it");
}
process.exit(0);

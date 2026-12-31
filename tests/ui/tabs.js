// The tab bar: only what changed is drawn again, icons, loading, and a click that falls into a change.
const { JSDOM } = require("jsdom"), { src } = require("./parts");
const sent = [], ok = (c, m) => { console.log(c ? "ok   " + m : "FAIL " + m); if (!c) process.exitCode = 1; };
const w = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; } }).window, d = w.document;
let tabs = [{ id: 1, title: "One", url: "https://one.example/a", active: true }, { id: 2, title: "Two", url: "https://two.example/" }, { id: 3, title: "Three", url: "https://three.example/", hibernated: true }];
const state = (se = {}) => w.ferrox.state({ tabs: tabs.map((t) => ({ ...t })), settings: { sidebar_sites: [], ...se }, stats: {}, blocked: 0, version: "0.2.0", downloads: [], workspaces: [], scripts: [], kept: [], logins: [], vault: {}, pending: null, side: null, bookmarks: [] });
const el = (id) => d.querySelector(`#tabs .tab[data-id="${id}"]`), last = (c) => sent.filter((m) => m.cmd === c).pop();
state(); const one = el(1), two = el(2), img = one.querySelector("img.fav"); let made = 0;
new w.MutationObserver((l) => made += l.length).observe(d.querySelector("#tabs"), { childList: true, subtree: true, attributes: true, characterData: true });
new w.MutationObserver((l) => made += l.length).observe(d.body, { childList: true, subtree: true, characterData: true });
state(); state();
setTimeout(() => {
  ok(made === 0, "the same again: nothing is touched (" + made + ")");
  tabs[1].title = "Two (1)"; tabs[1].audible = true; state();
  ok(el(1) === one && el(2) === two && one.querySelector("img.fav") === img && two.querySelector(".tt").textContent === "Two (1)" && two.querySelector(".aud"), "a new title changes that title, and no element goes");
  two.dispatchEvent(new w.MouseEvent("mousedown", { bubbles: true })); tabs[1].title = "Two (2)"; state(); d.querySelector('[data-id="2"] .tt').dispatchEvent(new w.MouseEvent("click", { bubbles: true }));
  ok(last("activate").id === 2 && two.classList.contains("active") && !one.classList.contains("active"), "a click counts when the name changes in between, and shows at once");
  two.querySelector("[data-mute]").click(); ok(last("tab_mute").id === 2, "mute"); two.querySelector(".x").click(); ok(last("close_tab").id === 2, "close");
  w.ferrox.icons({ "https://one.example": "data:image/png;base64,AAAA" }); ok(one.querySelector("img.fav").src.startsWith("data:image/png"), "the site's own icon");
  const f = two.querySelector("img.fav"); ok(f.src === "https://two.example/favicon.ico", "or the usual place"); f.dispatchEvent(new w.Event("error")); ok(two.querySelector(".fl").textContent === "T", "or its first letter"); state(); ok(two.querySelector(".fl"), "and that stays");
  ok(el(3).querySelector("img.fav") && el(3).querySelector(".zz"), "a sleeping tab keeps its icon");
  tabs[0].loading = true; state(); ok(one.querySelector(".spin"), "it turns while it loads"); state({ tab_spinner: false }); ok(!one.querySelector(".spin"), "with a switch"); tabs[0].loading = false;
  tabs = [tabs[2], tabs[0], { id: 9, title: "<b>x", url: "" }]; state(); ok([...d.querySelectorAll("#tabs .tab")].map((x) => x.dataset.id).join() === "3,1,9" && el(1) === one && el(9).querySelector(".tt").textContent === "<b>x" && d.querySelector("#tabs").lastElementChild.id === "plus", "moved, closed and new");
  tabs[1].group = tabs[2].group = 2; state(); const chip = d.querySelector(".gchip"); ok(chip.nextElementSibling === one, "a group has its name in front"); chip.click(); ok(!el(9) && el(1), "folded: only the one in front"); chip.click(); ok(el(9), "and open again");
  tabs.forEach((t) => delete t.group); state(); ok(!d.querySelector(".gchip"), "the name goes with the group");
  process.exit();
}, 30);

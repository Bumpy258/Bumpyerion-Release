// Right-click or hold Back and Forward: the list of pages.
const { src } = require("./parts"), { JSDOM } = require("jsdom"), ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const sent = [], w = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; } }).window, all = (c) => sent.filter((m) => m.cmd === c), last = (c) => all(c).pop();
const b = w.document.querySelector("#back"), ev = (e, t, o = {}) => e.dispatchEvent(new w.MouseEvent(t, { bubbles: true, cancelable: true, ...o })); b.disabled = false;
(async () => {
  ev(b, "mousedown"); ev(b, "mouseup"); ev(b, "click"); ok(last("shortcut").k === "back" && !all("nav_list").length, "a click is one step back");
  ev(b, "contextmenu"); ok(last("nav_list").dir === -1, "right-click asks for the list");
  ev(b, "mousedown"); await new Promise((r) => setTimeout(r, 550)); ev(b, "mouseup"); ev(b, "click"); ok(all("nav_list").length === 2 && all("shortcut").length === 1, "hold: the list, and no step");
  w.ferrox.navMenu([{ n: -1, title: "e - Search", url: "https://www.google.com/search?q=e" }, { n: -2, title: "", url: "" }]); const m = last("menu_open").items;
  ok(m.length === 4 && m[0].l === "e - Search" && m[0].u === "https://www.google.com/favicon.ico" && m[1].l === "Bumpy Corner" && m[2].sep && m[3].l === "Show full history", "pages with icons, then the history");
  w.ferrox.menuPick(1, ""); ok(last("nav_go").n === -2, "goes there in one go"); w.ferrox.navMenu([{ n: -1, title: "a", url: "https://a.com/" }]); w.ferrox.menuPick(2, ""); ok(last("shortcut").k === "history", "full history"); process.exit(0);
})();

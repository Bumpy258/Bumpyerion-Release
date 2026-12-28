// Side panels: awake, asleep, and the right-click menu of their icons.
const { src } = require("./parts"), { JSDOM } = require("jsdom"), ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const sent = [], w = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; w.matchMedia = () => ({ matches: false, addEventListener() {} }); } }).window, d = w.document;
const sites = [{ name: "One", url: "https://one.com/", mode: "" }, { name: "Two", url: "https://two.com/", mode: "" }, { name: "Three", url: "https://three.com/", mode: "" }];
const state = (x, set) => w.ferrox.state({ tabs: [{ id: 1, title: "A", url: "https://a.com/", active: true }], settings: { sidebar_sites: sites, nap_sites: [], awake_panels: true, ...set }, stats: {}, blocked: 0, version: "0.2.0", revision: 0, platform: "windows", downloads: [], kept: [], slept: [], ...x });
const icons = () => [...d.querySelectorAll("#sites .sbtn")], menu = (i) => { icons()[i].dispatchEvent(new w.MouseEvent("contextmenu", { bubbles: true, cancelable: true })); return sent.filter((m) => m.cmd === "menu_open").pop().items.map((x) => x.l).filter(Boolean); };
state({ side: { name: "One", site: "https://one.com/", unread: 0 }, kept: [{ site: "https://two.com/", unread: 3 }], slept: ["https://three.com/"] });
ok(icons()[1].classList.contains("kept") && icons()[1].dataset.n === "3" && icons()[2].classList.contains("asleep") && !icons()[0].classList.contains("asleep"), "awake with a count, and asleep");
ok(menu(0).includes("Sleep") && menu(1).includes("Sleep") && !menu(2).includes("Sleep") && menu(2).includes("Sleep all panels"), "only an awake panel can sleep");
const pick = (l) => { const it = sent.filter((m) => m.cmd === "menu_open").pop().items; w.ferrox.menuPick(it.findIndex((x) => x.l === l)); return sent[sent.length - 1]; };
if (w.ferrox.menuPick) { menu(1); const m = pick("Sleep"); ok(m.cmd === "side_sleep" && m.url === "https://two.com/", "sleep that one"); menu(1); ok(pick("Sleep when I close it").cmd === "side_nap", "sleep when closed"); }
state({}, { awake_panels: false }); ok(!menu(0).includes("Sleep when I close it"), "not needed when all of them sleep");
process.exit(0);

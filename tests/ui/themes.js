// Themes, the theme maker, animations and the memory button on side panels.
const { src, part } = require("./parts"), { JSDOM } = require("jsdom");
const ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const base = { tabs: [{ id: 1, title: "A", url: "https://a.com/", active: true }], settings: { sidebar_sites: [], theme: "crimson", motion: "calm", my_themes: [] }, stats: {}, blocked: 0, version: "0.2.0", revision: 0, platform: "windows", downloads: [], vault: {}, logins: [], workspaces: [], scripts: [], kept: [], bookmarks: [] };
const ui = (se = {}, st = {}) => {
  const sent = [], S = { ...base, ...st, settings: { ...base.settings, ...se } }, d = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; } });
  d.window.ferrox.state(S);
  return { w: d.window, d: d.window.document, sent, S, last: () => sent.filter((m) => m.cmd === "set").pop() };
};
{
  const { sent } = ui({ theme: "violet" });
  ok(sent.some((m) => m.look && m.look.accent === "#a855f7" && m.look.bg === ""), "old colour choice is carried over");
}
{
  const { w, d, last } = ui(); w.ferrox.cmd("themes");
  const ids = [...d.querySelectorAll("[data-th]")].map((x) => x.dataset.th);
  ok(["neon", "code", "ember", "space", "frost", "sunset", "steel", "aero", "clean"].every((i) => ids.includes(i)), "nine new themes");
  const fx = new Set(src("control.rs").match(/EFFECTS: &\[&str\] = &\[([^\]]+)/)[1].match(/\w+/g)), draw = src("corner.html");
  let good = true;
  ids.forEach((i) => { d.querySelector(`[data-th="${i}"]`).onclick(); const l = last().look; if (!fx.has(l.fx) || (l.fx !== "none" && !new RegExp(`^    ${l.fx}: function`, "m").test(draw)) || !["bg", "bg2", "bg3", "line", "fg", "dim", "accent", "accent2"].every((k) => l[k] === "" || /^#[0-9a-f]{6}$/.test(l[k]))) { good = false; console.log("bad", i, l); } });
  ok(good, "every theme has real colours and an animation that exists");
}
{
  const look = { bg: "#101010", bg2: "#202020", bg3: "#303030", line: "#404040", fg: "#ffffff", dim: "#999999", accent: "#223388", accent2: "#5566aa", fx: "stars" };
  const { d } = ui({ theme: "my:X", look, appearance: "light", glow: true });
  const s = d.body.style;
  ok(s.getPropertyValue("--bg") === "#101010" && !d.body.classList.contains("light"), "full theme colours the app, even with Light chosen");
  ok(s.getPropertyValue("--on") === "#fff", "white text on dark buttons"); ok(d.body.classList.contains("glow") && d.body.classList.contains("mo"), "glow and animations on");
  ok(!ui({ motion: "off", look }).d.body.classList.contains("mo"), "animations off");
  ok(ui({ theme: "clean", appearance: "light" }).d.body.classList.contains("light"), "Clean follows Light");
}
{
  const { w, d, last, S } = ui(); w.ferrox.cmd("themes");
  const i = d.querySelector('[data-mk="accent"]'); i.value = "#00ff00"; i.onchange();
  ok(last().theme === "custom" && last().look.accent === "#00ff00" && /^#/.test(last().look.dim), "maker previews live");
  d.querySelector("#mksave").onclick(); ok(/name/.test(d.querySelector("#mkmsg").textContent), "needs a name");
  d.querySelector("#mkname").value = "Zed <b>"; d.querySelector("#mksave").onclick(); const m = last();
  ok(m.theme === "my:Zed <b>" && m.my_themes.length === 1, "saves");
  w.ferrox.state({ ...S, settings: { ...S.settings, theme: m.theme, look: m.look, my_themes: m.my_themes } });
  ok(d.querySelector("#thshare") && !d.querySelector(".thc b"), "can be shared; the name is shown as plain text");
  d.querySelector("[data-thdel]").onclick({ stopPropagation() {} }); ok(last().my_themes.length === 0, "delete");
}
{
  const { w, d, S } = ui(); ok(!d.querySelector(".tab.in"), "no slide-in at startup");
  w.ferrox.state({ ...S, tabs: [...S.tabs, { id: 2, title: "B", url: "https://b.com/" }] });
  ok(d.querySelectorAll(".tab.in").length === 1 && d.querySelector(".tab.in").dataset.id === "2", "only the new tab slides in");
}
{
  const calls = {}; let raf = [];
  const html = src("corner.html").replace('"__THEME__"', JSON.stringify({ look: { bg: "#050814", accent: "#8fb4ff", accent2: "#d5e2ff", fx: "stars" }, motion: "calm", hold: false }));
  const w = new JSDOM(html, { runScripts: "dangerously", beforeParse(w) {
    w.fetch = () => new Promise(() => {}); w.ipc = { postMessage() {} }; w.requestAnimationFrame = (f) => raf.push(f);
    Object.defineProperty(w.document, "hidden", { get: () => false });
    const g = new Proxy({}, { get: (t, k) => k in t ? t[k] : (...a) => { calls[k] = (calls[k] || 0) + 1; return { addColorStop() {} }; }, set: (t, k, v) => ((t[k] = v), true) });
    w.HTMLCanvasElement.prototype.getContext = () => g;
  } }).window;
  const step = (t) => { const r = raf; raf = []; r.forEach((f) => f(t)); };
  step(100); ok(calls.arc > 50, "start page draws the animation"); ok(raf.length === 1, "and keeps going");
  const th = (o) => w.__theme({ look: { bg: "#050814", accent: "#8fb4ff", accent2: "#d5e2ff", fx: "stars" }, motion: "calm", hold: false, ...o });
  th({ hold: true }); step(200); const n = calls.arc; step(300); ok(raf.length === 0 && calls.arc === n, "stops while a game is in front");
  th({}); ok(raf.length === 1, "starts again after");
  let at = 1000;
  for (const fx of ["grid", "rain", "embers", "snow", "sunset", "sweep", "bubbles"]) { const b = JSON.stringify(calls); th({ look: { accent: "#ff0000", accent2: "#00ff00", fx } }); step((at += 200)); step((at += 200)); ok(JSON.stringify(calls) !== b, fx + " draws"); }
  th({ motion: "off" }); step(9000); ok(raf.length === 0, "off means off");
  ok(w.document.documentElement.style.getPropertyValue("--ac") === "#8fb4ff", "start page follows the theme colour");
}
{
  const sent = [], w = new JSDOM(part("head.html"), { runScripts: "dangerously", beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; } }).window, k = w.document.getElementById("sleep");
  w.__set({ name: "Discord" }); k.onclick(); ok(sent[0].a === "sleep", "sleep button works");
  const { w: w2, d } = ui({}, { kept: [{ site: "x" }] }); w2.ferrox.cmd("settings"); ok(!/Keep panels loaded/.test(d.querySelector("#panel").textContent), "gone from Settings"); w2.ferrox.cmd("control"); ok(d.querySelector("#keepclear"), "unload button in Bumpy Control");
}
{
  // A theme with its own picture: made, changed, undone, shared.
  const D = "data:image/png;base64,iVBORw0KGgo=", ID = "0123456789abcdef", look = { bg: "#101010", bg2: "#202020", bg3: "#303030", line: "#404040", fg: "#ffffff", dim: "#999999", accent: "#22aaff", accent2: "#5566aa", fx: "none", pic: ID, wide: true, blur: 4, dark: 30, glass: 40, font: "georgia", round: 9, tab: "#663399" };
  const { w, d, last, S, sent } = ui({ theme: "custom", look }); const b = d.body, v = (k) => b.style.getPropertyValue(k);
  ok(!b.classList.contains("pic"), "no picture yet: nothing see-through"); w.ferrox.themePic(ID, D);
  ok(b.classList.contains("pic") && v("--pic").includes(D) && v("--glass") === "60%" && v("--blur") === "4px" && v("--rnd") === "8px" && v("--tabC") === "#663399" && /Georgia/.test(b.style.fontFamily), "picture, blur, see-through, corners, tab and font");
  w.ferrox.themePic(ID, 'data:image/png;base64,AA");x{'); ok(!b.classList.contains("pic"), "only a real picture gets in"); w.ferrox.themePic(ID, D);
  w.ferrox.cmd("themes"); const r = d.querySelector('[data-mr="blur"]'); r.value = "10"; r.oninput(); ok(v("--blur") === "10px" && !last(), "a slider shows at once, and saves when you let go"); r.onchange(); ok(last().look.blur === 10 && last().look.pic === ID && last().theme === "custom", "and keeps the rest");
  const c = d.querySelector('[data-mk="accent"]'); c.value = "#00ff00"; c.onchange(); ok(last().look.accent === "#00ff00" && last().look.pic === ID && last().look.font === "georgia", "another colour keeps the picture");
  w.ferrox.state({ ...S, settings: { ...S.settings, look: last().look } }); d.querySelector("#mkundo").onclick(); ok(last().look.accent === "#22aaff", "undo");
  w.ferrox.state(S); d.querySelector("#mkname").value = "Mine"; d.querySelector("#mksave").onclick(); ok(last().my_themes[0].look.pic === ID && last().my_themes[0].look.round === 9, "saved with everything"); d.querySelector("#mknopic").onclick(); const t = sent.filter((m) => m.cmd === "theme_pic").pop(); ok(t && t.data === "" && t.look.pic === "", "picture off");
}
{
  const { w, d, sent } = ui({ theme: "crimson" }); w.ferrox.cmd("themes"); const f = new w.File([JSON.stringify({ ferrox_theme: 1, name: "Pal", look: { bg: "#111111" }, pic: "data:image/gif;base64,AAAAAAAAAAAAAAAAAAAAAAAA" })], "a.json");
  Object.defineProperty(d.querySelector("#thfile"), "files", { value: [f] }); d.querySelector("#thfile").onchange({ target: d.querySelector("#thfile") });
  setTimeout(() => { const t = sent.filter((m) => m.cmd === "theme_pic").pop(); ok(t && t.name === "Pal" && t.data.startsWith("data:image/gif"), "a friend's theme brings its picture"); }, 80);
}
setTimeout(() => process.exit(), 400);

// Mouse gestures, and the QR code of "Send to phone".
const { src, part } = require("./parts"), { JSDOM } = require("jsdom"), ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const page = (linux) => {
  const sent = [], w = new JSDOM('<p id=p>x</p><canvas id=map></canvas>', { runScripts: "outside-only", url: "https://a.com/" }).window, d = w.document; w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) };
  w.eval(part("tab_script.js").replace("swipe: false", "swipe: true").replace(/!e\.isTrusted/g, "false").replace(/e\.isTrusted/g, "true"));
  const ev = (t, x, y, o) => { const e = new w.MouseEvent(t, { bubbles: true, cancelable: true, composed: true, clientX: x, clientY: y, button: 2, buttons: 2, ...o }); (d.getElementById((o || {}).on || "p")).dispatchEvent(e); return e; };
  return { w, d, go(path, o) { sent.length = 0; let x = 300, y = 300; ev("mousedown", x, y, o); if (linux) ev("contextmenu", x, y, o); for (const c of path) for (let i = 0; i < 4; i++) { x += { L: -20, R: 20 }[c] || 0; y += { U: -20, D: 20 }[c] || 0; ev("mousemove", x, y, o); } const sign = [...d.documentElement.children].pop().textContent; ev("mouseup", x, y, { ...o, buttons: 0 }); if (!linux) ev("contextmenu", x, y, o); return sent.filter((m) => /^(swipe|ctx)$/.test(m.k)).map((m) => m.d || m.k).join() + (path && !(o || {}).on ? " " + sign : ""); } };
};
for (const linux of [false, true]) {
  const p = page(linux), on = linux ? " (Linux)" : "";
  ok(p.go("") === "ctx", "a right-click is a right-click" + on); ok(p.go("L") === "back \u2190 Back" && p.go("R") === "forward \u2192 Forward" && p.go("U") === "reload \u2191 Reload", "one way" + on); ok(p.go("D") === "newtab \u2193 New tab" && p.go("DR") === "close \u21b3 Close tab", "down, and down then right" + on);
  ok(p.go("LR") === " \u2715", "anything else does nothing" + on); if (!linux) ok(p.go("L", { on: "map" }) === "", "not on a drawing, a map or a game");
  p.w.addEventListener("mousedown", (e) => e.preventDefault(), true); ok(!/back/.test(p.go("L")), "not when the page uses the button" + on);
}
{
  const sent = [], w = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; Object.assign(w, { __ov: true, __ovPanel: "phone", __ovState: { tabs: [], settings: {}, stats: {}, downloads: [], vault: {}, logins: [], workspaces: [], scripts: [], kept: [], bookmarks: [], version: "0.2.1", revision: 2, qr: { url: "https://a.com/<b>", size: 2, bits: "1001" } } }); } }).window, d = w.document;
  ok(d.querySelector("#panel path").getAttribute("d") === "M4 4h1v1h-1zM5 5h1v1h-1z" && /a\.com\/<b>/.test(d.querySelector("#panel").textContent), "the code is drawn, the address is under it"); d.querySelector("#qrcopy").onclick(); ok(sent.some((m) => m.cmd === "copy_text" && m.t === "https://a.com/<b>"), "copy");
}
process.exit(0);

// Things a hostile page, or an out-of-date copy, must not get wrong.
const { src } = require("./parts"), { JSDOM } = require("jsdom");
const ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const m = src("main.rs"), dial = m.slice(m.indexOf('k == "dial_get"')).split("return;")[0];
ok(/if msg\["t"\][^{]*corner_token[^{]*\{\s*self\.send_dial/.test(dial), "bookmarks only go to the start page");
ok(src("corner.html").includes('t: "__TOKEN__"') && !/with_html\(CORNER_HTML|load_html\(CORNER_HTML/.test(m), "start page always gets its token");
const ui = (upd, mode = "auto") => {
  const sent = [], d = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (x) => sent.push(JSON.parse(x)) }; } });
  d.window.ferrox.state({ tabs: [{ id: 1, title: "A", url: "https://a.com/", active: true }], settings: { sidebar_sites: [], update_repo: "a/b", update_mode: mode }, stats: {}, blocked: 0, version: "0.2.0", revision: 10, platform: "windows", downloads: [], vault: {}, logins: [], workspaces: [], scripts: [], kept: [], bookmarks: [], upd });
  d.window.ferrox.cmd("settings");
  return { q: (s) => d.window.document.querySelector(s), text: d.window.document.querySelector("#panel").textContent, sent };
};
{ const { q, text } = ui({ st: "latest" }); ok(/up to date/.test(text) && q("#upd") && q("#updbtn").style.display === "none", "up to date: no button in the top bar"); }
{ const { q, text, sent } = ui({ st: "ready", version: "0.2.0.11" }); ok(/v0\.2\.0\.11 is ready.*when you close/.test(text) && q("#updbtn").style.display === "", "ready: says when it installs"); q("#updbtn").onclick(); ok(sent.pop().cmd === "update_restart", "restart to update"); }
{ const { q, text, sent } = ui({ st: "available", version: "0.2.0.11", url: "https://github.com/x" }, "ask"); ok(/is available/.test(text), "ask first: only offers it"); q("#updget").onclick(); ok(sent.pop().cmd === "update_get", "update now"); q("#updmode").onchange({ target: { value: "off" } }); ok(sent.pop().update_mode === "off", "can be turned off"); }
process.exit(0);

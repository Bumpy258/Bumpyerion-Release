// Translate, the leak check, and the picture themes.
const { src } = require("./parts"), { JSDOM } = require("jsdom"), ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const open = (panel, st = {}, se = {}) => {
  const sent = [], S = { tabs: [{ id: 1, title: "A", url: "https://a.com/", active: true }], settings: { my_themes: [], theme: "crimson", ...se }, stats: {}, blocked: 0, version: "0.2.1", revision: 3, downloads: [], vault: {}, logins: [], workspaces: [], scripts: [], kept: [], bookmarks: [], ...st };
  const w = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; w.HTMLCanvasElement.prototype.getContext = function () { const g = { addColorStop() {} }; return new Proxy({}, { get: (t, k) => k in t ? t[k] : k === "getTransform" ? () => ({ a: 1 }) : /^create/.test(k) ? () => g : k === "getImageData" ? () => ({ data: [] }) : () => {}, set: (t, k, v) => { t[k] = v; return true; } }); }; w.HTMLCanvasElement.prototype.toDataURL = function () { return `data:image/jpeg;base64,${this.width}`; }; Object.assign(w, { __ov: true, __ovPanel: panel, __ovState: S }); } }).window, d = w.document;
  return { w, d, S, sent, p: d.querySelector("#panel"), last: (c) => sent.filter((m) => m.cmd === c).pop() };
};
{
  const { d, p, last } = open("translate"); ok(/Google Translate does this/.test(p.textContent) && d.querySelector("#trto").value === "en", "says who does it, in your language");
  d.querySelector("#trto").value = "ja"; d.querySelector("#trkeep").checked = false; d.querySelector("#trgo").onclick(); ok(last("translate").to === "ja" && last("translate").keep === false && last("panel").open === false, "translate once");
}
{
  const { w, d, p, last } = open("passwords", { vault: { exists: true, unlocked: true }, logins: [{ id: 4, origin: "https://a.com", username: "bob" }] });
  d.querySelector("#pwleaks").onclick(); ok(!!last("pw_leaks"), "asks"); w.ferrox.pwLeaks({ total: 3, items: [{ id: 4, origin: "https://a.com", username: "<b>bob", n: 9545824 }] }); ok(/1 of 3 were in a known leak/.test(p.textContent) && /<b>bob · seen 9,545,824 times/.test(p.textContent), "shows which ones");
  w.ferrox.pwLeaks({ total: 3, items: [] }); ok(/None of your 3/.test(p.textContent), "good news"); w.ferrox.pwLeaks(null); ok(/didn't answer/.test(p.textContent) && !/None of your/.test(p.textContent), "no answer is no good news");
}
{
  const { w, d, p, sent, last } = open("themes"); ok(d.querySelectorAll("[data-gal]").length === 8 && /url\("?data:image\/jpeg/.test(d.querySelector("[data-gal]").getAttribute("style")), "eight pictures");
  d.querySelector('[data-gal="aurora"]').onclick(); const t = last("theme_pic"); ok(t.name === "Northern Lake" && t.data.endsWith(",1920") && t.look.accent === "#4df0b0" && t.look.wide, "one click makes the theme");
  d.querySelector("#galget").onclick(); ok(last("gallery_get") && !last("gallery_get").name, "looks for friends' themes"); w.ferrox.gallery(["Cool<i>.bumpyerion-theme.json"]); ok(/Cool<i>/.test(p.textContent) && !/bumpyerion-theme/.test(p.textContent), "shows them"); d.querySelector("[data-friend]").onclick(); ok(last("gallery_get").name === "Cool<i>.bumpyerion-theme.json", "gets one");
  w.ferrox.themeFile(JSON.stringify({ ferrox_theme: 1, name: "Cool", look: { accent: "#ffffff" } })); ok(last("set").theme === "my:Cool", "and uses it"); w.ferrox.themeFile("<html>"); ok(/isn't a Bumpyerion theme/.test(d.querySelector("#mkmsg").textContent), "nonsense is refused");
  const again = open("themes", {}, { my_themes: [{ name: "Northern Lake", look: { accent: "#123456" } }] }); again.d.querySelector('[data-gal="aurora"]').onclick(); ok(!again.last("theme_pic") && again.last("set").theme === "my:Northern Lake", "already there: just use it");
}
process.exit(0);

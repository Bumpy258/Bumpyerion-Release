// The password list, the "Save this password?" box, logins under a box on the page, and the Google box.
const { src, embedded } = require("./parts"), { JSDOM } = require("jsdom"), ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const mk = (name, S) => { const sent = [], w = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; if (name) { w.__ov = true; w.__ovPanel = name; w.__ovAsk = null; w.__ovState = S; } } }).window; if (!name) w.ferrox.state(S); return { w, sent, d: w.document, p: w.document.querySelector("#panel"), last: () => sent[sent.length - 1] }; };
const base = { tabs: [{ id: 1, title: "A", url: "https://a.com/", active: true }], settings: { sidebar_sites: [] }, stats: {}, blocked: 0, version: "0.2.0", revision: 0, platform: "windows", downloads: [], workspaces: [], scripts: [], kept: [], bookmarks: [], logins: [{ id: 1, origin: "https://a.com", username: "<b>bob</b>" }, { id: 2, origin: "https://www.zoo.com", username: "eve" }, { id: 3, origin: "https://mail.com", username: "" }], vault: { exists: true, unlocked: true, site_origin: "https://a.com" }, pending: null };
{
  const { w, d, p, sent, last } = mk("passwords", base), q = (s) => p.querySelector(s);
  ok([...p.querySelectorAll(".pwr b")].map((b) => b.textContent).join() === "a.com,mail.com,zoo.com" && /<b>bob<\/b>/.test(p.textContent) && p.querySelectorAll("[data-fill]").length === 1, "this site first, the rest by name, as plain text");
  q('[data-pwopen="2"]').click(); ok(!/hunter2/.test(p.innerHTML) && q('[data-pwshow="2"]'), "opens, password still hidden");
  q('[data-pwshow="2"]').click(); ok(last().cmd === "vault_show" && last().id === 2 && !last().copy, "Show asks for that one"); w.ferrox.pwShow(2, "<i>hunter2</i>", false); ok(q(".pwd code").textContent === "<i>hunter2</i>", "shown as plain text"); q('[data-pwshow="2"]').click(); ok(!/hunter2/.test(p.innerHTML), "and hidden again");
  let copied = ""; d.execCommand = () => { copied = d.querySelector("textarea").value; return true; }; w.ferrox.pwShow(2, "hunter2", true); ok(copied === "hunter2" && q('[data-pwcopy="2"]').textContent === "Copied" && !/hunter2/.test(p.innerHTML), "copied without showing it");
  q('[data-pwedit="2"]').click(); q("#peuser").value = "eve2"; q("#pesave").click(); ok(last().cmd === "vault_edit" && last().id === 2 && last().u === "eve2" && last().p === "", "edit the name, keep the password");
  q('[data-pwdel="2"]').click(); ok(last().cmd !== "vault_delete", "delete asks first"); q('[data-pwdel="2"]').click(); ok(last().cmd === "vault_delete" && last().id === 2, "then deletes");
  q("#pwadd").click(); q("#pesite").value = "discord.com"; q("#peuser").value = "me"; q("#pepw").value = "secret"; q("#pesave").click(); ok(last().cmd === "vault_edit" && last().id === undefined && last().site === "discord.com" && last().p === "secret", "add one by hand");
  q("#pwq").value = "zoo"; q("#pwq").oninput({ target: q("#pwq") }); ok([...p.querySelectorAll(".pwr[data-pwopen]")].filter((r) => r.style.display !== "none").length === 1, "search");
}
{
  const P = { origin: "https://accounts.google.com", username: "me@x.com", update: false };
  let b = mk("pwbox", { ...base, pending: P }), q = (s) => b.p.querySelector(s); ok(/accounts\.google\.com/.test(b.p.textContent) && q("#pbu").value === "me@x.com" && !q("#pbm"), "asks to save");
  q("#pbu").value = "you@x.com"; q("#pbsave").click(); ok(b.sent.slice(-2).map((m) => m.cmd).join() === "vault_name,vault_save" && b.sent.slice(-2)[0].u === "you@x.com", "with a corrected name");
  b.w.ferrox.state(base); ok(b.sent.some((m) => m.cmd === "panel" && m.open === false), "closes when it is saved");
  b = mk("pwbox", { ...base, pending: P, vault: { exists: true, unlocked: false } }); q("#pbm").value = "master99"; q("#pbsave").click(); ok(b.last().cmd === "vault_unlock" && b.last().save === true, "unlocks and saves in one go");
  b = mk("pwbox", { ...base, pending: P, vault: { exists: false } }); q("#pbm").value = "master99"; q("#pbm2").value = "other"; q("#pbsave").click(); ok(b.last().cmd !== "vault_create" && /match/.test(q("#pbmsg").textContent), "a new vault needs the same password twice");
  const m = mk(null, { ...base, pending: P }); ok(m.d.querySelector("#pwbtn").style.display === "", "key button"); ok(m.d.querySelector("#pwbtn").dataset.panel === "pwbox", "asks while one waits"); m.w.ferrox.state(base); m.d.querySelector("#pwbtn").click(); ok(m.last().cmd === "panel" && m.last().name === "passwords", "otherwise opens the list"); m.w.ferrox.state({ ...base, settings: { sidebar_sites: [], pw_button: false } }); ok(m.d.querySelector("#pwbtn").style.display === "none", "can be turned off"); const m2 = mk(null, { ...base, pending: P }); m2.w.ferrox.cmd("pwbox"); ok(m2.sent.some((x) => x.cmd === "panel" && x.name === "pwbox"), "opens by itself");
}
{
  const { w, sent, last } = mk(null, base), menu = () => sent.filter((m) => m.cmd === "menu_open").pop();
  w.ferrox.loginMenu({ x: 100, y: 200, w: 300, locked: false, list: [{ id: 1, u: "bob" }, { id: 7, u: "" }] }); ok(menu().quiet === true && menu().at.x === 100 && menu().items.map((i) => i.l).join() === "bob,(no name),,Manage passwords", "logins under the box, the page keeps the keyboard");
  w.ferrox.menuPick(1, ""); ok(last().cmd === "vault_fill" && last().id === 7, "a click fills it in");
  w.ferrox.loginMenu({ x: 1, y: 2, w: 300, locked: true, list: [] }); ok(/Unlock/.test(menu().items[0].l), "locked: offers to unlock");
  w.document.querySelector("#menubtn").click(); ok(menu().quiet === false && menu().items.filter((i) => !i.sep && !i.zoom && !i.h).every((i) => i.i), "every line in the menu has an icon");
}
{
  const g = mk("google", { ...base, settings: { sidebar_sites: [], google_user: 1 } }), urls = [...g.p.querySelectorAll("[data-gurl]")].map((x) => x.dataset.gurl);
  ok(urls.includes("https://mail.google.com/mail/u/1/") && urls.every((u) => /^https:\/\/([a-z]+\.)*(google|youtube)\.com\//.test(u)) && g.p.querySelector("#winpk"), "links for the chosen account");
  g.p.querySelector('[data-guser="2"]').click(); ok(g.last().google_user === 2, "another account");
  ok(/don't work on Linux/.test(mk("google", { ...base, platform: "linux" }).p.textContent), "Linux says passkeys don't work");
}
{
  // Filling: only on the login's own site, and never into a hidden password box when there is a real one.
  const run = (o, u, pw) => { const w = new JSDOM('<form><input id="n" type="email"><input id="h" type="password"><input id="r" type="password"></form>', { runScripts: "outside-only", url: "https://a.com/login" }).window; w.document.querySelector("#r").getClientRects = () => [1]; w.eval(embedded("FILL_SCRIPT").replace("(__O__, __U__, __P__)", () => `(${JSON.stringify(o)}, ${JSON.stringify(u)}, ${JSON.stringify(pw)})`)); return ["n", "h", "r"].map((i) => w.document.querySelector("#" + i).value).join("|"); };
  ok(run("https://a.com", "__P__", "s$&'\"x") === "__P__||s$&'\"x", "fills the visible boxes, any characters");
  ok(run("https://b.com", "bob", "secret") === "||" && run("http://a.com", "bob", "secret") === "||", "another site gets nothing");
}
{
  // Unlock with Windows Hello: only offered when it is on, and it only asks the app.
  const V = (x, extra) => ({ ...base, vault: { exists: true, unlocked: false, ...x }, ...extra });
  ok(!mk("passwords", V({})).p.querySelector("[data-hello]"), "no Windows button while it is off");
  let b = mk("passwords", V({ hello: true })); b.p.querySelector("[data-hello]").click(); ok(b.last().cmd === "hello_unlock" && b.last().save === false && b.p.querySelector("#pwm"), "Windows button, the master password stays");
  b = mk("pwbox", V({ hello: true }, { pending: { origin: "https://a.com", username: "me", update: false } })); b.p.querySelector("[data-hello]").click(); ok(b.last().cmd === "hello_unlock" && b.last().save === true, "unlocks and saves");
  const st = (x, platform = "windows") => mk("settings", { ...V(x), platform, settings: { sidebar_sites: [], set_cat: "Passwords and privacy" } });
  b = st({ hello_can: true }); b.p.querySelector("#hellosw").click(); ok(b.last().cmd === "hello_set" && b.last().on === true, "switch it on"); b = st({ hello: true }); b.p.querySelector("#hellosw").click(); ok(b.last().on === false, "and off");
  ok(!st({}).p.querySelector("#hellosw") && /Make a PIN first/.test(st({}).p.textContent) && !/Windows PIN/.test(st({}, "linux").p.textContent), "no PIN in Windows: says what to do; not on Linux");
  const l = mk(null, V({ hello: true }, { locked: true })), k = l.d.querySelector("#lkhello"); ok(k.style.display === "", "on the lock screen too"); k.click(); ok(l.last().cmd === "hello_unlock", "asks the app");
}
process.exit(0);

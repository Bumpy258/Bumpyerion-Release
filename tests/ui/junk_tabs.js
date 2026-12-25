// Pages can't open junk tabs: only their own site, a sign-in, or the link that was clicked.
const { part } = require("./parts"), { JSDOM } = require("jsdom"), ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const page = (popok, url = "https://www.books.co.uk/a") => {
  const sent = [], opened = [], w = new JSDOM('<a id="ad" target="_blank" href="https://ads.example/x"></a><a id="own" target="_blank" href="https://cdn.books.co.uk/b"></a>', { runScripts: "outside-only", url }).window;
  w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; w.open = (u) => { opened.push(u); return {}; };
  let s = part("junk_script.js"); if (popok) s = s.replace("POPOK = []", `POPOK = ${JSON.stringify(popok)}`);
  w.eval(s); return { w, opened, junk: () => sent.filter((m) => m.k === "junk_tab").map((m) => m.url) };
};
{
  const p = page(), o = (u) => { const n = p.opened.length; p.w.open(u); return p.opened.length > n; };
  ok(!o("https://mydownloadsitecenter.com/sitesteps/?filename=Ebenezer") && !o("//ads.example/login-free") && p.junk().length === 2, "another site is stopped and reported");
  ok(!o("https://ads.example/?go=/login/"), "a sign-in word after the ? does not count");
  ok(o("/next") && o("https://cdn.books.co.uk/x") && o("about:blank") && !o("https://other.co.uk/"), "its own site is fine, another .co.uk is not");
  ok(o("https://accounts.google.com/o/oauth2/v2/auth") && o("https://steamcommunity.com/openid/login") && o("https://discord.com/oauth2/authorize") && o("https://www.paypal.com/checkoutnow") && o("https://www.facebook.com/v19.0/dialog/oauth"), "sign-ins still work");
  let stop = 0; const c = (id) => { const e = new p.w.MouseEvent("click", { bubbles: true, cancelable: true }); p.w.document.getElementById(id).dispatchEvent(e); return e.defaultPrevented; };
  ok(c("ad") && !c("own"), "a script can't click an ad link");
  const n = p.junk().length, a = p.w.document.createElement("a"); a.target = "_blank"; a.href = "https://ads.example/y"; a.click(); ok(p.junk().length === n + 1, "also when the link is not on the page");
}
{
  const p = page(), f = p.w.document.createElement("iframe"); p.w.document.body.append(f); f.contentWindow.open("https://ads.example/"); f.contentDocument.defaultView.open("https://ads.example/");
  ok(p.junk().length === 2 && !p.opened.length, "a new frame is no way around it");
}
{
  const p = page(), w = p.w.open("https://ads.example/z"); ok(w && !w.closed && !p.opened.length, "the page thinks it opened"); w.close(); ok(w.closed, "and can close it");
  let seen = 0; p.w.document.getElementById("ad").addEventListener("click", () => seen++); p.w.document.getElementById("ad").dispatchEvent(new p.w.MouseEvent("click", { bubbles: true, cancelable: true })); ok(seen === 1, "a stopped click still reaches the page");
}
{
  const p = page(["books.co.uk"]); p.w.open("https://ads.example/"); ok(p.opened.length === 1 && !p.junk().length, "allowed on this site");
}
process.exit(0);

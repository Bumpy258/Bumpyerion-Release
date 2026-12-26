// Messages about the ad blocker go away; anything about paying or signing in stays.
const { src } = require("./parts"), { JSDOM } = require("jsdom"), ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const run = async (inner, o = {}) => {
  const w = new JSDOM(`<body style="overflow:hidden"><div id="p">Article</div><div id="m" style="position:${o.pos || "fixed"}">${inner}</div></body>`, { runScripts: "outside-only", pretendToBeVisual: true }).window, d = w.document, m = d.getElementById("m");
  Object.defineProperty(w.HTMLElement.prototype, "innerText", { get() { return this.textContent; } }); m.getBoundingClientRect = () => ({ width: 700, height: o.h || 500 }); m.getClientRects = () => [1]; d.elementFromPoint = () => m; w.shut = 0;
  w.eval(src("nag.js")); await new Promise((r) => setTimeout(r, 1300)); return { hidden: m.style.display === "none", scroll: d.body.style.overflow === "auto", shut: w.shut };
};
(async () => {
  let r = await run("<h1>We noticed that ads aren't being displayed.</h1><p>Adjusting your ad blocking settings helps.</p>"); ok(r.hidden && r.scroll, "goes away and the page can scroll");
  r = await run("<b>Please turn off your ad blocker</b><button aria-label='Close' onclick='0'></button>"); ok(r.hidden, "still there after its close button: hidden");
  for (const [t, why] of [["Your ad blocker is on. Subscribe to continue reading.", "paying"], ["Ad blocker found. Log in to read on.", "signing in"], ["You have 1 free article left", "a paywall"], ["We use cookies to show ads that fit you", "cookies"], ["Ad blocker tips <input type=password>", "a form"]]) ok(!(await run(t)).hidden, "left alone: " + why);
  ok(!(await run("How ad blocker tools work, a story", { pos: "static" })).hidden, "left alone: normal text on the page"); ok(!(await run("Turn off your ad blocker", { h: 40 })).hidden, "left alone: a thin bar"); process.exit(0);
})();

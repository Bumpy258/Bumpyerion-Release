// The notes on articles: which one, on what, and never on who people are.
const { JSDOM } = require("jsdom"), { src } = require("./parts");
const ok = (c, m) => { console.log(c ? "ok   " + m : "FAIL " + m); if (!c) process.exitCode = 1; };
const ALL = ["left", "right", "politics", "heavy", "opinion", "bait"];
const page = (title, body, o = {}) => new Promise((done) => {
  const paras = (Array.isArray(body) ? body : [body, body, body]).map((t) => `<p>${t}</p>`).join(""), sent = [];
  let root = null; const dom = new JSDOM(`<!doctype html><html><head><title>${title}</title>${o.head || '<meta property="og:type" content="article">'}</head><body><article><h1>${title}</h1>${paras}</article></body></html>`, { url: o.url || "https://news.example/2026/story-one", runScripts: "outside-only", pretendToBeVisual: true });
  const w = dom.window, real = w.Element.prototype.attachShadow; w.Element.prototype.attachShadow = function (x) { ok.closed = x.mode === "closed"; root = real.call(this, { mode: "open" }); return root; };
  w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) };
  w.eval(src("warn.js").replace("__WARN__", JSON.stringify({ on: o.on || ALL, words: o.words || [] })).replace("__KEY__", "k"));
  setTimeout(() => done({ t: root && w.document.documentElement.lastElementChild !== w.document.body ? root.textContent : "", w, root, sent }), 900);
});
const long = " This sentence is only here to make the paragraph long enough to count as a real one in the story.";
(async () => {
  const T = async (name, want, title, body, o) => { const { t } = await page(title, Array.isArray(body) ? body : body + long, o); ok(want instanceof RegExp ? want.test(t) : t === want, name + ": " + (t.slice(0, 110) || "no note")); };
  await T("left", /Left Political Topic.*DEI/, "Company expands DEI program", "The DEI office and progressives praised the plan. Critics call it woke.");
  await T("right", /Right Political Topic.*MAGA/, "MAGA rally fills the arena", "Supporters of the MAGA movement and conservatives came. Republicans spoke about gun rights.");
  await T("both sides: just politics", /^\u26A0 Political Topic/, "Senate passes budget bill", "Democrats and Republicans in the Senate voted. Democrats and Republicans in Congress will meet again, the White House said.");
  await T("against DEI from the right", /(Left |Right )?Political Topic/, "Republicans vote to end DEI", "Republicans and conservatives said the DEI rules must go. The GOP wants a vote.");
  await T("anti-woke is not woke", /Right Political Topic/, "The anti-woke movement grows", "The anti-woke movement and conservatives gained voters. Republicans joined.");
  await T("heavy", /Heavy News/, "Earthquake: death toll rises", "The earthquake hit at night. Victims were found and the death toll rose. Rescue teams work.");
  await T("a game about war", "", "Best shooting games", "The gameplay is great and the boss fight is hard. Multiplayer has shooting and hostages. The DLC adds missile levels.");
  await T("opinion", /Opinion, not news/, "Why I like mornings", "Mornings are calm.", { url: "https://news.example/opinion/mornings" });
  await T("clickbait", /Clickbait headline/, "You won't believe what this cat did", "The cat slept.");
  await T("a normal story", "", "New bakery opens downtown", "The bakery sells bread and cakes from Tuesday on.");
  // Who people are is not politics.
  for (const g of ["Muslim families celebrate Ramadan", "Jewish community opens a museum", "Gay couple wins baking show", "Transgender athlete writes a book", "White people and Black people share a garden", "Christian choir sings", "Immigrant opens a restaurant"]) await T("people", "", g, g + " in the town, neighbours said.");
  await T("a front page", "", "News", ["DEI", "MAGA", "Election"], { url: "https://news.example/" });
  await T("a chat or shop", "", "Chat", "I think the democrats and republicans in congress are funny.", { head: "<title>x</title>", url: "https://chat.example/" });
  await T("only what is on", "", "Company expands DEI program", "The DEI office and progressives praised the plan. Critics call it woke.", { on: ["right", "heavy"] });
  await T("my own word", /On your list.*zorblax/, "Zorblax ending explained", "Zorblax wins.", { on: [], words: ["zorblax"] }); await T("whole words only", "", "Category five", "The category is new.", { on: [], words: ["cat"] }); await T("my own site", /On your list/, "Hello", "Hi there.", { on: [], words: ["news.example"] });
  const p = await page("<b>MAGA</b> rally", "The MAGA movement and conservatives came. Republicans spoke." + long); ok(ok.closed && [...p.root.querySelectorAll("button")].map((b) => b.textContent).join() === "Not on this site,Hide" && !p.root.querySelector("b"), "closed box, two buttons, plain text");
  p.root.querySelector("button").click(); ok(!p.sent.length, "the page can't press the buttons itself");
  // Both sides get the same treatment.
  const s = src("warn.js"), n = (k) => eval(s.match(new RegExp("var " + k + " = (\\[.*?\\]);"))[1]); ok(Math.abs(n("LEFT").length - n("RIGHT").length) <= 2, "as many words for the left as for the right: " + n("LEFT").length + ", " + n("RIGHT").length);
  ok(!/muslim|islam|jew|lgbt|\bgay\b|lesbian|trans(?:gender|sexual)|black people|white people|immigrants?\b(?! policy)/i.test(["LEFT", "RIGHT", "MIDDLE", "HEAVY"].map((k) => n(k).join(" ")).join(" ")), "no words for who people are");
  process.exit();
})();

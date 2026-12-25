// A box inside a page that was stopped: players get a dark box with buttons, ads just disappear.
const { part } = require("./parts"), { JSDOM } = require("jsdom"), ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
const sent = [], w = new JSDOM('<div><iframe id="v" allowfullscreen style="display:inline-block" src="https://video.example/e/1"></iframe><iframe id="s" allowfullscreen src="https://ads.example/s"></iframe><iframe id="b" src="https://ads.example/b"></iframe></div>', { runScripts: "outside-only", url: "https://a.com/" }).window, d = w.document;
w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) };
const shadows = [], att = w.Element.prototype.attachShadow; w.Element.prototype.attachShadow = function (o) { const s = att.call(this, o); shadows.push([o.mode, s]); return s; };
const size = { v: [800, 450], s: [120, 60], b: [728, 300] }; for (const i in size) d.getElementById(i).getBoundingClientRect = () => ({ width: size[i][0], height: size[i][1], left: 0, top: 0 });
w.eval(part("tab_script.js")); const f = (i) => d.getElementById(i);
(async () => { await new Promise((r) => setTimeout(r, 1600)); ok(sent.filter((m) => m.k === "box").length === 3 && sent.some((m) => m.k === "box" && m.url === "https://video.example/e/1"), "asks once about every box");
w.__ferBox("https://ads.example/s", "ads", "ads.example"); w.__ferBox("https://ads.example/b", "ads", "ads.example");
ok(f("s").style.visibility === "hidden" && f("b").style.visibility === "hidden" && !shadows.length, "small boxes and boxes that are no player just disappear");
w.__ferBox("https://video.example/e/1", "ads", "<i>video.example"); w.__ferBox("https://video.example/e/1", "ads", "video.example");
const s = shadows[0][1]; ok(shadows.length === 1 && shadows[0][0] === "closed" && f("v").style.display === "none" && /ad blocker stopped/.test(s.textContent) && !s.querySelector("i"), "a player gets one box with the reason, as plain text");
ok([...s.querySelectorAll("button")].map((b) => b.textContent).join() === "Allow <i>video.example,Try again", "buttons"); sent.length = 0; s.querySelector("button").click(); ok(!sent.length, "the page can't press Allow");
w.__ferBoxAgain("other.example"); ok(f("v").style.display === "none", "another address changes nothing"); w.__ferBoxAgain("video.example"); ok(f("v").style.display === "inline-block" && !s.host.isConnected, "loads again once it is allowed");
w.__ferBox("https://video.example/e/1", "refused", "video.example"); ok(/could not be shown/.test(shadows[1][1].textContent) && /new tab/.test(shadows[1][1].textContent) && !/Allow/.test(shadows[1][1].textContent), "refused by the site: says so");
process.exit(0); })();

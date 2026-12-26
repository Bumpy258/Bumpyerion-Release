const {src,part}=require("./parts");
const {JSDOM}=require("jsdom"),fs=require("fs");const ok=(c,m)=>console.log(c?"ok  ":"FAIL",m);
// overlay window page
{const sent=[],dom=new JSDOM(part("menu.html"),{runScripts:"dangerously",beforeParse(w){w.ipc={postMessage:m=>sent.push(JSON.parse(m))};w.__init={items:[{n:1,l:"Restart to update",i:"undo"},{b:1,l:"New tab",i:"plus"},{b:1,l:"New window",i:"win"},{h:"<b>Your</b> things"},{l:"History  \u203A",i:"clock"},{l:"Downloads",k:"Ctrl+J",i:"down"},{ft:1,l:"Exit",i:"exit"}],vars:{}};}}),d=dom.window.document;
ok(d.querySelectorAll(".top div").length===2&&d.querySelector(".gh").textContent==="<b>Your</b> things"&&d.querySelector(".nt")&&d.querySelectorAll(".foot div").length===1&&d.querySelectorAll("svg").length===6,"big buttons, notice, title and bottom row");
ok(d.querySelector(".grp .mi span").textContent==="History"&&d.querySelector(".grp .ch"),"an arrow for lists that open more");
d.querySelectorAll(".top div")[1].click();d.querySelector(".foot div").click();ok(sent.map(m=>m.i).join()==="2,6","each click sends its own number");}
{const sent=[];const html=part("menu.html");
const dom=new JSDOM(html,{runScripts:"dangerously",beforeParse(w){w.ipc={postMessage:m=>sent.push(JSON.parse(m))};w.__init={items:[{l:"New tab",k:"Ctrl+T"},{sep:1},{zoom:125},{l:"<img src=x onerror=alert(1)>"}],vars:{bg2:"#112233",evil:"red;x",accent:"url(javascript:1)"}};}});
const d=dom.window.document;
ok(d.querySelectorAll(".mi").length===3&&d.querySelectorAll(".grp").length===2,"renders items in their boxes");
ok(d.querySelector("img")===null&&d.body.textContent.includes("<img"),"labels are text, not HTML");
ok(d.documentElement.style.getPropertyValue("--bg2")==="#112233"&&!d.documentElement.style.getPropertyValue("--accent"),"only safe colours accepted");
d.querySelectorAll(".mi")[0].click();ok(sent[0].k==="pick"&&sent[0].i===0,"pick posts index");
[...d.querySelectorAll(".mz button")].find(b=>b.textContent==="+").click();ok(sent[1].k==="zoom"&&sent[1].a==="zoom_in","zoom + posts");
dom.window.__zoom(135);ok(d.querySelector(".mz b").textContent==="135%","zoom label updates");
dom.window.dispatchEvent(new dom.window.KeyboardEvent("keydown",{key:"Escape"}));ok(sent[2].k==="close","Esc closes");}
// chrome side
{const sent=[];const dom=new JSDOM(src("ui.html"),{runScripts:"dangerously",pretendToBeVisual:true,beforeParse(w){w.ipc={postMessage:m=>sent.push(JSON.parse(m))};w.fetch=async()=>{throw new Error("x")}}});
const w=dom.window,d=w.document;
w.ferrox.state({tabs:[{id:1,title:"A",url:"https://a.com",active:true,zoom:1.5}],settings:{adblock:true,sidebar_sites:[]},stats:{},blocked:0,awake:1,status:"",version:"1",downloads:[],vault:{},logins:[],workspaces:[],pending:null,side:null,kept:[],locked:false,bookmarks:[]});
d.getElementById("menubtn").click();const mo=sent.find(m=>m.cmd==="menu_open");
ok(mo&&mo.items.some(i=>i.l==="Settings  \u203A")&&mo.items.some(i=>i.zoom===150)&&/^#/.test(mo.vars.bg2),"menu_open sends items, zoom and colours");
ok(!sent.some(m=>m.cmd==="panel"&&m.open===true),"page is not resized");
const idx=mo.items.findIndex(i=>i.l==="Themes");sent.length=0;w.ferrox.menuPick(idx);ok(sent.some(m=>m.cmd==="panel"&&m.name==="themes"),"pick runs item");
sent.length=0;d.getElementById("menubtn").click();d.getElementById("menubtn").click();ok(sent.some(m=>m.cmd==="menu_close"),"second click closes");
sent.length=0;d.getElementById("menubtn").click();d.getElementById("url").dispatchEvent(new w.MouseEvent("mousedown",{bubbles:true}));ok(sent.some(m=>m.cmd==="menu_close"),"click on toolbar closes");
}

{
  const { src } = require("./parts"), { JSDOM } = require("jsdom"), sent = [], w = new JSDOM(src("ui.html"), { runScripts: "dangerously", pretendToBeVisual: true, beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; } }).window, ok = (c, m) => console.log(c ? "ok  " : "FAIL", m);
  const c = (n, win) => ({ title: n, url: `https://${n}.com/`, win });
  w.ferrox.state({ tabs: [{ id: 1, title: "A", url: "https://a.com/", active: true }], settings: { sidebar_sites: [] }, stats: {}, blocked: 0, version: "0.2.0", revision: 0, platform: "windows", downloads: [], workspaces: [], scripts: [], kept: [], bookmarks: [], logins: [], vault: {}, closed: [c("one", 0), c("two", 0), c("x", 3), c("y", 3), c("z", 4)] });
  const last = (c) => sent.filter((m) => m.cmd === c).pop(), names = () => last("sub_open").items.filter((i) => i.l || i.h).map((i) => i.h || i.l), nth = (l) => last("sub_open").items.findIndex((i) => i.l && i.l.startsWith(l));
  const show = (l) => w.ferrox.menuSub(last("menu_open").items.findIndex((i) => i.l === l + "  \u203A"), 120), pick = (l) => w.ferrox.subPick(nth(l), "");
  const click = () => w.document.querySelector("#menubtn").click(); click(); show("History");
  ok(names().join("|") === "Open history page|Reopen closed tab|Recent tabs|one|two|2 tabs  \u203A|z" && last("sub_open").y === 120 && last("sub_open").vars.fly === "1", "history opens beside the menu, a closed window is one row");
  pick("2 tabs"); ok(names().join("|") === "\u2039  Back|Open all 2 tabs|Closed window|x|y", "its tabs are one step away"); pick("\u2039"); ok(names().includes("one"), "and back");
  pick("2 tabs"); sent.length = 0; pick2(); function pick2() { w.ferrox.subPick(2, ""); }
  ok(sent[0].cmd === "menu_close" && sent.filter((m) => m.cmd === "new_tab").map((m) => m.url).join() === "https://y.com/,https://x.com/", "opens all of them and closes the menu");
  click(); for (const l of ["Passwords", "Downloads", "Bookmarks", "Google", "Find and edit", "This page", "Settings", "More tools"]) { show(l); if (!names().length) ok(false, l); if (/&#?\w+;/.test(JSON.stringify(last("sub_open").items))) ok(false, l + ": codes instead of icons"); }
  show("Google"); { const g = last("sub_open").items[0]; ok(g.l === "Gmail" && g.f === "\u2709" && g.u === "https://mail.google.com/favicon.ico", "Google list has icons"); }
  show("Settings"); ok(names().slice(0, 5).join() === "All settings,Block ads and trackers,Reopen last tabs,Quiet: no pop-ups,Look" && names().includes("Updates"), "settings in the menu");
  const sw = () => last("sub_open").items[nth("Block ads")].sw, was = sw(), opens = sent.filter((m) => m.cmd === "menu_close").length; pick("Block ads"); ok(last("set").adblock === !was && sw() === !was && sent.filter((m) => m.cmd === "menu_close").length === opens, "a switch works without leaving");
  pick("Alerts"); ok(last("set").set_cat === "Alerts" && last("panel").name === "settings", "straight to a page");
  click(); show("Find and edit"); pick("Paste"); ok(last("edit_page").what === "paste", "paste"); sent.length = 0; w.ferrox.subPick(1, ""); ok(!sent.length, "a late click after closing does nothing");
}
{
  const { part } = require("./parts"), { JSDOM } = require("jsdom"), sent = [], ok = (c, m) => console.log(c ? "ok  " : "FAIL", m), mk = (init) => new JSDOM(part("menu.html"), { runScripts: "dangerously", beforeParse(w) { w.ipc = { postMessage: (m) => sent.push(JSON.parse(m)) }; w.__init = init; } }).window;
  const w = mk({ items: [{ l: "History  \u203A" }, { l: "Themes" }, { zoom: 100 }], vars: {} }), r = w.document.querySelectorAll(".mi"); r[0].click(); r[0].click(); ok(sent.length === 1 && sent[0].k === "sub" && sent[0].i === 0 && r[0].classList.contains("open"), "a row with an arrow opens its list once");
  sent.length = 0; [...w.document.querySelectorAll(".mz button")].pop().click(); ok(sent[0].a === "fullscreen", "full screen button");
  const f = mk({ items: [{ l: "A", sw: true }, { l: "B  \u203A" }], vars: { fly: "1" } }); ok(sent.some((m) => m.k === "h") && f.document.querySelector(".sw.on"), "the list says how high it is"); f.document.querySelectorAll(".mi")[1].click(); ok(sent.pop().k === "pick", "rows in it are picked");
  f.__load({ items: [{ l: "<b>x</b>" }], vars: { fly: "1" } }); ok(f.document.querySelectorAll(".mi").length === 1 && f.document.body.textContent.includes("<b>x</b>"), "shows the next list");
}
process.exit(0);

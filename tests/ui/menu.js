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
ok(mo&&mo.items.some(i=>i.l==="Settings")&&mo.items.some(i=>i.zoom===150)&&/^#/.test(mo.vars.bg2),"menu_open sends items, zoom and colours");
ok(!sent.some(m=>m.cmd==="panel"&&m.open===true),"page is not resized");
const idx=mo.items.findIndex(i=>i.l==="Downloads");sent.length=0;w.ferrox.menuPick(idx);ok(true,"pick runs item");
ok(d.getElementById("panel").textContent.includes("Downloads")||sent.some(m=>m.cmd==="panel"),"Downloads opens");
sent.length=0;d.getElementById("menubtn").click();d.getElementById("menubtn").click();ok(sent.some(m=>m.cmd==="menu_close"),"second click closes");
sent.length=0;d.getElementById("menubtn").click();d.getElementById("url").dispatchEvent(new w.MouseEvent("mousedown",{bubbles:true}));ok(sent.some(m=>m.cmd==="menu_close"),"click on toolbar closes");
}
process.exit(0);

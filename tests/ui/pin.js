const {src,part}=require("./parts");
const {JSDOM}=require("jsdom"),fs=require("fs");const ok=(c,m)=>console.log(c?"ok  ":"FAIL",m);
const html=src("ui.html");
const st=(locked)=>({tabs:[{id:1,title:"A",url:"https://a.com/",active:true}],settings:{adblock:true,sidebar_sites:[],panel_pinned:locked},stats:{},blocked:0,awake:1,status:"",version:"1",downloads:[],vault:{},logins:[],workspaces:[],scripts:[],pending:null,side:null,kept:[],locked:false,bookmarks:[]});
const mk=(ov,locked)=>{const sent=[];const dom=new JSDOM(html,{runScripts:"dangerously",pretendToBeVisual:true,beforeParse(w){w.ipc={postMessage:m=>sent.push(JSON.parse(m))};if(ov){w.__ov=true;w.__ovPanel="history";w.__ovAsk=null;w.__ovState=st(locked)}}});return{w:dom.window,d:dom.window.document,sent}};
{const {d}=mk(true,false);ok(!d.querySelector("#plk"),"no lock button any more");}
{const {d}=mk(true,true);ok(d.querySelector("#ppin").classList.contains("on"),"shows pinned state");}
{const {w,d,sent}=mk(false);w.ferrox.state(st(false));w.ferrox.panelSet("history",null);
sent.length=0;d.querySelector("#tabs, body").dispatchEvent(new w.MouseEvent("mousedown",{bubbles:true}));ok(sent.some(m=>m.cmd==="outside_click"),"unpinned: click outside asks the app to close");
w.ferrox.state(st(true));w.ferrox.panelSet("history",null);sent.length=0;d.body.dispatchEvent(new w.MouseEvent("mousedown",{bubbles:true}));ok(!sent.some(m=>m.cmd==="outside_click"||m.cmd==="panel"),"pinned: click outside keeps it");
w.ferrox.state(st(false));w.ferrox.panelSet("history",null);sent.length=0;d.querySelector('[data-panel=settings]').dispatchEvent(new w.MouseEvent("mousedown",{bubbles:true}));ok(!sent.some(m=>m.cmd==="panel"&&m.open===false),"toolbar panel buttons don't pre-close");}
{const {d,sent}=mk(true,false);const p=d.querySelector("#ppin");ok(p&&!p.classList.contains("on"),"pin button shown, not pinned");
const hb=d.querySelector(".hb");ok([...hb.children].map(e=>e.id).join(",")==="ppin,xp","order: pin, close");
p.click();ok(sent.some(m=>m.cmd==="set"&&m.panel_pinned===true),"click pins");}
process.exit(0);

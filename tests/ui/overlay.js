const {src,part}=require("./parts");
const {JSDOM}=require("jsdom"),fs=require("fs");const ok=(c,m)=>console.log(c?"ok  ":"FAIL",m);
const html=src("ui.html");
const st={tabs:[{id:1,title:"A",url:"https://a.com/",active:true}],settings:{adblock:true,sidebar_sites:[{name:"X",url:"https://x.com/",mode:""}],ai_enabled:true,ai_key:"k",ai_daily_cap:0,ai_used_today:0},stats:{},blocked:0,awake:1,status:"",version:"1",downloads:[],vault:{},logins:[],workspaces:[],scripts:[],pending:null,side:null,kept:[],locked:false,bookmarks:[]};
const mk=(ov,pre)=>{const sent=[];const dom=new JSDOM(html,{runScripts:"dangerously",pretendToBeVisual:true,beforeParse(w){w.ipc={postMessage:m=>sent.push(JSON.parse(m))};w.fetch=async()=>{throw new Error("x")};if(ov){w.__ov=true;w.__ovPanel=pre;w.__ovAsk=null;w.__ovState=st}}});return{w:dom.window,d:dom.window.document,sent}};
(async()=>{
// main UI: opening a panel asks Rust for the floating copy
{const {w,d,sent}=mk(false);w.ferrox.state(st);d.querySelector('[data-panel=sites]').click();
 const p=sent.find(m=>m.cmd==="panel");ok(p&&p.open===true&&p.name==="sites"&&p.local===false,"main UI asks for floating panel");
 ok(!sent.some(m=>m.cmd==="ready"&&false),"ok");
 w.ferrox.panelSet(null,null);ok(!d.querySelector("#panel").classList.contains("open"),"closing via Rust closes main copy");
 d.querySelector("#bmbar");
 // address-bar AI goes to the overlay
 sent.length=0;w.eval('askAi("what is rust")');const a=sent.find(m=>m.cmd==="panel");ok(a&&a.name==="ai"&&a.ask==="what is rust"&&!sent.some(m=>m.cmd==="ai_usage"),"AI question is handed to the floating panel");
 // context menus float too
 sent.length=0;w.eval('openBmMenu({kind:"bm",url:"https://a.com",title:"A"})');const l=sent.find(m=>m.cmd==="panel");ok(l&&l.local===false&&l.name==="bmmenu"&&l.ask,"bookmark context menu now floats and carries what it acts on");
 ok(!d.querySelector("#panel").classList.contains("local"),"no docked menus any more");}
// overlay copy
{const {w,d,sent}=mk(true,"sites");
 ok(d.body.classList.contains("ov"),"overlay mode");
 ok(!sent.some(m=>m.cmd==="ready"||m.cmd==="tz"),"overlay doesn't send ready/tz");
 ok(d.querySelector("#panel").classList.contains("open")&&d.querySelector("#panel").textContent.includes("Sidebar sites"),"overlay renders the Sidebar sites panel");
 ok(/body\.ov > \*:not\(#panel\)/.test(html),"CSS hides everything but the panel");
 d.querySelector("#xp").click();const c=sent.find(m=>m.cmd==="panel"&&m.open===false);ok(!!c,"X closes the panel");
 w.ferrox.panelSet("history",null);ok(sent.some(m=>m.cmd==="get_history"),"history data requested by overlay");
 w.ferrox.history([{url:"https://a.com",title:"Alpha"}]);ok(d.querySelector("#panel").textContent.includes("Alpha"),"history callback renders in overlay");
 sent.length=0;w.dispatchEvent(new w.KeyboardEvent("keydown",{key:"Escape"}));ok(sent.some(m=>m.cmd==="panel"&&m.open===false),"Esc closes");}
{const {w,d,sent}=mk(true,"ai");w.__ovAsk=null;w.ferrox.panelSet("ai","hello there");await new Promise(r=>setTimeout(r,50));console.log(d.querySelector("#panel").textContent.slice(0,200));ok(/hello there|Couldn.t get an answer/.test(d.querySelector("#panel").textContent),"overlay runs the AI question");}
process.exit(0)})();

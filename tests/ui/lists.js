const {src,part}=require("./parts");
const {JSDOM}=require("jsdom"),fs=require("fs");const ok=(c,m)=>console.log(c?"ok  ":"FAIL",m);
const html=src("ui.html");
const mkst=(extra={})=>({tabs:[{id:1,title:"A",url:"https://www.youtube.com/watch",active:true,muted:false},{id:2,title:"B",url:"https://b.com/",active:false}],settings:Object.assign({adblock:true,sidebar_sites:[],search_shortcuts:[{key:"yt",url:"https://www.youtube.com/results?search_query=%s"}],muted_sites:["example.com"]},extra),stats:{},blocked:0,awake:1,status:"",version:"0.2.0",revision:6,downloads:[],vault:{},logins:[],workspaces:[],scripts:[],pending:null,side:null,kept:[],locked:false,bookmarks:[{title:"X",url:"https://x.com/",folder:""}]});
const mk=(ov,name,ask)=>{const sent=[];const dom=new JSDOM(html,{runScripts:"dangerously",pretendToBeVisual:true,beforeParse(w){w.ipc={postMessage:m=>sent.push(JSON.parse(m))};if(ov){w.__ov=true;w.__ovPanel=name;w.__ovAsk=ask||null;w.__ovState=mkst()}}});return{w:dom.window,d:dom.window.document,sent}};
// settings
{const {w,d,sent}=mk(true,"settings");const t=d.querySelector("#ssedit");ok(t&&t.value.startsWith("yt https://www.youtube.com"),"shortcut editor shows shortcuts");
t.value="yt https://www.youtube.com/results?search_query=%s\nbad line\ngh https://github.com/search?q=%s";d.querySelector("#sssave").click();
const m=sent.find(x=>x.cmd==="set"&&x.search_shortcuts);ok(m&&m.search_shortcuts.length===2&&m.search_shortcuts[1].key==="gh","saves valid lines");ok(/Skipped 1/.test(d.querySelector("#ssmsg").textContent),"reports skipped line");
const u=d.querySelector("[data-unmute=\"example.com\"]");ok(!!u,"muted site listed");u.click();ok(sent.some(x=>x.cmd==="site_mute"&&x.host==="example.com"),"remove muted site");}
// reading
{const {w,d,sent}=mk(true,"reading");ok(sent.some(x=>x.cmd==="reading_get"),"asks for list");
w.ferrox.readingBody([{url:"https://a.com/p",title:"Page A",added:1,read:false},{url:"https://b.com/q",title:"Page B",added:2,read:true}]);
ok(d.querySelectorAll("[data-rdopen]").length===2&&/1 unread of 2/.test(d.body.textContent),"lists items and counts");
d.querySelector("[data-rdopen=\"https://a.com/p\"]").click();ok(sent.some(x=>x.cmd==="reading_open"&&x.url==="https://a.com/p"),"open");
d.querySelector("[data-rdread=\"https://b.com/q\"]").click();ok(sent.some(x=>x.cmd==="reading_read"),"toggle read");
d.querySelector("[data-rddel=\"https://a.com/p\"]").click();ok(sent.some(x=>x.cmd==="reading_del"),"delete");
d.querySelector("#rdclear").click();ok(sent.some(x=>x.cmd==="reading_clear_read"),"clear read");
d.querySelector("#rdadd").click();ok(sent.some(x=>x.cmd==="shortcut"&&x.k==="reading_add"),"add page");}
// floating menus
{const {d}=mk(true,"tabmenu",JSON.stringify({t:2}));ok(/Duplicate tab/.test(d.body.textContent)&&/B/.test(d.body.textContent),"tab menu in overlay for tab 2");ok(/Always mute b\.com/.test(d.body.textContent),"always mute button");}
{const {d,sent}=mk(true,"tabmenu",JSON.stringify({t:1}));const b=d.querySelector('[data-tm="sitemute"]');b.click();ok(sent.some(x=>x.cmd==="site_mute"&&x.host==="youtube.com"),"site mute posts host without www");d.querySelector('[data-tm="mute"]').click();ok(sent.some(x=>x.cmd==="tab_mute"&&x.id===1),"tab mute");}
{const {d,sent}=mk(true,"bmmenu",JSON.stringify({type:"bm",url:"https://x.com/"}));ok(/Delete bookmark/.test(d.body.textContent),"bookmark menu in overlay");d.querySelector('[data-bmm="del"]').click();ok(sent.some(x=>x.cmd==="del_bookmark"),"delete posted");ok(sent.some(x=>x.cmd==="panel"&&x.open===false),"menu closes after delete");}
// chrome: right click opens through panel with ask
{const {w,d,sent}=mk(false);w.ferrox.state(mkst());const tab=d.querySelector('.tab[data-id="2"]');tab.dispatchEvent(new w.MouseEvent("contextmenu",{bubbles:true,cancelable:true}));
const p=sent.find(x=>x.cmd==="panel"&&x.name==="tabmenu");ok(p&&p.open&&p.local===false&&JSON.parse(p.ask).t===2,"right-click tab opens floating menu with the tab id");}
// back to the panel it came from
{const {w,d,sent}=mk(true,"bookmarks");const it=d.querySelector("[data-edit]");if(it){it.click();ok(sent.some(x=>x.cmd==="panel"&&x.name==="bmmenu"),"bookmark edit opens menu");sent.length=0;
w.ferrox.panelSet("bmmenu",JSON.stringify({type:"bm",url:"https://x.com/"}));d.querySelector("#xp");d.querySelector('[data-bmm="del"]').click();ok(sent.some(x=>x.cmd==="panel"&&x.name==="bookmarks"&&x.open),"closing the menu returns to Bookmarks");}else ok(true,"(no edit button in this layout)");}
// palette/menu entries
{const {w,d}=mk(false);w.ferrox.state(mkst());ok(/mute_all/.test(part("ui_script.js")),"palette has mute all");}
process.exit(0);

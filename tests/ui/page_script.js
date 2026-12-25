const {src,part}=require("./parts");
const {JSDOM}=require("jsdom"),fs=require("fs");const ok=(c,m)=>console.log(c?"ok  ":"FAIL",m);const sleep=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{
// cookie banner
{const dom=new JSDOM('<html><body style="overflow:hidden"><div id="onetrust-consent-sdk">We use cookies</div><p id=p>Hello</p></body></html>',{runScripts:"outside-only",url:"https://example.com/",pretendToBeVisual:true});
const w=dom.window;w.ipc={postMessage(){}};w.eval(part("tab_script.js"));
const st=w.document.querySelector('style[data-ferrox=cookies]');ok(st&&st.textContent.includes("#onetrust-consent-sdk")&&st.textContent.includes("display:none !important"),"banner CSS injected");
await sleep(700);ok(w.document.body.style.getPropertyValue("overflow")==="auto","scrolling restored when a banner was present");}
{const dom=new JSDOM('<body></body>',{runScripts:"outside-only",url:"https://example.com/"});const w=dom.window;w.ipc={postMessage(){}};w.eval(part("tab_script_nocookie.js"));ok(!w.document.querySelector('style[data-ferrox=cookies]'),"off: nothing injected");}
// keys
{const sent=[];const dom=new JSDOM('<body></body>',{runScripts:"outside-only",url:"https://example.com/"});const w=dom.window;w.ipc={postMessage:m=>sent.push(JSON.parse(m))};w.eval(part("tab_script.js"));
const key=(o)=>w.dispatchEvent(new w.KeyboardEvent("keydown",Object.assign({bubbles:true,cancelable:true},o)));
key({key:"PageDown",ctrlKey:true});key({key:"PageUp",ctrlKey:true});key({key:"S",ctrlKey:true,shiftKey:true});key({key:"Tab",ctrlKey:true});
const ks=sent.map(m=>m.k);ok(ks.includes("strip_next")&&ks.includes("strip_prev")&&ks.includes("screenshot_area")&&ks.includes("next_tab"),"Ctrl+PageDown/Up, Ctrl+Shift+S, Ctrl+Tab forwarded");}
// screenshot overlay
{const sent=[];const dom=new JSDOM(part("shot.html"),{runScripts:"dangerously",pretendToBeVisual:true,beforeParse(w){w.ipc={postMessage:m=>sent.push(JSON.parse(m))};w.__shot="data:image/png;base64,AAAA";
 w.HTMLCanvasElement.prototype.getContext=()=>({drawImage(){}});w.HTMLCanvasElement.prototype.toDataURL=()=>"data:image/png;base64,iVBORw0KGgo=";}});
const w=dom.window,d=w.document;const mv=(t,x,y)=>d.dispatchEvent(new w.MouseEvent(t,{clientX:x,clientY:y,button:0,bubbles:true}));
mv("mousedown",100,100);mv("mousemove",300,250);mv("mouseup",300,250);
ok(d.getElementById("sel").style.width==="200px"&&d.getElementById("sel").style.height==="150px"&&d.getElementById("bar").style.display==="flex","drag selects a rectangle and shows buttons");
d.getElementById("bc").click();const c=sent.find(m=>m.k==="crop");ok(c&&c.copy===true&&c.save===false&&c.data.startsWith("data:image/png;base64,"),"Copy sends cropped png");
d.getElementById("bs").click();ok(sent.filter(m=>m.k==="crop").pop().save===true,"Save");
d.getElementById("bx").click();ok(sent.some(m=>m.k==="cancel"),"Cancel");
w.dispatchEvent(new w.KeyboardEvent("keydown",{key:"Escape"}));ok(sent.filter(m=>m.k==="cancel").length===2,"Esc cancels");
sent.length=0;mv("mousedown",0,0);mv("mouseup",1,1);ok(d.getElementById("sel").style.width===w.innerWidth+"px","click without drag selects the whole page");}
// UI
const sent=[];const dom=new JSDOM(src("ui.html"),{runScripts:"dangerously",pretendToBeVisual:true,beforeParse(w){w.ipc={postMessage:m=>sent.push(JSON.parse(m))};w.fetch=async()=>{throw new Error("x")}}});
const w=dom.window,d=w.document,last=()=>sent.filter(m=>m.cmd!=="panel"&&m.cmd!=="suggest_open").slice(-1)[0];
const st={tabs:[{id:1,title:"A",url:"https://news.com/x",active:true}],settings:{adblock:true,sidebar_sites:[],mru_tabs:true,cookie_banners:true},stats:{},blocked:0,awake:1,status:"",version:"1",downloads:[],vault:{},logins:[],workspaces:[],scripts:[{id:1,name:"Hide stuff",matches:"news.com",enabled:true,css_n:10,js_n:0}],pending:null,side:null,kept:[],locked:false,bookmarks:[]};
w.ferrox.state(st);
w.ferrox.cmd("scripts");ok(d.querySelector("#panel").textContent.includes("Hide stuff")&&d.querySelector("#panel").textContent.includes("news.com"),"scripts list");
d.querySelector("[data-ustog]").click();ok(last().cmd==="us_toggle"&&last().id===1,"toggle script");
d.querySelector("[data-usedit]").click();ok(last().cmd==="us_get","edit asks for body");
w.ferrox.usBody({id:1,name:"Hide stuff",matches:"news.com",css:".ad{display:none}",js:"",enabled:true});ok(d.querySelector("#uscss").value===".ad{display:none}","editor shows body");
d.querySelector("#uscss").value=".x{display:none}";d.querySelector("#ussave").click();ok(last().cmd==="us_save"&&last().id===1&&last().css===".x{display:none}","save script");
d.querySelector("#usnew").click();d.querySelector("#ussave").click();ok(d.querySelector("#usmsg").textContent.includes("Needs"),"validation message");
d.querySelector("#uscancel").click();d.querySelector("[data-usex='2']").click();ok(d.querySelector("#usmatch").value==="news.com"&&d.querySelector("#uscss").value.includes("font-size"),"example uses current site");
d.querySelector("#uscancel").click();d.querySelector("[data-usdel]").click();ok(last().cmd==="us_delete","delete script");
d.querySelector('[data-panel=settings]').click();
d.querySelector("#impfind").click();ok(last().cmd==="imp_detect","find browsers");
w.ferrox.impList([{i:0,name:"Opera GX",n:42}]);ok(d.querySelector("#panel").textContent.includes("Opera GX")&&d.querySelector("#panel").textContent.includes("42"),"detected browsers listed");
d.querySelector("[data-imp]").click();ok(last().cmd==="imp_run"&&last().i===0,"import posts");
d.querySelector("[data-sw=mru_tabs]").click();ok(last().mru_tabs===false,"toggle MRU");d.querySelector("[data-sw=cookie_banners]").click();ok(last().cookie_banners===false,"toggle cookie banners");
// palette/menu items exist
d.getElementById("menubtn").click();const mo=()=>sent.filter(m=>m.cmd==="menu_open").pop().items.map(i=>i.l||"");const pick=t=>w.ferrox.menuPick(mo().findIndex(l=>l.startsWith(t)),"");
ok(mo().filter(Boolean).length<=20&&mo().includes("Settings"),"main menu is short: "+mo().filter(Boolean).length);pick("This page");ok(mo().includes("Screenshot an area")&&mo().includes("Reader mode"),"page tools one step away");pick("\u2039");ok(mo().some(l=>l.startsWith("History")),"back");pick("History");ok(mo().includes("Open history page")&&mo().includes("Reopen closed tab"),"history list");pick("\u2039");pick("More tools");ok(mo().includes("Page scripts")&&mo().includes("Workspaces"),"more tools one step away");
process.exit(0);})();

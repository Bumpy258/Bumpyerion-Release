const {src,part}=require("./parts");
const {JSDOM}=require("jsdom"),fs=require("fs");const ok=(c,m)=>console.log(c?"ok  ":"FAIL",m);
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{
// ---- page script: find + ctrl+click
{const sent=[];const dom=new JSDOM('<body><p>Hello world, hello WORLD and Hello again</p><a id=l href="https://x.org/p">link</a><script>var q="hello"</script></body>',{runScripts:"outside-only",url:"https://example.com/",pretendToBeVisual:true});
const w=dom.window;w.ipc={postMessage:m=>sent.push(JSON.parse(m))};w.Element.prototype.scrollIntoView=function(){};
w.eval(part("tab_script.js"));
w.__ferFind("hello",false,true,0);let r=sent.filter(m=>m.k==="find_res").pop();ok(r&&r.n===3&&r.i===1,"find counts 3 case-insensitive matches");
w.__ferFind("hello",false,true,1);r=sent.filter(m=>m.k==="find_res").pop();ok(r.i===2,"next -> 2");
w.__ferFind("hello",false,true,-1);w.__ferFind("hello",false,true,-1);r=sent.filter(m=>m.k==="find_res").pop();ok(r.i===3,"previous wraps to 3");
w.__ferFind("hello",true,true,0);r=sent.filter(m=>m.k==="find_res").pop();ok(r.n===1,"match case -> 1");
w.__ferFind("hello",false,false,0);ok(w.document.querySelectorAll("mark.__ferm.__ferhide").length===2,"highlight-all off hides others");
ok(!/__ferm/.test(w.document.querySelector("script").outerHTML),"script text untouched");
w.__ferFindClear();ok(w.document.querySelectorAll("mark").length===0&&w.document.querySelector("p").textContent==="Hello world, hello WORLD and Hello again","clear restores text");
w.__ferFind("zzz",false,true,0);r=sent.filter(m=>m.k==="find_res").pop();ok(r.n===0,"no match -> 0");
sent.length=0;w.document.getElementById("l").dispatchEvent(new w.MouseEvent("click",{ctrlKey:true,bubbles:true,cancelable:true,button:0}));ok(sent.some(m=>m.k==="open_bg"&&m.url==="https://x.org/p"),"ctrl+click -> background tab");
sent.length=0;w.dispatchEvent(new w.KeyboardEvent("keydown",{key:"A",ctrlKey:true,shiftKey:true,bubbles:true,cancelable:true}));ok(sent.some(m=>m.k==="tab_search"),"Ctrl+Shift+A forwarded"); }
// ---- UI
const sent=[];const dom=new JSDOM(src("ui.html"),{runScripts:"dangerously",pretendToBeVisual:true,beforeParse(w){w.ipc={postMessage:m=>sent.push(JSON.parse(m))};w.fetch=async()=>{throw new Error("x")}}});
const w=dom.window,d=w.document,last=()=>sent.filter(m=>m.cmd!=="panel"&&m.cmd!=="suggest_open").slice(-1)[0];
const st={tabs:[{id:1,title:"Alpha page",url:"https://a.com/x",active:true,zoom:1.25,keep:false},{id:2,title:"Beta docs",url:"https://b.com/y",hibernated:true,keep:true}],settings:{adblock:true,bookmarks_bar:true,sidebar_sites:[],ram_limit_mb:0,net_limit_kbps:0,idle_minutes:15,site_prefs:{"a.com":{zoom:1.25,adblock_off:true}},awake_sites:["b.com"],appearance:"light",corner_bg:""},stats:{},blocked:0,awake:1,status:"",version:"1",downloads:[{id:1,name:"f.zip",done:true,ok:false,retry:true},{id:2,name:"g.zip",done:false,ok:false}],dl_active:1,workspaces:[{name:"School",n:3}],vault:{exists:true,unlocked:true,site_origin:"https://a.com"},logins:[{id:1,origin:"https://a.com",username:"bob"}],pending:null,side:null,kept:[],locked:false,bookmarks:[]};
w.ferrox.state(st);
ok(d.body.classList.contains("light"),"appearance light applied");
ok(d.getElementById("zoombadge").style.display!=="none"&&d.getElementById("zoombadge").textContent==="125%","zoom badge shows 125%");d.getElementById("zoombadge").click();ok(last().k==="zoom_reset","zoom badge resets");
ok(d.querySelector('#dlbtn').classList.contains("busy")&&d.querySelector('#dlbtn').style.display==="","downloads button busy while downloading");
// tab search
w.ferrox.cmd("tab_search");ok(d.getElementById("palq").placeholder==="Search your open tabs","tab search opens");
d.getElementById("palq").value="beta";d.getElementById("palq").dispatchEvent(new w.Event("input"));ok(d.querySelectorAll("#pallist .pr").length===1&&d.querySelector("#pallist .pr").textContent.includes("sleeping"),"finds sleeping tab by title");
d.getElementById("palq").dispatchEvent(new w.KeyboardEvent("keydown",{key:"Enter",bubbles:true}));ok(last().cmd==="activate"&&last().id===2,"enter activates it");
d.getElementById("palq").dispatchEvent(new w.KeyboardEvent("keydown",{key:"Escape",bubbles:true}));
// keep-awake icon on tab
ok(!!d.querySelector('.tab[data-id="2"] .kp'),"keep-awake marker on tab");
// tab tip
const tab=d.querySelector('.tab[data-id="2"]');tab.getBoundingClientRect=()=>({left:100,bottom:40,top:10,right:200,width:100,height:30});tab.dispatchEvent(new w.MouseEvent("mouseenter"));await sleep(700);ok(d.getElementById("tabtip").style.display==="block"&&d.getElementById("tabtip").textContent.includes("Sleeping"),"hover card after delay");
tab.dispatchEvent(new w.MouseEvent("mouseleave"));ok(d.getElementById("tabtip").style.display==="none","hover card hides");
// find UI
w.ferrox.findres(7,2);ok(true,"findres ok");d.getElementById("fq").value="x";w.ferrox.findres(7,2);ok(d.getElementById("fcount").textContent==="2 of 7","find counter text");
d.getElementById("fq").dispatchEvent(new w.Event("input"));ok(last().cmd==="find"&&last().step===0&&last().all===true&&last().case===false,"find input");
d.getElementById("fcase").click();ok(last().case===true,"match case toggle");d.getElementById("fall").click();ok(last().all===false,"highlight all toggle");
d.getElementById("fnext").click();ok(last().step===1,"next");
// workspaces
d.querySelector("[data-panel=settings]").click();
w.ferrox.cmd("workspaces");ok(!!d.querySelector("#wssave"),"workspaces panel");d.querySelector("#wsname").value="Gaming";d.querySelector("#wssave").click();ok(last().cmd==="ws_save"&&last().name==="Gaming","save workspace");
d.querySelector("[data-wsopen]").click();ok(last().cmd==="ws_open"&&last().replace===true,"switch workspace");d.querySelector("[data-wsadd]").click();ok(last().replace===false,"add workspace");d.querySelector("[data-wsdel]").click();ok(last().cmd==="ws_delete","delete workspace");
// site data
w.ferrox.cmd("sitedata");ok(d.querySelector("#panel").textContent.includes("a.com")&&d.querySelector("#panel").textContent.includes("b.com"),"site settings lists prefs and awake sites");
d.querySelector("[data-sreset]").click();ok(last().cmd==="site_reset"&&last().host==="a.com","reset one site");
d.querySelector("[data-awake]").click();ok(last().cmd==="awake_toggle"&&last().host==="b.com","remove awake site");
d.querySelector("#awnew").value="https://music.com/x";d.querySelector("#awadd").click();ok(last().cmd==="awake_toggle"&&last().host==="music.com","add awake site");
// downloads retry
w.ferrox.cmd("downloads");w.ferrox.cmd("dlbox");ok(d.querySelector("#panel h2").textContent.startsWith("Downloads"),"a new download leaves an open panel alone");const rb=d.querySelector("[data-retry]");ok(!!rb,"retry button on failed download");rb&&rb.click();ok(last().cmd==="dl_retry"&&last().id===1,"retry posts");
// history range
d.querySelector('[data-panel=history]').click();d.querySelector("#hrange").value="day";d.querySelector("#hclear").click();ok(last().cmd==="history_clear_range"&&last().range==="day","history clear range");
// presets
w.ferrox.cmd("control");d.querySelector('[data-preset=gaming]').click();ok(last().cmd==="set"&&last().ram_limit_mb===2048&&last().idle_minutes===5,"gaming preset");
d.querySelector('[data-preset=work]').click();ok(last().idle_minutes===30&&last().ram_limit_mb===0,"work preset");
// password health
d.querySelector('[data-panel=passwords]').click();d.querySelector("#pwhealth").click();ok(last().cmd==="pw_health","health check posts");
w.ferrox.pwHealth({total:3,items:[{id:1,origin:"https://a.com",username:"bob",reused:true,weak:"shorter than 8 characters"}]});ok(d.querySelector("#panel").textContent.includes("used on more than one site")&&d.querySelector("#panel").textContent.includes("1 of 3"),"health results shown");
// settings: appearance, bg, default browser
d.querySelector('[data-panel=settings]').click();
d.querySelector("#appear").value="windows";d.querySelector("#appear").dispatchEvent(new w.Event("change"));ok(last().appearance==="windows","appearance setting");
d.querySelector("#bgcol").value="#223344";d.querySelector("#bgcol").dispatchEvent(new w.Event("change"));ok(last().corner_bg==="#223344","bg colour");
d.querySelector("#bgclear").click();ok(last().cmd==="bg_clear","bg reset");
d.querySelector("#defbrowser").click();ok(last().cmd==="default_browser","default browser button");
// tab menu extras
tab.dispatchEvent(new w.MouseEvent("contextmenu",{bubbles:true,cancelable:true}));ok([...d.querySelectorAll("[data-tm]")].some(b=>b.dataset.tm==="side")&&d.querySelector('[data-tm=keep]').textContent.includes("sleep again"),"tab menu: side panel + keep awake");
d.querySelector('[data-tm=side]').click();ok(last().cmd==="tab_to_side"&&last().id===2,"move to side panel");
process.exit(0);})();

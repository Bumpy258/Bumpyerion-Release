const {src,part}=require("./parts");
const {JSDOM}=require("jsdom"),fs=require("fs");const ok=(c,m)=>console.log(c?"ok  ":"FAIL",m);
const sent=[];const dom=new JSDOM(src("ui.html"),{runScripts:"dangerously",pretendToBeVisual:true,beforeParse(w){w.ipc={postMessage:m=>sent.push(JSON.parse(m))};w.__ov=true;w.__ovPanel="downloads";w.__ovAsk=null;
const st={tabs:[],settings:{},stats:{},blocked:0,awake:0,status:"",version:"1",downloads:[{id:1,name:"game.zip",done:false,ok:false,cancelled:false,retry:true,risky:false,size:52428800,total:104857600,speed:5242880},{id:2,name:"movie.mp4",done:false,ok:false,cancelled:false,retry:true,risky:false,size:3000,total:0,speed:0},{id:5,name:"old.iso",done:false,ok:false,cancelled:true,retry:true,risky:false,size:10,total:0,speed:0},{id:3,name:"setup.exe",done:true,ok:true,retry:true,risky:true,size:2000000,total:2000000,speed:0},{id:4,name:"x.pdf",done:true,ok:false,retry:true,risky:false,size:0,total:0,speed:0}],vault:{},logins:[],workspaces:[],scripts:[],pending:null,side:null,kept:[],locked:false,bookmarks:[]};w.__ovState=st}});
const d=dom.window.document,t=d.querySelector("#panel").textContent;
ok(t.includes("In progress")&&t.includes("Earlier"),"groups");
ok(t.includes("50.0 MB of 100.0 MB (50%)")&&t.includes("5.0 MB/s")&&t.includes("10 s left"),"progress, speed and time left: "+t.match(/50\.0 MB[^D]*left/));
ok(d.querySelector(".bar i").style.width==="50%","bar width");
ok(d.querySelector(".bar.ind"),"unknown size shows moving bar");
ok(!d.querySelector('[data-open="3"]')&&d.querySelector('[data-show="3"]'),"exe can't be launched, only revealed");
ok(d.querySelector(".dlc.bad [data-retry]"),"failed has retry");
d.querySelector("[data-dlrm='4']").click();ok(sent.some(m=>m.cmd==="dl_remove"&&m.id===4),"remove one");
ok(d.querySelector("[data-dlcancel='1']")&&!d.querySelector("[data-dlcancel='5']"),"cancel button on running download only; hidden while cancelling");
ok(t.includes("Cancelling"),"cancelling status");
d.querySelector("[data-dlcancel='1']").click();ok(sent.some(m=>m.cmd==="dl_cancel"&&m.id===1),"cancel posts");
{
  const S={tabs:[],settings:{},stats:{},blocked:0,awake:0,status:"",version:"1",downloads:[{id:7,name:"a (1).zip",done:false,ok:false,retry:true,size:5,total:10,speed:0,same:"<b>a</b>.zip"},{id:8,name:"gone.pdf",done:true,ok:true,gone:true,retry:true,size:9,total:9}]};
  dom.window.ferrox.state(S);const c=[...d.querySelectorAll(".dlc")];
  ok(/You already have <b>a<\/b>\.zip/.test(c[0].textContent),"same name: asks, name as plain text");
  d.querySelector("[data-same='7']").click();d.querySelector("[data-both='7']").click();ok(sent.filter(m=>m.cmd==="dl_same"&&m.id===7).map(m=>m.replace).join()==="true,false","replace or keep both");
  ok(/Deleted/.test(c[1].textContent)&&c[1].classList.contains("gone")&&!c[1].querySelector("[data-open],[data-show]")&&c[1].querySelector("[data-retry]").title==="Download again","deleted file is marked and can be downloaded again");
}
{
  const D=(o)=>({id:9,name:"big.zip",done:false,ok:false,retry:true,size:50,total:100,speed:0,pause:true,paused:false,...o}),S=(o)=>dom.window.ferrox.state({tabs:[],settings:{},stats:{},blocked:0,awake:0,status:"",version:"1",downloads:[D(o)]});
  const last=()=>sent.filter(m=>m.cmd==="dl_pause").pop(),b=()=>d.querySelector("[data-dlpause='9']");
  S();b().click();ok(last().on===true&&b().title==="Pause","pause");
  S({paused:true});b().click();ok(last().on===false&&b().title==="Resume"&&/Paused · 50 B of 100 B \(50%\)/.test(d.querySelector(".dlc").textContent)&&!d.querySelector(".bar.ind"),"resume, and how far it is");
  S({pause:false});ok(!b(),"no button where it can't be paused");
}
{
  const w=dom.window,D=(id,name,o)=>({id,name,done:true,ok:true,retry:true,size:22016,total:22016,...o}),S=(downloads)=>w.ferrox.state({tabs:[],settings:{},stats:{},blocked:0,awake:0,status:"",version:"1",downloads});
  w.ferrox.panelSet(null);S([D(26,"run.zip",{done:false,ok:false,size:25,total:100,speed:25,pause:true}),D(25,"<b>cat</b>.jpg"),D(24,"setup.exe",{risky:true}),D(23,"old.pdf",{gone:true}),D(22,"x.iso",{ok:false}),D(21,"sixth.txt")]);w.ferrox.cmd("dlbox");
  const p=d.querySelector("#panel"),rows=[...p.querySelectorAll(".dlb")],n=()=>sent[sent.length-1];
  ok(rows.length===5&&/22 KB/.test(rows[1].textContent)&&/<b>cat<\/b>/.test(rows[1].textContent),"the last five, names as plain text");
  ok(sent.some(m=>m.cmd==="box_h")&&!p.querySelector("#ppin"),"tells its height, no pin");
  rows[1].click();ok(n().cmd==="open_download"&&n().id===25,"a click opens the file");
  const at=sent.length;rows[1].querySelector("[data-show]").click();ok(sent.length===at+1&&n().cmd==="show_download","Folder does not open the file too");
  rows[2].click();ok(n().cmd==="show_download"&&n().id===24,"a program only shows its folder");
  const b4=sent.length;rows[3].click();rows[4].click();rows[0].click();ok(sent.length===b4,"nothing to open for deleted, failed and running ones");
  ok(rows[0].querySelector("[data-dlpause]")&&rows[0].querySelector(".bar i").style.width==="25%"&&rows[4].querySelector("[data-retry]"),"pause, bar and again");
  ok(d.querySelector("#dlbtn .dlr").style.strokeDasharray.startsWith("20")&&d.querySelector("#dlbtn").style.display==="","ring on the button");
  p.querySelector("#dlall").click();ok(/In progress/.test(p.textContent)&&p.querySelector('.dr[data-open="25"]')&&p.querySelector('.dr[data-show="24"]'),"the whole list, names open files too");
}
{
  // The page: days, search, kinds, menu, pictures. And nothing jumps while something runs.
  const w=dom.window,now=Math.floor(Date.now()/1000),D=(id,name,o)=>({id,name,done:true,ok:true,retry:true,size:2048,total:2048,at:now,from:"site.example",...o});
  let run=D(90,"run.zip",{done:false,ok:false,size:25,total:100,speed:25,pause:true}),list=()=>[run,D(89,"cat.png"),D(88,"setup.exe",{risky:true,at:now-86400}),D(87,"old.pdf",{at:now-90*86400,from:"docs.example"})];
  const S=()=>w.ferrox.state({tabs:[],settings:{},stats:{},blocked:0,awake:0,status:"",version:"1",platform:"windows",downloads:list()});
  w.ferrox.panelSet(null);S();w.ferrox.panelSet("downloads");const p=d.querySelector("#panel"),n=()=>sent[sent.length-1],days=()=>[...p.querySelectorAll(".dlday")].map(x=>x.textContent),rows=()=>p.querySelectorAll("[data-dl]").length;
  ok(days().slice(0,3).join()==="In progress,Today,Yesterday"&&days().length===4&&/2 KB · site\.example/.test(p.textContent),"by day, and from which site: "+days());
  const row=p.querySelector('[data-dl="90"]');run={...run,size:50};S();ok(p.querySelector('[data-dl="90"]')===row&&row.querySelector(".bar i").style.width==="50%"&&/50 B of 100 B/.test(row.textContent),"progress moves without drawing the list again");
  ok(d.querySelector("#dlbtn text").textContent==="50%"&&d.querySelector("#dlbtn").classList.contains("pct"),"percent on the button");
  const q=p.querySelector("#dlq");q.focus();q.value="docs";q.dispatchEvent(new w.Event("input"));ok(rows()===1&&d.activeElement===p.querySelector("#dlq")&&d.activeElement.value==="docs","search, also by site, and typing goes on");
  p.querySelector("#dlq").value="";p.querySelector("#dlq").dispatchEvent(new w.Event("input"));p.querySelector('[data-dlk="app"]').click();ok(rows()===1&&/setup\.exe/.test(p.textContent),"only programs");p.querySelector('[data-dlk=""]').click();
  ok(!p.querySelector('[data-dlk="film"]'),"no button for a kind there is none of");
  ok(sent.some(m=>m.cmd==="dl_pics"&&m.ids.includes(89)),"asks for pictures once");w.ferrox.dlPics({88:"data:image/png;base64,AAAA"});ok(p.querySelector('[data-dl="88"] img.app'),"a program shows its icon");
  p.querySelector('[data-dl="89"]').dispatchEvent(new w.MouseEvent("contextmenu",{bubbles:true,cancelable:true,clientX:5,clientY:6}));ok(n().cmd==="dl_menu"&&n().id===89&&n().x===5,"right-click");
  const pt=(t,x)=>{const e=new w.MouseEvent(t,{bubbles:true,button:0,clientX:x,clientY:10});return e;};p.querySelector('[data-dl="89"] .nm').dispatchEvent(pt("pointerdown",10));d.dispatchEvent(pt("pointermove",12));ok(n().cmd!=="dl_drag","a small move is no drag");d.dispatchEvent(pt("pointermove",40));ok(n().cmd==="dl_drag"&&n().id===89,"drag a file out");
}
process.exit(0);

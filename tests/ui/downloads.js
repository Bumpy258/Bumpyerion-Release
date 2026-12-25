const {src,part}=require("./parts");
const {JSDOM}=require("jsdom"),fs=require("fs");const ok=(c,m)=>console.log(c?"ok  ":"FAIL",m);
const sent=[];const dom=new JSDOM(src("ui.html"),{runScripts:"dangerously",pretendToBeVisual:true,beforeParse(w){w.ipc={postMessage:m=>sent.push(JSON.parse(m))};w.__ov=true;w.__ovPanel="downloads";w.__ovAsk=null;
const st={tabs:[],settings:{},stats:{},blocked:0,awake:0,status:"",version:"1",downloads:[{id:1,name:"game.zip",done:false,ok:false,cancelled:false,retry:true,risky:false,size:52428800,total:104857600,speed:5242880},{id:2,name:"movie.mp4",done:false,ok:false,cancelled:false,retry:true,risky:false,size:3000,total:0,speed:0},{id:5,name:"old.iso",done:false,ok:false,cancelled:true,retry:true,risky:false,size:10,total:0,speed:0},{id:3,name:"setup.exe",done:true,ok:true,retry:true,risky:true,size:2000000,total:2000000,speed:0},{id:4,name:"x.pdf",done:true,ok:false,retry:true,risky:false,size:0,total:0,speed:0}],vault:{},logins:[],workspaces:[],scripts:[],pending:null,side:null,kept:[],locked:false,bookmarks:[]};w.__ovState=st}});
const d=dom.window.document,t=d.querySelector("#panel").textContent;
ok(t.includes("In progress")&&t.includes("Finished"),"groups");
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
  ok(/Deleted/.test(c[1].textContent)&&c[1].classList.contains("gone")&&!c[1].querySelector("[data-open],[data-show]")&&/Download again/.test(c[1].textContent),"deleted file is marked and can be downloaded again");
}
{
  const D=(o)=>({id:9,name:"big.zip",done:false,ok:false,retry:true,size:50,total:100,speed:0,pause:true,paused:false,...o}),S=(o)=>dom.window.ferrox.state({tabs:[],settings:{},stats:{},blocked:0,awake:0,status:"",version:"1",downloads:[D(o)]});
  const last=()=>sent.filter(m=>m.cmd==="dl_pause").pop(),b=()=>d.querySelector("[data-dlpause='9']");
  S();b().click();ok(last().on===true&&b().textContent==="Pause","pause");
  S({paused:true});b().click();ok(last().on===false&&b().textContent==="Resume"&&/Paused · 50 B of 100 B \(50%\)/.test(d.querySelector(".dlc").textContent)&&!d.querySelector(".bar.ind"),"resume, and how far it is");
  S({pause:false});ok(!b(),"no button where it can't be paused");
}
process.exit(0);

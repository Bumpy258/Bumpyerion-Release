const {src,part}=require("./parts");
const {JSDOM}=require("jsdom"),fs=require("fs");const ok=(c,m)=>console.log(c?"ok  ":"FAIL",m);
(async()=>{
{const sent=[];const dom=new JSDOM('<body><video id=v></video></body>',{runScripts:"outside-only",url:"https://example.com/watch?v=1",pretendToBeVisual:true});
const w=dom.window;w.ipc={postMessage:m=>sent.push(JSON.parse(m))};const v=w.document.getElementById("v");v.getBoundingClientRect=()=>({left:0,top:0,right:600,bottom:400,width:600,height:400});
Object.defineProperty(v,"currentTime",{value:12.5});
w.eval(part("tab_script.js"));
w.dispatchEvent(new w.KeyboardEvent("keydown",{key:"p",altKey:true,bubbles:true,cancelable:true}));
const m=sent.find(x=>x.k==="pip_open");ok(m&&m.url==="https://example.com/watch?v=1"&&m.t===12.5&&typeof m.paused==="boolean","Alt+P asks Rust for mini player");}
{const sent=[];const dom=new JSDOM('<body><div id=movie_player><video id=v></video></div><div id=other>x</div></body>',{runScripts:"outside-only",url:"https://www.youtube.com/watch?v=1",pretendToBeVisual:true});
const w=dom.window;w.ipc={postMessage:m=>sent.push(JSON.parse(m))};const v=w.document.getElementById("v");v.getBoundingClientRect=()=>({width:600,height:400});
Object.defineProperty(v,"readyState",{value:4});let played=0;v.play=()=>{played++;return Promise.resolve()};
w.eval(part("pip_script.js"));await new Promise(r=>setTimeout(r,900));
const mp=w.document.getElementById("movie_player");
ok(mp.style.getPropertyValue("position")==="fixed"&&mp.style.getPropertyValue("width")==="100vw","YouTube player fills window");
ok(w.document.documentElement.style.getPropertyValue("visibility")==="hidden"&&mp.style.getPropertyValue("visibility")==="visible","rest of page hidden");
ok(played===1,"auto-resumes");
const btns=[...w.document.querySelectorAll("button")];btns.find(b=>b.textContent==="50%").click();btns.find(b=>b.textContent==="\u2715").click();
ok(sent.some(x=>x.k==="pip_opacity"&&x.v===0.5)&&sent.some(x=>x.k==="pip_close"),"opacity and close buttons");}
{const dom=new JSDOM('<body><video id=v></video></body>',{runScripts:"outside-only",url:"https://example.org/a",pretendToBeVisual:true});
const w=dom.window;w.ipc={postMessage(){}};const v=w.document.getElementById("v");v.getBoundingClientRect=()=>({width:600,height:400});Object.defineProperty(v,"readyState",{value:4});v.play=()=>Promise.resolve();
w.eval(part("pip_script.js"));await new Promise(r=>setTimeout(r,900));
ok(v.currentTime===42&&v.controls&&v.style.getPropertyValue("position")==="fixed","generic video: seeks to 42s, controls, fills window");}
process.exit(0);})();

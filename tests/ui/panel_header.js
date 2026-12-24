const {src,part}=require("./parts");
const {JSDOM}=require("jsdom"),fs=require("fs");const sent=[];
const dom=new JSDOM(part("head.html"),{runScripts:"dangerously",beforeParse(w){w.ipc={postMessage:m=>sent.push(JSON.parse(m).a)};w.__init={vars:{bg2:"#112233",evil:"url(x)"}}}});
const d=dom.window.document;dom.window.__set({name:"YouTube",lock:true,pinned:true});
console.log(d.getElementById("nm").textContent==="YouTube"?"ok":"FAIL","name");
console.log(d.getElementById("pin").classList.contains("on")?"ok":"FAIL","pin state");
console.log(d.documentElement.style.getPropertyValue("--bg2")==="#112233"&&!d.documentElement.style.getPropertyValue("--evil")?"ok":"FAIL","vars validated");
["pin","reload","tab","newtab","close"].forEach(i=>d.getElementById(i).click());
console.log(sent.join()==="pin,reload,tab,newtab,close"?"ok":"FAIL "+sent,"buttons");

const {src}=require("./parts");
// every command the UI sends must have a handler in on_ipc
const fs=require("fs");
const ui=src("ui.html"),m=src("main.rs");
const a=m.indexOf("fn on_ipc("),b=m.indexOf("\n    fn ",a+10),body=m.slice(a,b>0?b:undefined);
const miss=[...new Set([...ui.matchAll(/cmd: ?"([a-z_]+)"/g)].map(x=>x[1]))].filter(c=>!body.includes('"'+c+'"'));
console.log(miss.length?"FAIL missing: "+miss:"ok   every UI command has a handler");

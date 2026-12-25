const {src,part}=require("./parts");
const {JSDOM}=require("jsdom"),fs=require("fs");const ok=(c,m)=>console.log(c?"ok  ":"FAIL",m);
const sent=[];const dom=new JSDOM(src("ui.html"),{runScripts:"dangerously",pretendToBeVisual:true,beforeParse(w){w.ipc={postMessage:m=>sent.push(JSON.parse(m))};w.fetch=async()=>{throw new Error("x")}}});
const w=dom.window,d=w.document;
const st={tabs:[{id:1,title:"A",url:"https://a.com",active:true},{id:2,title:"B",url:"https://b.com"},{id:3,title:"C",url:"https://c.com"}],settings:{adblock:true,bookmarks_bar:true,sidebar_sites:[{name:"S1",url:"https://s1.com",mode:""},{name:"S2",url:"https://s2.com",mode:""},{name:"S3",url:"https://s3.com",mode:""}]},stats:{},blocked:0,awake:0,status:"",version:"1",downloads:[],vault:{},logins:[],pending:null,side:null,kept:[],locked:false,
 bookmarks:[{title:"One",url:"https://one.com/",folder:""},{title:"Two",url:"https://two.com/",folder:""},{title:"Docs",url:"https://a.com/d",folder:"Work"}]};
w.ferrox.state(st);
const rect=(l,t,wd,ht)=>({left:l,top:t,width:wd,height:ht,right:l+wd,bottom:t+ht});
function drag(src,from,to,target){
  d.elementFromPoint=()=>target;
  src.dispatchEvent(new w.MouseEvent("pointerdown",{button:0,clientX:from[0],clientY:from[1],bubbles:true}));
  d.dispatchEvent(new w.MouseEvent("pointermove",{clientX:to[0],clientY:to[1],bubbles:true}));
  d.dispatchEvent(new w.MouseEvent("pointerup",{clientX:to[0],clientY:to[1],bubbles:true}));
}
const live=()=>{const l=[...d.querySelectorAll("#tabs .tab")];l.forEach((t,i)=>t.getBoundingClientRect=()=>rect(i*100,0,100,30));return l;};
// several tabs, picked with Ctrl+click
{const ck=(e,o)=>e.dispatchEvent(new w.MouseEvent("click",{bubbles:true,...o})),l=live();ck(l[2],{ctrlKey:true});
 ok(l[0].classList.contains("sel")&&l[2].classList.contains("sel")&&!sent.some(m=>m.cmd==="activate"),"Ctrl+click picks tabs, with the one on screen");
 drag(l[2],[210,10],[250,300],d.body);ok(sent.some(m=>m.cmd==="tab_out"&&m.ids.join()==="1,3")&&sent.some(m=>m.cmd==="tab_drag"&&m.n===2),"both go together");
 w.ferrox.dropHere(true);ok(d.querySelector("#tabs").classList.contains("drophere"),"the bar lights up");w.ferrox.dropHere(false);sent.length=0;}
// tabs: drag A to before C (left half of C)
let tabs=[...d.querySelectorAll("#tabs .tab")];tabs.forEach((t,i)=>t.getBoundingClientRect=()=>rect(i*100,0,100,30));
drag(tabs[0],[10,10],[210,10],tabs[2]);ok(sent.some(m=>m.cmd==="tab_move"&&m.id===1&&m.before===3),"tab dropped on left half -> before C");
sent.length=0;tabs=[...d.querySelectorAll("#tabs .tab")];tabs.forEach((t,i)=>t.getBoundingClientRect=()=>rect(i*100,0,100,30));
drag(tabs[0],[10,10],[290,10],tabs[2]);ok(sent.some(m=>m.cmd==="tab_move"&&m.id===1&&m.before===0),"tab dropped on right half of last -> end");
ok(!sent.some(m=>m.cmd==="activate"),"drag doesn't activate/click");
sent.length=0;drag(tabs[0],[10,10],[12,11],tabs[0]);ok(!sent.some(m=>m.cmd==="tab_move"),"tiny move is not a drag");
// out of the bar: its own window
sent.length=0;drag(live()[0],[10,10],[150,60],d.body);ok(!sent.some(m=>m.cmd==="tab_out"),"a little below the bar does nothing");
sent.length=0;drag(live()[1],[110,10],[150,300],d.body);ok(sent.some(m=>m.cmd==="tab_out"&&m.ids.join()==="2")&&!sent.some(m=>m.cmd==="tab_move"),"dragged down into the page -> own window");
sent.length=0;drag(live()[1],[110,10],[-80,10],null);ok(sent.some(m=>m.cmd==="tab_out"),"dragged out of the side of the window too");
ok(sent.some(m=>m.cmd==="tab_drag"&&m.title==="B"&&m.n===1),"a floating tab is asked for");
d.dispatchEvent(new w.KeyboardEvent("keydown",{key:"n",ctrlKey:true,bubbles:true}));ok(sent.some(m=>m.k==="new_window"),"Ctrl+N");
// sidebar
let sb=[...d.querySelectorAll("#sites .sbtn")];sb.forEach((b,i)=>b.getBoundingClientRect=()=>rect(0,i*50,48,48));
sent.length=0;drag(sb[0],[10,10],[10,140],sb[2]);const sm=sent.find(m=>m.cmd==="sites_set");ok(sm&&sm.sites.map(x=>x.name).join()==="S2,S3,S1","sidebar icon moved to end");
// bar
let bar=[...d.querySelectorAll("#bmbar [data-go]")];bar.forEach((b,i)=>b.getBoundingClientRect=()=>rect(i*100,0,100,28));
sent.length=0;drag(bar[1],[150,10],[10,10],bar[0]);ok(sent.some(m=>m.cmd==="bm_move"&&m.url==="https://two.com/"&&m.before==="https://one.com/"&&m.folder===""),"bar reorder");
const fold=d.querySelector("#bmbar [data-folder]");sent.length=0;drag(bar[0],[10,10],[500,10],fold);ok(sent.some(m=>m.cmd==="bm_folder"&&m.url==="https://one.com/"&&m.folder==="Work"),"bar bookmark dropped on folder");
sent.length=0;drag(bar[0],[10,10],[900,10],d.querySelector("#bmbar"));ok(sent.some(m=>m.cmd==="bm_move"&&m.before===""),"drop on empty bar -> end");
// panel
setTimeout(()=>{d.querySelector("[data-panel=bookmarks]").click();
const items=[...d.querySelectorAll("#panel .item[data-go]")];items.forEach((b,i)=>b.getBoundingClientRect=()=>rect(0,i*50,300,48));
sent.length=0;drag(items[0],[10,10],[10,90],items[1]);ok(sent.some(m=>m.cmd==="bm_move"&&m.url===items[0].dataset.go&&m.before===(items[2]?items[2].dataset.go:"")),"panel reorder (after second item)");
const chip=[...d.querySelectorAll("#panel [data-bmfilter]")].find(c=>c.dataset.bmfilter==="Work");sent.length=0;drag(items[0],[10,10],[50,300],chip);ok(sent.some(m=>m.cmd==="bm_folder"&&m.folder==="Work"),"panel bookmark dropped on folder chip");
const none=[...d.querySelectorAll("#panel [data-bmfilter]")].find(c=>c.dataset.bmfilter==="__none");sent.length=0;drag(items[2]||items[0],[10,10],[50,300],none);ok(sent.some(m=>m.cmd==="bm_folder"&&m.folder===""),"drop on No folder chip");
ok(!d.querySelector(".dragghost")&&!d.body.classList.contains("dragging"),"ghost cleaned up");
},120);setTimeout(()=>process.exit(0),400);

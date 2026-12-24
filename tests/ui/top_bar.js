const {src,part}=require("./parts");
const {JSDOM}=require("jsdom"),fs=require("fs");const ok=(c,m)=>console.log(c?"ok  ":"FAIL",m);
const html=src("ui.html");
const mk=(size,bar)=>{const sent=[];const dom=new JSDOM(html,{runScripts:"dangerously",pretendToBeVisual:true,beforeParse(w){w.ipc={postMessage:m=>sent.push(JSON.parse(m))}}});
const st={tabs:[{id:1,title:"A",url:"https://a.com/",active:true}],settings:{adblock:true,sidebar_sites:[],tab_size:size,show_tabbar:bar},stats:{},blocked:0,awake:1,status:"",version:"1",downloads:[],vault:{},logins:[],workspaces:[],scripts:[],pending:null,side:null,kept:[],locked:false,bookmarks:[]};
dom.window.ferrox.state(st);return{w:dom.window,d:dom.window.document,sent}};
const V=(d,k)=>d.documentElement.style.getPropertyValue(k);
for(const [i,h,b] of [[0,20,30],[2,32,48],[3,38,54],[6,64,78]]){const {d}=mk(i,true);ok(V(d,"--tabsH")===h+"px"&&V(d,"--barH")===b+"px"&&V(d,"--topH")===(h+b+32)+"px","size "+i+" => tabs "+h+", address bar "+b+", top "+(h+b+32));}
{const {d}=mk(undefined,true);ok(V(d,"--tabsH")==="32px","default is Thin 32px");}
{const {d}=mk(6,false);ok(V(d,"--topH")==="110px","hidden tab bar: only address bar + bookmarks scale");}
{const {w,d,sent}=mk(2,true);w.ferrox.cmd("settings");const s=d.querySelector("#tabsize");ok(s&&s.options.length===7&&s.options[0].textContent==="Super Thinnier"&&s.options[6].textContent==="Super Thick"&&s.options[2].selected,"dropdown with 7 names, Thin selected");
s.value="4";s.onchange({target:s});ok(sent.some(m=>m.cmd==="set"&&m.tab_size===4),"posts tab_size");}
{const {w,d}=mk(2,true);const st={tabs:[{id:1,title:"A",url:"https://a.com/",active:true}],settings:{adblock:true,sidebar_sites:[]},stats:{},blocked:0,version:"0.2.0",revision:9,downloads:[],vault:{},logins:[],workspaces:[],scripts:[],kept:[],bookmarks:[]};w.ferrox.state(st);w.ferrox.cmd("settings");ok(/v0\.2\.0\.9/.test(d.body.textContent),"settings shows the full version");}
process.exit(0);

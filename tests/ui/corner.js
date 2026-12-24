const {src,part}=require("./parts");
const {JSDOM}=require("jsdom"),fs=require("fs");const ok=(c,m)=>console.log(c?"ok  ":"FAIL",m);
const html=src("corner.html");
const mk=()=>{const sent=[];const dom=new JSDOM(html,{runScripts:"dangerously",pretendToBeVisual:true,beforeParse(w){w.ipc={postMessage:m=>sent.push(JSON.parse(m))};w.fetch=()=>Promise.reject(new Error("off"));w.AudioContext=function(){}}});return{w:dom.window,d:dom.window.document,sent}};
const saved=s=>JSON.parse(s.filter(m=>m.k==="corner_save").slice(-1)[0].cfg);
const RSS=`<rss xmlns:media="http://search.yahoo.com/mrss/"><channel><item><title>Big &amp; news</title><link>https://ex.com/a</link><pubDate>Wed, 23 Dec 2026 10:00:00 GMT</pubDate><media:thumbnail url="https://ex.com/i.jpg"/></item><item><title>Older</title><link>https://ex.com/b</link><pubDate>Tue, 22 Dec 2026 10:00:00 GMT</pubDate></item><item><title>bad link</title><link>javascript:alert(1)</link></item></channel></rss>`;
(async()=>{
const {w,d,sent}=mk();
ok(sent.some(m=>m.k==="dial_get"),"asks for dial");
const tiles=[...d.querySelectorAll("a.tile")];
ok(tiles.length===6&&tiles[0].textContent.includes("Steam")&&tiles[0].classList.contains("c-gold"),"6 default stores, Steam first and gold");
ok(!d.querySelector('[data-id=news]')&&d.querySelector('[data-id=specials]'),"news off, Steam deals on by default");
ok(d.querySelector('[data-id=sound]')&&d.querySelector('[data-id=giveaways]'),"giveaways + sound on");
w.__dial([{url:"https://a.com",title:"Alpha"},{url:"javascript:alert(1)",title:"bad"}]);ok(d.querySelectorAll("a.dt").length===1,"dial tiles (bad url dropped)");
d.getElementById("custom").click();ok(d.querySelector("#cpanel .panel")&&d.querySelectorAll(".tw .x").length===6,"customize shows panel and remove buttons");
// remove Epic, restore
d.querySelectorAll(".tw .x")[1].click();ok(saved(sent).stores.find(s=>s.id==="epic").off===true&&[...d.querySelectorAll("a.tile")].every(t=>!t.textContent.includes("Epic")),"remove a store");
[...d.querySelectorAll(".gone button")].find(b=>b.parentNode.textContent.startsWith("Epic")).click();ok([...d.querySelectorAll("a.tile")].some(t=>t.textContent.includes("Epic")),"bring it back");
// remove dial tile
d.querySelector("a.dt .x").click();ok(saved(sent).dialOff[0]==="https://a.com"&&!d.querySelector("a.dt"),"remove dial tile");
// hide section and bring back
d.querySelector('[data-id=sound] .tools button:nth-child(3)').click();ok(saved(sent).off.includes("sound")&&!d.querySelector('[data-id=sound]'),"remove section");
d.querySelector('[data-id=giveaways] .tools button:nth-child(2)').click();const ord=saved(sent).order;ok(ord.indexOf("giveaways")>ord.indexOf("stores"),"move section down");
// add store (valid + invalid)
[...d.querySelectorAll("a.tile")].find(t=>t.textContent.includes("Add a store")).click();
let inputs=d.querySelectorAll("#cpanel input[type=text]");const nm=[...inputs].find(i=>i.placeholder==="Name"),ur=[...inputs].find(i=>i.placeholder==="https://...");
nm.value="My Shop";ur.value="javascript:alert(1)";[...d.querySelectorAll("#cpanel .btn")].find(b=>b.textContent==="Save").click();ok(d.querySelector("#cpanel").textContent.includes("Needs a name"),"bad address rejected");
ur.value="https://shop.example.com";[...d.querySelectorAll("#cpanel .btn")].find(b=>b.textContent==="Save").click();ok(saved(sent).stores.some(s=>s.name==="My Shop"&&s.custom),"custom store added");
// gold colour option exists / edit
// turn news on, feed flow
[...d.querySelectorAll(".gone button")].find(b=>b.parentNode.textContent.startsWith("News")).click();
const f=sent.filter(m=>m.k==="corner_fetch"&&!m.url.includes("steampowered"));ok(f.length===2&&f.every(x=>x.url.startsWith("https://feeds.bbci.co.uk")),"news asks Rust for 2 topic feeds");
f.forEach((x,i)=>w.__feed(x.key,i===0?RSS:""));
const cards=d.querySelectorAll('[data-id=news] a.nw');ok(cards.length===2&&cards[0].textContent.includes("Big & news")&&cards[0].querySelector("img"),"RSS parsed, newest first, thumbnail, bad link dropped");
ok(!d.querySelector('[data-id=news] a[href^=javascript]'),"no javascript links");
// custom feed
const cf=[...d.querySelectorAll("#cpanel input[type=text]")];const fname=cf.find(i=>i.placeholder==="Name"&&i.parentNode.textContent.includes("Add feed")),furl=cf.find(i=>i.placeholder.includes("feed.xml"));
fname.value="Mine";furl.value="http://insecure.com/x";[...d.querySelectorAll("#cpanel .btn")].find(b=>b.textContent==="Add feed").click();ok(d.querySelector("#cpanel").textContent.includes("https address"),"http feed rejected");
furl.value="https://mine.example.com/feed.xml";[...d.querySelectorAll("#cpanel .btn")].find(b=>b.textContent==="Add feed").click();ok(saved(sent).feeds.length===1,"custom feed saved");
// specials
const sf=sent.filter(m=>m.k==="corner_fetch"&&m.url.includes("steampowered")).slice(-1)[0];ok(sf.url.includes("store.steampowered.com/api/featuredcategories"),"specials fetch");
w.__feed(sf.key,JSON.stringify({specials:{items:[{id:10,name:"Game A",discount_percent:50,final_price:999,small_capsule_image:"https://cdn.x/i.jpg"}]},top_sellers:{items:[]}}));
const sp=d.querySelector("a.sp");ok(sp&&sp.href.endsWith("/app/10")&&sp.textContent.includes("-50%")&&sp.textContent.includes("$9.99"),"Steam specials rendered in gold card");
// accent
const acc=[...d.querySelectorAll("#cpanel select")][0];acc.value="gold";acc.onchange();ok(d.documentElement.style.getPropertyValue("--ac")==="#ffc83d","accent colour");
// export / import / sanitize
const ta=d.querySelector('#cpanel textarea[placeholder^="Press Export"]');[...d.querySelectorAll("#cpanel .btn")].find(b=>b.textContent==="Export").click();const ex=JSON.parse(ta.value);ok(ex.stores.length>=7,"export");
ta.value=JSON.stringify({stores:[{id:"x",name:"Evil",url:"javascript:alert(1)"},{id:"y",name:"Fine",url:"https://fine.com",color:"nope"}],feeds:[{name:"A",url:"http://x.com"}],ui:{accent:"<script>"},news:{count:999}});
[...d.querySelectorAll("#cpanel .btn")].find(b=>b.textContent==="Import").click();const s2=saved(sent);ok(s2.stores.length===1&&s2.stores[0].name==="Fine"&&s2.stores[0].color===""&&s2.feeds.length===0&&s2.ui.accent==="crimson"&&s2.news.count===12,"import is sanitized");
// load from Rust
w.__cfg(JSON.stringify({ui:{cols:"3",density:"compact"},off:[]}));ok(d.body.classList.contains("cols3")&&d.body.classList.contains("compact"),"config from Rust applies");
// reset
d.getElementById("custom").click();d.getElementById("custom").click();
let rb=[...d.querySelectorAll("#cpanel .btn")].find(b=>/Reset/.test(b.textContent));rb.click();rb=[...d.querySelectorAll("#cpanel .btn")].find(b=>/Press again/.test(b.textContent));ok(!!rb,"reset needs a second press");rb.click();ok(saved(sent).stores.length===10&&saved(sent).off.includes("news"),"reset restores defaults");
w.__bg("#112233");ok(d.body.style.background.includes("rgb(17, 34, 51)")||d.body.style.background==="#112233","background still works");
process.exit(0)})();

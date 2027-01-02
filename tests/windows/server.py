import http.server,time
class H(http.server.BaseHTTPRequestHandler):
    def log_message(s,*a): pass
    hits = {}
    def do_GET(s):
        key = s.path.split("?")[0]; H.hits[key] = H.hits.get(key, 0) + 1
        if key == "/hits" and "?" in s.path: H.hits = {}
        if key in ("/live", "/hits", "/beat"):
            import json
            b = json.dumps(H.hits).encode() if key == "/hits" else b"" if key == "/beat" else b"<title>Live</title><h1>Live page</h1><script>setInterval(function(){fetch('/beat')},500)</script>"
            s.send_response(200); s.send_header("Content-Type","application/json" if key == "/hits" else "text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b); return
        if key == "/many":
            b = b"<title>Many</title><body><script>var t=performance.now(),n=0,q=location.search;for(var i=0;i<600;i++){var m=new Image();m.onload=m.onerror=function(){if(++n==600)fetch('/took-'+Math.round(performance.now()-t))};m.src='/pic-'+i+q;document.body.appendChild(m)}</script>"
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key.startswith(("/pic-", "/took-")):
            s.send_response(200); s.send_header("Content-Length","0"); s.end_headers()
        elif key == "/adpage":
            # Ads of every kind, and beside them what must keep working. The other site is "localhost".
            a = "?key=x1&SUB_ID_SHORT=1&COST_CPC=0.002&ZONE_ID=59"; o = "http://localhost:8098"
            b = f"""<title>News</title><body style='margin:0;background:#fff'><style>div,a{{position:absolute;left:0;width:300px;height:60px;display:block}}</style>
<div id=ad_top style='top:0;background:#f00'>ad box</div><div id=story style='top:70px;background:#00c000'>story</div>
<img src=/ads/banner_300x250.gif style='position:absolute;top:600px'><img src=/story.gif style='position:absolute;top:600px'>
<iframe src='{o}/ad-box{a}' style='position:absolute;left:400px;top:0;width:200px;height:60px'></iframe><iframe src='{o}/good-box' style='position:absolute;left:400px;top:70px;width:200px;height:60px'></iframe>
<a style='top:140px;background:#fc8' target=_blank href='{o}/ad-link{a}'>a link to an ad</a><a style='top:210px;background:#cf8' target=_blank href='{o}/good-link?campaign_id=5'>a good link</a>
<div style='top:280px;background:#c8f' onclick="location.href='{o}/ad-own{a}'">turns into an ad</div><div style='top:350px;background:#8cf' onclick="window.open('{o}/detour')">opens a page that goes on to an ad</div>
<script>setTimeout(function(){{var d=document.createElement('div');d.id='ad_top';d.className='late';d.style.cssText='left:0;top:420px;background:#f00';document.body.appendChild(d);
setTimeout(function(){{var h=function(q){{return getComputedStyle(document.querySelector(q)).display==='none'?'hidden':'shown'}};fetch('/see-ad-'+h('#ad_top')+'-late-'+h('.late')+'-story-'+h('#story'))}},1500)}},800)</script>""".encode()
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key == "/detour":
            s.send_response(302); s.send_header("Location","http://127.0.0.1:8098/ad-hop?ZONE_ID=5&COST_CPC=1"); s.send_header("Content-Length","0"); s.end_headers()
        elif key.startswith(("/ad-", "/good-", "/see-", "/story.gif", "/ads/")) and key not in ("/ad-click", "/ad-cover", "/ad-frame"):
            b = b"<title>Other</title><body style='background:#ffd'>other"
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key.startswith("/fill/"):
            # One colour. "slow": the page takes a moment. "busy": its title never stops changing. Its icon is not at the usual place.
            c = key[6:12]
            if "slow" in key: time.sleep(.7)
            b = ("<title>" + key[6:] + "</title><link rel=icon href=/my-icon.png><body style='margin:0;background:#" + c + "'>page" + ("<script>n=0;setInterval(function(){document.title='busy '+n++},60)</script>" if "busy" in key else "")).encode()
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b); return
        elif key == "/story":
            b = ("<title>Company expands DEI program</title><meta property='og:type' content='article'><body style='margin:60px;font:18px sans-serif'><article><h1>Company expands DEI program</h1>" + "<p>The DEI office and progressives praised the plan. Critics call it woke. More details will follow next week, the company said.</p>" * 3 + "</article>").encode()
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b); return
        elif key.startswith("/svg-"):
            w, h = key[5:].split("x"); b = f"<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}'><rect width='100%' height='100%' fill='#c80'/></svg>".encode()
            s.send_response(200); s.send_header("Content-Type","image/svg+xml"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b); return
        elif key == "/mediaads":
            # Ads that no list knows, and a box to block.
            b = b"""<title>Media</title><body style='margin:20px;background:#fff'><div class=annoy><p id=box style='margin:0;width:300px;height:40px;background:#8cf'>annoying box</p></div><p id=story>the story</p>
<div><a id=banner href='https://casino.example/x'><img src=/svg-728x90></a></div><div id=marked><small>Advertisement</small><img src=/svg-400x60></div>
<div><a id=film href='https://casino.example/y'><video width=300 height=250 muted></video></a></div>
<script>setTimeout(function(){fetch('/see-media-'+['banner','marked','film','story','box'].map(function(i){return i+'-'+(document.getElementById(i).getClientRects().length?'shown':'hidden')}).join('-'))},3000)</script>"""
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b); return
        elif key == "/type":
            # A text box that tells what is in it, and a button for "where does Tab go".
            b = b"""<title>Type</title><body style='margin:0;background:#fff'><textarea id=t aria-label=thebox style='position:fixed;left:20px;top:20px;width:600px;height:120px;box-sizing:border-box;padding:0;border:0;outline:1px solid;font:20px/30px Consolas,monospace'></textarea><script>t.focus();t.oninput=function(){fetch('/wrote-'+t.value.replace(/[^a-z]/gi,'_'))}</script>"""
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b); return
        elif key in ("/cert", "/plain"):
            b = b"<title>Opened</title><body style='margin:0;background:#00c000'><h1>Opened</h1>"
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key == "/spot":
            # A long page with a long video. A click goes to second 40 and down the page; it tells where it is.
            b = b"""<title>Spot</title><body style='margin:0;height:5000px'><video id=v src=/long.wav preload=auto autoplay style='width:600px;height:300px;background:#005'></video><script>
onclick=function(){v.currentTime=40;v.play();scrollTo(0,1500)};setInterval(function(){fetch('/spot-'+(v.currentTime>39?'late':'start')+'-'+(v.paused?'paused':'plays')+'-'+(scrollY>1400?'down':'top'))},1000)</script>"""
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key.startswith("/spot-"):
            s.send_response(200); s.send_header("Content-Length","0"); s.end_headers()
        elif key == "/long.wav":
            import struct
            n = 8000 * 120; d = b"RIFF" + struct.pack("<I", 36 + n) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 1, 8000, 8000, 1, 8) + b"data" + struct.pack("<I", n) + b"\x80" * n
            r = s.headers.get("Range"); at = int(r.split("=")[1].split("-")[0]) if r else 0; b = d[at:]
            s.send_response(206 if r else 200); s.send_header("Content-Type","audio/wav"); s.send_header("Accept-Ranges","bytes")
            if r: s.send_header("Content-Range", f"bytes {at}-{len(d)-1}/{len(d)}")
            s.send_header("Content-Length",str(len(b))); s.end_headers()
            try: s.wfile.write(b)
            except OSError: pass
        elif key == "/full":
            # A click fills the screen, like the button of a video.
            b = b"<title>Full</title><body style='margin:0;background:#00c000;height:100vh'><script>onclick=function(){document.documentElement.requestFullscreen()}</script>"
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key.startswith("/swap"):
            # A site that changes its page and address without loading a new page, like YouTube.
            b = b"<title>Swap one</title><body onclick=\"history.pushState({},'','/swap/two');document.title='Swap two'\" style='height:600px'><h1>Swap</h1>"
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif s.path.startswith("/chat"):
            b=b'<title>Chat</title><body style="background:'+(b"#fff" if s.path=="/chat" else b"#bfe3ff")+b';font:26px sans-serif"><h1>Chat page</h1><p><a target=_blank rel=noopener href="/f/a.zip">a.zip</a></p><p><a target=_blank href="/chat3">link</a></p>'
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key in ("/login", "/login2", "/inside"):
            # A sign-in in two steps with plain buttons, like Google's.
            p = {"/login": "<title>Sign in</title><h3>Step 1</h3><p><input type=email name=identifier autocomplete=username style='position:fixed;left:10px;top:60px;width:300px;height:30px;box-sizing:border-box'></p><p><button type=button style='position:fixed;left:10px;top:200px;width:120px;height:40px' onclick=\"location.href='/login2'\">Next</button></p>",
                 "/login2": "<title>Password</title><h3>Step 2</h3><p><input type=password name=pw autocomplete=current-password style='position:fixed;left:10px;top:60px;width:300px;height:30px;box-sizing:border-box'></p><p><button type=button style='position:fixed;left:10px;top:200px;width:120px;height:40px' onclick=\"location.href='/inside'\">Next</button></p><p id=o style='position:fixed;left:10px;top:260px'></p><script>setInterval(function(){var v=document.querySelector('input').value;if(v&&v!==window.v0){window.v0=v;fetch('/got-'+v)};o.textContent='typed: '+v},300)</script>", "/inside": "<title>In</title><h1>Signed in</h1>"}[key]
            b = p.encode(); s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key in ("/video", "/vid"):
            # A video player, alone or in a box from another site, under the layers that ad pages put on top.
            t = s.path.split("?")[1]; where, trap = t.split("-")
            traps = {"plain": "", "link": "var a=lay('a');a.target='_blank';a.href=ad;a.onclick=function(){a.remove()}",
                     "layer": "var d=lay('div');d.onclick=function(){if(window.open(ad))d.remove()}",
                     "hold": "var done=0;document.addEventListener('click',function(e){if(!done){e.preventDefault();e.stopPropagation();if(window.open(ad))done=1}},true)",
                     "full": "addEventListener('click',function(){v.requestFullscreen().then(function(){fetch('/full-T')})})", "stay": "var d=lay('div');d.onclick=function(){window.open(ad)}"}
            js = "<script>var ad='http://127.0.0.3:8098/ad-T';function lay(t){var e=document.createElement(t);e.style='position:fixed;inset:0;z-index:99';document.body.append(e);return e};" + traps[trap] + "</script>"
            player = "<canvas id=c width=64 height=36 hidden></canvas><video id=v muted style='position:fixed;inset:0;width:100%;height:100%;background:#050'></video><script>var x=c.getContext('2d'),n=0;setInterval(function(){x.fillStyle='hsl('+(n+=9)+',80%,40%)';x.fillRect(0,0,64,36)},50);v.srcObject=c.captureStream();v.onclick=function(){fetch('/click-T');if(v.paused)v.play();else v.pause()};v.onplaying=function(){fetch('/playing-T')}</script>"
            box = "<iframe allowfullscreen allow='autoplay; fullscreen' src='http://127.0.0.2:8098/vid?" + t + "' style='position:fixed;left:0;top:0;width:560px;height:320px;border:0'></iframe>"
            top = {"in": box, "over": box.replace(t, "in-plain") + js, "page": player + js}[where] if key == "/video" else player + (js if where == "in" else "")
            b = ("<title>Video</title><body style='margin:0;background:#223'>" + top).replace("in-plain'" if where == "over" else "~", "over-" + trap + "'").replace("-T", "-" + t).encode()
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key in ("/nag", "/nagin"):
            # Messages about the ad blocker: with a cross, in a box from another site, without a cross; and one about paying.
            t = s.path.split("?")[1] if "?" in s.path else ""
            say = "<h1>We noticed that ads aren't being displayed.</h1><p>Adjusting your ad blocking settings helps.</p>"
            inner = {"cross": "<button aria-label=Close onclick=\"fetch('/closed');m.remove();p.style.filter='';document.body.style.overflow=''\">x</button>" + say, "hard": say, "pay": "<h1>Subscribe to continue reading</h1><p>Your ad blocker is on. From $1 per month.</p>",
                     "box": "<iframe src='http://127.0.0.2:8098/nagin' style='width:100%;height:100%;border:0'></iframe>"}.get(t, "")
            b = (("<body>" + say) if key == "/nagin" else "<title>Nag</title><body style='overflow:hidden;background:#fff'><div id=p style='filter:blur(9px)'><h1>The article</h1></div><div id=b style='position:fixed;inset:0;background:rgba(0,0,0,.6);z-index:999'></div><div id=m style='position:fixed;left:20%;top:20%;width:60%;height:60%;background:#eee;z-index:1000'>" + inner + "</div><script>setInterval(function(){var o=document.elementFromPoint(innerWidth/2,innerHeight/2);if(document.readyState=='complete')fetch('/nag-" + t + "-'+(o&&(o.id=='m'||o.closest('#m')||o.id=='b')?'open':getComputedStyle(p).filter=='none'&&getComputedStyle(document.body).overflowY!='hidden'?'free':'stuck'))},1000)</script>").encode()
            s.send_response(200); s.send_header("Content-Type", "text/html"); s.send_header("Content-Length", str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key == "/noise":
            # A website with sound that starts and stops with a click.
            b = b"<title>Noise</title><body style='background:#cfc'><audio id=a loop src=/song.wav></audio><script>onclick=function(){a.paused?a.play():a.pause()};['play','pause'].forEach(function(k){a.addEventListener(k,function(){fetch('/noise-'+k)})})</script>"
            s.send_response(200); s.send_header("Content-Type", "text/html"); s.send_header("Content-Length", str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key in ("/song", "/song.wav"):
            # A song with a name: a quiet tone of two minutes.
            if key == "/song.wav":
                import math, struct
                n = 8000 * 120; b = b"RIFF" + struct.pack("<I", 36 + n) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 1, 8000, 8000, 1, 8) + b"data" + struct.pack("<I", n) + bytes(128 + int(9 * math.sin(i / 3)) for i in range(400)) * (n // 400)
                kind = "audio/wav"
            else:
                b = b"<title>Song</title><audio id=a loop autoplay src=/song.wav></audio><script>navigator.mediaSession.metadata=new MediaMetadata({title:'Test song',artist:'Bumpy'});navigator.mediaSession.setActionHandler('nexttrack',function(){fetch('/song-next')});['play','pause'].forEach(function(k){a.addEventListener(k,function(){fetch('/song-'+k)})})</script>"; kind = "text/html"
            s.send_response(200); s.send_header("Content-Type", kind); s.send_header("Content-Length", str(len(b))); s.end_headers()
            try: s.wfile.write(b)
            except OSError: pass
        elif key in ("/pip", "/pipbox", "/clip.webm"):
            # A video with a time (it says every second where it is), in the page or in a box from another site.
            if key == "/clip.webm":
                import os
                b = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "clip.webm"), "rb").read(); r = s.headers.get("Range"); n = len(b)
                if r:
                    at, _, to = r.split("=")[1].partition("-"); at = int(at); to = min(int(to or n - 1), n - 1); b = b[at:to + 1]
                s.send_response(206 if r else 200); s.send_header("Content-Type", "video/webm"); s.send_header("Accept-Ranges", "bytes")
                if r: s.send_header("Content-Range", f"bytes {at}-{to}/{n}")
            else:
                b = ("<title>Clip</title><body style='margin:0;background:#a00'><div style='transform:scale(1);opacity:.9'><video id=v loop src=/clip.webm style='position:absolute;left:20px;top:20px;width:480px;height:270px'></video></div><p style='position:fixed;left:20px;top:300px;visibility:visible'>Text</p><script>v.onclick=function(){v.paused?v.play():v.pause()};var where=window.__bumpMini?'mini':'tab';setInterval(function(){if(!v.paused)fetch('/at-'+where+'-'+Math.floor(v.currentTime))},1000);['play','pause','seeked'].forEach(function(k){v.addEventListener(k,function(){fetch('/ev-'+where+'-'+k+'-'+v.currentTime.toFixed(1))})})</script>"
                     if key == "/pip" else "<title>Clip box</title><body style='margin:0;background:#a00'><iframe allow=autoplay src='http://127.0.0.2:8098/pip' style='position:absolute;left:0;top:0;width:520px;height:340px;border:0'></iframe>").encode()
                s.send_response(200); s.send_header("Content-Type", "text/html")
            s.send_header("Content-Length", str(len(b))); s.end_headers()
            try: s.wfile.write(b)
            except OSError: pass
        elif key == "/hop":
            s.send_response(302); s.send_header("Location","/refused"); s.send_header("Content-Length","0"); s.end_headers()
        elif key in ("/boxes", "/player", "/refused", "/gone", "/raw"):
            fr = lambda u, x, y, a="allowfullscreen": f"<iframe {a} src='{u}' style='position:fixed;left:{x}px;top:{y}px;width:330px;height:190px;border:0'></iframe>"
            b = {"/boxes": "<title>Boxes</title><body style='margin:0;background:#223'>" + fr("http://ads.doubleclick.net/player", 10, 10) + fr("http://127.0.0.2:8098/player", 350, 10) + fr("http://127.0.0.2:8098/refused", 10, 210) + fr("https://ads.doubleclick.net/player", 10, 410) + fr("http://127.0.0.2:8098/gone", 350, 410) + fr("http://127.0.0.2:8098/hop", 690, 10) + "<script>setInterval(function(){document.querySelectorAll('iframe').forEach(function(f){if(f.style.display=='none')fetch('/dark'+new URL(f.src).pathname)})},1500)</script>",
                 "/gone": "<body style='background:#005'><script>fetch('/gone-ran')</script>", "/raw": "<meta http-equiv=Content-Security-Policy content=\"frame-src https: http://127.0.0.2:*\"><title>Raw</title><body style='margin:0;background:#223'>" + fr("http://127.0.0.2:8098/refused", 10, 10, "") + fr("https://nothing.invalid/", 350, 10, "") + fr("http://localhost:8098/player", 10, 210, "") + fr("https://127.0.0.2:8098/", 350, 210, ""),
                 "/player": "<body style='background:#050'><script>fetch('/player-ran')</script>", "/refused": "no"}[key].encode()
            s.send_response(404 if key == "/gone" else 200); s.send_header("Content-Type","text/html")
            if key == "/refused": s.send_header("X-Frame-Options","DENY")
            s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key == "/heavy":
            # A page that is a lot of work to draw, like a chat with many people.
            b = ("<title>Heavy</title><style>div{position:absolute;width:52px;height:30px;border-radius:9px;box-shadow:0 3px 12px #000;font:9px serif;overflow:hidden;filter:saturate(1.3)}</style><body style='background:#2b2d31;margin:0;color:#fff'>" + "".join(f"<div style='left:{i%8*54}px;top:{i//8*34}px;background:linear-gradient({i*7%360}deg,hsl({i*37%360},70%,40%),hsl({i*61%360},70%,25%))'>row {i} of text</div>" for i in range(6000))).encode()
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key in ("/panel", "/panel2"):
            st = "position:fixed;left:20px;width:200px;height:36px;top:"
            b = ("<title>Panel</title><body style='background:" + ("#0a64c8" if key == "/panel" else "#0a9632") + ";color:#fff'><script>setInterval(function(){fetch(\"/alive-" + key[1:] + "\")},1000)</script><button style='" + st + "20px' onclick='this.textContent+=1;fetch(\"/pressed\")'>Button</button><a style='" + st + "80px' href='/panel?2'>Same page</a><a target=_blank style='" + st + "140px' href='/chat3'>New tab</a>").encode()
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key in ("/pics", "/pic.png", "/other.png"):
            import base64
            png = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAoAAAAKCAIAAAACUFjqAAAAEklEQVR4nGP4z8CABzGMSjNgCRYAt8pjnQuW7QgAAAAASUVORK5CYII=")
            im = lambda u, y: "<img src='" + u + "' style='position:fixed;left:20px;top:" + str(y) + "px;width:200px;height:100px'>"
            b = png if key != "/pics" else ("<title>Pics</title><p style='position:fixed;left:20px;top:0;font-size:30px'>Selectme</p>" + im("/pic.png", 100) + im("http://127.0.0.2:8098/other.png", 240)).encode()
            s.send_response(200); s.send_header("Content-Type","image/png" if key != "/pics" else "text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key == "/junk":
            # Three tricks: any click opens a tab, a see-through link over the page, and a clean window.open from a new frame.
            b = b"""<title>Junk</title><body style="margin:0"><a target=_blank href="http://localhost:8098/real" style="position:fixed;left:10px;top:10px;width:200px;height:50px;background:#8f8">Real link</a>
<button id=c style="position:fixed;left:10px;top:100px;width:200px;height:50px">Cover</button><button id=f style="position:fixed;left:10px;top:200px;width:200px;height:50px">Frame</button>
<script>var ad='http://127.0.0.2:8098/ad-';document.addEventListener('click',function(e){
if(e.target.id=='c'){var a=document.createElement('a');a.target='_blank';a.href=ad+'cover';a.style='position:fixed;inset:0;z-index:9';document.body.append(a);setTimeout(function(){a.remove()},8000)}
else if(e.target.id=='f'){var i=document.createElement('iframe');document.body.append(i);i.contentWindow.open(ad+'frame')}
else if(e.target.tagName!='A'||e.target.style.inset=='')window.open(ad+'click')})</script>"""
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif key == "/real" or key.startswith("/ad-"):
            b = b"<title>Opened</title><h1>" + key.encode() + b"</h1>"; s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif s.path == "/dl":
            b=b"<title>Dl</title><h1>Downloading</h1><script>setTimeout(function(){location.href='/f/b.zip'},1500)</script>"
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif s.path.startswith("/f/b.zip"):
            # Slow, and can go on from the middle.
            data = bytes((i // 1000) % 251 for i in range(3000000)); r = s.headers.get("Range"); at = int(r.split("=")[1].split("-")[0]) if r else 0
            if r: H.hits["range"] = at
            s.send_response(206 if r else 200); s.send_header("Content-Type","application/zip"); s.send_header("Content-Disposition",'attachment; filename="b.zip"'); s.send_header("Accept-Ranges","bytes"); s.send_header("ETag",'"b1"')
            if r: s.send_header("Content-Range", f"bytes {at}-{len(data)-1}/{len(data)}")
            s.send_header("Content-Length",str(len(data)-at)); s.end_headers()
            try:
                for i in range(at, len(data), 100000): s.wfile.write(data[i:i+100000]); s.wfile.flush(); time.sleep(0.7)
            except OSError: pass
        elif s.path.startswith("/f/a.zip"):
            s.send_response(200); s.send_header("Content-Type","application/zip"); s.send_header("Content-Disposition",'attachment; filename="a.zip"'); s.send_header("Content-Length","600000"); s.end_headers()
            for i in range(6): s.wfile.write(b"N"*100000); s.wfile.flush(); time.sleep(1.5)
        else: s.send_response(404); s.send_header("Content-Length","0"); s.end_headers()
import os, ssl, threading
if os.environ.get("BADCERT"):
    # 127.0.0.6: a certificate nobody knows. 127.0.0.5: no secure connection at all, only the old way.
    c = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); c.load_cert_chain(os.environ["BADCERT"] + ".crt", os.environ["BADCERT"] + ".key")
    for host, port in (("127.0.0.6", 443), ("127.0.0.5", 80), ("127.0.0.5", 443)):
        sv = http.server.ThreadingHTTPServer((host, port), H)
        if host == "127.0.0.6": sv.socket = c.wrap_socket(sv.socket, server_side=True)
        threading.Thread(target=sv.serve_forever, daemon=True).start()
http.server.ThreadingHTTPServer(("",8098),H).serve_forever()

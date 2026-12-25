import http.server,time
class H(http.server.BaseHTTPRequestHandler):
    def log_message(s,*a): pass
    hits = {}
    def do_GET(s):
        key = s.path.split("?")[0]; H.hits[key] = H.hits.get(key, 0) + 1
        if key in ("/live", "/hits", "/beat"):
            import json
            b = json.dumps(H.hits).encode() if key == "/hits" else b"" if key == "/beat" else b"<title>Live</title><h1>Live page</h1><script>setInterval(function(){fetch('/beat')},500)</script>"
            s.send_response(200); s.send_header("Content-Type","application/json" if key == "/hits" else "text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b); return
        if s.path.startswith("/chat"):
            b=b'<title>Chat</title><body style="background:'+(b"#fff" if s.path=="/chat" else b"#bfe3ff")+b';font:26px sans-serif"><h1>Chat page</h1><p><a target=_blank rel=noopener href="/f/a.zip">a.zip</a></p><p><a target=_blank href="/chat3">link</a></p>'
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif s.path == "/dl":
            b=b"<title>Dl</title><h1>Downloading</h1><script>setTimeout(function(){location.href='/f/b.zip'},1500)</script>"
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif s.path.startswith("/f/b.zip"):
            s.send_response(200); s.send_header("Content-Type","application/zip"); s.send_header("Content-Disposition",'attachment; filename="b.zip"'); s.send_header("Content-Length","2000000"); s.end_headers()
            for i in range(20): s.wfile.write(b"N"*100000); s.wfile.flush(); time.sleep(1.5)
        elif s.path.startswith("/f/a.zip"):
            s.send_response(200); s.send_header("Content-Type","application/zip"); s.send_header("Content-Disposition",'attachment; filename="a.zip"'); s.send_header("Content-Length","600000"); s.end_headers()
            for i in range(6): s.wfile.write(b"N"*100000); s.wfile.flush(); time.sleep(1.5)
        else: s.send_response(404); s.send_header("Content-Length","0"); s.end_headers()
http.server.ThreadingHTTPServer(("",8098),H).serve_forever()

import http.server,time
class H(http.server.BaseHTTPRequestHandler):
    def log_message(s,*a): pass
    def do_GET(s):
        if s.path.startswith("/chat"):
            b=b'<title>Chat</title><body style="background:'+(b"#fff" if s.path=="/chat" else b"#bfe3ff")+b';font:26px sans-serif"><h1>Chat page</h1><p><a target=_blank rel=noopener href="/f/a.zip">a.zip</a></p><p><a target=_blank href="/chat3">link</a></p>'
            s.send_response(200); s.send_header("Content-Type","text/html"); s.send_header("Content-Length",str(len(b))); s.end_headers(); s.wfile.write(b)
        elif s.path.startswith("/f/a.zip"):
            s.send_response(200); s.send_header("Content-Type","application/zip"); s.send_header("Content-Disposition",'attachment; filename="a.zip"'); s.send_header("Content-Length","600000"); s.end_headers()
            for i in range(6): s.wfile.write(b"N"*100000); s.wfile.flush(); time.sleep(1.5)
        else: s.send_response(404); s.send_header("Content-Length","0"); s.end_headers()
http.server.ThreadingHTTPServer(("",8098),H).serve_forever()

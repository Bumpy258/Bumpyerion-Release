// Two things. "Block this": pick a box and it is gone on this site. And picture, GIF and video ads that the lists miss:
// pictures in the exact sizes ads are sold in with a link to another site, things marked "Advertisement", and boxes that
// stick to the screen with a link to another site.
(function () {
  if (window.__bumpBoxes || window.top !== window || !/^https?:$/.test(location.protocol)) return;
  var cw = window.chrome && window.chrome.webview, post = cw ? cw.postMessage.bind(cw) : window.ipc ? window.ipc.postMessage.bind(window.ipc) : function () {};
  var tell = function (m) { try { post(JSON.stringify(m)); } catch (e) {} }, shadow = Element.prototype.attachShadow;
  var def = function (n, v) { Object.defineProperty(window, n, { value: v }); };
  var sheet = null, media = false;

  // ---- what you blocked
  var keep = function () { if (sheet && document.adoptedStyleSheets.indexOf(sheet) < 0) document.adoptedStyleSheets = Array.from(document.adoptedStyleSheets).concat(sheet); };
  var boxes = function (list, ads) {
    if (!sheet && list.length) sheet = new CSSStyleSheet();
    if (sheet) {
      while (sheet.cssRules.length) sheet.deleteRule(0);
      list.forEach(function (s) { try { sheet.insertRule(s + '{display:none!important}', 0); } catch (e) {} });
      keep();
    }
    media = !!ads; if (media) soon();
  };
  def('__bumpBoxes', boxes);
  if (cw) cw.addEventListener('message', function (e) { if (e.data && e.data.bump === 'boxes') boxes(e.data.a, e.data.b); });

  // ---- media ads
  var SIZES = ['728x90', '970x90', '970x250', '980x120', '930x180', '468x60', '234x60', '900x250', '950x90', '300x250', '336x280', '300x600', '300x1050', '160x600', '120x600', '240x400', '250x360', '580x400', '320x50', '320x100', '300x50', '300x100'];
  var adSize = function (w, h) { w = Math.round(w); h = Math.round(h); return SIZES.indexOf(w + 'x' + h) >= 0 || SIZES.indexOf(w / 2 + 'x' + h / 2) >= 0; };
  var siteOf = function (h) { var p = h.split('.'), n = p.length; return p.slice(n > 2 && p[n - 1].length === 2 && p[n - 2].length < 4 ? -3 : -2).join('.'); };
  var here = siteOf(location.hostname), finder = /(^|\.)(google|bing|duckduckgo|yahoo|ecosia|brave|pinterest|yandex|startpage)\./.test(location.hostname);
  var LABEL = /^(ads?|advert(isement|ising)?s?|sponsored( (ad|content|post))?|promoted|paid (ad|content)|annonce|anzeige|publicit[eé]|publicidad|reklama?)[\s:.]*$/i;
  var WAY = /\/(ads?|adclick|adserver|banners?|sponsors?|out|redirect|go)([\/.?]|$)/i;
  // A link that leaves the site, or goes out by a counting page.
  var leaves = function (a) { return /^https?:$/.test(a.protocol) && (siteOf(a.hostname) !== here || WAY.test(a.pathname)); };
  var gone = new WeakSet(), tries = new WeakMap(), timer = 0;
  var words = function (e) { return (e.textContent || '').replace(/\s+/g, ' ').trim(); };
  var hide = function (e) { gone.add(e); e.style.setProperty('display', 'none', 'important'); };
  var drop = function (el) {
    [el].concat(Array.from(el.querySelectorAll('video,audio'))).forEach(function (v) { if (/^(VIDEO|AUDIO)$/.test(v.tagName)) try { v.pause(); v.muted = true; v.removeAttribute('src'); v.load(); } catch (e) {} });
    // The empty frame around it goes too.
    for (var i = 0, p = el.parentElement; i < 4 && p && p !== document.body && p !== document.documentElement; i++, p = p.parentElement) {
      if (/^(MAIN|ARTICLE|NAV|HEADER|FOOTER)$/.test(p.tagName)) break;
      var t = words(p).replace(words(el), '').trim();
      if (t && !LABEL.test(t) || Array.from(p.querySelectorAll('img,video,iframe,canvas,input,button,select,textarea,h1,h2,h3')).some(function (o) { return !el.contains(o) && !gone.has(o); })) break;
      el = p;
    }
    hide(el);
  };
  var sticky = function (e) {
    for (var i = 0; i < 6 && e && e !== document.body && e !== document.documentElement; i++, e = e.parentElement) {
      if (/^(HEADER|NAV|DIALOG)$/.test(e.tagName)) return null;
      var p = getComputedStyle(e).position;
      if (p === 'fixed' || p === 'sticky') return e;
    }
    return null;
  };
  // Is this picture, GIF, video or drawing an ad?
  var isAd = function (m) {
    var a = m.closest('a[href]'), out = a && leaves(a), r = m.getBoundingClientRect();
    if (r.width < 100 || r.height < 30) return null;
    if (m === a && !/url\(/.test(getComputedStyle(a).backgroundImage)) return null; // a plain link with a colour
    // Marked as one: nothing else in its box but that word.
    for (var i = 0, p = (a || m).parentElement; i < 3 && p && p !== document.body; i++, p = p.parentElement) {
      var t = words(p); if (t.length > 30) break;
      if (LABEL.test(t) && p.querySelectorAll('img,video,iframe,canvas').length < 3) return p;
    }
    if (!out) return null;
    var size = m.tagName === 'IMG' ? adSize(m.naturalWidth, m.naturalHeight) : adSize(r.width, r.height);
    if (size && !finder && words(a).length < 30) return a;
    var s = r.height >= 50 && siteOf(a.hostname) !== here && sticky(a);
    return s && words(s).length < 40 && s.querySelectorAll('a[href]').length < 3 && !s.querySelector('input,textarea') ? s : null;
  };
  var scan = function () {
    timer = 0; keep();
    if (!media) return;
    var all = document.querySelectorAll('img,video,canvas,iframe,a[target][style*="background"]');
    for (var i = 0; i < all.length; i++) {
      var m = all[i], n = tries.get(m) || 0;
      if (n > 5 || gone.has(m) || m.tagName === 'IMG' && !m.naturalWidth) continue;
      tries.set(m, n + 1);
      var ad = isAd(m); if (ad) { drop(ad); gone.add(m); }
    }
  };
  var soon = function () { if (!timer) timer = setTimeout(scan, 200); };
  new MutationObserver(soon).observe(document, { childList: true, subtree: true });
  document.addEventListener('load', function (e) { if (e.target && e.target.tagName === 'IMG') { tries.delete(e.target); soon(); } }, true);
  document.addEventListener('loadedmetadata', soon, true);

  // ---- "Block this"
  var last = null, close = null;
  window.addEventListener('contextmenu', function (e) { if (e.isTrusted) last = e.target.nodeType === 1 ? e.target : e.target.parentElement; }, true);
  var esc = function (s) { return CSS.escape(s); };
  // Names that are made anew on every visit are no use.
  var steady = function (n) { return n && n.length < 60 && !/\d{3}|[a-z]\d+[a-z]|\d[A-Z]|^(css|sc|jsx)-/.test(n); };
  var only = function (s, el) { try { var l = document.querySelectorAll(s); return l.length === 1 && l[0] === el; } catch (e) { return false; } };
  var own = function (el) {
    var tag = esc(el.localName), s, u;
    if (steady(el.id) && only(s = '#' + esc(el.id), el)) return s;
    if (el.localName === 'iframe') try { u = new URL(el.src); if (siteOf(u.hostname) !== here && only(s = 'iframe[src*="//' + u.hostname + '/"]', el)) return s; } catch (e) {}
    var c = Array.from(el.classList).filter(steady).slice(0, 4);
    return c.length && only(s = tag + '.' + c.map(esc).join('.'), el) ? s : null;
  };
  var selector = function (el) {
    var path = '';
    for (var e = el; e && e !== document.body && e !== document.documentElement; e = e.parentElement) {
      var s = own(e); if (s) return only(s + path, el) ? s + path : null;
      var n = 1, b = e; while ((b = b.previousElementSibling)) if (b.localName === e.localName) n++;
      path = ' > ' + esc(e.localName) + ':nth-of-type(' + n + ')' + path;
    }
    path = (e === document.documentElement ? 'html' : 'body') + path;
    return only(path, el) ? path : null;
  };
  var big = function (e) { return !e || e === document.body || e === document.documentElement; };
  // A little click on a picture means the whole box that holds only it.
  var whole = function (el) {
    var size = function (e) { var r = e.getBoundingClientRect(); return r.width * r.height; };
    for (var p; (p = el.parentElement) && !big(p) && p.tagName !== 'MAIN' && size(p) <= size(el) * 1.35; el = p);
    return el;
  };
  def('__bumpPick', function (here_) {
    if (close) close();
    var host = document.createElement('div'), sh = shadow.call(host, { mode: 'closed' }), css = new CSSStyleSheet(), cur = null, down = [], set = false, end = 0;
    css.replaceSync(':host{all:initial!important;position:fixed!important;inset:0!important;z-index:2147483647!important;display:block!important;width:auto!important;height:auto!important;background:none!important;border:0!important;margin:0!important;padding:0!important;overflow:visible!important;pointer-events:none!important}.c,.b{pointer-events:auto}' +
      '.c{position:fixed;inset:0;cursor:crosshair}.f{position:fixed;border:2px solid #ff2d55;background:#ff2d5533;border-radius:4px;pointer-events:none;box-sizing:border-box}' +
      '.b{position:fixed;left:50%;bottom:24px;transform:translateX(-50%);background:#14141c;color:#e8e8f0;border:1px solid #2a2a3a;border-radius:10px;padding:9px 12px;display:flex;gap:8px;align-items:center;font:13px system-ui,sans-serif;box-shadow:0 6px 24px #000a;white-space:nowrap}' +
      'button{font:inherit;color:inherit;background:#1c1c27;border:1px solid #2a2a3a;border-radius:7px;padding:5px 11px;cursor:pointer}button:hover{border-color:#ff2d55}.y{background:#ff2d55;color:#fff}');
    sh.adoptedStyleSheets = [css];
    var mk = function (t, c, p) { var e = document.createElement(t); e.className = c; (p || sh).appendChild(e); return e; };
    var cover = mk('div', 'c'), frame = mk('div', 'f'), bar = mk('div', 'b'), say = mk('span', '', bar);
    var btn = function (t, c, f) { var b = mk('button', c, bar); b.textContent = t; b.onclick = function (e) { if (e.isTrusted) f(); }; return b; };
    var show = function () {
      if (!cur) { frame.style.display = 'none'; return; }
      var r = cur.getBoundingClientRect(); frame.style.cssText = 'left:' + r.left + 'px;top:' + r.top + 'px;width:' + r.width + 'px;height:' + r.height + 'px';
    };
    var at = function (e) { return document.elementsFromPoint(e.clientX, e.clientY).find(function (x) { return x !== host && !big(x); }) || null; };
    var choose = function (el) { cur = el; down = []; set = !!el; say.textContent = el ? 'Block this on ' + location.hostname.replace(/^www\./, '') + '?' : 'Click the box you want to block'; more.style.display = less.style.display = yes.style.display = el ? '' : 'none'; show(); };
    var bigger = function () { var p = cur && cur.parentElement; if (!big(p)) { down.push(cur); cur = p; show(); } }, smaller = function () { if (down.length) cur = down.pop(); else if (cur && cur.firstElementChild) cur = cur.firstElementChild; show(); };
    var block = function () {
      var s = cur && selector(cur);
      if (!s) { say.textContent = 'This one can\'t be blocked. Try Bigger'; return; }
      tell({ k: 'block', s: s }); cover.remove(); frame.remove(); [more, less, yes, no].forEach(function (b) { b.remove(); });
      say.textContent = 'Gone on this site.'; btn('Undo', '', function () { tell({ k: 'block_undo' }); close(); }); end = setTimeout(close, 7000); window.removeEventListener('keydown', key, true);
    };
    var more = btn('Bigger', '', bigger), less = btn('Smaller', '', smaller), yes = btn('Block', 'y', block), no = btn('Cancel', '', function () { close(); });
    var key = function (e) {
      if (!e.isTrusted) return;
      var f = { Escape: close, Enter: set && block, ArrowUp: set && bigger, ArrowDown: set && smaller }[e.key];
      if (f) { e.preventDefault(); e.stopImmediatePropagation(); f(); }
    };
    cover.onmousemove = function (e) { if (!set) { var x = at(e); cur = x && whole(x); show(); } };
    cover.onclick = function (e) { var x = at(e); if (e.isTrusted && x) choose(whole(x)); };
    cover.onwheel = function () { setTimeout(show, 60); };
    close = function () { clearTimeout(end); host.remove(); window.removeEventListener('keydown', key, true); window.removeEventListener('scroll', show, true); close = null; };
    window.addEventListener('keydown', key, true); window.addEventListener('scroll', show, true);
    document.documentElement.appendChild(host);
    choose(here_ && last && last.isConnected && !big(last) ? whole(last) : null);
  });
  tell({ k: 'boxes' });
})();

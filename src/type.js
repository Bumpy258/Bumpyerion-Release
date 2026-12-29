// Typing help in the text boxes of a page: the next word in grey (Tab takes it), and lines under mistakes.
// The page can't read any of it: the drawing is in a closed box, and answers only come for real keys.
(function () {
  if (window.__bumpType || window.top !== window) return;
  var cfg = __CFG__, key = '__KEY__', host = location.hostname.replace(/^www\./, '');
  var cw = window.chrome && window.chrome.webview, wk = window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.ipc;
  var post = cw ? cw.postMessage.bind(cw) : wk ? wk.postMessage.bind(wk) : window.ipc.postMessage.bind(window.ipc), shadow = Element.prototype.attachShadow;
  var send = function (o) { o.k = 'type'; o.t = key; post(JSON.stringify(o)); };
  var on = function (what) { return cfg[what] && cfg.off.indexOf(host) < 0; };
  var box = null, seq = 0, ghost = '', took = false, marks = [], pop = null, wait = 0, waitG = 0, seen = new WeakMap(), quiet = false, layer = null, root = null;

  var area = function () { return box && box.tagName === 'TEXTAREA'; };
  // Not in code, search boxes, or anything that says it is private.
  var good = function (e) {
    if (!e || e.nodeType !== 1) return null;
    if (e.isContentEditable) { while (e.parentElement && e.parentElement.isContentEditable) e = e.parentElement; } else if (e.tagName !== 'TEXTAREA') return null;
    if (e === document.body || e === document.documentElement || e.readOnly || e.disabled) return null;
    if (e.getAttribute('role') === 'combobox' || e.tagName === 'TEXTAREA' && /list|both|inline/.test(e.getAttribute('aria-autocomplete') || '')) return null;
    if (e.getAttribute('spellcheck') === 'false' && !seen.has(e) || /^(cc-|off-private|one-time)/.test(e.getAttribute('autocomplete') || '')) return null;
    if (e.closest('.CodeMirror,.cm-editor,.monaco-editor,.ace_editor,[data-gramm_private]') || (getComputedStyle(e).webkitTextSecurity || 'none') !== 'none') return null;
    if (/seed.?phrase|recovery|mnemonic|secret|passw|private.?key|\bcard/i.test([e.name, e.id, e.placeholder, e.getAttribute('aria-label')].join(' '))) return null;
    return e;
  };

  // The text of a box, and where each piece of it is on the page.
  var pieces = function () {
    var out = [], text = '', last = null;
    var w = document.createTreeWalker(box, 5), n;
    while ((n = w.nextNode())) {
      if (n.nodeType === 1) { if (n.tagName === 'BR' && text && text.slice(-1) !== '\n') text += '\n'; continue; }
      if (/^[\ufeff\u200b]*$/.test(n.data) || n.parentElement.closest('[contenteditable=false],style,script')) continue;
      var b = n.parentElement; while (b !== box && /^inline/.test(getComputedStyle(b).display)) b = b.parentElement;
      if (last && b !== last && text.slice(-1) !== '\n') text += '\n';
      last = b; out.push({ n: n, at: text.length }); text += n.data;
    }
    return { text: text, list: out };
  };
  var textOf = function () { return area() ? box.value : pieces().text; };
  var COPY = 'direction boxSizing borderTopWidth borderRightWidth borderBottomWidth borderLeftWidth paddingTop paddingRight paddingBottom paddingLeft fontStyle fontVariant fontWeight fontStretch fontSize lineHeight fontFamily textAlign textTransform textIndent letterSpacing wordSpacing tabSize'.split(' ');
  // Something the size of the box, with the same text, to find out where a letter is.
  var mirror = function (text) {
    var m = document.createElement('div'), c = getComputedStyle(box), r = box.getBoundingClientRect();
    COPY.forEach(function (k) { m.style[k] = c[k]; });
    m.style.cssText += ';position:fixed;visibility:hidden;border-style:solid;white-space:pre-wrap;overflow-wrap:break-word;overflow:hidden;height:auto;left:' + r.left + 'px;top:' + (r.top - box.scrollTop) + 'px;width:' + (box.clientWidth + parseFloat(c.borderLeftWidth) + parseFloat(c.borderRightWidth)) + 'px;box-sizing:border-box';
    m.appendChild(document.createTextNode(text + '\u200b')); draw().appendChild(m); return m;
  };
  var draw = function () {
    if (!layer) {
      layer = document.createElement('div'); layer.style.cssText = 'all:initial;position:fixed;left:0;top:0;width:0;height:0;z-index:2147483600;pointer-events:none';
      root = shadow.call(layer, { mode: 'closed' });
    }
    // Inside a <dialog> or a full screen part, or it would be behind it.
    var top = document.fullscreenElement || box && box.closest('dialog[open]') || document.documentElement;
    if (layer.parentNode !== top) top.appendChild(layer);
    return root;
  };
  var wipe = function (cls) { if (root) root.querySelectorAll('.' + cls).forEach(function (e) { e.remove(); }); };
  // Where some letters are, one part per line.
  var places = function (m, p, a, b) {
    var r = document.createRange();
    if (m) { r.setStart(m.firstChild, a); r.setEnd(m.firstChild, b); return [].slice.call(r.getClientRects()); }
    var out = [];
    p.list.forEach(function (x) {
      var s = Math.max(a, x.at), e = Math.min(b, x.at + x.n.length);
      if (s < e) { r.setStart(x.n, s - x.at); r.setEnd(x.n, e - x.at); out.push.apply(out, r.getClientRects()); }
    });
    return out;
  };
  var inside = function (r) { var b = box.getBoundingClientRect(); return r.top >= b.top - 2 && r.bottom <= b.bottom + 4 && r.left >= b.left - 2 && r.right <= b.right + 2; };

  // The text before the cursor. Only when nothing is selected and the line ends there.
  var before = function () {
    if (area()) {
      var i = box.selectionStart, v = box.value; if (i !== box.selectionEnd || i < v.length && v[i] !== '\n') return null;
      return { text: v.slice(0, i), at: i };
    }
    var s = getSelection(); if (!s.rangeCount || !s.isCollapsed || !box.contains(s.focusNode)) return null;
    var n = s.focusNode, o = s.focusOffset, p = pieces();
    if (n.nodeType !== 3) { var k = n.childNodes[o - 1] || n; while (k && k.lastChild) k = k.lastChild; if (!k || k.nodeType !== 3) return null; n = k; o = k.length; }
    var x = p.list.filter(function (y) { return y.n === n; })[0]; if (!x) return null;
    var at = x.at + o; if (at < p.text.length && p.text[at] !== '\n') return null;
    return { text: p.text.slice(0, at), at: at, p: p };
  };

  var hush = function () { ghost = ''; seq++; wipe('g'); };
  var ask = function () {
    clearTimeout(wait); hush(); if (!box || !on('predict')) return;
    var mine = seq;
    wait = setTimeout(function () {
      if (mine !== seq || !box) return; var b = before(); if (!b) return;
      var line = b.text.slice(b.text.lastIndexOf('\n') + 1).slice(-120); if (!line.trim()) return;
      send({ w: 'p', n: mine, s: took && /[^\s]$/.test(line) ? line + ' ' : line });
    }, 25);
  };
  var show = function (n, rest) {
    if (n !== seq || !box || !rest || document.activeElement !== box && !box.contains(document.activeElement)) return;
    var b = before(); if (!b || !b.at) return;
    if (took && /[^\s]$/.test(b.text)) rest = ' ' + rest;
    var m = area() ? mirror(box.value) : null, r = places(m, b.p, b.at - 1, b.at).pop(); if (m) m.remove();
    if (!r) return;
    var c = getComputedStyle(area() ? box : (b.p.list.filter(function (x) { return x.at < b.at; }).pop() || { n: box }).n.parentElement || box), g = document.createElement('span');
    g.className = 'g'; g.textContent = rest;
    g.style.cssText = 'position:fixed;white-space:pre;opacity:.45;left:' + r.right + 'px;top:' + r.top + 'px;line-height:' + r.height + 'px;color:' + c.color + ';font:' + c.font + ';letter-spacing:' + c.letterSpacing;
    g.style.lineHeight = r.height + 'px'; draw().appendChild(g);
    if (!inside(g.getBoundingClientRect())) return g.remove(); // no room on this line
    ghost = rest;
  };

  // Puts text in the way a key press does, so Discord and others notice.
  var insert = function (s) {
    if (!area()) { var e = new InputEvent('beforeinput', { inputType: s ? 'insertText' : 'deleteContentBackward', data: s || null, bubbles: true, cancelable: true, composed: true }); if (!box.dispatchEvent(e)) return; }
    document.execCommand(s ? 'insertText' : 'delete', false, s);
  };
  var fix = function (m, s) {
    var b = box; shut();
    if (area()) { if (b.value.slice(m.a, m.b) !== m.was) return; b.focus(); b.setSelectionRange(m.a, m.b); insert(s); return; }
    var p = pieces(); if (p.text.slice(m.a, m.b) !== m.was) return;
    var find = function (at, end) { var f = p.list.filter(function (x) { return end ? x.at < at : x.at <= at; }).pop(); return [f.n, at - f.at]; };
    var s1 = find(m.a), s2 = find(m.b, true); b.focus(); getSelection().setBaseAndExtent(s1[0], s1[1], s2[0], s2[1]);
    // Discord's kind of box looks at the selection a little later.
    setTimeout(function () { if (box === b && String(getSelection()) === m.was) insert(s); }, 180);
  };

  var check = function () {
    clearTimeout(waitG); marks = []; lines(); shut(); if (!box || !on('grammar')) return;
    waitG = setTimeout(function () { if (!box) return; var t = textOf(); if (t.trim().length > 2 && t.length <= 6000) send({ w: 'g', n: ++cn, s: t }); }, 600);
  }, cn = 0;
  var lines = function () {
    wipe('l'); if (!marks.length || !box) return;
    var m = area() ? mirror(box.value) : null, p = m ? null : pieces();
    marks.forEach(function (k) {
      k.r = places(m, p, k.a, k.b).filter(function (r) { return r.width > 1 && inside(r); });
      k.r.forEach(function (r) { var d = document.createElement('i'); d.className = 'l'; d.style.cssText = 'position:fixed;height:2px;border-radius:1px;background:' + (k.w ? '#ff4d5e' : '#4d9dff') + ';left:' + r.left + 'px;width:' + r.width + 'px;top:' + (r.bottom - 1) + 'px'; draw().appendChild(d); });
    });
    if (m) m.remove();
  };
  var shut = function () { if (pop) { pop.remove(); pop = null; } };
  var open = function (k) {
    shut(); var r = k.r[0], d = pop = document.createElement('div'); d.className = 'pop';
    d.style.cssText = 'position:fixed;pointer-events:auto;box-sizing:border-box;max-width:300px;padding:8px;background:#1c1c27;color:#e8e8f0;border:1px solid #3a3a4a;border-radius:8px;font:13px/1.35 "Segoe UI",system-ui,sans-serif;box-shadow:0 6px 20px #0008';
    var t = document.createElement('div'); t.textContent = k.m.replace(/`/g, '"'); t.style.cssText = 'margin:0 2px 7px;color:#a8a8bc;font-size:12px'; d.appendChild(t);
    var b = function (label, main, f) {
      var e = document.createElement('button'); e.textContent = label; e.style.cssText = 'all:initial;display:inline-block;margin:0 5px 4px 0;padding:4px 10px;border-radius:6px;cursor:pointer;font:' + (main ? '600 ' : '') + '13px "Segoe UI",system-ui,sans-serif;color:' + (main ? '#fff' : '#a8a8bc') + ';background:' + (main ? '#2f6fd0' : '#2a2a38');
      e.addEventListener('click', function (ev) { ev.stopPropagation(); if (ev.isTrusted) f(); }); d.appendChild(e);
    };
    k.f.forEach(function (s) { b(s || 'Remove it', true, function () { fix(k, s); }); });
    b('Ignore', false, function () { skip.push(k.was); marks = marks.filter(function (x) { return x.was !== k.was; }); shut(); lines(); });
    if (k.w) b('Add to my words', false, function () { send({ w: 'ok', s: k.was }); marks = marks.filter(function (x) { return x.was !== k.was; }); shut(); lines(); });
    d.addEventListener('mousedown', function (e) { e.preventDefault(); e.stopPropagation(); });
    draw().appendChild(d); var h = d.offsetHeight, w = d.offsetWidth;
    d.style.left = Math.max(4, Math.min(r.left, innerWidth - w - 4)) + 'px'; d.style.top = (r.bottom + h + 8 > innerHeight ? Math.max(4, r.top - h - 6) : r.bottom + 5) + 'px';
  }, skip = [];

  // Learns when you are done: the box went empty (sent) or you left it. Only what is new since the last time.
  var last = '';
  var learn = function () {
    if (!box || !on('predict')) return; var old = seen.get(box) || '', t = last; last = '';
    if (!t.trim() || t === old) return; seen.set(box, t);
    send({ w: 'l', s: (old && t.indexOf(old) === 0 ? t.slice(old.length) : t).slice(-4000) });
  };
  var typed = false;
  var enter = function (e) {
    var b = good(e); if (b === box) return; if (box) leave(); box = b; if (!b) return;
    if (!seen.has(b)) seen.set(b, textOf()); now = textOf(); last = ''; typed = false; // what was there already isn't yours
    if (eye && !area()) eye.observe(b, { childList: true, characterData: true, subtree: true });
    if (on('grammar')) b.spellcheck = false; // one line under a word, not two
  };
  var leave = function () { if (typed) learn(); hush(); clearTimeout(waitG); marks = []; wipe('l'); shut(); if (eye) eye.disconnect(); clearTimeout(later); box = null; };

  document.addEventListener('focusin', function (e) { if (cfg.predict || cfg.grammar) enter(e.target); }, true);
  document.addEventListener('focusout', function () { if (box) leave(); }, true);
  addEventListener('pagehide', function () { if (box) leave(); });
  document.addEventListener('input', function (e) {
    if (!e.isTrusted && !quiet || !(cfg.predict || cfg.grammar)) return; if (!box) enter(e.composedPath()[0]); if (!box || !e.composedPath().includes(box)) return;
    if (e.inputType !== 'insertFromPaste') typed = true;
    busy = e.isComposing; changed(true);
  }, true);
  // Some boxes (Discord) change their text themselves, without a word. And a chat empties the box when it sends.
  var busy = false, now = '', later = 0, eye = window.MutationObserver ? new MutationObserver(function () { clearTimeout(later); later = setTimeout(changed, 20); }) : null;
  var changed = function (sure) {
    if (!box) return; var t = textOf(); if (t === now && sure !== true) return; now = t;
    if (!t.trim() && last.trim()) { if (typed) learn(); last = ''; seen.set(box, ''); } else last = t;
    if (!quiet && sure === true) took = false; if (busy) hush(); else ask(); check();
  };
  document.addEventListener('keyup', function (e) { if (box && e.isTrusted) { clearTimeout(later); later = setTimeout(changed, 60); } }, true);
  document.addEventListener('selectionchange', function () { if (ghost && !quiet) { var b = before(); if (!b || b.text !== at) hush(); } });
  var at = '';
  window.addEventListener('keydown', function (e) {
    if (!box || !e.isTrusted) return;
    if (e.key === 'Escape' && (ghost || pop)) { if (pop) { e.preventDefault(); e.stopImmediatePropagation(); } hush(); shut(); return; }
    if (e.key !== 'Tab' || !ghost || e.shiftKey || e.ctrlKey || e.altKey || e.metaKey || e.isComposing) return;
    e.preventDefault(); e.stopImmediatePropagation();
    var s = ghost; hush(); quiet = true; insert(s); quiet = false; took = true;
    typed = true; setTimeout(function () { if (box) { last = now = textOf(); ask(); check(); } }, 60);
  }, true);
  document.addEventListener('click', function (e) {
    if (!e.isTrusted || e.composedPath().indexOf(layer) >= 0) return; shut(); if (!box || !box.contains(e.target)) return;
    var k = marks.filter(function (m) { return m.r.some(function (r) { return e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom + 3; }); })[0];
    if (k) open(k);
  }, true);
  var moved = 0, move = function () { if (!box || !(ghost || marks.length || pop)) return; hush(); shut(); wipe('l'); clearTimeout(moved); moved = setTimeout(lines, 120); };
  addEventListener('scroll', move, true); addEventListener('resize', move);

  Object.defineProperty(window, '__bumpType', { value: function (what, n, v) {
    if (what === 'cfg') { cfg = n; if (!on('predict')) hush(); if (!on('grammar')) { marks = []; lines(); shut(); } else check(); }
    else if (what === 'p') { show(n, v); var b = ghost && before(); at = b ? b.text : ''; }
    else if (what === 'g' && n === cn && box && on('grammar')) { var t = textOf(); marks = v.filter(function (m) { return t.slice(m.a, m.b) === m.was && skip.indexOf(m.was) < 0; }); lines(); }
  } });
})();

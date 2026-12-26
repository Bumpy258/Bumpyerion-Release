// Runs inside the mini player window, in the page and in every box in it. Shows only the video, with our own controls.
// A box with a video tells its parent ("here"); the page picks one and says "go". Only the picked one shows controls.
(function () {
  if (window.__bumpMini) return;
  Object.defineProperty(window, '__bumpMini', { value: true });
  var T = __T__, PAUSED = __PAUSED__, BOX = __BOX__, OP = __OP__;
  var TOP = window.top === window, host = location.hostname, yt = /(^|\.)youtube\.com$/.test(host), tw = /(^|\.)twitch\.tv$/.test(host), netflix = /(^|\.)netflix\.com$/.test(host);
  var born = Date.now(), go = TOP, kids = [], shown = null, vid = null, started = false, ratio = 0, first = '', ui = null, U = {}, hideT = 0, bad = null;
  var send = function (o) { try { if (TOP) window.ipc.postMessage(JSON.stringify(o)); else window.top.postMessage({ __bumpMsg: o }, '*'); } catch (e) {} };
  var which = function () { return yt ? location.pathname + (new URLSearchParams(location.search).get('v') || '') : location.pathname + location.search; };
  var ad = function () { return !!(vid && vid.closest('.ad-showing')); };
  var live = function () { return !vid || !isFinite(vid.duration) || netflix || ad(); };

  var CSS = 'html.__bp,html.__bp body{background:#000!important;overflow:hidden!important}' +
    'html.__bp body *:not(.__bpv):not(.__bpv *){visibility:hidden!important}' +
    '.__bpv{position:fixed!important;left:0!important;top:0!important;right:auto!important;bottom:auto!important;width:100vw!important;height:100vh!important;min-width:0!important;min-height:0!important;max-width:none!important;max-height:none!important;' +
    'margin:0!important;padding:0!important;border:0!important;border-radius:0!important;transform:none!important;z-index:2147483000!important;background:#000!important;visibility:visible!important;opacity:1!important}' +
    // A parent with one of these would keep the video small.
    '.__bpa{transform:none!important;filter:none!important;backdrop-filter:none!important;perspective:none!important;contain:none!important;container-type:normal!important;will-change:auto!important;clip-path:none!important;opacity:1!important;content-visibility:visible!important}' +
    'video.__bpv,.__bpv video{object-fit:contain!important}.__bpv .html5-video-container{width:100%!important;height:100%!important}' +
    '.__bpv video.html5-main-video{left:0!important;top:0!important;width:100%!important;height:100%!important}' +
    '.__bpv .ytp-chrome-top,.__bpv .ytp-chrome-bottom,.__bpv .ytp-gradient-top,.__bpv .ytp-gradient-bottom,.__bpv .ytp-ce-element,.__bpv .ytp-pause-overlay,.__bpv .ytp-cards-teaser,.__bpv .player-controls,.__bpv .top-bar{display:none!important}';
  var UI = ':host{all:initial;position:fixed!important;left:0;top:0;width:0;height:0;z-index:2147483647!important;visibility:visible!important;font:12px system-ui,sans-serif;color:#fff;user-select:none}' +
    '.bar{position:fixed;left:0;right:0;display:flex;align-items:center;gap:2px;padding:5px 7px;opacity:0;pointer-events:none;transition:opacity .15s}.on .bar{opacity:1}' +
    // Also while they can't be seen: Windows says the mouse left when the window becomes see-through.
    '.bar button,.bar input{pointer-events:auto}' +
    '.t{top:0;padding-bottom:18px;background:linear-gradient(rgba(0,0,0,.7),transparent)}.b{bottom:0;flex-wrap:wrap;padding-top:18px;background:linear-gradient(transparent,rgba(0,0,0,.8))}' +
    'button{all:unset;box-sizing:border-box;height:28px;min-width:28px;padding:0 6px;border-radius:6px;display:flex;align-items:center;justify-content:center;cursor:pointer;font-weight:600}button:hover{background:rgba(255,255,255,.2)}' +
    'button:focus-visible{outline:2px solid #fff}button.y{background:rgba(255,255,255,.28)}svg{width:16px;height:16px;fill:none;stroke:#fff;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}svg.f{fill:#fff;stroke:none}.sp{flex:1}' +
    'input{accent-color:#fff;height:14px;margin:0;cursor:pointer}.seek{flex:1 0 100%;width:100%}.vol{width:60px}.time{margin-left:auto;font-variant-numeric:tabular-nums}[hidden]{display:none!important}' +
    '.cover{position:fixed;inset:0;background:#000;display:flex;align-items:center;justify-content:center;color:#aaa;font-size:14px}.e{position:fixed}@media(max-width:320px){.vol{display:none}}';
  var style = function (root, css) {
    try { var s = new CSSStyleSheet(); s.replaceSync(css); root.adoptedStyleSheets = [].slice.call(root.adoptedStyleSheets).concat(s); }
    catch (e) { var el = document.createElement('style'); el.textContent = css; (root.head || root.documentElement || root).appendChild(el); }
  };
  var ICON = { play: '!M7 4l13 8-13 8z', pause: '!M6 4h4v16H6zM14 4h4v16h-4z', back: 'M11 6l-6 6 6 6M18 6l-6 6 6 6', fwd: 'M13 6l6 6-6 6M6 6l6 6-6 6', loud: 'M4 9v6h4l5 4V5L8 9zM16 9a4 4 0 010 6M18.5 6.500a8 8 0 010 11', mute: 'M4 9v6h4l5 4V5L8 9zM16 9l5 6M21 9l-5 6', tab: 'M10 19H3V5h18v6M21 20l-7-6M14 19v-5h5', x: 'M6 6l12 12M18 6L6 18' };
  var icon = function (b, n) {
    if (b.n === n) return; b.n = n;
    var N = 'http://www.w3.org/2000/svg', s = document.createElementNS(N, 'svg'), p = document.createElementNS(N, 'path'), d = ICON[n];
    s.setAttribute('viewBox', '0 0 24 24'); if (d[0] === '!') { s.setAttribute('class', 'f'); d = d.slice(1); }
    p.setAttribute('d', d); s.appendChild(p); b.textContent = ''; b.appendChild(s);
  };
  var clock = function (s) { s = Math.max(0, Math.floor(s || 0)); var h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60, x = s % 60; return (h ? h + ':' + (m < 10 ? '0' : '') : '') + m + ':' + (x < 10 ? '0' : '') + x; };

  var toggle = function () { if (!vid) return; if (vid.paused) { var p = vid.play(); if (p && p.catch) p.catch(function () {}); } else vid.pause(); };
  var skip = function (d) { if (!live()) vid.currentTime = Math.max(0, Math.min(vid.duration, vid.currentTime + d)); };
  var loud = function (x) { if (vid) { vid.muted = false; vid.volume = Math.max(0, Math.min(1, x)); } };
  var at = function () { if (vid && started) send({ k: 'pip_at', t: which() === first && !ad() && isFinite(vid.duration) ? vid.currentTime : -1, play: which() === first && !vid.paused && !vid.ended }); };
  var leave = function (k) { at(); send({ k: k }); };
  // Captions: the site's own button on YouTube, else the video's own track.
  var tracks = function () { return vid ? [].filter.call(vid.textTracks || [], function (t) { return t.kind === 'captions' || t.kind === 'subtitles'; }) : []; };
  var ccBtn = function () { var b = yt && document.querySelector('.ytp-subtitles-button'); return b && b.style.display !== 'none' ? b : null; };
  var ccOn = function () { var b = ccBtn(); return b ? b.getAttribute('aria-pressed') === 'true' : tracks().some(function (t) { return t.mode === 'showing'; }); };
  var cc = function () { var b = ccBtn(); if (b) { b.click(); return; } var t = tracks(), on = ccOn(); t.forEach(function (x) { x.mode = 'disabled'; }); if (!on && t[0]) t[0].mode = 'showing'; };

  var make = function () {
    ui = document.createElement('div'); var r = ui.attachShadow({ mode: 'open' }); style(r, UI);
    var el = function (tag, cls, to) { var e = document.createElement(tag); if (cls) e.className = cls; to.appendChild(e); return e; };
    var box = U.box = el('div', '', r);
    var b = function (k, to, title, fn, ic) { var e = U[k] = el('button', '', to); e.title = title; e.setAttribute('aria-label', title); if (ic) icon(e, ic); e.onclick = function () { fn(); draw(); }; return e; };
    if (TOP) { U.cover = el('div', 'cover', box); U.cover.textContent = 'Opening the video\u2026'; }
    var t = el('div', 'bar t', box), m = el('div', 'bar b', box);
    b('op', t, 'See-through', function () { var S = [1, 0.75, 0.5, 0.3], i = 0; S.forEach(function (x, n) { if (Math.abs(x - OP) < Math.abs(S[i] - OP)) i = n; }); OP = S[(i + 1) % 4]; send({ k: 'pip_opacity', v: OP }); });
    b('cc', t, 'Captions', cc); U.cc.textContent = 'CC'; el('span', 'sp', t);
    b('tab', t, 'Back to tab', function () { leave('pip_tab'); }, 'tab'); b('x', t, 'Close (Esc)', function () { leave('pip_close'); }, 'x');
    U.seek = el('input', 'seek', m); U.seek.type = 'range'; U.seek.min = 0; U.seek.max = 1000; U.seek.title = 'Time';
    U.seek.oninput = function () { if (!live()) vid.currentTime = vid.duration * U.seek.value / 1000; };
    b('play', m, 'Play or pause (Space)', toggle, 'play'); b('back', m, 'Back 10 seconds', function () { skip(-10); }, 'back'); b('fwd', m, 'Forward 10 seconds', function () { skip(10); }, 'fwd');
    b('snd', m, 'Sound on or off (M)', function () { vid.muted = !vid.muted; }, 'loud');
    U.vol = el('input', 'vol', m); U.vol.type = 'range'; U.vol.min = 0; U.vol.max = 100; U.vol.title = 'Volume'; U.vol.oninput = function () { loud(U.vol.value / 100); };
    U.time = el('span', 'time', m);
    // The edges change the size.
    [['n', 'left:12px;right:12px;top:0;height:6px', 'ns'], ['s', 'left:12px;right:12px;bottom:0;height:6px', 'ns'], ['w', 'top:12px;bottom:12px;left:0;width:6px', 'ew'], ['e', 'top:12px;bottom:12px;right:0;width:6px', 'ew'],
      ['nw', 'left:0;top:0;width:12px;height:12px', 'nwse'], ['se', 'right:0;bottom:0;width:12px;height:12px', 'nwse'], ['ne', 'right:0;top:0;width:12px;height:12px', 'nesw'], ['sw', 'left:0;bottom:0;width:12px;height:12px', 'nesw']].forEach(function (d) {
      var e = el('div', 'e', box); e.style.cssText = d[1] + ';cursor:' + d[2] + '-resize';
      e.onmousedown = function (x) { if (x.button) return; x.preventDefault(); bad = 'moved'; send({ k: 'pip_size', d: d[0] }); };
    });
  };
  var draw = function () {
    if (!ui) return; var v = vid, l = live();
    U.op.textContent = Math.round(OP * 100) + '%';
    U.cc.hidden = !v || !(ccBtn() || tracks().length); U.cc.className = ccOn() ? 'y' : '';
    [U.play, U.snd, U.vol].forEach(function (e) { e.hidden = !v; }); [U.seek, U.back, U.fwd].forEach(function (e) { e.hidden = l; });
    if (!v) { U.time.textContent = ''; return; }
    icon(U.play, v.paused ? 'play' : 'pause'); icon(U.snd, v.muted || !v.volume ? 'mute' : 'loud');
    if (r0() !== U.vol) U.vol.value = v.muted ? 0 : v.volume * 100;
    if (!l) U.seek.value = v.currentTime / v.duration * 1000;
    U.time.textContent = ad() ? 'Ad' : l ? '' : clock(v.currentTime) + ' / ' + clock(v.duration);
  };
  var r0 = function () { return ui.shadowRoot.activeElement; };

  var ready = function () {
    var best = null, top = 0;
    [].forEach.call(document.querySelectorAll('video'), function (v) {
      if (v.readyState < 1 || v.ended && v !== vid) return;
      var r = v.getBoundingClientRect(), s = r.width * r.height + (v === vid ? 1 : 0);
      if (s > top) { best = v; top = s; }
    });
    return best;
  };
  var kid = function () {
    var best = null, top = 0;
    [].forEach.call(document.querySelectorAll('iframe'), function (f) {
      if (kids.indexOf(f.contentWindow) < 0) return; var r = f.getBoundingClientRect(), s = r.width * r.height + 1; if (s > top) { best = f; top = s; }
    });
    return best;
  };
  // Fill the window with one element and hide the rest.
  var show = function (el) {
    if (shown !== el) { [].forEach.call(document.querySelectorAll('.__bpv,.__bpa'), function (e) { e.classList.remove('__bpv', '__bpa'); }); shown = el; }
    el.classList.add('__bpv'); for (var p = el.parentElement; p && p !== document.documentElement; p = p.parentElement) p.classList.add('__bpa');
    document.documentElement.classList.add('__bp');
  };
  var styled = false;
  var tick = function () {
    if (!document.documentElement) return;
    if (!styled) { styled = true; style(document, CSS); }
    var v = ready(), k = kid();
    if (!TOP) { if (v || k) window.parent.postMessage({ __bumpHere: 1 }, '*'); if (!go) return; }
    if (BOX && TOP && !k && Date.now() - born < 8000) v = null;
    if (k && (!v || BOX && TOP)) { v = null; show(k); k.contentWindow.postMessage({ __bumpGo: 1 }, '*'); } else k = null;
    vid = v;
    if (v) {
      show(yt && v.closest('#movie_player') || tw && v.closest('.video-player') || v);
      if (v.controls) v.controls = false;
      if (!started) {
        started = true; first = which();
        if (T > 1 && !yt && !netflix && isFinite(v.duration) && T < v.duration) v.currentTime = T;
        if (PAUSED) v.pause(); else if (v.paused) toggle();
      }
      var q = v.videoWidth / v.videoHeight; if (q > 0 && Math.abs(q - ratio) > 0.01) { ratio = q; send({ k: 'pip_ratio', r: q }); }
      at();
    }
    if (!ui) make();
    if (U.cover && (v || k || Date.now() - born > 6000)) { U.cover.remove(); U.cover = null; }
    ui.style.display = k ? 'none' : ''; if (!ui.isConnected) document.documentElement.appendChild(ui);
    draw();
  };
  window.addEventListener('message', function (e) {
    var d = e.data; if (!d || typeof d !== 'object') return;
    if (d.__bumpHere && kids.indexOf(e.source) < 0) kids.push(e.source);
    if (d.__bumpGo && !TOP && e.source === window.parent && !go) { go = true; tick(); }
    if (d.__bumpMsg && TOP && e.source !== window) send(d.__bumpMsg);
  });

  // The mouse: rest it on the video for the controls, click to play or pause, hold and move to drag the window.
  var ours = function (e) { return ui && e.composedPath().indexOf(ui) >= 0; }, down = null;
  var button = function (e) { return e.target.closest && e.target.closest('button,a,input,[role=button]'); };
  // The controls stay while the mouse rests on one of them: else the next click would go to the video.
  var wake = function (e) {
    U.box.className = 'on'; clearTimeout(hideT);
    if (!(ours(e) && e.composedPath()[0].closest('button,input'))) hideT = setTimeout(function () { U.box.className = ''; }, 2200);
  };
  document.addEventListener('mousemove', function (e) {
    if (!ui) return;
    if (bad === 'moved' && !(e.buttons & 1)) { bad = null; send({ k: 'pip_drop' }); }
    if (down && !(e.buttons & 1)) down = null;
    if (down && Math.abs(e.screenX - down[0]) + Math.abs(e.screenY - down[1]) > 4) { down = null; bad = 'moved'; send({ k: 'pip_drag' }); }
    wake(e);
  }, true);
  document.addEventListener('mouseout', function (e) { if (ui && !e.relatedTarget) U.box.className = ''; }, true);
  document.addEventListener('mousedown', function (e) {
    if (ui) wake(e);
    if (ours(e) && e.composedPath()[0].closest('button,input,.e')) return;
    if (e.button === 0) { down = [e.screenX, e.screenY]; if (!button(e)) e.preventDefault(); }
  }, true);
  ['click', 'dblclick'].forEach(function (n) {
    document.addEventListener(n, function (e) {
      if (!vid || ours(e) || button(e)) return;
      e.preventDefault(); e.stopImmediatePropagation();
      if (n === 'click' && bad !== 'moved') { toggle(); draw(); }
    }, true);
  });
  window.addEventListener('wheel', function (e) { if (vid) { loud((vid.muted ? 0 : vid.volume) + (e.deltaY < 0 ? 0.05 : -0.05)); draw(); } }, { capture: true, passive: true });
  window.addEventListener('keydown', function (e) {
    if (e.ctrlKey || e.metaKey || e.altKey && e.key.toLowerCase() !== 'p') return;
    var k = e.key, f = k === 'Escape' || e.altKey ? function () { leave('pip_close'); } : !vid ? null : k === ' ' ? (ours(e) ? null : toggle) : k === 'ArrowLeft' ? function () { skip(-10); } : k === 'ArrowRight' ? function () { skip(10); } :
      k === 'ArrowUp' ? function () { loud(vid.volume + 0.05); } : k === 'ArrowDown' ? function () { loud(vid.volume - 0.05); } : k.toLowerCase() === 'm' ? function () { vid.muted = !vid.muted; } : null;
    if (f) { e.preventDefault(); e.stopImmediatePropagation(); f(); draw(); }
  }, true);
  tick(); setInterval(tick, 500);
})();

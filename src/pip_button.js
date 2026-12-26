// Runs in every page and in every box in it: the PiP button on videos, Alt+P, and going on at the same spot afterwards.
(function () {
  if (window.__bumpPip) return;
  var TOP = window.top === window, cur = null, curUrl = '', btn = null, over = null, hide = 0, last = 0, SITES = __SITES__;
  // The site in the address bar counts, also for a box from another site.
  var here = function () {
    var a = location.ancestorOrigins, h = location.hostname;
    try { if (!TOP && a && a.length) h = new URL(a[a.length - 1]).hostname; } catch (e) {}
    return !SITES || TOP && /(^|\.)amazon\./.test(h) && /\/(gp\/)?video\//.test(location.pathname) || SITES.some(function (s) { return h === s || h.slice(-s.length - 1) === '.' + s; });
  };
  var tell = function (d) { for (var i = 0; i < window.frames.length; i++) try { window.frames[i].postMessage({ __bumpDo: d }, '*'); } catch (e) {} };
  var best = function () {
    var b = null, top = 0;
    [].forEach.call(document.querySelectorAll('video'), function (v) {
      var r = v.getBoundingClientRect(), w = Math.min(r.right, innerWidth) - Math.max(r.left, 0), h = Math.min(r.bottom, innerHeight) - Math.max(r.top, 0);
      var s = w > 0 && h > 0 ? w * h * (v.paused ? 0.5 : 1) : 0;
      if (s > top) { b = v; top = s; }
    });
    return b;
  };
  var open = function (v) {
    var m = { k: 'pip_open', url: location.href, t: 0, paused: false };
    if (v) { cur = v; curUrl = location.href; m.t = v.closest('.ad-showing') ? 0 : v.currentTime || 0; m.paused = !!v.paused; }
    if (TOP) window.ipc.postMessage(JSON.stringify(m)); else window.top.postMessage({ __bumpAsk: m }, '*');
  };
  var act = function (d) {
    if ('sites' in d) SITES = d.sites;
    if (d.find) { var b = best(); if (b) { open(b); return; } }
    if (d.pause && cur) cur.pause();
    // Only if the page still shows that video. Netflix breaks when its video is moved from outside.
    if (d.back && cur && cur.isConnected && curUrl === location.href) {
      if (d.t >= 0 && isFinite(cur.duration) && !/(^|\.)netflix\.com$/.test(location.hostname)) cur.currentTime = d.t;
      if (d.play) { var p = cur.play(); if (p && p.catch) p.catch(function () {}); }
    }
    tell(d);
  };
  Object.defineProperty(window, '__bumpPip', { value: act });
  window.addEventListener('message', function (e) {
    var d = e.data; if (!d || typeof d !== 'object') return;
    if (!TOP && d.__bumpDo && e.source === window.parent) act(d.__bumpDo);
    // A box asks: only right after a click or key, and one at a time.
    if (TOP && d.__bumpAsk && Date.now() - last > 800 && (!navigator.userActivation || navigator.userActivation.isActive)) {
      last = Date.now(); cur = null;
      window.ipc.postMessage(JSON.stringify({ k: 'pip_open', url: location.href, t: +d.__bumpAsk.t || 0, paused: !!d.__bumpAsk.paused, box: true }));
    }
  });
  var make = function () {
    btn = document.createElement('div'); btn.title = 'Picture-in-picture (Alt+P)';
    btn.style.cssText = 'all:initial;position:fixed;z-index:2147483647;display:none;box-sizing:border-box;width:34px;height:30px;padding:6px 8px;border-radius:7px;background:rgba(20,20,28,.88);border:1px solid rgba(255,255,255,.25);cursor:pointer;';
    var N = 'http://www.w3.org/2000/svg', s = document.createElementNS(N, 'svg'), p = document.createElementNS(N, 'path');
    s.setAttribute('viewBox', '0 0 24 24'); s.style.cssText = 'display:block;width:16px;height:16px;fill:none;stroke:#fff;stroke-width:2;';
    p.setAttribute('d', 'M10 19H3V5h18v6M13 14h8v6h-8z'); s.appendChild(p); btn.appendChild(s);
    // The player under it must not see these clicks.
    ['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'dblclick'].forEach(function (n) { btn.addEventListener(n, function (e) { e.stopPropagation(); }); });
    btn.addEventListener('click', function (e) { e.preventDefault(); e.stopPropagation(); btn.style.display = 'none'; open(over); });
  };
  document.addEventListener('mousemove', function (e) {
    if (btn && e.composedPath().indexOf(btn) >= 0) { clearTimeout(hide); return; }
    var hit = null;
    if (!document.fullscreenElement && here()) [].forEach.call(document.getElementsByTagName('video'), function (v) {
      var r = v.getBoundingClientRect();
      if (r.width > 200 && r.height > 120 && e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom && !v.disablePictureInPicture) hit = v;
    });
    if (!hit) { if (btn) btn.style.display = 'none'; return; }
    if (!btn) make();
    if (!btn.isConnected) (document.body || document.documentElement).appendChild(btn);
    over = hit; var q = hit.getBoundingClientRect();
    btn.style.left = Math.max(4, Math.min(innerWidth, q.right) - 46) + 'px'; btn.style.top = Math.max(4, q.top + 10) + 'px'; btn.style.display = 'block';
    clearTimeout(hide); hide = setTimeout(function () { btn.style.display = 'none'; }, 2500);
  }, true);
  window.addEventListener('keydown', function (e) {
    if (!e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || (e.key || '').toLowerCase() !== 'p') return;
    e.preventDefault(); e.stopPropagation();
    var b = best(); if (b || !TOP) open(b); else if (window.frames.length) tell({ find: 1 }); else open(null);
  }, true);
})();

// Runs in every page and every box in it: closes messages that only complain about the ad blocker.
// Anything about paying, subscribing or signing in is left alone: that is the site's own door.
(function () {
  if (window.__bumpNag) return;
  Object.defineProperty(window, '__bumpNag', { value: true });
  var NAG = /\bad[\s-]?block|\bads (are not|aren.t|were not|weren.t) (being )?(displayed|shown|loading)|\b(allow|enable|unblock) ads\b/i;
  var PAY = /subscri(be|ption)|already a (member|subscriber)|free (article|stor)|(log|sign) ?in to|create (a|an|your) (free )?account|per month|\/ ?mo(nth)?\b|paywall/i;
  var BYE = /^(\u00d7|\u2715|\u2716|x|close|dismiss|not now|no,? thanks|maybe later|continue without.*|close (dialog|modal|popup|this.*))$/i;
  var TOP = window.top === window, left = 8, tried = new WeakSet(), wait = 0;
  var nag = function (t) { t = (t || '').trim(); return t.length > 15 && t.length < 1500 && NAG.test(t) && !PAY.test(t); };
  // The biggest layer over the page around `el` that still is only this message.
  var layer = function (el, ok) {
    var hit = null;
    for (; el && el !== document.body && el !== document.documentElement; el = el.parentElement) {
      var c = getComputedStyle(el); if (c.position !== 'fixed' && !(c.position === 'absolute' && +c.zIndex > 99) && el.tagName !== 'DIALOG') continue;
      var r = el.getBoundingClientRect(); if (r.width * r.height >= innerWidth * innerHeight * 0.12 && (ok || nag(el.innerText)) && !el.querySelector('input[type=password],input[type=email],video')) hit = el;
      if (ok && hit && (el.innerText || '').length > 1500) return null;
    }
    return hit;
  };
  var hide = function (e) { e.style.setProperty('display', 'none', 'important'); };
  // The page behind it is often blurred, dark and can't scroll.
  var restore = function () {
    [document.documentElement, document.body].forEach(function (e) {
      var c = getComputedStyle(e); if (/hidden|clip/.test(c.overflowY)) e.style.setProperty('overflow', 'auto', 'important');
      if (c.position === 'fixed') e.style.setProperty('position', 'static', 'important');
    });
    [].slice.call(document.querySelectorAll('body,body>*,body>*>*,body>*>*>*'), 0, 400).forEach(function (e) {
      var c = getComputedStyle(e); if (/blur/.test(c.filter)) e.style.setProperty('filter', 'none', 'important');
      var r = c.position === 'fixed' && e.getBoundingClientRect();
      if (r && r.width >= innerWidth * 0.95 && r.height >= innerHeight * 0.95 && !(e.innerText || '').trim() && !e.querySelector('img,video,iframe,canvas,input') && (/blur/.test(c.backdropFilter || '') || /rgba|rgb/.test(c.backgroundColor) && c.backgroundColor !== 'rgba(0, 0, 0, 0)')) hide(e);
    });
  };
  var end = function (el) {
    if (left <= 0) return; left--;
    var x = null;
    if (!tried.has(el)) [].forEach.call(el.querySelectorAll('button,a,[role=button],[aria-label],[class*=close i]'), function (b) {
      if (x || b.tagName === 'A' && /^https?:/.test(b.href) && b.getAttribute('href')[0] !== '#') return;
      if (BYE.test((b.getAttribute('aria-label') || b.title || b.innerText || '').trim()) || !(b.innerText || '').trim() && /close/i.test(b.getAttribute('class') || '')) x = b;
    });
    tried.add(el);
    // Its own close button first: then the site tidies up by itself.
    if (x) x.click(); else if (el.tagName === 'DIALOG' && el.close) el.close(); else hide(el);
    setTimeout(function () { if (x && el.isConnected && el.getClientRects().length) hide(el); restore(); }, x ? 600 : 0);
  };
  var look = function () {
    wait = 0; if (left <= 0 || !document.body) return;
    if (!TOP) { if (innerWidth > 250 && nag(document.body.innerText)) window.parent.postMessage({ __bumpNag: 1 }, '*'); return; }
    [[0.5, 0.5], [0.3, 0.4], [0.7, 0.6], [0.5, 0.9]].some(function (p) {
      var el = document.elementFromPoint(innerWidth * p[0], innerHeight * p[1]), hit = el && layer(el); if (hit) end(hit); return hit;
    });
  };
  window.addEventListener('message', function (e) {
    if (!e.data || !e.data.__bumpNag) return;
    if (!TOP) { window.parent.postMessage({ __bumpNag: 1 }, '*'); return; }
    [].forEach.call(document.querySelectorAll('iframe'), function (f) { if (f.contentWindow === e.source && f.getClientRects().length) { var l = layer(f, true); if (l) end(l); } });
  });
  var soon = function () { if (!wait) wait = setTimeout(look, 400); };
  var on = function () { soon(); new MutationObserver(soon).observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'open'] }); };
  if (document.body) on(); else document.addEventListener('DOMContentLoaded', on);
  window.addEventListener('load', soon);
})();

// Remembers where you are on a page: the time in a video and how far you scrolled. After a restart it goes back there.
(function () {
  if (window.__bumpSpot || window.top !== window) return;
  try { Object.defineProperty(window, '__bumpSpot', { value: 1 }); } catch (e) { return; }
  var WANT = __WANT__, last = '', used = function () { return !!navigator.userActivation && navigator.userActivation.hasBeenActive; };
  var nav = performance.getEntriesByType && performance.getEntriesByType('navigation')[0];
  // Only for the page that was open, and only when it is opened again: not for a reload or a later visit.
  if (WANT && (location.href !== WANT.u || Date.now() - WANT.at > 120000 || nav && nav.type === 'reload')) WANT = null;
  var ad = function (v) { return !!(v.closest && v.closest('.ad-showing,.ad-interrupting')); };
  var video = function () {
    var best = null, size = 0;
    [].forEach.call(document.getElementsByTagName('video'), function (v) {
      var r = v.getBoundingClientRect(), a = r.width * r.height;
      if (isFinite(v.duration) && v.duration >= 60 && a > size && !ad(v)) { best = v; size = a; }
    });
    return best;
  };
  var t = WANT && WANT.t || 0, y = WANT && WANT.y || 0, moved = false;
  var tell = function () {
    var v = video(), at = v ? v.currentTime : 0;
    if (t && location.href !== WANT.u) t = 0;
    var s = JSON.stringify({ k: 'spot', u: location.href, t: t || (v && at > 10 && at < v.duration - 10 ? Math.floor(at) : 0), y: y || Math.round(window.scrollY || 0) });
    if (s !== last) { last = s; try { window.ipc.postMessage(s); } catch (e) {} }
  };
  setInterval(tell, 5000);
  addEventListener('pagehide', tell);
  if (t) {
    // Quiet until you press play.
    document.addEventListener('play', function (e) { if (t && !used() && e.target.pause) e.target.pause(); }, true);
    var seek = setInterval(function () {
      if (!t || location.href !== WANT.u) { t = 0; clearInterval(seek); return; }
      var v = video();
      if (!v || v.readyState < 1 || v.duration <= t) return;
      if (Math.abs(v.currentTime - t) > 15) v.currentTime = t;
      if (!used()) v.pause();
      clearInterval(seek);
      setTimeout(function () { t = 0; }, 4000); // players like to start a moment later
    }, 300);
  }
  if (y) {
    ['wheel', 'touchstart', 'mousedown', 'keydown'].forEach(function (k) { addEventListener(k, function () { moved = true; }, { capture: true, passive: true, once: true }); });
    var n = 0, go = setInterval(function () {
      var room = document.documentElement ? document.documentElement.scrollHeight - innerHeight : 0;
      if (moved || ++n > 40 || Math.abs(window.scrollY - y) < 5 && n > 8) { clearInterval(go); y = 0; return; }
      if (room >= y || n > 30) window.scrollTo(0, y);
    }, 250);
  }
})();

// Runs on music sites: tells which song plays, and does play, pause and skip from the sidebar.
(function () {
  if (window.__bumpMusic || window.top !== window) return;
  var ms = navigator.mediaSession, hand = {}, els = [], last = '';
  // The site's own buttons: what it gives the media keys of the keyboard.
  if (ms && ms.setActionHandler) { var set = ms.setActionHandler.bind(ms); try { ms.setActionHandler = function (a, f) { hand[a] = f; return set(a, f); }; } catch (e) {} }
  var add = function (m) { if (els.indexOf(m) < 0) { els.push(m); if (els.length > 20) els.shift(); } };
  // Some sites play with a player that is not on the page.
  var play = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function () { add(this); return play.apply(this, arguments); };
  document.addEventListener('play', function (e) { if (e.target instanceof HTMLMediaElement) add(e.target); }, true);
  var cur = function () { var on = els.filter(function (m) { return !m.paused && !m.ended; }); return on[on.length - 1] || els[els.length - 1] || null; };
  var on = function (m) { return m ? !m.paused && !m.ended : !!ms && ms.playbackState === 'playing'; };
  var send = function (o) { var s = JSON.stringify(o); if (s !== last) { last = s; window.ipc.postMessage(s); } };
  var tick = function () {
    var m = cur(), d = ms && ms.metadata; if (!m && !(ms && ms.playbackState && ms.playbackState !== 'none')) return;
    var art = d && d.artwork && d.artwork.length ? d.artwork[d.artwork.length - 1].src : '';
    send({ k: 'music', title: String(d && d.title || document.title).slice(0, 200), artist: String(d && d.artist || '').slice(0, 200), art: /^https:/.test(art) ? art : '', on: on(m), next: !!hand.nexttrack, prev: !!hand.previoustrack });
  };
  // Slowly quieter and louder. `base`: the volume you had. It always comes back to that.
  var fm = null, base = null, timer = 0;
  var home = function () { clearInterval(timer); timer = 0; if (fm && base !== null) fm.volume = base; fm = base = null; };
  // The site shouldn't remember our volume as yours.
  addEventListener('volumechange', function (e) { if (timer && e.target === fm) e.stopImmediatePropagation(); }, true);
  var slide = function (to, ms, end) {
    var t0 = Date.now(), from = base ? Math.sqrt(Math.min(1, fm.volume / base)) : 0, set = fm.volume, played = false;
    clearInterval(timer);
    timer = setInterval(function () {
      if (Math.abs(fm.volume - set) > .02) { clearInterval(timer); timer = 0; fm = base = null; return; } // you moved the slider: yours counts
      played = played || !fm.paused;
      if (fm.paused && (played || Date.now() - t0 > 3000)) return home(); // you paused it
      var k = Math.min(1, (Date.now() - t0) / ms), x = from + (to - from) * k;
      fm.volume = Math.min(1, base * x * x); set = fm.volume;
      if (k === 1) end();
    }, 40);
  };
  Object.defineProperty(window, '__bumpMusic', { value: function (what, fade) {
    if (what === 'pause' && !on(cur()) || what === 'play' && on(cur())) return;
    var m = cur(), press = function () { act(what, m); };
    if (!fade || !m || !(base || m.volume)) { home(); return press(); }
    if (fm !== m) { home(); fm = m; base = m.volume; }
    if (what === 'pause') slide(0, 1000, function () {
      clearInterval(timer); timer = 0; press();
      // Some sites take a moment. Only when it is silent the volume goes back.
      var n = 0, w = setInterval(function () { if (timer) return clearInterval(w); if (m.paused || ++n > 20) { clearInterval(w); if (fm === m) home(); } }, 50);
    }); else { m.volume = 0; press(); slide(1, 2000, home); }
  } });
  var act = function (what, m) {
    var a = what === 'next' ? 'nexttrack' : what === 'prev' ? 'previoustrack' : on(m) ? 'pause' : 'play';
    if (hand[a]) hand[a]({ action: a }); else if (m && a === 'pause') m.pause(); else if (m && a === 'play') { var p = m.play(); if (p && p.catch) p.catch(function () {}); }
    setTimeout(tick, 150);
  };
  window.ipc.postMessage('{"k":"music","off":1}'); // a new page: the song from the page before is gone
  setInterval(tick, 1000);
})();

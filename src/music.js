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
  Object.defineProperty(window, '__bumpMusic', { value: function (what) {
    if (what === 'pause' && !on(cur()) || what === 'play' && on(cur())) return;
    var m = cur(), a = what === 'next' ? 'nexttrack' : what === 'prev' ? 'previoustrack' : on(m) ? 'pause' : 'play';
    if (hand[a]) hand[a]({ action: a }); else if (m && a === 'pause') m.pause(); else if (m && a === 'play') { var p = m.play(); if (p && p.catch) p.catch(function () {}); }
    setTimeout(tick, 150);
  } });
  window.ipc.postMessage('{"k":"music","off":1}'); // a new page: the song from the page before is gone
  setInterval(tick, 1000);
})();

// A small note on top of articles about politics, heavy news, opinions and clickbait, or with a word from your own list.
// It only looks at the words on the page, on this computer. It never blocks anything.
// The lists are about politics (parties, movements, laws). Never add words for who people are: no religion, race, sex or origin.
(function () {
  if (window.__bumpWarn || window.top !== window || !/^https?:$/.test(location.protocol)) return;
  Object.defineProperty(window, '__bumpWarn', { value: 1 });
  var CFG = __WARN__, KEY = '__KEY__', cw = window.chrome && window.chrome.webview, post = cw ? cw.postMessage.bind(cw) : window.ipc.postMessage.bind(window.ipc), shadow = Element.prototype.attachShadow;
  var on = function (k) { return CFG.on.indexOf(k) >= 0; };
  var LEFT = ['DEI', 'diversity, equity,? and inclusion', '(?<!anti-)woke(?:ness|ism)?', 'progressives?', 'democratic socialis(?:ts?|m)', 'socialis(?:ts?|m)', 'marxis(?:ts?|m)', 'antifa', 'defund the police', 'white privilege', 'systemic racism', 'critical race theory', 'democrats?', 'democratic party', 'green new deal', 'abolish ice', 'liberals', 'left[- ]wing(?:ers?)?', 'far[- ]left', 'reparations', 'labour party', 'cancel culture', 'gun control'];
  var RIGHT = ['MAGA', 'make america great again', 'america first', 'anti-woke', 'republicans?', 'republican party', 'GOP', 'conservatives', 'right[- ]wing(?:ers?)?', 'far[- ]right', 'alt[- ]right', 'freedom caucus', 'tea party', 'project 2025', 'second amendment', 'gun rights', 'border wall', 'mass deportations?', 'anti-white bias', 'reverse racism', 'tory party', 'election integrity'];
  var MIDDLE = ['elections?', 'presidential', 'congress', 'senat(?:e|ors?)', 'house of representatives', 'parliament', 'prime minister', 'governor', 'lawmakers?', 'legislation', 'white house', 'supreme court', 'voters?', 'ballots?', 'campaign trail', 'politic(?:s|al|ians?)', 'abortion', 'immigration policy', 'primary election', 'midterms?', 'impeach(?:ment|ed)?', 'executive order', 'bipartisan'];
  var HEAVY = ['people (?:were )?killed', 'killed in', 'dead after', 'found dead', 'death toll', 'mass shooting', 'shooting', 'murder(?:ed|er)?', 'manslaughter', 'bombings?', 'air ?strikes?', 'missile', 'earthquake', 'hurricane', 'tornado', 'wildfires?', 'plane crash', 'fatal crash', 'hostages?', 'stabb(?:ing|ed)', 'massacre', 'war in', 'war crimes?', 'famine', 'victims', 'casualties', 'terror(?:ist)? attack'];
  var GAMES = /\b(gameplay|patch notes|boss fight|dlc|playstation|xbox|nintendo|steam deck|multiplayer|speedrun|respawn|modpack|esports)\b/gi;
  var BAIT = /you won.?t believe|what happen(?:s|ed) next|(?:one|this|these) (?:weird|simple|crazy)?\s?tricks?\b|will (?:shock|amaze|surprise) you|blow your mind|(?:doctors|experts|dentists) hate|jaw[- ]dropping|the reason (?:why )?(?:will|is shocking)|number \d+ will|#\d+ (?:will|is)|is breaking the internet|can.?t stop (?:laughing|crying)|wait (?:till|until) you see/i;

  var count = function (list, title, text) {
    var n = 0, found = [], head = false;
    list.forEach(function (w) {
      var caps = /^[A-Z]{3,4}$/.test(w), re = new RegExp('(?<![\\w-])(?:' + w + ')(?![\\w-])', caps ? 'g' : 'gi'), t = title.match(re), b = text.match(re);
      if (!t && !b) return; if (t) head = true;
      n += (t ? 4 : 0) + Math.min(4, b ? b.length : 0); found.push((t || b)[0]);
    });
    return { n: n, found: found, head: head };
  };
  var look = function () {
    var q = function (s) { return document.querySelector(s); }, meta = function (n) { var m = q('meta[property="' + n + '"],meta[name="' + n + '"]'); return m && m.content || ''; };
    var h1 = q('article h1, main h1, h1'), title = (h1 && h1.textContent.trim().slice(0, 300) || '') + ' \n ' + (meta('og:title') || document.title);
    var box = [].slice.call(document.querySelectorAll('article,[role=article],main')).sort(function (a, b) { return b.textContent.length - a.textContent.length; })[0] || document.body;
    var long = box ? [].map.call(box.querySelectorAll('p'), function (p) { return p.textContent.trim(); }).filter(function (t) { return t.length > 60; }) : [], text = long.join(' \n ').slice(0, 9000);
    var data = [].map.call(document.querySelectorAll('script[type="application/ld+json"]'), function (s) { return s.textContent.slice(0, 20000); }).join(' ');
    var news = long.length >= 3 && location.pathname.length > 1 && (meta('og:type') === 'article' || /"@type"\s*:\s*\[?\s*"[A-Za-z]*(?:Article|BlogPosting)"/.test(data) || text.length > 900 && !!q('article,time[datetime]'));
    var out = [];
    if (news) {
      var l = count(LEFT, title, text), r = count(RIGHT, title, text), m = count(MIDDLE, title, text), all = l.found.concat(r.found, m.found);
      if (l.n + r.n + m.n >= 7 && all.length >= 2 || (l.head || r.head) && all.length >= 2) {
        // One side only when it clearly is: most news names both.
        var side = l.n >= 4 && l.n >= 2 * r.n + 1 ? 'left' : r.n >= 4 && r.n >= 2 * l.n + 1 ? 'right' : 'politics';
        if (on(side)) out.push({ t: { left: 'Left Political Topic', right: 'Right Political Topic', politics: 'Political Topic' }[side], w: (side === 'left' ? l : side === 'right' ? r : { found: all }).found });
      }
      var h = count(HEAVY, title, text);
      if (on('heavy') && (h.head && h.found.length >= 2 || h.n >= 6 && h.found.length >= 3) && (text.match(GAMES) || []).length < 2) out.push({ t: 'Heavy News', w: h.found });
      if (on('opinion') && (/OpinionNewsArticle/.test(data) || /^(opinions?|editorials?|commentary|op-?ed)$/i.test(meta('article:section').trim()) || /\/(opinions?|editorials?|commentary|commentisfree|op-?eds?)\//i.test(location.pathname) || /^\s*(opinion|editorial|commentary)\s*[:|]/i.test(title))) out.push({ t: 'Opinion, not news', w: [] });
      if (on('bait') && BAIT.test(title)) out.push({ t: 'Clickbait headline', w: [] });
    }
    if (CFG.words.length) {
      var some = (title + ' \n ' + text).toLowerCase().replace(/\u2019/g, "'"), host = location.hostname.toLowerCase(), mine = CFG.words.filter(function (w) {
        if (/^[\w-]+(\.[\w-]+)+$/.test(w) && (host === w || host.slice(-w.length - 1) === '.' + w)) return true;
        for (var i = some.indexOf(w); i >= 0; i = some.indexOf(w, i + 1)) if (!/[\p{L}\p{N}]/u.test(some[i - 1] || ' ') && !/[\p{L}\p{N}]/u.test(some[i + w.length] || ' ')) return true;
        return false;
      });
      if (mine.length) out.push({ t: 'On your list', w: mine });
    }
    return out;
  };

  var bar = null, gone = '', shown = '';
  var hide = function () { if (bar) bar.remove(); bar = null; shown = ''; };
  var show = function (list) {
    var key = JSON.stringify(list); if (key === shown && bar && bar.isConnected) return; hide(); if (!list.length) return; shown = key;
    bar = document.createElement('div'); bar.style.cssText = 'all:initial;position:fixed;left:0;right:0;top:8px;height:0;z-index:2147483500;display:flex;justify-content:center;pointer-events:none';
    var root = shadow.call(bar, { mode: 'closed' }), mk = function (tag, css, text) { var e = document.createElement(tag); e.style.cssText = 'all:unset;font:13px/1.3 "Segoe UI",system-ui,sans-serif;' + css; if (text) e.textContent = text; return e; };
    var box = mk('div', 'pointer-events:auto;display:flex;align-items:center;gap:10px;height:fit-content;max-width:min(860px,calc(100vw - 24px));box-sizing:border-box;padding:7px 8px 7px 12px;background:#1b1b26f2;color:#eeeef5;border:1px solid #45455c;border-radius:12px;box-shadow:0 6px 20px #0007');
    box.setAttribute('role', 'note');
    var words = []; list.forEach(function (x) { x.w.forEach(function (w) { if (words.length < 5 && !words.some(function (y) { return y.toLowerCase() === w.toLowerCase(); })) words.push(w); }); });
    var txt = mk('div', 'min-width:0;flex:1'); txt.appendChild(mk('div', 'display:block;font-weight:600;color:#ffcf6b', '\u26A0 ' + list.map(function (x) { return x.t; }).join('  \u00b7  ')));
    if (words.length) txt.appendChild(mk('div', 'display:block;font-size:12px;color:#b4b4c8;overflow:hidden;text-overflow:ellipsis;white-space:nowrap', 'This page talks about: ' + words.join(', ')));
    box.appendChild(txt);
    var b = function (label, f) { var e = mk('button', 'cursor:pointer;flex:none;padding:5px 11px;border-radius:8px;background:#30303f;color:#eeeef5;font-size:12px', label); e.addEventListener('click', function (ev) { if (ev.isTrusted) f(); }); box.appendChild(e); };
    b('Not on this site', function () { CFG.on = []; CFG.words = []; hide(); post(JSON.stringify({ k: 'warn_off', t: KEY })); });
    b('Hide', function () { gone = location.href; hide(); });
    root.appendChild(box); document.documentElement.appendChild(bar);
  };
  var go = function () { if ((CFG.on.length || CFG.words.length) && gone !== location.href && document.body) show(look()); };
  var at = location.href, soon = 0, again = function (ms) { clearTimeout(soon); soon = setTimeout(go, ms); };
  if (document.readyState === 'complete') again(300); else addEventListener('load', function () { again(500); });
  addEventListener('DOMContentLoaded', function () { again(1200); });
  // Sites that change the page without loading a new one.
  setInterval(function () { if (location.href !== at) { at = location.href; hide(); again(1500); } }, 700);
})();

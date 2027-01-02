// Takes away the boxes of ads. The page tells which classes and ids it has, Bumpyerion answers with the style that hides the ad ones.
(function () {
  if (window.__bumpHide || window.top !== window || !/^https?:$/.test(location.protocol)) return;
  var seen = new Set(), todo = { c: [], i: [] }, wait = 0, sheet = null;
  var send = function (m) { m.k = 'hide'; m.u = location.href; try { window.ipc.postMessage(JSON.stringify(m)); } catch (e) {} };
  // Some sites put their own list of styles in its place.
  var keep = function () { if (sheet && document.adoptedStyleSheets.indexOf(sheet) < 0) document.adoptedStyleSheets = Array.from(document.adoptedStyleSheets).concat(sheet); };
  var hide = function (css) {
    // Not a <style>: sites may forbid those, or look for them.
    if (!sheet) sheet = new CSSStyleSheet();
    keep();
    css.split('\n').forEach(function (r) { if (r) try { sheet.insertRule(r, sheet.cssRules.length); } catch (e) {} });
  };
  Object.defineProperty(window, '__bumpHide', { value: hide });
  var cw = window.chrome && window.chrome.webview;
  if (cw) cw.addEventListener('message', function (e) { if (e.data && e.data.bump === 'hide') hide(e.data.a); });
  var note = function (list, name) { var k = (list === todo.c ? '.' : '#') + name; if (name && name.length < 100 && seen.size < 8000 && !seen.has(k)) { seen.add(k); list.push(name); } };
  var look = function (e) { if (e.id) note(todo.i, String(e.id)); var c = e.classList; if (c) for (var i = 0; i < c.length; i++) note(todo.c, c[i]); };
  var flush = function () { wait = 0; keep(); if (todo.c.length + todo.i.length) { send({ c: todo.c.splice(0), i: todo.i.splice(0) }); } };
  var soon = function () { if (!wait) wait = setTimeout(flush, 60); };
  send({});
  new MutationObserver(function (all) {
    for (var a = 0; a < all.length; a++) for (var n = all[a].addedNodes, i = 0; i < n.length; i++) if (n[i].nodeType === 1) {
      look(n[i]); for (var q = n[i].getElementsByTagName('*'), j = 0; j < q.length; j++) look(q[j]);
    }
    soon();
  }).observe(document, { childList: true, subtree: true });
})();

// Bumpyerion's own page for a site without a good certificate. The two buttons go to an address that Bumpyerion catches.
(function (D) {
  if (D.check && location.protocol === 'https:') return; // the page works after all
  var el = function (tag, text, css, up) { var e = document.createElement(tag); if (text) e.textContent = text; for (var k in css) e.style[k] = css[k]; if (up) up.appendChild(e); return e; };
  var root = document.documentElement;
  while (root.firstChild) root.removeChild(root.firstChild);
  root.style.colorScheme = 'dark';
  el('title', 'Not secure: ' + D.host, {}, el('head', '', {}, root));
  var body = el('body', '', { margin: '0', minHeight: '100vh', display: 'flex', alignItems: 'center', justifyContent: 'center', background: D.back, color: '#ececf2', font: '15px/1.5 system-ui,"Segoe UI",sans-serif' }, root);
  var box = el('div', '', { width: 'min(500px, 88vw)', padding: '26px 28px', background: 'rgba(255,255,255,.05)', border: '1px solid rgba(255,255,255,.12)', borderRadius: '10px' }, body);
  el('div', '\u26A0', { fontSize: '34px', lineHeight: '1', color: '#ffb020' }, box);
  el('h1', D.title, { font: '600 21px/1.3 system-ui,"Segoe UI",sans-serif', margin: '12px 0 2px' }, box);
  el('div', D.host, { color: '#a5a5b5', wordBreak: 'break-all' }, box);
  el('p', D.why, { margin: '14px 0 8px' }, box);
  el('p', D.tip, { margin: '0 0 20px', color: '#a5a5b5', fontSize: '14px' }, box);
  var row = el('div', '', { display: 'flex', gap: '10px', flexWrap: 'wrap' }, box);
  var btn = function (text, what, css) {
    var b = el('button', text, { font: 'inherit', padding: '8px 16px', borderRadius: '6px', cursor: 'pointer', border: '1px solid rgba(255,255,255,.22)', background: 'transparent', color: '#ececf2' }, row);
    for (var k in css) b.style[k] = css[k];
    b.onclick = function () { location.href = 'https://bumpyerion.invalid/' + what; };
    return b;
  };
  btn('Go back', 'back', { background: D.accent, borderColor: D.accent, color: D.on, fontWeight: '600' }).focus();
  if (D.go) btn('Continue anyway', 'go', {});
})(__DATA__);

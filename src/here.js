// Tells when this page has drawn itself for the first time, and the colour behind it: then it may come in front.
// The page does this itself. Asking it from outside counts as a click, and a video would start.
(function () {
  if (window.top !== window || location.href === 'about:blank') return;
  var post = window.ipc.postMessage, colour = function (k) {
    var w = innerWidth, h = innerHeight, l = document.elementsFromPoint(w / 2, h / 2).concat(document.body || [], document.documentElement), c = '';
    for (var i = 0; i < l.length; i++) { var r = l[i].getBoundingClientRect(); if ((r.width * r.height > w * h * .8 || i > l.length - 3) && !/^rgba|transparent/.test(c = getComputedStyle(l[i]).backgroundColor)) break; }
    post(JSON.stringify({ k: k, c: c }));
  };
  var n = 0, wait = function () {
    if (!document.documentElement || ++n < 60 && !performance.getEntriesByType('paint').length) return setTimeout(wait, 16);
    setTimeout(colour, 15, 'here');
  };
  wait();
  // Again later: some pages turn dark once their script runs.
  addEventListener('load', function () { setTimeout(colour, 60, 'back'); setTimeout(colour, 3000, 'back'); });
})();

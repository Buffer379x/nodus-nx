// Vor dem ersten Zeichnen, damit die Seite nicht in fremden Farben aufblitzt.
(function () {
  var r = document.documentElement, g = function (k) { try { return localStorage.getItem('nodus-' + k); } catch (e) { return null; } };
  if (g('theme')) r.dataset.theme = g('theme');
  if (g('scheme')) r.dataset.scheme = g('scheme');
  if (g('row')) r.dataset.row = g('row');
  var m = g('mode') || 'dark';
  r.dataset.mode = m === 'system' ? (matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark') : m;
})();

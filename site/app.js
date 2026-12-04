(function () {
  var $ = function (id) { return document.getElementById(id); };
  var all = function (s) { return document.querySelectorAll(s); };
  var de = document.documentElement.lang === 'de';
  var base = de ? '../images/' : 'images/';
  var n = function (s) { return de ? s.replace('.', ',') : s; };
  var crop = 'barn', left = 'original', prof = 'standard';
  // Werte aus tiu-compressed-jpg 0.3.3 für docs/sample/sample-photo.jpg
  var data = {
    lossless: ['1.68 MB', 6, null, '0.00'],
    best: ['1.29 MB', 28, '89.2', '0.16'],
    standard: ['874 KB', 52, '85.4', '0.08'],
    small: ['547 KB', 70, '80.4', '0.32']
  };
  function show() {
    $('img-left').src = base + crop + (left === 'diff' ? '-standard-diff' : '-original') + '.png';
    $('img-right').src = base + crop + '-standard.png';
    $('lab-left').textContent = left === 'diff' ? (de ? 'Unterschied ×8' : 'Difference ×8') : 'Original · ' + n('1.79 MB');
    $('p-img').src = base + crop + '-' + prof + '.png';
    $('p-diff').src = base + crop + '-' + prof + '-diff.png';
    var d = data[prof];
    $('r-size').textContent = n(d[0]);
    $('r-save').textContent = d[1] + (de ? ' %' : '%');
    $('r-ssim').textContent = d[2] ? n(d[2]) : (de ? 'identisch' : 'identical');
    $('r-de').textContent = n(d[3]);
  }
  function group(attr, set) {
    all('[data-' + attr + ']').forEach(function (b) {
      b.addEventListener('click', function () {
        set(b.dataset[attr]);
        all('[data-' + attr + ']').forEach(function (o) { o.setAttribute('aria-pressed', o === b); });
        show();
      });
    });
  }
  group('crop', function (v) { crop = v; });
  group('prof', function (v) { prof = v; });
  all('input[name=left]').forEach(function (r) { r.addEventListener('change', function () { left = r.value; show(); }); });
  $('split').addEventListener('input', function () { $('loupe').style.setProperty('--x', this.value + '%'); });

  var ua = navigator.userAgent, os = /Mac/.test(ua) ? 'mac' : /Windows/.test(ua) ? 'win' : /Linux/.test(ua) ? 'linux' : '';
  var li = os && document.querySelector('#files [data-os=' + os + ']');
  if (li) li.classList.add('mine');

  function openHash() { var d = $(location.hash.slice(1)); if (d && d.tagName === 'DETAILS') d.open = true; }
  window.addEventListener('hashchange', openHash); openHash();

  var more = document.querySelector('.more');
  document.addEventListener('click', function (e) { if (!more.contains(e.target)) more.open = false; });
  document.addEventListener('keydown', function (e) { if (e.key === 'Escape') more.open = false; });
})();

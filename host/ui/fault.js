// What the log is told of how the page does, and the player if it cannot be drawn. It has to run in browsers in which app.js does not, so it is
// written as in 2015 and comes before it.
(function () {
  // The oldest in which every page was looked at.
  var NEEDS = 84, by = /Chrome\/([\d.]+)/.exec(navigator.userAgent), now = by ? parseInt(by[1], 10) : 0, told = 0, had = {}, slow = 0;
  function tell(m) { try { window.chrome.webview.postMessage(m); } catch (e) { } }
  tell({ do: 'drawn', by: by ? by[1] : '' });
  // Each mistake once: one that comes with every picture would fill the log.
  function note(what) { what = String(what).slice(0, 400); if (had[what] || told >= 20) return; had[what] = true; told++; tell({ do: 'fault', text: what }); }
  function file(from) { return String(from || '').split('/').pop(); }
  function fault(what) {
    note(what);
    var view = document.getElementById('view');
    if (!view || view.firstChild) return;
    var old = now && now < NEEDS, box = document.createElement('div'), head = document.createElement('h2'), line = document.createElement('p');
    head.textContent = old ? '系统网页组件太旧' : '页面打不开';
    line.textContent = old ? '现在是 ' + now + ' 版，在应用商店把「Android System WebView」更新到 ' + NEEDS + ' 版以上' : 'QQ 群 1134761752';
    box.style.cssText = 'margin:auto;padding:24px;text-align:center;font-size:16px;line-height:1.8';
    box.appendChild(head); box.appendChild(line); view.appendChild(box);
  }
  window.addEventListener('error', function (e) {
    if (e.message) return fault(e.message + ' ' + file(e.filename) + ':' + e.lineno + ':' + e.colno);
    // A file of the page itself; pictures are missing now and then.
    var t = e.target || {};
    if (t.tagName === 'SCRIPT') fault('not loaded: ' + file(t.src)); else if (t.tagName === 'LINK') note('not loaded: ' + file(t.href));
  }, true);
  document.addEventListener('securitypolicyviolation', function (e) { note('not allowed by ' + e.violatedDirective + ': ' + String(e.blockedURI).slice(0, 80) + ' ' + file(e.sourceFile) + ':' + e.lineNumber); });
  window.addEventListener('unhandledrejection', function (e) { fault(e.reason && e.reason.stack || e.reason); });
  // When there is something to see first.
  var view = document.getElementById('view'), first = new MutationObserver(function () { if (!view.firstChild) return; first.disconnect(); tell({ do: 'shown', ms: Math.round(performance.now()) }); });
  first.observe(view, { childList: true });
  // What he waited for after a press, and what held the page up: at most one a second. Not every browser can tell.
  function late(type, least) {
    return function (all) {
      all.getEntries().forEach(function (e) {
        var ms = Math.round(e.duration), at = performance.now();
        if (ms < least || type === 'event' && e.name !== 'click' && e.name !== 'keydown' || at < slow + 1000) return;
        slow = at;
        tell({ do: 'slow', what: type === 'event' ? e.name : 'page', ms: ms });
      });
    };
  }
  try { new PerformanceObserver(late('event', 300)).observe({ type: 'event', durationThreshold: 300 }); } catch (e) { }
  try { new PerformanceObserver(late('longtask', 1000)).observe({ type: 'longtask', buffered: true }); } catch (e) { }
})();

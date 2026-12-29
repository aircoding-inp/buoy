// What the player and the log are told if the page cannot be drawn. It has to run in browsers in which app.js does not, so it is
// written as in 2015 and comes before it.
(function () {
  // The oldest in which every page was looked at.
  var NEEDS = 84, by = /Chrome\/([\d.]+)/.exec(navigator.userAgent), now = by ? parseInt(by[1], 10) : 0, told = 0;
  function tell(m) { try { window.chrome.webview.postMessage(m); } catch (e) { } }
  tell({ do: 'drawn', by: by ? by[1] : '' });
  function fault(what) {
    if (told++ < 5) tell({ do: 'fault', text: String(what).slice(0, 400) });
    var view = document.getElementById('view');
    if (!view || view.firstChild) return;
    var old = now && now < NEEDS, box = document.createElement('div'), head = document.createElement('h2'), line = document.createElement('p');
    head.textContent = old ? '系统网页组件太旧' : '页面打不开';
    line.textContent = old ? '现在是 ' + now + ' 版，在应用商店把「Android System WebView」更新到 ' + NEEDS + ' 版以上' : 'QQ 群 1134761752';
    box.style.cssText = 'margin:auto;padding:24px;text-align:center;color:#e8eef2;font-size:16px;line-height:1.8';
    box.appendChild(head); box.appendChild(line); view.appendChild(box);
  }
  window.addEventListener('error', function (e) { if (e.message) fault(e.message + ' ' + String(e.filename || '').split('/').pop() + ':' + e.lineno + ':' + e.colno); });
  window.addEventListener('unhandledrejection', function (e) { fault(e.reason && e.reason.stack || e.reason); });
})();

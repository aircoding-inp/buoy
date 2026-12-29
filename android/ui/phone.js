// The page speaks to a window on a PC; here Android stands in its place.
window.chrome = { webview: {
  postMessage: m => buoy.says(JSON.stringify(m)),
  addEventListener: (_, hears) => { window.news = data => hears({ data }); buoy.ready(); },
} };
// Whether this browser knows the space between things in a row.
(() => {
  const row = document.createElement('div'); row.style.cssText = 'display:flex;flex-direction:column;row-gap:1px;position:absolute';
  row.append(document.createElement('i'), document.createElement('i')); document.documentElement.append(row);
  document.documentElement.classList.toggle('close', row.scrollHeight !== 1); row.remove();
})();

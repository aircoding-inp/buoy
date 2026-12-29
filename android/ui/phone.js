// The page speaks to a window on a PC; here Android stands in its place.
window.chrome = { webview: {
  postMessage: m => buoy.says(JSON.stringify(m)),
  addEventListener: (_, hears) => { window.news = data => hears({ data }); buoy.ready(); },
} };

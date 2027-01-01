// What is pressed in a game: a keyboard, or a controller, that lies before the game's art and catches its light. The board is painted once
// for each way it can lie; what does something stands up out of it as a button of its own. What has no place on the board lies before it.
import { $, $$, M, S, art, awake, calm, dress, esc, oneof, tell } from './base.js';
import { set, stage } from './nav.js';
import { said } from './pad.js';
import { above, hull, path } from './space.js';

/** Those of the program itself. */
const OWN = { note: '标记问题', walk: '录制路线', mark: '放标记', near: '实景提示', shot: '截图' };
const HOLDS = [['ctrlKey', 'Ctrl'], ['altKey', 'Alt'], ['shiftKey', 'Shift']];
/** As keys.rs names them. */
const CODES = { Backquote: '`', Minus: '-', Equal: '=', BracketLeft: '[', BracketRight: ']', Backslash: '\\', Semicolon: ';', Quote: "'", Comma: ',', Period: '.', Slash: '/', ArrowLeft: 'Left', ArrowUp: 'Up', ArrowRight: 'Right', ArrowDown: 'Down', NumpadEnter: 'Enter' };
const SAME = ['Space', 'Tab', 'CapsLock', 'Enter', 'Backspace', 'Pause', 'ScrollLock', 'PageUp', 'PageDown', 'End', 'Home', 'Insert', 'Delete'], MOUSE = ['MouseLeft', 'MouseMiddle', 'MouseRight', 'Mouse4', 'Mouse5'];
const NEVER = ['Alt+F4', 'Alt+Tab', 'Alt+Shift+Tab', 'Ctrl+Alt+Delete'], DEAD = ['Esc', 'Win', 'Fn', 'Menu', 'Ctrl', 'Alt', 'Shift'];
/** `asks`: the action that waits for its new press; `sure`: one that somebody else has, until he says that they change.*/
let root, asks = '', sure = null, side = 'keys', wrong = 0;
const key_ = k => `${k.plugin}/${k.id}`;
/** Whose it is, and its id there, which may have a part in it. */
const split = key => [key.slice(0, key.indexOf('/')), key.slice(key.indexOf('/') + 1)];
const title = k => k.name || OWN[k.id] || k.id;
/** On the pages of a plugin only its own, and those of the program itself (`note` is one). */
const plugins = () => { const l = M.keys?.plugins || [], own = all().find(k => k.id === 'note')?.plugin; return l.filter(p => p.id === S.plugin || p.id === own); }, all = () => M.keys?.all || [], one = key => all().find(k => key_(k) === key);

/* ---- the boards: every key, where it lies and how large it is, in keys ---- */
const line = (y, x, l) => l.split(' ').flatMap(k => { const [, id, w] = /^(.+?)(?::([\d.]+))?$/.exec(k); if (id === '_') { x += +w; return []; } const o = { id: id.replace(/^(\D{3,})2$/, '$1'), x, y, w: +w || 1, h: 1 }; x += o.w; return [o]; });
const WHOLE = [...line(0, 0, 'Esc _:1 F1 F2 F3 F4 _:.5 F5 F6 F7 F8 _:.5 F9 F10 F11 F12'), ...line(1.25, 0, '` 1 2 3 4 5 6 7 8 9 0 - = Backspace:2'), ...line(2.25, 0, 'Tab:1.5 Q W E R T Y U I O P [ ] \\:1.5'), ...line(3.25, 0, "CapsLock:1.75 A S D F G H J K L ; ' Enter:2.25"), ...line(4.25, 0, 'Shift:2.25 Z X C V B N M , . / Shift2:2.75'), ...line(5.25, 0, 'Ctrl:1.25 Win Alt:1.75 Space:6 Alt2:1.25 Fn:1.25 Menu:1.25 Ctrl2:1.25')];
/** In a narrow window its two halves lie one before the other. */
const LEFT = [...line(0, 0, '` 1 2 3 4 5'), ...line(1, 0, 'Tab:1.5 Q W E R T'), ...line(2, 0, 'CapsLock:1.75 A S D F G'), ...line(3, 0, 'Shift:2.25 Z X C V B'), ...line(4, 0, 'Ctrl:1.25 Win Alt:1.75 Space:3.25')];
const RIGHT = [...line(0, .5, '6 7 8 9 0 - ='), ...line(1, 0, 'Y U I O P [ ]'), ...line(2, .25, "H J K L ; ' Enter:1.75"), ...line(3, -.25, 'N M , . / Shift2:2.75'), ...line(4, -.25, 'Space:2.75 Alt2:1.25 Fn:1.25 Ctrl2:1.25')];
const SAY = { Space: '', Win: '', Menu: '', Backspace: '←', CapsLock: 'Caps' };
/** The controller: each button by its number in keys.rs, round ones by their middle. */
const disc = (b, x, y, r = .64) => ({ id: `b${b}`, x: x - r, y: y - r, w: 2 * r, h: 2 * r, round: true }), HALF = [[1.9, -2.4], [3.1, -2.78], [4.6, -2.84], [5.75, -2.2], [6.35, -.7], [6.75, 1.3], [6.95, 3.3], [6.6, 4.8], [5.6, 5.1], [4.75, 4.2], [4.05, 3.05], [3.1, 2.62], [1.6, 2.6]];
const DISCS = [disc(3, 3.95, -1.68), disc(2, 2.8, -.55), disc(1, 5.1, -.55), disc(0, 3.95, .58), disc(12, -3.95, -1.68), disc(14, -5.1, -.55), disc(15, -2.8, -.55), disc(13, -3.95, .58), disc(10, -1.65, 1.45, .74), disc(11, 1.65, 1.45, .74), disc(8, -.92, -1.12, .5), disc(9, .92, -1.12, .5)];
const BACK = [[4, -5.35, -4.42, 2.6, 1.5, -.42], [5, 2.75, -4.42, 2.6, 1.5, -.42], [6, -4.95, -5.95, 2.1, 1.4, -.7], [7, 2.85, -5.95, 2.1, 1.4, -.7]].map(([b, x, y, w, h, z]) => ({ id: `b${b}`, x, y, w, h, z }));
/** How high the caps are, and those that do something. */
const LOW = .2, HIGH = .46;
/** Signs that no font has as heavy as its letters. */
const THIN = /[○□△⧉]/g;
const name = id => id[0] === 'b' && id.length > 1 ? said(1 << id.slice(1)) : SAY[id] ?? id;

/* ---- how they lie ---- */
/** A board turned to the left by `a`, seen by someone who looks down on it: `s` pixels for a key at `c`, which is seen at `o`, `d` keys away. */
function eye({ a, t, s, d, c, o }) {
  const ca = Math.cos(a * Math.PI / 180), sa = Math.sin(a * Math.PI / 180), cam = above({ c: [0, 0], o, s, t, d: d * s }), far = (x, y) => (y - c[1]) * ca - (x - c[0]) * sa;
  return { see: (x, y, z = 0) => cam.see((x - c[0]) * ca + (y - c[1]) * sa, far(x, y), z * s), far };
}
const round = (x, y, w, h, r) => { const l = []; for (const [cx, cy, from] of [[x + w - r, y + r, -90], [x + w - r, y + h - r, 0], [x + r, y + h - r, 90], [x + r, y + r, 180]]) for (let i = 0; i <= 8; i++) { const a = (from + i * 11.25) * Math.PI / 180; l.push([cx + r * Math.cos(a), cy + r * Math.sin(a)]); } return l; };
/** What is seen of a cap: its top, the outline of the whole, and the box of the top on the board. */
const inner = k => k.round ? [k.x + .06, k.y + .06, k.w - .12, k.h - .12] : [k.x + .07, k.y + .04, k.w - .14, k.h - .15];
const foot = (e, k, z, by, r = .14) => round(k.x + by, k.y + by, k.w - 2 * by, k.h - 2 * by, k.round ? k.w / 2 - .02 - by : Math.max(.02, r)).map(p => e.see(...p, z + (k.z || 0)));
const lid = (e, k, z) => { const [x, y, w, h] = inner(k); return round(x, y, w, h, k.round ? w / 2 : .15).map(p => e.see(...p, z + (k.z || 0))); };
/** A closed line through points, without corners. */
const smooth = l => l.flatMap((p, i) => { const n = l.length, [a, c, d] = [l[(i + n - 1) % n], l[(i + 1) % n], l[(i + 2) % n]]; return [0, .125, .25, .375, .5, .625, .75, .875].map(t => [0, 1].map(j => .5 * (2 * p[j] + (c[j] - a[j]) * t + (2 * a[j] - 5 * p[j] + 4 * c[j] - d[j]) * t * t + (3 * p[j] - a[j] - 3 * c[j] + d[j]) * t ** 3))); });
/** The boards of this window. `more`: what has no place on them needs one before them. */
function lie(more) {
  const { W, H, tall } = S, on = side === 'pad', x = (W - 1216) * .4, y = (H - 760) * .5;
  if (!tall && !on) return [{ keys: WHOLE, cam: more ? { a: -6.5, t: 33, s: 82, d: 24, c: [6.4, 3.4], o: [738 + x, 412 + y] } : { a: -8, t: 33, s: 85, d: 22, c: [6.4, 3.4], o: [748 + x, 447 + y] } }];
  if (!tall) { const cam = { a: -7, t: 36, s: more > 6 ? 64 : 70, d: 17, c: [0, .6], o: [698 + x, (more > 6 ? 392 : 440) + y] }; return [{ keys: BACK, cam, loose: true }, { keys: DISCS, cam, body: smooth([...HALF, [0, 2.6], ...HALF.map(([x, y]) => [-x, y]).reverse(), [0, -2.35]]) }]; }
  const low = H - (more ? 88 : 16), top = Math.max(152, low - 600), mid = (low - top) / 2, s = Math.min(67, Math.max(56, mid / 4.3));
  if (!on) return [LEFT, RIGHT].map((keys, i) => ({ keys, cam: { a: -7, t: 33, s, d: 24, c: [i ? 2.42 : 4.35, 2.5], o: [200, top + mid * (i + .46)] } }));
  return [-1, 1].flatMap((d, i) => { const cam = { a: -7, t: 34, s: Math.min(56, Math.max(46, mid / 5.4)), d: 16, c: [3.75 * d, -.2], o: [200, top + 12 + mid * (i + .52)] }, mine = k => (k.x + k.w / 2) * d > 0; return [{ keys: BACK.filter(mine), cam, loose: true }, { keys: DISCS.filter(mine), cam, half: d, body: smooth([[.35 * d, 2.3], [.3 * d, 0], [.35 * d, -2.1], [.9 * d, -2.4], ...HALF.map(([x, y]) => [x * d, y]), [.85 * d, 2.6]]) }]; });
}

/* ---- the board, painted once ---- */
const mix = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t), rgb = (c, a = 1) => `rgba(${c.map(Math.round).join(',')},${a})`, WHITE = [255, 255, 255];
/** The colours of the game, as three numbers each. */
const paints = () => { const c = {}; for (const [, n, v] of dress(S.game).matchAll(/--(\w+):([^;]+)/g)) c[n] = (v.match(/\d+/g) || []).map(Number); return c; };
/** Where the art lies: as large as its part of the window wants it, with what counts in it above the board. It begins where the mask of .ring still hides it, so that dark art has no edge. */
function scene(p) {
  const { W, H, tall } = S, [low, from] = tall ? [H * .46, 0] : [H * (side === 'pad' ? .82 : .67), W * .19], w = Math.max(W * (tall ? 1.7 : 1.1), low * (tall || side !== 'pad' ? 1.18 : 1.04) * p.wide), h = w / p.wide, fit = (v, a, b) => Math.min(b, Math.max(a, v));
  return [fit(W * (tall ? .56 : .67) - p.x * w, W - w, from), fit((tall ? 168 : H * .16) - p.y * h, low - h, 0), w];
}
/** Of each way to lie one board, and the paler one that is seen while he is asked. */
let board = null, light = null, asked = '';
/** The keys of all boards as they lie, and what of each can be hit. */
const laid = more => { const l = lie(more).map(o => ({ ...o, eye: eye(o.cam) })); return { all: l, caps: l.flatMap(o => o.keys.map(k => ({ k, e: o.eye, hit: lid(o.eye, k, LOW) }))) }; };
function paint(b, pale, k) {
  const c = paints(), { W, H } = S, e = document.createElement('canvas'), g = e.getContext('2d'); e.width = W * k; e.height = H * k; g.scale(k, k);
  const { pa, mid, deep, in: ink } = c, free = pale ? mix(pa, WHITE, .55) : mix(pa, mix(mid, pa, .3), .22), wall = mix(pa, mid, pale ? .34 : .5), well = pale ? mix(pa, mid, .5) : mix(mid, deep, .22);
  const fill = (l, color, line, w = 1) => { const p = new Path2D(l); if (color) { g.fillStyle = color; g.fill(p); } if (line) { g.strokeStyle = line; g.lineWidth = w; g.stroke(p); } };
  const down = (y0, y1, ...l) => { const s = g.createLinearGradient(0, y0, 0, y1); for (const [at, color] of l) s.addColorStop(at, color); return s; }, span = l => [Math.min(...l.map(p => p[1])), Math.max(...l.map(p => p[1]))];
  const cast = l => { if (pale) return; g.save(); g.filter = `blur(${24 * k}px)`; fill(path(l.map(([x, y]) => [x - 8, y + 34])), rgb(mix(deep, mid, .55), .5)); g.restore(); };
  // The art as the board mirrors it: upside down, small, and blurred while it is made large again.
  const p = art(S.game), glass = light && p && (() => {
    const [x, y, w] = scene(p), h = w / p.wide, q = 1 / 5, s = document.createElement('canvas'), t = s.getContext('2d'), m = S.tall ? 250 : H * .41; s.width = W * q; s.height = H * q; t.scale(q, q);
    for (let i = -1; i < 2; i++) for (const up of [-1, 1]) { t.save(); t.translate(x + i * (w - 1) + (i ? w : 0), 2 * m - y + (up < 0 ? 0 : -1)); t.scale(i ? -1 : 1, up); t.drawImage(light, 0, 0, w, h); t.restore(); }
    return s;
  })();
  for (const o of b) {
    const { see } = o.eye, box = (by, z, r) => { const x0 = Math.min(...o.keys.map(k => k.x)) - by, y0 = Math.min(...o.keys.map(k => k.y)) - by, x1 = Math.max(...o.keys.map(k => k.x + k.w)) + by, y1 = Math.max(...o.keys.map(k => k.y + k.h)) + by; return round(x0, y0, x1 - x0, y1 - y0, r).map(p => see(...p, z)); }, lit = [];
    if (o.body) {
      cast(o.body.map(p => see(...p, -1))); const n = o.body.length, [mx, my] = [0, 1].map(j => o.body.reduce((v, p) => v + p[j], 0) / n), N = 28;
      for (let i = 0; i <= N; i++) { const t = i / N, q = 1 - .03 * (1 - Math.sqrt(1 - t ** 3 * .98)); fill(path(o.body.map(([x, y]) => see(mx + (x - mx) * q, my + (y - my) * q, -.85 + .85 * t))), rgb(mix(mix(pa, mid, .75), mix(pa, WHITE, .8), t ** 1.4))); }
      const skin = o.body.map(([x, y]) => see(x * .97, y * .97)); fill(path(skin), down(...span(skin), [0, rgb(WHITE, .9)], [1, rgb(WHITE, .2)])); lit.push(path(skin));
      const ring = (x, y, r) => path(Array.from({ length: 48 }, (_, i) => see(x + r * Math.cos(i * Math.PI / 24), y + r * Math.sin(i * Math.PI / 24)))), line = pale ? rgb(WHITE, .7) : '#fff';
      for (const d of [-1, 1]) if (!o.half || o.half === d) { fill(ring(3.95 * d, -.55, 1.88), rgb(mix(pa, mid, .26)), line, 2); fill(ring(1.65 * d, 1.45, .96), rgb(mix(pa, mid, pale ? .4 : .55)), line, 2); fill(ring(.92 * d, -1.12, .62), rgb(mix(pa, mid, .3)), line, 1.5); }
    } else if (!o.loose) {
      cast(box(.26, -.9, .5)); const rim = hull([...box(.26, -.36, .4), ...box(.26, .1, .4)]);
      fill(path(rim), rgb(mix(pa, mid, .5))); fill(path(rim), down(...span(rim), [.45, rgb(WHITE, .25)], [1, 'rgba(0,16,48,.13)'])); fill(path(box(.26, .1, .4)), rgb(mix(pa, WHITE, .75)), '#fff', 1.5);
      g.lineJoin = 'round'; fill(o.keys.map(k => path(round(k.x - .02, k.y - .02, k.w + .04, k.h + .04, .04).map(p => see(...p, .1)))).join(''), rgb(well), rgb(well), 7);
    }
    const caps = [...o.keys].sort((a, b) => o.eye.far(a.x + a.w / 2, a.y + a.h) - o.eye.far(b.x + b.w / 2, b.y + b.h)).map(k => { const top = lid(o.eye, k, LOW); return { k, top, whole: path(hull([...foot(o.eye, k, 0, .03, .12), ...top])) }; });
    if (o.loose && !pale) { g.save(); g.filter = `blur(${7 * k}px)`; for (const q of caps) fill(q.whole, rgb(mix(deep, mid, .3), .3)); g.restore(); }
    for (const q of caps) { fill(q.whole, rgb(wall)); fill(path(q.top), rgb(free)); if (!o.loose) lit.push(q.whole); }
    if (glass && lit.length) { g.save(); const at = new Path2D(); for (const l of lit) at.addPath(new Path2D(l)); g.clip(at); g.globalAlpha = pale ? .1 : .32; g.filter = `blur(${5 * k}px) saturate(1.2) brightness(1.22)`; g.drawImage(glass, 0, 0, W, H); g.restore(); }
    for (const { k: q, top } of caps) {
      fill(path(top), down(...span(top), [0, rgb(WHITE, .5)], [.55, rgb(WHITE, 0)]), rgb(WHITE, .62), 1); const word = name(q.id); if (!word) continue;
      // What stands on it lies on it: as the board leans right there.
      const [x, y, w, h] = inner(q), z = LOW + (q.z || 0), at = q.round ? [x + w / 2, y + h / 2] : [x + .1, y + .1], n = see(...at, z), u = see(at[0] + .01, at[1], z), v = see(at[0], at[1] + .01, z);
      g.save(); g.transform(u[0] - n[0], u[1] - n[1], v[0] - n[0], v[1] - n[1], n[0], n[1]); g.font = `700 ${q.round ? q.w > 1.1 ? 28 : 25 : q.z ? 30 : 21}px "Noto Sans SC","Microsoft YaHei UI",sans-serif`; g.textAlign = q.round ? 'center' : 'left'; g.textBaseline = q.round ? 'middle' : 'top'; g.fillStyle = g.strokeStyle = rgb(ink); g.fillText(word, 0, q.round ? 2 : 0); if (word.search(THIN) >= 0) { g.lineWidth = 2; g.strokeText(word, 0, q.round ? 2 : 0); } g.restore();
    }
  }
  return e;
}
/** Lays the boards of this window under the caps, painted anew only where something of them is another. */
function under(more) {
  const p = art(S.game), k = (+$('#win').style.zoom || 1) * Math.min(devicePixelRatio || 1, 2), as = [side, more > 6 ? 2 : +!!more, S.W, S.H, k, dress(S.game), p?.url, M.keys?.pad].join();
  if (board?.as !== as) board = { as, k, ...laid(more) };
  if (asked !== (p?.url || '')) { light = null; asked = p?.url || ''; if (p) { const i = new Image(); i.onload = () => { if (asked !== p.url) return; light = i; if (root?.isConnected) update(); }; i.src = p.url.slice(5, -2); } }
  if (board.lit !== light || !board.plain) { board.lit = light; board.plain = paint(board.all, false, k); board.pale = null; }
  const c = paints(), { pa, mid, go, in: ink } = c, warm = go[0] > go[1] && go[1] > go[2];
  for (const [n, v] of Object.entries({ milk: mix(pa, mid, .3), gold: warm ? mix(go, [186, 98, 0], .42) : mix(go, ink, .3), ink: mix(ink, WHITE, .22), sunk: mix(pa, mid, .55), low: mix(pa, mid, .34) })) root.style.setProperty(`--k-${n}`, rgb(v));
  const put = (e, at) => { if (at.firstChild !== e) { at.textContent = ''; at.append(e); } };
  put(board.plain, $('.k-board', root));
  clearTimeout(under.late); const pale = () => { if (!board.pale) board.pale = paint(board.all, true, k); put(board.pale, $('.k-pale', root)); }; if (asks || sure) pale(); else under.late = setTimeout(() => { if (root?.isConnected) pale(); }, 700);
}

/* ---- what stands up ---- */
/** What is held with it, and the key itself, as the ids of the boards. */
const parts = k => side === 'pad' ? Array.from({ length: 16 }, (_, i) => (i + 4) % 16).filter(b => k.buttons >> b & 1).map(b => `b${b}`) : k.press ? k.press.split('+') : [];
const pressed = k => side === 'pad' ? k.buttons : k.press;
const pen = document.createElement('canvas').getContext('2d'), wide = t => { pen.font = '900 100px "Noto Sans SC","Microsoft YaHei UI",sans-serif'; return pen.measureText(t).width / 100; };
/** One that is too long even so: the first line takes what fits, at a gap if there is one, and the second one ends where it must. */
function full(t, w) { let i = 1; while (i < t.length && wide(t.slice(0, i + 1)) <= w) i++; const gap = t.lastIndexOf(' ', i); if (gap > 1) i = gap; return [t.slice(0, i).trim(), t.slice(i).trim()].filter(Boolean); }
/** A name on one line or two, as large as fits into `w` and `h`. */
function words(t, w, h, most, least) {
  const line = Math.min(most, w / wide(t)); if (line >= Math.max(least, most * .92) || t.length < 2) return [[t], Math.max(line, least)];
  let best = null; for (let i = 1; i < t.length; i++) { const two = [t.slice(0, i).trim(), t.slice(i).trim()], broken = /\w\w/.test(t.slice(i - 1, i + 1)) ? 1.6 : 1, n = Math.max(...two.map(wide)) * broken; if (!best || n < best.n) best = { n, two }; }
  const px = Math.min(most, w / Math.max(...best.two.map(wide)), h / 2.16); return px <= line && line >= least ? [[t], line] : Math.max(...best.two.map(wide)) * least <= w ? [best.two, Math.max(least, px)] : [full(t, w / least), least];
}
/** What each cap is and where: on its key, if that is seen, free, and pressed with one other at most; else before the board. */
function seats(all_ = board.caps) {
  const on = side === 'pad', own = new Set(plugins().map(p => p.id)), mine = k => own.has(k.plugin), times = new Map(), list = all().map(k => ({ k, ids: parts(k) })), count = l => l.filter(o => mine(o.k)).forEach(o => { const h = o.ids.slice(0, -1).join('+'); if (o.ids.length) times.set(h, (times.get(h) || 0) + 1); });
  count(list); const alone = times.get('') || 0; times.delete(''); const [held, n] = [...times].sort((a, b) => b[1] - a[1])[0] || ['', 0], hold = n >= Math.min(alone, 3) ? held : '';
  const rank = o => (mine(o.k) ? 0 : 4) + (hold && o.ids.slice(0, -1).join('+') === hold ? 0 : 1), taken = new Set(), caps = [], tray = [];
  const place = id => all_.find(c => c.k.id === id && !taken.has(c.k) && lid(c.e, c.k, HIGH).every(([x, y]) => x > 4 && x < S.W - 4 && y < S.H - 4));
  for (const id of hold ? hold.split('+') : []) { const at = place(id); if (at) taken.add(at.k); (at ? caps : tray).push({ key: `!${id}`, hold: true, at, id }); }
  if ((asks || sure) && !on) { const at = place('Esc'); if (at) { taken.add(at.k); caps.push({ key: '!Esc', leave: true, at, id: 'Esc' }); } }
  for (const { k, ids } of list.map((o, i) => ({ ...o, i, r: rank(o) })).sort((a, b) => a.r - b.r || a.i - b.i)) {
    const id = ids[ids.length - 1], with_ = ids.slice(0, -1), so = with_.join('+') === hold, at = id && (so || with_.length < 2) && place(id), o = { key: key_(k), k, id, at, with: so ? [] : with_, so: so && !!hold, alone: !!hold && !with_.length, dim: !mine(k) };
    if (at) { taken.add(at.k); caps.push(o); } else if (!o.dim || o.key === asks) tray.push({ ...o, with: with_ });
  }
  // First what has a key, then what waits for one.
  return { caps, tray: [...tray.filter(o => o.id), ...tray.filter(o => !o.id)] };
}
const kind = o => sure && (o.key === sure.key || o.key === sure.has) ? 'ink' : o.key === asks || o.hold && !asks && !sure ? 'gold' : o.dim && !asks && !sure ? 'sunk' : 'milk';
/** One cap as a picture of its own, its words beside each other as they lie, and yet level enough to be read. */
function cap(e, k, z, o, least) {
  const top = lid(e, k, z), whole = hull([...foot(e, k, k.off ? 0 : LOW * .2, .03), ...top]), xs = whole.map(p => p[0]), ys = whole.map(p => p[1]), x0 = Math.min(...xs) - 3, y0 = Math.min(...ys) - 3, w = Math.max(...xs) - x0 + 3, h = Math.max(...ys) - y0 + 3, off = l => path(l.map(([x, y]) => [x - x0, y - y0]));
  const [x, y, a, b] = inner(k), see = (u, v) => e.see(x + a * u, y + b * v, z + (k.z || 0)), tl = see(0, 0), tr = see(1, 0), bl = see(0, 1), br = see(1, 1), lean = Math.atan2(tr[1] - tl[1], tr[0] - tl[0]), low = Math.atan2(br[1] - bl[1], br[0] - bl[0]), long = Math.hypot(br[0] - bl[0], br[1] - bl[1]), deep = Math.abs((bl[1] - tl[1] + br[1] - tr[1]) / 2), edge = (tl[0] - bl[0]) / deep, put = (x, y, r, px) => `left:${(x - x0).toFixed(1)}px;top:${(y - y0).toFixed(1)}px;font-size:${px.toFixed(1)}px;transform:rotate(${r.toFixed(3)}rad)`;
  const svg = `<svg width="${w.toFixed(1)}" height="${h.toFixed(1)}"><path class="sd" d="${off(whole)}"/><path class="sh" d="${off(whole)}"/><path class="tp" d="${off(top)}"/><path class="gl" d="${off(top)}"/></svg>`, pre = o.with?.length ? `<i>${o.with.map(id => esc(name(id))).join(' ')}</i>` : '';
  let text;
  if (o.hold) { const px = Math.min(deep * .66, (long - 20) / wide(name(o.id))); text = `<small style="${put(tl[0] + 8, tl[1] + deep * .06, lean, Math.max(least, 13))}">按住</small><b class="lg" style="${put(bl[0] + 9 + px * edge, bl[1] - px * 1.06, low, px)}">${esc(name(o.id))}</b>`; }
  else if (k.round) { const mx = (tl[0] + br[0]) / 2, my = (tl[1] + br[1]) / 2, [l, px] = words(title(o.k), long * .86, deep * .56, 15.5, least); text = `<span class="mid" style="${put(mx, my, (lean + low) / 2, px)}"><s><b style="font-size:${Math.min(20, deep * (l.length > 1 ? .26 : .32)).toFixed(1)}px">${pre}${esc(name(o.id)).replace(THIN, '<q>$&</q>')}</b>${l.map(t => `<u>${esc(t)}</u>`).join('')}</s></span>`; }
  else {
    const word = o.leave ? '取消' : title(o.k), px0 = Math.min(20, deep * .36), id = o.off ?? name(o.id), bare = o.off === '', thin = wide(id) * 15 + 12;
    let [l, px] = words(word, long - 5, deep - px0 - 7, 15.5, least);
    // Where two lines leave no room above them the key stands beside the first.
    const beside = !bare && l.length > 1 && deep < l.length * px * 1.08 + 14; if (beside) [l, px] = words(word, long - thin, deep - 6, 15.5, least);
    const bad = o.k?.taken && side === 'keys', left = long - 9 - (pre ? wide(o.with.map(name).join(' ')) * least + 4 : 0), more = (bad || o.alone && !k.off) && left > (wide(id) + 2.85) * least + 4 ? bad ? '<em class="bad">被占用</em>' : '<em>单独按</em>' : '',
      first = Math.max(12, Math.min(px0, (left - (more ? 2.85 * least + 4 : 4)) / Math.max(.6, wide(id)), l.length > 1 ? deep - l.length * px * 1.08 - 5 : 99)), up = l.length > 1 ? .02 : .07, room = long - (beside ? thin : 5), run = Math.max(...l.map(wide)) * px - .5;
    text = `${bare ? '' : beside ? `<b style="${put(tr[0] - thin + 4, tr[1] - 1, lean, 15)}">${esc(id)}</b>` : `<b style="${put(tl[0] + (more ? 4 : 8), tl[1] + deep * up + (l.length > 1 ? 0 : (px0 - first) * .6), lean, first)}"${bad && !more ? ' class="bad"' : ''}>${pre}${esc(id || '空格').replace(THIN, '<q>$&</q>')}${more}</b>`}<span style="${put(bl[0] + 4 + Math.max(0, l.length * px * .8 * edge), bare ? (tl[1] + bl[1]) / 2 - l.length * px * .54 : bl[1] - l.length * px * 1.06 - deep * (l.length > 1 ? .05 : .07), low, px)};width:${Math.ceil(run <= room ? Math.max(room, run + 3) : room)}px${bare ? ';text-align:center' : ''}">${l.map(t => `<u>${esc(t)}</u>`).join('')}</span>`;
  }
  return { x0, y0, w, h, html: svg + text, top, whole };
}
/** Sets one of them, new or as it was, and lets it go from where it was to where it is now. */
const made = new Map();
function stand(at, o, c, z, i) {
  let e = made.get(o.key); const new_ = !e || e.parentNode !== at;
  if (new_) { e?.remove(); e = document.createElement('button'); made.set(o.key, e); at.append(e); }
  const cls = `k-cap ${kind(o)}${o.key === asks ? ' on' : ''}`, say = o.hold ? `按住 ${name(o.id)}` : o.leave ? '取消' : `${title(o.k)} ${side === 'pad' ? said(o.k.buttons) : o.k.text}`.trim();
  if (e.className !== cls) e.className = cls; Object.assign(e.dataset, o.hold ? { act: 'hold' } : o.leave ? { act: 'leave' } : { act: 'ask', key: o.key });
  if (e.was !== c.html) e.innerHTML = e.was = c.html; e.title = o.k?.taken && side === 'keys' ? `${say}，其他程序在用` : say; e.setAttribute('aria-label', say);
  const old = e.at; e.at = [c.x0, c.y0]; e.style.cssText = `left:${c.x0.toFixed(1)}px;top:${c.y0.toFixed(1)}px;width:${c.w.toFixed(1)}px;height:${c.h.toFixed(1)}px;z-index:${z}`;
  if (calm.matches) return; const by = old && !new_ ? [old[0] - c.x0, old[1] - c.y0] : null;
  if (by && Math.hypot(...by) > 1) e.animate([{ transform: `translate(${by[0]}px,${by[1]}px)`, zIndex: 99 }, { transform: 'none', zIndex: 99 }], { duration: Math.hypot(...by) > 30 ? 460 : 160, easing: 'cubic-bezier(.2,.9,.25,1)' });
  else if (new_ && fresh) e.animate([{ transform: 'translateY(16px)' }, { transform: 'translateY(-4px)', offset: .7 }, { transform: 'none' }], { duration: 380, delay: 60 + i * 16, easing: 'cubic-bezier(.2,.8,.3,1)', fill: 'backwards' });
}
let fresh = true;
/** The light under what goes with the key that is held, and the shadow of the rest. */
function glow(l) {
  const at = $('.k-glow', root), k = board.k, c = paints(), as = [board.as, asks, !!sure, ...l.map(q => q.o.key + q.type + q.o.so)].join(); if (at.was === as) return; at.was = as;
  let e = at.firstChild; if (!e) at.append(e = document.createElement('canvas')); e.width = S.W * k; e.height = S.H * k; const g = e.getContext('2d'); g.scale(k, k);
  const put = (l, color, a, blur) => { g.filter = `blur(${blur * k}px)`; g.fillStyle = rgb(color, a); g.fill(new Path2D(path(l))); }, base = q => q.at.k.z ? 0 : LOW;
  for (const { o, type, e, k: q } of l) {
    if (type === 'gold') put(foot(e, q, .05, -.17, .26), c.go, .95, 12); else { if (type === 'milk' && o.so && !asks && !sure) put(foot(e, q, .05, -.07, .26), c.go, .9, 5.5); const b = base({ at: { k: q } }); put(hull([...foot(e, q, b, 0, .16), ...foot(e, { ...q, x: q.x - .1, y: q.y + .16 }, b, 0, .16)]), mix(c.deep, c.mid, .3), asks || sure ? .22 : .38, 4.5); }
  }
}
/** What lies before the board: caps of their own, level, and as many as there are; where they have no room they are drawn along. */
function shelf(tray, least) {
  const at = $('.k-tray', root), in_ = at.firstChild, tall = S.tall, s = tall ? 62 : 74, box = side === 'pad' && !tall ? [290, S.H - (tray.length > 6 ? 172 : 96), S.W - 290 - 250] : tall ? [0, S.H - 90, S.W] : [150, S.H - 88, S.W - 150], room = box[2] - (tall ? 32 : 40);
  const l = tray.map(o => { const off = o.hold ? name(o.id) : o.id ? o.ids ?? key(o) : '', n = title(o.k || { id: '' }), w = Math.max(1.12, Math.min(2.6, (o.hold ? 74 : Math.max(Math.min(wide(n) * 15 + 20, n.length > 5 ? wide(n) * 8 + 24 : 999), off ? wide(off) * 18 + wide((o.with || []).map(name).join(' ')) * 13 + 30 : 0)) / s)); return { ...o, off: o.hold ? undefined : off, w }; });
  const rows = tray.length > 6 && side === 'pad' && !tall ? 2 : 1, set = l.some(o => o.id), sum = l.reduce((n, o) => n + o.w * s + 10, 0), each = Math.max(room, sum / rows + 82); let x = 0, y = 0, gap = false; const out = [];
  for (const o of l) { const px = o.w * s + 10; if (x && x + px > each && y < rows - 1) { x = set ? 0 : 52; y++; } if (!o.id && !gap) { gap = true; out.push({ sign: true, x: x + (x ? 10 : 0), y }); x += x ? 62 : 52; } out.push({ ...o, px: x, y }); x += px; }
  at.style.cssText = `left:${box[0]}px;top:${box[1]}px;width:${box[2]}px;height:${S.H - box[1]}px`; at.hidden = !l.length; const long = Math.max(room, ...out.filter(o => o.w).map(o => o.px + o.w * s + 20)); in_.style.width = `${long}px`; at.classList.toggle('more', long > room + 1);
  // Between the grips it lies in the middle.
  const by = side === 'pad' && !tall && long <= room + 1 ? (room - Math.max(0, ...out.map(o => o.px + o.w * s || 0))) / 2 : 0; for (const o of out) o.sign ? o.x += by : o.px += by;
  return { at: in_, l: out, s };
  function key(o) { const n = side === 'pad' ? name(o.id) : o.k.text.split(/\+(?=.)/).pop(); return /^Mouse/.test(o.id) ? `鼠标${n}` : n; }
}

export function begin() { asks = ''; sure = null; fresh = true; }
export function draw(r) {
  root = r; made.clear();
  root.innerHTML = `<div class="k-art"></div><div class="k-board"></div><div class="k-pale"></div><div class="k-glow"></div><svg class="k-aim" aria-hidden="true"><defs><linearGradient id="k-wall" x1="0" y1="0" x2="0" y2="1"><stop offset=".45" stop-color="#fff" stop-opacity=".25"/><stop offset="1" stop-color="#001030" stop-opacity=".13"/></linearGradient><linearGradient id="k-top" x1="0" y1="0" x2=".2" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".5"/><stop offset=".6" stop-color="#fff" stop-opacity="0"/></linearGradient><linearGradient id="k-milk" x1="0" y1="0" x2=".2" y2="1"><stop offset=".25" stop-color="#fff"/><stop offset="1" style="stop-color:rgb(var(--pa));stop-opacity:1"/></linearGradient></defs><path/></svg><div class="k-caps"></div><div class="k-tray"><div></div></div><div class="k-head"></div><div class="k-end"></div>${set('ring')}`;
  root.addEventListener('pointerdown', drag); update(); fresh = false;
}
/** The upper edge: what is asked of him. */
function head() {
  const at = $('.k-head', root), away = S.tall || side === 'pad' ? '<button data-act="leave">取消</button>' : '';
  const twice = sure && all().filter(k => title(k) === sure.name).length > 1 && sure.whose, down = HOLDS.filter(h => held[h[0]]).map(h => h[1]);
  const html = sure ? `<div class="k-ask"><p>${esc(sure.text)} 已用于${twice ? `「${esc(sure.whose)}」的` : ''}「${esc(sure.name)}」</p><button class="go" data-act="change">${sure.back ? '互换' : '改到这里'}</button>${away}</div>`
    : asks ? `<div class="k-ask" role="status"><p class="lg">${wrong ? '换一个键' : down.length && side === 'keys' ? down.join(' ') : '按下新的键'}</p>${away}</div>`
    : '';
  if (at.was !== html) { at.innerHTML = at.was = html; }
}
/** Those whose presses are others than at first. */
const changed = () => plugins().filter(p => side === 'pad' ? all().some(k => k.plugin === p.id && k.buttons) : p.own);
export function update() {
  if (asks && !one(asks)) asks = ''; if (sure && !(one(sure.key) && one(sure.has))) sure = null;
  const p = art(S.game), art_ = stage(p ? scene(p) : undefined), a = $('.k-art', root); if (a.was !== art_) a.innerHTML = a.was = art_;
  const was = [asks, sure]; asks = ''; sure = null; const more = seats(laid(0).caps).tray.length; [asks, sure] = was; under(more);
  const { caps, tray } = seats(), least = Math.max(S.tall ? 12.4 : 13, 12.1 / (+$('#win').style.zoom || 1)), keep = new Set(), lit = [], at = $('.k-caps', root); root.style.setProperty('--k-least', `${least.toFixed(1)}px`);
  caps.sort((a, b) => a.at.e.far(a.at.k.x + a.at.k.w / 2, a.at.k.y + a.at.k.h / 2) - b.at.e.far(b.at.k.x + b.at.k.w / 2, b.at.k.y + b.at.k.h / 2) || 0);
  caps.map((o, i) => ({ o, i, n: board.all.findIndex(b => b.eye === o.at.e) })).sort((a, b) => (a.n >> 1) - (b.n >> 1) || a.i - b.i).forEach(({ o }, i) => { const { k, e } = o.at, type = kind(o), z = o.key === asks ? LOW + .04 : type === 'sunk' ? LOW + .06 : HIGH; stand(at, o, cap(e, k, z, o, least), i + 1, i); keep.add(o.key); lit.push({ o, type, e, k }); });
  const t = shelf(tray, least), sign_ = t.l.find(o => o.sign); t.l.filter(o => o.w).forEach((o, i) => { const k = { x: 0, y: 0, w: o.w, h: 1, off: true }, e = eye({ a: -4, t: 33, s: t.s, d: 19, c: [o.w / 2, .5], o: [(S.tall ? 16 : 14) + o.px + o.w * t.s / 2, 46 + o.y * 78] }); stand(t.at, o, cap(e, k, o.key === asks ? .18 : .32, o, least), 1, i); keep.add(o.key); });
  let w = $('.k-none', t.at); if (sign_) { if (!w) { w = document.createElement('span'); w.className = 'k-none'; w.textContent = '未设置'; t.at.append(w); } w.style.cssText = `left:${(S.tall ? 16 : 14) + sign_.x}px;top:${34 + sign_.y * 78}px`; } else w?.remove();
  for (const [key, e] of made) if (!keep.has(key)) { e.remove(); made.delete(key); }
  glow(lit); head(); root.classList.toggle('k-busy', !!(asks || sure)); root.classList.toggle('k-pad', side === 'pad');
  const foot_ = asks || sure ? '' : `${changed().length ? '<button class="k-first qt" data-act="first">恢复默认</button>' : ''}<div class="k-side">${oneof('side', [['keys', '键盘'], ['pad', '手柄']], side)}</div>`, f = $('.k-end', root); if (f.was !== foot_) f.innerHTML = f.was = foot_;
  motes();
}
/** The light under the one that waits breathes, while somebody looks. */
export function motes() { root?.classList.toggle('k-live', awake() && !!asks); }
/** The wheel: what lies before the board is drawn along under it, else the next one's. */
export function wheel(by, e) {
  const t = $('.k-tray', root); if (e?.target?.closest?.('.k-tray') && t.classList.contains('more')) return t.scrollBy({ left: by * 220, behavior: calm.matches ? 'auto' : 'smooth' });
}
const code = e => /^Key[A-Z]$/.test(e.code) ? e.code.slice(3) : /^Digit\d$/.test(e.code) ? e.code.slice(5) : /^Numpad(\d|Add|Subtract|Multiply|Divide|Decimal)$/.test(e.code) ? 'Num' + e.code.slice(6) : /^F\d+$/.test(e.code) || SAME.includes(e.code) ? e.code : CODES[e.code];
const whole = (e, key) => [...HOLDS.filter(h => e[h[0]]).map(h => h[1]), key].join('+');
/** Whether one of the two cannot be pressed without the other. */
const meets = (a, b) => a && b && ((a & b) === a || (a & b) === b);
/** What he has pressed for it. Nothing of another plugin changes before he has said yes. */
function gives(press, key = asks) {
  const on = side === 'pad', [plugin, id] = split(key), order = { do: on ? 'buttons' : 'key', plugin, id, press }, had = all().filter(k => key_(k) !== key && (on ? meets(k.buttons, press) : k.press === press)), has = had.find(k => k.plugin !== plugin); asks = '';
  if (has) sure = { order, key, has: key_(has), text: on ? said(has.buttons) : has.text.replace(/\+(?=.)/g, ' '), whose: M.keys.plugins.find(p => p.id === has.plugin)?.name || '', name: title(has), back: had.length < 2 && pressed(one(key)) }; else tell(order);
  update();
}
/** While one is asked for, all but Escape is for it. */
export const waits = () => !!asks && side === 'keys';
/** What is held down while he is asked, so that he sees it come. */
let held = {};
const hear = e => { if (!root?.isConnected || !waits()) return; held = e.type === 'blur' ? {} : e; head(); };
addEventListener('keyup', hear); addEventListener('blur', hear);
export function key(e) {
  if (!waits()) { if (!asks && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) wheel(e.key === 'ArrowLeft' ? -1 : 1); return; }
  e.preventDefault(); const n = code(e), press = n && whole(e, n); held = e; if (n && !e.metaKey && press !== 'Alt+F4') { held = {}; return gives(press); }
  // One that nothing can be laid on.
  if (!['Control', 'Alt', 'Shift', 'Meta', 'AltGraph'].includes(e.key)) { clearTimeout(wrong); wrong = setTimeout(() => { wrong = 0; if (root?.isConnected) head(); }, 1400); } head();
}
/** A button of the mouse, while one is asked for; the left and the right one alone are for the page. */
export function mouse(e) {
  const press = whole(e, MOUSE[e.button]); if (!waits() || !MOUSE[e.button] || press === 'MouseLeft' || press === 'MouseRight') return false;
  gives(press); return true;
}
/** One cap taken by the hand: laid on another the two change places, laid on a free key it has that. */
function drag(e) {
  const cap = !asks && !sure && !e.button && e.target.closest?.('.k-cap[data-key]'); if (!cap) return;
  const from = cap.dataset.key, box = root.getBoundingClientRect(), k = box.width / (root.clientWidth || 1), of_ = Math.abs(k - (+$('#win').style.zoom || 1)) < Math.abs(k - 1), z = +$('#win').style.zoom || 1, spot = m => [m.clientX / z - (of_ ? box.left / z : box.left), m.clientY / z - (of_ ? box.top / z : box.top)], aim = $('.k-aim path', root); let on = null, up = null;
  const within = (l, [x, y]) => l.every(([a, b], i) => { const [c, d] = l[(i + 1) % l.length]; return (c - a) * (y - b) - (d - b) * (x - a) >= 0; });
  const move = m => {
    const x = m.clientX - e.clientX, y = m.clientY - e.clientY; if (!up && Math.hypot(x, y) < 8) return;
    if (!up) { up = cap; cap.classList.add('held'); if (cap.closest('.k-tray')) { up = cap.cloneNode(true); up.at = null; const r = cap.getBoundingClientRect(), q = of_ ? z : 1; up.style.left = `${(r.left - box.left) / q}px`; up.style.top = `${(r.top - box.top) / q}px`; root.append(up); cap.style.opacity = 0; } }
    up.style.transform = `translate(${x / z}px,${y / z}px)`; const t = document.elementsFromPoint(m.clientX, m.clientY).map(e => e.closest?.('.k-cap[data-key]')).find(c => c && c !== cap && c !== up), key = !t && board.caps.find(c => !DEAD.includes(c.k.id) && within(c.hit, spot(m)) && !lies.has(c.k)); on = t ? { to: t.dataset.key } : key ? { id: key.k.id } : null;
    for (const c of $$('.k-cap.to', root)) if (c !== t) c.classList.remove('to'); t?.classList.add('to'); aim.setAttribute('d', key ? path(key.hit) : '');
  }, lies = new Set(seats().caps.map(c => c.at.k));
  const end = m => {
    removeEventListener('pointermove', move); removeEventListener('pointerup', end); removeEventListener('pointercancel', end); aim.setAttribute('d', ''); for (const c of $$('.k-cap.to', root)) c.classList.remove('to');
    if (up) { if (up !== cap) up.remove(); cap.classList.remove('held'); cap.style.opacity = ''; const t = up.style.transform; cap.style.transform = ''; if (up === cap && !calm.matches) cap.animate([{ transform: t }, { transform: 'none' }], { duration: 220, easing: 'cubic-bezier(.2,.9,.25,1)' }); }
    if (m.type !== 'pointerup' || !on) return; const [plugin, id] = split(from), me = one(from), other = on.to && one(on.to); if (!me) return;
    if (other && other.plugin === plugin) return tell({ do: 'key-swap', plugin, id, with: other.id, pad: side === 'pad' });
    if (other) { if (pressed(other)) gives(pressed(other), from); return; }
    const with_ = parts(me).slice(0, -1); if (side === 'pad') return gives([...with_, on.id].reduce((n, b) => n | 1 << b.slice(1), 0), from);
    const press = [...(with_.length || me.press ? with_ : (plugins().find(p => p.held)?.held || '').split('+').filter(Boolean)), on.id].join('+'); if (!NEVER.includes(press)) gives(press, from);
  };
  addEventListener('pointermove', move); addEventListener('pointerup', end); addEventListener('pointercancel', end);
}
/** Whether the next press of the controller is for an action, and that press: a bit for each button. */
export const awaits = () => !!asks && side === 'pad';
export const takes = press => gives(press);
export const shut = () => asks || sure ? (asks = '', sure = null, held = {}, update(), true) : false;
/** Its pictures are as large as the window, and nobody looks at them now. */
export function gone() { clearTimeout(under.late); made.clear(); board = light = null; asked = ''; }
export const DO = {
  ask: d => { asks = asks === d.key ? '' : d.key; sure = null; held = {}; update(); },
  side: d => { side = d.to; asks = ''; sure = null; fresh = true; update(); fresh = false; },
  // The same is held for all that are seen, so all of them go on to the next.
  hold: () => { const l = plugins().filter(p => p.held), h = l[0]?.held; if (side === 'keys') for (const p of l) if (p.held === h) tell({ do: 'hold', plugin: p.id }); },
  change: () => { const { order } = sure; sure = null; tell({ ...order, sure: true }); update(); },
  // Twice round, for one may lie where another belongs until that has gone back too.
  first: () => {
    const l = changed(), all = (l.length > 1 && side === 'keys' ? [...l, ...l] : l).map(p => ({ do: 'keys-first', plugin: p.id, pad: side === 'pad' }));
    if (l.length > 1) S.sure = { text: '全部按键恢复默认？', word: '恢复', tell: all[0], done: () => all.slice(1).forEach(tell) }; else all.forEach(tell);
  },
};

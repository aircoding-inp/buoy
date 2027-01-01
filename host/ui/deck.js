// All plugins for the game: thick cards in one long box that runs into its art. The chosen one stands in front, the next ones behind it, and on the
// end of the box is what can be done with it. What is on is lit from its slot, and what it is for steps out of its card. A card is a few flat
// layers that only move and grow; what is thick, round or soft about them is drawn once into a canvas.
import { $, $$, I, M, S, TAGS, art, calm, dress, esc, game, look, mb, percent, phone, plus, round, seats, sign, tell } from './base.js';
import { WHITE, colors, css, mix, pictures, scene, seed } from './card.js';
import { hear, holder, land, there } from './land.js';
import { nav, stage } from './nav.js';
import { eye, hull, thick } from './space.js';

/** What a plugin is for, see TAGS in words.rs. */
const REST = 'rest', SEEK = 4, COUNT = 12;
let root, find = '', seek = false, tag = '', at = 0, chosen = '', wants = '', address = '', open_ = '', adding = false, spot = 0;

/* ---- what there is ---- */
const order = t => { const i = Object.keys(TAGS).indexOf(t); return i < 0 ? 99 : i }, group = c => TAGS[c.tag] ? c.tag : REST;
/** Of what comes in from outside and is on no list there is a card of its own. */
const stray = () => { const n = M.guests.now; return n && !M.guests.all.some(q => q.name === n.what) ? n : null; };
const had = new Map();
function whole() {
  const now = M.guests.now, guests = M.guests.all.filter(q => q.game === S.game), all = game()?.plugins || [];
  // One that is off tells nothing of itself: it keeps what it had.
  const part = id => { const l = seats().find(s => s.id === id)?.parts || [], p = l.find(p => p.choice || p.map) || l.find(p => p.home) || {}, k = `${S.game} ${id}`; if (p.choice || p.map || !had.has(k)) had.set(k, p); return had.get(k); };
  const ours = all.filter(q => !guests.some(g => g.id === q.id)).map(q => ({ key: q.id, ours: q, name: q.name, tag: q.tags[0], p: part(q.id), has: q.there, on: q.there && q.on, new: q.new, done: q.done, why: q.why }));
  const theirs = guests.map(q => { const n = now?.what === q.name ? now : null; return { key: q.id, guest: q, name: q.name, tag: q.tags[0], p: part(q.id), has: q.there, on: q.there && q.on, new: q.new, done: n && !n.fault && !n.card ? n.done || 0 : null, why: n?.fault?.say, card: n?.card }; });
  const bad = M.shop.bad.map(b => ({ key: `bad ${b.id}`, bad: b, has: true, name: b.name, p: {} }));
  return [...ours, ...theirs, ...bad].sort((a, b) => order(a.tag) - order(b.tag));
}
function all() {
  const l = whole().filter(c => (!tag || group(c) === tag) && (!find || `${c.name} ${c.guest?.author || ''} ${c.guest?.about || ''}`.toLowerCase().includes(find.toLowerCase()))), n = stray();
  // On a phone there is no way to have a file of it.
  if (!phone && (n || adding)) { const name = n ? n.card?.name || n.what : '导入插件'; l.splice(Math.min(spot, l.length), 0, { key: 'import', add: true, name, p: {}, done: n && !n.fault && !n.card ? n.done || 0 : null, why: n?.fault && `${n.fault.say}${n.fault.far ? '，可以选下载好的插件包' : ''}`, card: n?.card }); }
  return l.length ? l : [{ key: 'none', none: true, name: '', p: {} }];
}
/** Lists change while he looks: he stays at the card he is at, or comes to the one that he waits for. */
function here() {
  const l = all(), i = [wants, chosen].map(k => k ? l.findIndex(c => c.key === k) : -1).find(i => i >= 0) ?? Math.min(at, l.length - 1);
  pos += i - at; at = i; chosen = l[at].key; return [l, l[at]];
}

/* ---- the space it stands in ---- */
/** `x`, `y` the foot of the chosen card at its left, `w`, `h`, `th` its size, `box` how high the box is and `pad` how much wider; `one` and `step` the
    way to the next card and from there on, `spine` the ground of the name, `out` how far a thing steps out, `top` how far down and `big` how large the name
    is, `ph` whether he looks down on it, as on a phone. */
let G, E, C, K = 1, baked = new Map(), wake = () => {};
const BIG = { x: 167, y: 0, w: 388, h: 532, th: 21, box: 80, pad: 23, one: 365, step: 289, spine: 86, rim: 7.6, r: 24.7, bend: 28.5, lip: 28.5, out: 57, top: 32, big: 51 };
/** What is drawn once, for the row and for the hand of the first page: each of them has its own. */
const kept = { row: new Map(), hand: new Map() };
/** `hand`: how wide a card is there; it is the same card, seen from the same side. */
function measure(hand) {
  const { W, H, tall } = S, ph = tall && !hand, h = Math.max(330, Math.min(480, H * .498)), q = hand ? hand / BIG.w : Math.min(1.25, H / 760), dress_ = dress(S.game);
  G = ph ? { x: 25, y: H - 131, w: 258, h, th: 15.4, box: 98, pad: 12.3, one: 228, step: 197, spine: 58, rim: 6, r: 20.5, bend: 22.5, lip: 30, out: 41, top: 24, big: 36, soft: .75, ph }
    : { ...Object.fromEntries(Object.entries(BIG).map(([n, v]) => [n, v * q])), soft: q, x: hand ? 0 : BIG.x, y: hand ? BIG.h * q : H - 105 * q };
  const P = ph ? 1128 : 1425 * q, ox = hand ? 1507 * q : W + (ph ? 308 : 494 * q), oy = ph ? 98 : G.y - 226 * q; E = { ...eye({ P, ox, oy }), P, ox, oy };
  // The one before the chosen one has gone past him, and only its edge still looks in.
  G.past = P * (1 - (ox - G.x - G.w) / (ox - (ph ? 7 : 13)));
  C = { key: dress_, ...colors(dress_, ['pa', 'pb', 'in', 'mid', 'deep', 'land', 'go']) };
  C.dark = mix(C.in, C.deep, .5); C.low = C.go.map((v, i) => v * [.88, .76, .62][i]); C.side = mix(C.pb, C.mid, .42);
  K = Math.min(2.5, (+$('#win').style.zoom || 1) * devicePixelRatio * (hand && tall ? .8 : 1));
  const on = hand ? 'hand' : 'row', of = `${C.key} ${K} ${W} ${H} ${S.cut}`; if (kept[on].of !== of) { kept[on] = new Map(); kept[on].of = of; } baked = kept[on];
}
const deep = d => d < 0 ? -d * G.past : -(d < 1 ? G.one * d : G.one + (d - 1) * G.step);
/** How many cards can be seen behind the first. */
const sight = () => { for (let n = 1; ; n++) if (n > 40 || E.see([G.x, G.y, deep(n)])[0] > S.W + S.cut[1] || E.see([G.x + G.w, G.y, deep(n - 1)])[0] > S.W + S.cut[1]) return n; };
const make = (w, h, k = K) => { const e = document.createElement('canvas'); e.width = Math.ceil(w * k); e.height = Math.ceil(h * k); const g = e.getContext('2d'); g.scale(k, k); return [e, g]; };
const once = (key, f) => { let v = baked.get(key); if (v === undefined) baked.set(key, v = f()); return v; };
const trace = (g, l) => { g.beginPath(); l.forEach(([x, y], i) => i ? g.lineTo(x, y) : g.moveTo(x, y)); g.closePath(); };
const arc = (x, y, r, a, b, n = 12) => Array.from({ length: n }, (_, i) => { const t = (a + (b - a) * i / (n - 1)) * Math.PI / 180; return [x + r * Math.cos(t), y + r * Math.sin(t)]; });
const shade = (g, x0, y0, x1, y1, ...s) => { const l = g.createLinearGradient(x0, y0, x1, y1); for (const [o, c, a] of s) l.addColorStop(o, css(c, a)); return l; };

/** The box, with its end towards him, its long side and its top. Of one single card it is just the stand. */
function box(alone) {
  const g = G, [cl, cr] = S.cut, [e, t] = make(S.W + cl + cr, S.H), see = p => { const [x, y] = E.see(p); return [x + cl, y]; }, far = alone ? -114 * g.soft : -30000, x0 = G.ph ? -24 - cl : g.x - g.pad, x1 = g.x + g.w + g.pad + g.th * .4, zf = g.lip, r = g.bend;
  const plan = [[x0, far], [x0, zf - r], ...arc(x0 + r, zf - r, r, 180, 90), ...arc(x1 - r, zf - r, r, 90, 0, 24), [x1, zf - r], [x1, far]], ring = y => plan.map(([x, z]) => see([x, g.y + y, z])), rim = ring(0), under = ring(g.box), front = mix(WHITE, C.pa, .55), dusk = mix(C.deep, C.mid, .4);
  t.fillStyle = css(dusk, .5); for (const [blur, x, y] of [[34, G.ph ? 2 : 8, 12], [9, 0, 5]]) { t.filter = `blur(${blur * g.soft * K}px)`; trace(t, under.map(p => [p[0] + x, p[1] + y])); t.fill(); } t.filter = 'none';
  const near = rim.slice(1, 14), low = under.slice(1, 14); t.fillStyle = css(front); trace(t, hull([...near, ...low])); t.fill();
  // Round the corner it turns from the light into the colour of the game.
  for (let i = 2; i < plan.length; i++) { const [p, q] = [plan[i], plan[i - 1]]; if (p[0] < x0 + r) continue; const turn = Math.min(1, Math.max(0, Math.atan2(q[1] - p[1], p[0] - q[0]) / (Math.PI / 2))); t.fillStyle = t.strokeStyle = css(mix(front, C.side, turn)); t.lineWidth = .8; trace(t, [rim[i - 1], rim[i], under[i], under[i - 1]]); t.fill(); t.stroke(); }
  const west = near.reduce((b, p, i) => p[0] < near[b][0] ? i : b, 0) + 1, wall = [...rim.slice(west), ...under.slice(west).reverse()], [top, end] = [Math.min(...wall.map(p => p[1])), Math.max(...wall.map(p => p[1]))];
  t.fillStyle = shade(t, 0, top, 0, end, [0, WHITE, .35], [.45, WHITE, 0], [1, C.dark, .09]); trace(t, wall); t.fill();
  const l = Math.min(...rim.map(p => p[0])), o = Math.max(...rim.map(p => p[0])); trace(t, rim); t.fillStyle = css(mix(C.pa, WHITE, .85)); t.fill(); t.fillStyle = shade(t, l, 0, o, 0, [.2, C.mid, 0], [1, C.mid, .3]); t.fill();
  t.beginPath(); rim.slice(1).forEach(([x, y], i) => i ? t.lineTo(x, y) : t.moveTo(x, y)); t.strokeStyle = '#fff'; t.lineWidth = 2.3; t.stroke();
  e.className = 'kbx'; e.style.cssText = `left:${-cl}px;width:${S.W + cl + cr}px;height:${S.H}px`; return e;
}
/** The slot in the top of the box, dark or with light in it; it lies there as a flat thing of its own. */
const FOOT = { l: 58, f: 70, r: 104 };
const foot = lit => once(`foot ${lit}`, () => {
  const g = G, w = FOOT.l + g.w + FOOT.r, h = FOOT.f + g.th + 110, [e, t] = make(w, h), q = (l, r, f, b) => [FOOT.l - l, FOOT.f - f, g.w + l + r, f + g.th + b];
  if (lit) { t.filter = `blur(${12 * g.soft * K}px)`; t.fillStyle = css(C.go, .9); t.fillRect(...q(10, G.ph ? 25 : 46, 21, G.ph ? 24 : 44)); t.filter = 'none'; }
  t.fillStyle = css(lit ? mix(C.go, WHITE, .25) : mix(C.mid, C.deep, .3)); t.fillRect(...q(6.6, 6.6, 8.5, 8.5)); return e;
});
/** The outline of a card, seen from its own corner: its face at `z` 0, or its back. */
const outline = z => { const g = G; return [...arc(g.r, g.r, g.r, 180, 270), ...arc(g.w - g.r, g.r, g.r, 270, 360), [g.w, g.h], [0, g.h]].map(([x, y]) => { const [a, b] = E.see([g.x + x, g.y - g.h + y, z]); return [a - g.x, b - g.y + g.h]; }); };
/** Its thick side, and the shadow that this throws on the next card. */
const DUSK = 110, side = (color, lit, glass) => once(`side ${color} ${lit} ${glass}`, () => {
  const g = G, x0 = g.w - g.r, [e, t] = make(g.r + DUSK, g.h + 40), face = outline(0), body = hull([...face, ...outline(-g.th)]); t.translate(-x0, 20);
  t.filter = `blur(${15 * g.soft * K}px)`; t.fillStyle = css(mix(C.deep, C.mid, .2), .36); trace(t, body.map(([x, y]) => [x + 20 * g.soft, Math.max(y, 50 * g.soft) + 3])); t.fill(); t.filter = 'none';
  // At the foot it ends on the box, softly.
  t.globalCompositeOperation = 'destination-out'; const l = t.createLinearGradient(0, g.h - 26, 0, g.h); l.addColorStop(0, 'rgba(0,0,0,0)'); l.addColorStop(1, '#000'); t.fillStyle = l; t.fillRect(0, 0, 2000, 2000); t.globalCompositeOperation = 'source-over';
  t.fillStyle = css(color, glass ? .7 : 1); trace(t, body); t.fill(); t.fillStyle = shade(t, 0, 0, 0, g.h, [0, WHITE, .75], [.5, WHITE, .1], [1, C.dark, .14]); t.fill();
  if (lit) { t.fillStyle = shade(t, 0, g.h, 0, g.h * .88, [0, C.go, .85], [.35, C.go, .36], [1, C.go, 0]); t.fill(); }
  // Through glass one would see it a second time.
  if (glass) { t.globalCompositeOperation = 'destination-out'; trace(t, face); t.fill(); } return e;
});

/* ---- what steps out of a card ---- */
const rect = (x, y, w, h, r) => `M${x + r} ${y}h${w - 2 * r}a${r} ${r} 0 0 1 ${r} ${r}v${h - 2 * r}a${r} ${r} 0 0 1 ${-r} ${r}h${2 * r - w}a${r} ${r} 0 0 1 ${-r} ${-r}v${2 * r - h}a${r} ${r} 0 0 1 ${r} ${-r}z`, ball = (x, y, r) => `M${x - r} ${y}a${r} ${r} 0 1 1 ${2 * r} 0a${r} ${r} 0 1 1 ${-2 * r} 0z`;
/** A piece of a puzzle; for each of its sides 1 a knob, -1 a hole, 0 straight. */
const jig = (x, y, s, ...k) => { const side = (ax, ay, dx, dy, k) => { if (!k) return `L${ax + dx * s} ${ay + dy * s}`; const p = (u, v) => `${ax + dx * s * u + dy * k * s * v} ${ay + dy * s * u - dx * k * s * v}`; return `L${p(.38, 0)}C${p(.46, .1)} ${p(.3, .14)} ${p(.34, .22)}C${p(.38, .32)} ${p(.62, .32)} ${p(.66, .22)}C${p(.7, .14)} ${p(.54, .1)} ${p(.62, 0)}L${p(1, 0)}`; }; return `M${x} ${y}${side(x, y, 1, 0, k[0])}${side(x + s, y, 0, 1, k[1])}${side(x + s, y + s, -1, 0, k[2])}${side(x, y + s, 0, -1, k[3])}Z`; };
const SWORD = `M150 34L167 62V246H133V62z${rect(98, 246, 104, 24, 12)}${rect(139, 262, 22, 74, 8)}${ball(150, 344, 17)}`;
const gear = () => { const p = []; for (let i = 0; i < 32; i++) { const a = ((i >> 2) * 45 + [-16, -10, 10, 16][i % 4] + 22) * Math.PI / 180, r = i % 4 % 3 ? 126 : 97; p.push(`${(150 + r * Math.cos(a)).toFixed(1)} ${(210 + r * Math.sin(a)).toFixed(1)}`); } return `M${p.join('L')}z${ball(150, 210, 50)}`; };
/** By its tag, on 300 by 420: parts of a thing, each with a body `d`, whose line is `line` wide where it is not filled, `y` in yellow, `z` before the
    others, `turn`ed so far, and what is drawn on it. White is what the game has, yellow what the plugin adds. */
const line = (t, d, w, color, a = 1) => { t.lineWidth = w; t.strokeStyle = css(color, a); t.stroke(new Path2D(d)); }, dot = (t, d, color, a = 1) => { t.fillStyle = css(color, a); t.fill(new Path2D(d)); };
const THINGS = {
  fight: () => [{ d: SWORD, turn: -40, face: t => line(t, 'M150 66V232', 6, C.in, .16) }, { d: SWORD, turn: 40, y: 1, z: 26, face: t => line(t, 'M150 66V232', 6, C.in, .2) }],
  puzzle: () => [{ d: jig(42, 104, 104, 0, 1, -1, 0) + jig(42, 208, 104, 1, -1, 0, 0) + jig(146, 208, 104, -1, 0, 0, 1), round: 9, face: t => line(t, jig(42, 104, 104, 0, 1, -1, 0) + jig(146, 208, 104, -1, 0, 0, 1), 3, C.mid, .42) }, { d: jig(168, 82, 100, 0, 0, 1, -1), round: 9, turn: 9, z: 34, y: 1 }],
  build: () => [{ d: rect(36, 66, 228, 298, 30), face: t => [96, 66, 82].forEach((w, i) => { const y = 126 + i * 88; if (i < 2) { dot(t, ball(84, y, 22), C.go); line(t, `M73.500 ${y}l7 7.700L95.200 ${y - 9}`, 6.5, C.in); } else line(t, ball(84, y, 19), 6, C.in, .3); line(t, `M126 ${y}h${w}`, 13, C.in, .34); }) }],
  timer: () => [{ d: ball(150, 210, 112), line: 40, face: t => { dot(t, ball(150, 210, 93), C.in, .5); line(t, ball(150, 210, 112), 18, C.in, .14); line(t, 'M150 98A112 112 0 1 1 48 256', 18, C.go); line(t, 'M150 142V210L194 234', 15, WHITE); } }],
  count: () => [{ d: rect(52, 246, 54, 104, 14) + rect(123, 174, 54, 176, 14) + rect(30, 342, 240, 24, 12) }, { d: rect(194, 86, 54, 256, 14), z: 14, y: 1 }],
  tool: () => [{ d: gear(), round: 9, hole: true }, { d: ball(150, 210, 50), line: 18, z: 14, t: 10, y: 1 }],
  rest: () => [{ d: rect(28, 104, 244, 214, 30), face: t => { dot(t, rect(56, 134, 96, 28, 14), C.go); line(t, 'M66 204H234M66 246H178', 13, C.in, .34); } }],
  import: () => [{ d: jig(76, 146, 148, 1, -1, -1, 1), round: 12, y: 1 }],
};
/** Such a thing where it stands before the chosen card: thick, and its shadow on the card. Its middle is `cx`, `cy` from the corner of the card. */
function thing(kind) {
  const g = G, w = g.w - g.spine, k = w / 300 * 1.04, x = g.x + w / 2 * .93 - 150 * k, y = g.y - g.h * .47 - 210 * k, parts = THINGS[kind](), pad = 46 * g.soft, p0 = E.see([x, y, g.out]), [e, t] = make(330 * k + pad * 2, 330 * k + pad * 2), X = p0[0] - pad - 15 * k, Y = p0[1] + 45 * k - pad;
  const put = (z, p, f) => { t.save(); const [a, b, s] = E.see([x, y, z]); t.translate(a - X, b - Y); t.scale(s * k, s * k); if (p.turn) { t.translate(150, 210); t.rotate(p.turn * Math.PI / 180); t.translate(-150, -210); } t.lineCap = t.lineJoin = 'round'; f(); t.restore(); };
  const body = (p, color) => { const d = new Path2D(p.d); t.fillStyle = t.strokeStyle = color; if (p.line) { t.lineWidth = p.line; t.stroke(d); } else { t.fill(d, p.hole ? 'evenodd' : 'nonzero'); if (p.round) { t.lineWidth = p.round; t.stroke(d); } } };
  for (const p of parts) {
    const z = g.out + (p.z || 0), deep = (p.t || 20) * g.soft, side = css(p.y ? C.low : mix(C.pb, C.mid, .5)), n = Math.ceil(deep * K);
    put(1, p, () => { t.filter = `blur(${11 * g.soft * K}px)`; t.translate(-8, 22); body(p, css(C.dark, .5)); });
    for (let i = 0; i < n; i++) put(z - deep + deep * i / n, p, () => body(p, side));
    put(z, p, () => { const [a, b] = p.y ? [mix(C.go, WHITE, .3), C.go] : [WHITE, mix(WHITE, C.pb, .55)], l = t.createLinearGradient(60, 40, 150, 380); l.addColorStop(0, css(a)); l.addColorStop(1, css(b)); body(p, l); p.face?.(t); });
  }
  const [ax, ay, s] = E.see([x + 150 * k, y + 210 * k, g.out]); return { e, x: X - g.x, y: Y - g.y + g.h, w: e.width / K, h: e.height / K, cx: ax - g.x, cy: ay - g.y + g.h, s };
}

/* ---- the piece of land of what collects ---- */
/** How large it is in its own pixels, and where on it things stand: place, size; the last one is where the way leads. */
const WIDE = 560, HIGH = 440, STAND = [[.36, .13, 54], [.74, .2, 56], [.87, .57, 62], [.5, .75, 118]], START = [.13, .52];
/** Pictures by their address; `f` when one has come. */
const images = new Map();
function image(url, f) { let i = images.get(url); if (!i) { images.set(url, i = new Image()); i.wait = []; i.onload = i.onerror = () => { i.done = true; for (const f of i.wait) f(); i.wait = []; }; i.src = url; } if (!i.done && f && !i.wait.includes(f)) i.wait.push(f); return i; }
const late = () => wake();
/** The game's real map, if the player has it: the part of it where most is to be found. Taken once for each game, on a canvas that the ground draws on as its pictures come. */
const pieces = new Map();
function piece() {
  const had = pieces.get(S.game); if (had?.e) return had.e;
  if (!there() || !M.open.fetch.every(f => f.on !== false && !f.missing)) return null;
  hear(); if (piece.runs) return null; piece.runs = true;
  const of = S.game, page = root; let e = null, was = '', same = 0, n = 0;
  const step = () => {
    if (of !== S.game || !page.isConnected || n++ > 40) { piece.runs = false; e?.remove(); if (n < 40) late(); return; }
    const d = land.all();
    if (!e && d?.worlds) { const c = d.worlds.slice().sort((a, b) => b.main.places.length - a.main.places.length)[0].main, b = fullest(c.places.filter(p => p.x != null)); if (!b) { piece.runs = false; pieces.set(of, {}); return; } e = Object.assign(document.createElement('canvas'), { width: WIDE * 1.5, height: HIGH * 1.5, className: 'kgo' }); page.append(e); land.plate(e, c.i, b, false, true); }
    else if (e) {
      const [s, t] = make(24, 18, 1); t.drawImage(e, 0, 0, 24, 18); const px = t.getImageData(0, 0, 24, 18).data, sum = px.join(); let full = 0; for (let i = 3; i < px.length; i += 4) if (px[i] > 200) full++;
      same = sum === was && full > 24 * 18 * (n < 16 ? .98 : .8) ? same + 1 : 0; was = sum;
      if (same > 2) { piece.runs = false; const [c, g] = make(WIDE, HIGH, 1.5); g.filter = e.style.filter || 'none'; g.drawImage(e, 0, 0, WIDE, HIGH); e.remove(); pieces.set(of, { e: c }); return late(); }
    }
    hear(); setTimeout(step, 350);
  };
  setTimeout(step, 700); return null;
}
function fullest(l) {
  if (l.length < 20) return null;
  const [x, y] = ['x', 'y'].map(n => { const s = l.map(p => p[n]).sort((a, b) => a - b); return s[Math.floor(.95 * (s.length - 1))] - s[Math.floor(.05 * (s.length - 1))]; }), w = Math.min(x, y * WIDE / HIGH) * .42, h = w * HIGH / WIDE; let best = l[0], most = 0;
  for (let i = 0; i < 70; i++) { const p = l[Math.floor(i * l.length / 70)], n = l.reduce((n, q) => n + (Math.abs(q.x - p.x) < w / 2 && Math.abs(q.y - p.y) < h / 2), 0); if (n > most) [best, most] = [p, n]; }
  return [best.x - w / 2, best.x + w / 2, best.y - h / 2, best.y + h / 2];
}
/** It lies in the card and comes out of it, with the way and what stands at it. */
function slab(c) {
  const urls = pictures(c.p).slice(0, 4).map(f => `shelf/${encodeURI(f)}`), i = urls.map(u => image(u, late)), map = c.ours && (pieces.get(S.game)?.e || (root?.isConnected && c.key === M.open?.id && holder()?.map ? piece() : null)), base = image('land.webp', late);
  if (![...i, base].every(i => i.done)) return null;
  const icons = i.filter(i => i.naturalWidth);
  return once(`slab ${c.key} ${!!map} ${urls}`, () => {
    const g = G, ph = g.ph, [flat, f] = make(WIDE, HIGH, 1.5), n = seed(`${S.game} ${c.key}`);
    // A piece broken out of the land: its edge is never the same.
    const edge = Array.from({ length: 26 }, (_, i) => { const a = i / 26 * Math.PI * 2, [u, v] = [Math.cos(a), Math.sin(a)], r = (.94 + .06 * Math.sin((n >>> i % 13) % 7 + i * 2.4)) / (Math.abs(u) ** 2.7 + Math.abs(v) ** 2.7) ** (1 / 2.7); return [WIDE / 2 * (1 + u * r * .985), HIGH / 2 * (1 + v * r * .985)]; });
    f.beginPath(); edge.forEach((p, i) => { const q = edge[(i + 1) % 26], m = [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2]; i ? f.quadraticCurveTo(...p, ...m) : (f.moveTo((edge[25][0] + p[0]) / 2, (edge[25][1] + p[1]) / 2), f.quadraticCurveTo(...p, ...m)); }); f.closePath(); f.save(); f.clip();
    if (map) f.drawImage(map, 0, 0, WIDE, HIGH); else { f.fillStyle = css(C.land); f.fillRect(0, 0, WIDE, HIGH); const k = 1.15, w = base.naturalWidth * k, h = base.naturalHeight * k; f.drawImage(base, -(n % 97) / 97 * (w - WIDE), -(n % 89) / 89 * (h - HIGH), w, h); }
    f.restore();
    const [mean] = make(1, 1, 1), m = mean.getContext('2d'); m.drawImage(flat, WIDE * .45, HIGH * .3, WIDE * .6, HIGH * .9, 0, 0, 1, 1); const tone = [...m.getImageData(0, 0, 1, 1).data].slice(0, 3);
    const at = ([x, y]) => [x * WIDE, y * HIGH], [a, b, e] = [START, STAND[1], STAND[3]].map(at), way = new Path2D(`M${a}C${a[0] + WIDE * .16} ${a[1] - HIGH * .42} ${b[0] - WIDE * .3} ${b[1] + HIGH * .06} ${b[0] - WIDE * .05} ${b[1] + HIGH * .1}S${e[0] + WIDE * .34} ${e[1] - HIGH * .02} ${e}`);
    f.lineCap = 'round'; f.lineWidth = 21; f.strokeStyle = css(C.deep, .5); f.stroke(way); f.lineWidth = 13.5; f.strokeStyle = css(C.go); f.stroke(way);
    f.translate(...a); dot(f, ball(0, 0, 30), WHITE); f.rotate(.6); dot(f, 'M0-20L15 16L0 8L-15 16z', C.in);
    // Leant back about its own middle, line by line: seen from there each line of it stays level.
    const w = (g.w - g.spine) * (ph ? 1.12 : 1.2), u = w / WIDE, lean = (ph ? 42 : 41) * Math.PI / 180, si = Math.sin(lean) * u, co = Math.cos(lean) * u, ox = g.x + g.w * .55, oy = ph ? g.y - g.h * .9 : g.y - 226 * g.soft, P = E.P;
    const mx = g.x + (g.w - g.spine) * (ph ? .5 : .47), my = g.y - g.h * .275, mz = HIGH * co / 2 + 6, y0 = my - HIGH / 2 * si, z0 = mz - HIGH / 2 * co, spot = (x, y) => { const z = z0 + y * HIGH * co, s = P / (P - z); return [ox + (mx + (x - .5) * w - ox) * s, oy + (y0 + y * HIGH * si - oy) * s, s]; };
    const top = spot(0, 0)[1], end = spot(0, 1)[1], left = Math.min(spot(0, 0)[0], spot(0, 1)[0]), right = Math.max(spot(1, 0)[0], spot(1, 1)[0]), [lies, l] = make(right - left, end - top); l.setTransform(1, 0, 0, 1, 0, 0); l.imageSmoothingQuality = 'high';
    const v = y => { const q = top + y / K - oy; return (q * (P - z0) - P * (y0 - oy)) / (P * si + q * co); };
    for (let y = 0; y < lies.height; y++) { const a = Math.max(0, v(y)), b = Math.min(HIGH, v(y + 1)); if (b <= a) continue; const [x, , s] = spot(0, (a + b) / 2 / HIGH); l.drawImage(flat, 0, a * 1.5, flat.width, Math.max(1, (b - a) * 1.5), (x - left) * K, y, w * s * K, 1); }
    const body = thick(lies, { deep: Math.round((ph ? 16 : 23) * g.soft * K), rim: 1.6 * K, side: mix(tone, C.dark, .5).map(Math.round).join(' '), edge: mix(tone, WHITE, .5).map(Math.round).join(' '), dusk: C.dark.map(Math.round).join(' '), soft: 17 * g.soft * K });
    // Room above for what stands on it.
    const over = 90 * g.soft, [out, t] = make(body.width / K, body.height / K + over); t.drawImage(body, 0, over, body.width / K, body.height / K); const X = left - body.pad / K, Y = top - body.pad / K - over;
    STAND.slice(0, 4).forEach(([x, y, size], j) => {
      const [a, b, s] = spot(x, y), z = size * s * g.soft * (ph ? .92 : 1), pic = icons.length ? icons[j] : null; if (icons.length && !pic) return; t.save(); t.translate(a - X, b - Y);
      t.filter = `blur(${4 * K}px)`; t.fillStyle = css(C.dark, .6); t.beginPath(); t.ellipse(0, 0, z * .48, z * .15, 0, 0, 7); t.fill(); t.filter = 'none';
      if (pic) { const k = z / Math.max(pic.naturalWidth, pic.naturalHeight); t.imageSmoothingQuality = 'high'; t.shadowColor = css(C.dark, .5); t.shadowBlur = 2 * K; t.shadowOffsetY = 1.5 * K; t.drawImage(pic, -pic.naturalWidth * k / 2, z * .08 - pic.naturalHeight * k, pic.naturalWidth * k, pic.naturalHeight * k); } else pin(t, z * .9, j === 3);
      t.restore();
    });
    return { e: out, x: X - g.x, y: Y - g.y + g.h, w: out.width / K, h: out.height / K, cx: mx - g.x, cy: g.h * .725, s: 1, land: true };
  });
}
/** A mark that stands on the land where the plugin has no pictures. */
const PIN = 'M0 0C-19-24-34-38-34-62a34 34 0 0 1 68 0C34-38 19-24 0 0z';
function pin(t, z, main) { t.scale(z / 100, z / 100); for (let i = 8; i >= 0; i--) { t.save(); t.translate(i, -i * .2); dot(t, PIN, i ? mix(C.pb, C.mid, .5) : WHITE); t.restore(); } dot(t, ball(0, -62, 21), main ? C.go : C.mid); }

/** What stands before this card; null as long as a picture for it is on its way, and before a picture of its own, which is to be seen. */
function steps(c) {
  if (c.none || cover(c)) return null; if (c.add) return c.card ? null : once('import', () => thing('import'));
  return c.tag === 'collect' ? slab(c) : once(`thing ${group(c)}`, () => thing(group(c)));
}

/* ---- a card ---- */
/** The address of its own picture, if it has one that can be had. */
const cover = c => { const f = c.guest?.cover && `shelf/${encodeURI(c.guest.cover)}`, i = f && image(f, late); return f && (!i.done || i.naturalWidth) ? f : ''; };
const drawn = c => scene(group(c), c.key);
/** The colour on which its name stands: that of the picture there, as light as paper. */
const tones = new WeakMap();
function tone(c) {
  if (c.add || c.none) return mix(C.pa, WHITE, .4); const own = cover(c), i = own ? image(own, late) : drawn(c), had = tones.get(i); if (had) return had;
  if (own && !i.done) return mix(C.pa, C.pb, .5);
  const [wide, h] = own ? [i.naturalWidth, i.naturalHeight] : [i.width, i.height], w = Math.min(wide, h * BIG.w / BIG.h), [, t] = make(1, 1, 1); t.drawImage(i, (wide - w) / 2 + w * .6, 0, w * .4, h, 0, 0, 1, 1);
  const [r, g, a] = t.getImageData(0, 0, 1, 1).data, mid = (Math.max(r, g, a) + Math.min(r, g, a)) / 2, k = Math.min(1.1, 25 / (Math.max(r, g, a) - Math.min(r, g, a) || 1)), v = [r, g, a].map(v => 229 + (v - mid) * k); tones.set(i, v); return v;
}
/** So large that all of it stands in one line. */
const ruler = document.createElement('canvas').getContext('2d');
const letters = name => { ruler.font = `900 100px ${getComputedStyle(document.body).fontFamily}`; return Math.min(G.big, (G.h - (G.ph ? 60 : 78 * G.soft)) / (ruler.measureText(name).width / 100 + [...name].length * .05)); };
/** Whose it is and what it will do, before the player lets it in. */
function back(c) {
  const q = c.card || c.guest; if (!q) return '';
  const d = q.new?.keys ? q.new : q.does, words = (d?.keys || []).slice(0, 4).map(([n, k]) => `<p><kbd>${esc(k.replace(/\+/g, ' '))}</kbd>${esc(n)}</p>`).join('');
  return `<h3>${esc(q.author || q.repo || '')}</h3><p>${c.card && !q.community ? '第三方插件 · 未审核' : '第三方插件'}</p>${words}${d?.from?.length ? `<p>从 ${esc(d.from.join('、'))} 下载数据</p>` : ''}${q.repo ? `<small>${esc(q.repo)}</small>` : ''}`;
}
/** `more`: what else is written on it. */
function face(c, more = `${c.new && c.has ? '<em>更新</em>' : ''}<div class="kbk">${back(c)}</div>`) {
  const t = tone(c), own = cover(c), pic = own ? `<i class="kpc" style="background-image:url('${esc(own)}')"></i>` : c.add ? '' : '<canvas class="kpc"></canvas>';
  const cold = c.done != null, inner = t => `${pic}<i class="kgr" style="background:linear-gradient(90deg,${css(t, 0)},${css(t, .92)} 42%,${css(t, .97)})"></i>`;
  return `<div class="kup"><canvas class="ksd"></canvas><div class="kfc"><div class="kin">${inner(cold ? mix(C.pa, WHITE, .4) : t)}</div>${cold ? `<div class="kfu"><div class="kin">${inner(t)}</div></div><s></s>` : ''}<b style="font-size:${letters(c.name).toFixed(1)}px">${esc(c.name)}</b><i class="krs"></i>${c.add && !c.card && c.done == null ? `<div class="kad"><input value="${esc(address)}" placeholder="GitHub 仓库地址" aria-label="GitHub 仓库地址" spellcheck="false" maxlength="200">${c.why ? `<p>${esc(c.why)}</p>` : ''}</div>` : ''}${more}</div></div>`;
}
/** Draws into the card `o.e` what has changed of it: its scene, its thick side and, if it `shows` it, the thing before it. */
function paint(o, c, shows) {
  const { e } = o, t = tone(c), side_ = `${c.on} ${c.has} ${t}`;
  if (o.side !== side_) { o.side = side_; const v = c.on ? mix(t, C.mid, .38) : C.side; copy($('.ksd', e), side(v, !!c.on, !c.has)); e.style.setProperty('--sc', css(mix(v, WHITE, .75))); for (const p of $$('canvas.kpc', e)) copy(p, drawn(c)); }
  if (c.done != null) e.style.setProperty('--l', `${(G.h * (1 - c.done)).toFixed(1)}px`);
  const s = shows ? steps(c) : null; if (s === o.thing) return; $('.ktg', e)?.remove(); o.thing = s;
  if (s) { const v = document.createElement('canvas'); copy(v, s.e); v.className = 'ktg'; v.style.cssText = `left:${s.x.toFixed(1)}px;top:${s.y.toFixed(1)}px;width:${s.w}px;height:${s.h}px;transform-origin:${(s.cx - s.x).toFixed(1)}px ${(s.cy - s.y).toFixed(1)}px`; $('.kup', e).append(v); }
}
const sizes = e => { for (const [n, v] of Object.entries({ x: G.x, y: G.y, w: G.w, h: G.h, sp: G.spine, rim: G.rim, rd: G.r, nt: G.top })) e.style.setProperty(`--${n}`, `${v.toFixed(2)}px`); };
/** The same cards in the hand of the first page: `box` holds them, `wide` is how wide one is, and `f` is called when a picture for them has come. */
export function inhand(box, wide, f) {
  measure(wide); wake = f; sizes(box); const l = whole();
  return { of: id => l.find(c => c.key === id), face, paint: (e, c, shows) => { const o = e.held || (e.held = { e, side: '', thing: null }); e.classList.toggle('on', !!c.on); e.classList.toggle('glass', !c.has); paint(o, c, shows); } };
}
/** What can be done with the chosen one. */
function verb(c) {
  const go = (act, word, why = '') => `<button class="go" data-act="${act}" title="${esc(why)}">${word}</button>`, qt = (act, word) => `<button class="qt" data-act="${act}">${word}</button>`, says = (t, why = '') => `<p title="${esc(why)}">${esc(t)}</p>`;
  if (c.none) return !find && !M.shop.looks && M.shop.why ? says('列表没加载出来', M.shop.why) + go('look', '重试') : `<b>${find ? '没找到' : M.shop.looks ? '正在检查' : '还没有插件'}</b>`;
  if (c.done != null) return `<b class="num">下载中 ${percent(c.done)}%</b>${c.ours ? '' : qt('refuse', '取消')}`;
  if (c.bad) return says(c.bad.known ? c.bad.why : '插件打不开') + (c.bad.known ? qt('drop', '删除') : M.shop.news ? go('mend', '重新下载') : '');
  if (c.card) return qt('refuse', '取消') + go('accept', c.card.old ? '更新' : '安装');
  if (c.add) return qt('refuse', '取消') + go('bring', address.trim() ? '下载' : '选择文件');
  if (c.ours?.early) return says('需要新版 Buoy') + go('buoy', '更新 Buoy');
  if (c.why) return says(c.ours ? '没下完' : c.why, c.why) + go('take', c.ours ? '继续下载' : '重试');
  if (!c.has) return (c.guest ? `<p><small>第三方插件</small>${esc(c.guest.author || '')}</p>` : '') + go('take', '下载', mb(c.ours?.size || c.guest?.size || 0));
  const v = c.ours?.version || c.guest?.version;
  return `<button class="swt ${c.on ? 'on' : ''}" data-act="${c.on ? 'away' : 'take'}" role="switch" aria-checked="${!!c.on}"><i>${sign(I.tick, 14, 3.5)}</i>启用</button>` + (c.on && c.new ? `${typeof c.new === 'string' ? `<span class="num">新版 ${esc(c.new)}</span>` : ''}${go('take', '更新')}` : `${v ? `<span class="num">版本 ${esc(v)}</span>` : ''}${c.on ? '' : round('drop', I.bin, '删除')}`);
}

/* ---- the row ---- */
/** Where the row stands: the card `pos` is in front, and between two while it moves. `cards`: those in sight, by their keys. */
let pos = 0, cards = new Map(), list = [], frame = 0, last = 0, hand = null, ends = 1;
const near = l => { const n = Math.floor(Math.min(pos, at)) - 1, m = Math.ceil(Math.max(pos, Math.min(at, pos + 2))) + ends; return [Math.max(0, n), Math.min(l.length - 1, m)]; };
/** Lays the cards that are in sight into the row, and takes away the others. */
function fill() {
  const [from, to] = near(list), row = $('.kro', root), keep = new Set();
  for (let i = from; i <= to; i++) {
    const c = list[i]; let o = cards.get(c.key); keep.add(c.key);
    if (!o) {
      const e = document.createElement('div'), f = document.createElement('div'); e.className = 'cd big'; f.className = 'kfo'; e.dataset.key = c.key; e.dataset.act = 'deal'; e.setAttribute('role', 'button'); f.innerHTML = '<canvas></canvas><canvas class="kli"></canvas>'; row.append(f, e);
      o = { e, f, i, off: 0, lift: c.on ? 1 : 0, html: '', side: '', thing: null }; cards.set(c.key, o); [false, true].forEach((lit, j) => copy($$('canvas', f)[j], foot(lit))); f.style.cssText = `width:${FOOT.l + G.w + FOOT.r}px;height:${FOOT.f + G.th + 110}px`;
      if (c.add) e.classList.add('knw');
    }
    o.i = i; o.c = c; dressed(o, c);
  }
  for (const [k, o] of cards) if (!keep.has(k)) { o.e.remove(); o.f.remove(); cards.delete(k); }
}
const copy = (e, of) => { e.width = of.width; e.height = of.height; e.getContext('2d').drawImage(of, 0, 0); };
function dressed(o, c) {
  const { e } = o, mid = o.i === at, html = c.none ? '' : face(c);
  if (o.html !== html && !(o.html && c.add && document.activeElement?.matches('.kad input') && e.contains(document.activeElement) && !c.why && c.done == null && !c.card)) { e.innerHTML = o.html = html; o.side = ''; o.thing = null; }
  e.classList.toggle('mid', mid); e.classList.toggle('gone1', o.i < at); e.classList.toggle('on', !!c.on); e.classList.toggle('glass', !c.has); e.classList.toggle('shows', mid && (!!c.card || open_ === c.key)); o.f.classList.toggle('on', !!c.on); e.tabIndex = mid ? 0 : -1; e.setAttribute('aria-label', c.name); e.hidden = !!c.none;
  // Only the first two show what stands before them.
  if (!c.none) paint(o, c, Math.abs(o.i - at) < 3);
}
/** Everything where it is now. */
function place() {
  const g = G, n = list.length, zoom = +$('#win').style.zoom || 1, turn = z => (E.P - z) / (E.P - z + g.th), first = 1 - turn(0), w = g.w - g.spine;
  for (const o of cards.values()) {
    const d = o.i - pos + o.off, z = deep(d), [x, y, s] = E.see([g.x, g.y - g.h, z]); o.e.style.transform = `translate(${x.toFixed(2)}px,${y.toFixed(2)}px) scale(${s.toFixed(5)})`;
    o.e.style.zIndex = 2 * (n - o.i) + 2; o.f.style.zIndex = 2 * (n - o.i) + 1; o.f.style.transform = E.plane([g.x - FOOT.l, g.y, z + FOOT.f], [1, 0, 0], [0, 0, -1]); const seen = d < 0 ? Math.max(0, 1 + d * 2.6, -5 * d - 4.2) : 1; o.e.style.opacity = seen.toFixed(3); o.f.style.opacity = Math.max(0, Math.min(1, 1 + d * 5));
    // So far behind the word could not be read.
    o.e.classList.toggle('mute', s * (S.tall ? 20 : 27) * zoom < (S.tall ? 13 : 12)); if (o.c.none) continue;
    $('.ksd', o.e).style.transform = `scaleX(${(d < 0 ? 1 + d * .52 : (g.r + (1 - turn(z)) / first * (g.th * .82)) / (g.r + g.th * .82)).toFixed(4)})`;
    const t = o.thing; if (!t) continue; const e = $('.ktg', o.e), q = Math.max(0, Math.min(1, d));
    if (t.land) { const k = (.93 + .07 * o.lift) * (1 - .3 * q); e.style.transform = `translateY(${(-10 * (1 - o.lift)).toFixed(1)}px) scale(${k.toFixed(4)})`; e.style.opacity = Math.max(0, 1 - q * 2.4).toFixed(3); continue; }
    const cx = (w / 2 * (.93 + .11 * (1 - o.lift))) * (1 - q) + g.w * .635 * q, cy = -g.h * (.47 - .22 * q), k = (.885 + .115 * o.lift) * (1 - .42 * q), [a, b, r] = E.see([g.x + cx, g.y + cy, z + g.out * (.25 + .75 * o.lift)]);
    e.style.transform = `translate(${((a - x) / s - t.cx).toFixed(2)}px,${((b - y) / s - t.cy).toFixed(2)}px) scale(${(k * r / t.s / s).toFixed(4)})`; e.style.opacity = Math.max(0, Math.min(1, S.tall ? 1 - d * 2.4 : (1.8 - d) * 1.4) * (o.c.has || o.c.add || o.c.done != null ? 1 : .93)).toFixed(3);
  }
}
/** Goes on until all stands: the row at its card, cards that others came between, and what has just been switched on or off. */
function run() { if (calm.matches) { settle(); return; } if (!frame) { last = 0; root.classList.add('moves'); frame = requestAnimationFrame(tick); } }
function settle() { pos = at; for (const o of cards.values()) { o.off = 0; o.lift = o.c.on ? 1 : 0; } root.classList.remove('moves'); fill(); place(); }
function tick(now) {
  frame = 0; if (!root.isConnected) return; const dt = Math.min(.05, last ? (now - last) / 1e3 : .016), k = 1 - Math.exp(-dt * 10), was = Math.floor(pos); last = now;
  let busy = !!hand?.far; if (!busy) { pos += (at - pos) * k; busy = Math.abs(at - pos) > .003; }
  for (const o of cards.values()) { const to = o.c.on ? 1 : 0; o.off *= 1 - k; o.lift += (to - o.lift) * k; busy = busy || Math.abs(o.off) > .003 || Math.abs(o.lift - to) > .004; }
  if (!busy) return settle();
  if (Math.floor(pos) !== was) fill(); place(); frame = requestAnimationFrame(tick);
}

/* ---- the page ---- */
/** The art begins behind the chosen card and lies so that what counts in it is seen above the row; with one card it has all of the right side. */
function scenery(alone) {
  const p = art(S.game); if (!p) return stage(null, null); const { W, H, tall } = S, [cl, cr] = S.cut;
  const [tx, ty, foot] = tall ? [.56, .2, .7] : alone ? [.75, .42, 1] : [.76, .21, .8], h = Math.max(ty / Math.max(.1, p.y), (foot - ty) / Math.max(.4, 1 - p.y), foot) * H, w = Math.max(h * p.wide, tall ? W : W * Math.max(alone ? 1.1 : .98, Math.min(alone ? 1.3 : 1.6, (tx - .17) / Math.max(.1, p.x)))), k = w / p.wide;
  return stage([Math.max(W + cr - w, Math.min(tall ? -cl : W * .17, tx * W - p.x * w)), Math.max(H * foot - k, Math.min(0, ty * H - p.y * k)), w]);
}
export function draw(r) {
  root = r; draw.was = {}; cards = new Map(); hand = null; cancelAnimationFrame(frame); frame = 0; measure(); wake = () => { if (root.isConnected) update(); }; ends = sight();
  root.innerHTML = `<div class="ksc"></div><div class="tabs" role="tablist"></div><input class="kas" value="${esc(find)}" placeholder="搜索插件" aria-label="搜索插件" spellcheck="false" hidden><div class="kro"><div class="klp"></div></div>${nav('deck')}`;
  sizes(root);
  const [, y, s] = E.see([G.x, G.y, G.lip]); $('.klp', root).style.cssText = `left:${G.x}px;top:${y.toFixed(1)}px;width:${G.w}px;height:${(G.box * s).toFixed(1)}px`;
  drag(root); here(); pos = at + (draw.fresh && !calm.matches ? -.9 : 0); draw.fresh = false; update();
}
/** From outside: at what can be had, if there is something. */
export function begin() {
  find = tag = open_ = wants = ''; seek = adding = false; spot = 0; const l = all(), i = l.findIndex(c => c.add), j = l.findIndex(c => c.new), k = l.findIndex(c => !c.on && !c.bad && !c.none); at = i >= 0 ? i : j >= 0 ? j : Math.max(0, k); chosen = l[at].key; draw.fresh = true;
}
export function update() {
  const w = draw.was, was = pos, before = new Map([...cards].map(([k, o]) => [k, o.i - pos + o.off])), [l, c] = here(), one = whole().length < 2 && !stray() && !adding; list = l;
  // A box that runs on without end for one card, or for none, would be all that is seen.
  const lone = l.length < 2, lies = scenery(one) + lone; if (lies !== w.lies) { const e = $('.ksc', root); if (w.lies?.endsWith(String(lone)) && $('.kbx', e)) $('.scene', e).outerHTML = scenery(one); else { e.innerHTML = scenery(one); e.append(box(lone)); } w.lies = lies; root.classList.toggle('sole', one); }
  if (Math.abs(at - pos) > 6) pos = at + Math.sign(pos - at) * 3; if (hand && was !== pos) hand.pos += pos - was;
  fill(); for (const [k, o] of cards) { const d = before.get(k); if (d !== undefined) { o.off = d - (o.i - pos); if (Math.abs(o.off) > 8) o.off = 0; } }
  const say = verb(c), el = $('.klp', root); if (say !== w.say) { const had = el.contains(document.activeElement) && document.activeElement.dataset.act; el.innerHTML = w.say = say; if (had) ($(`[data-act="${had}"]`, el) || $('button', el))?.focus(); } el.style.zIndex = 2 * (l.length - at) + 3;
  // What is seen as a whole needs neither to be looked for nor sorted.
  const every = whole(), groups = [...Object.keys(TAGS), REST].map(t => [t, every.filter(c => group(c) === t).length]).filter(g => g[1]), tabs = every.length > SEEK && groups.length > 1 && !seek ? [['', every.length], ...groups].map(([t, n]) => `<button role="tab" aria-selected="${t === tag}" class="${t === tag ? 'on' : ''}" data-act="tab" data-to="${t}">${t ? TAGS[t] || '其他' : '全部'}${every.length > COUNT && !S.tall ? `<small class="num">${n}</small>` : ''}</button>`).join('') : '';
  if (tabs !== w.tabs) { const e = $('.tabs', root), x = e.scrollLeft; e.innerHTML = w.tabs = tabs; e.scrollLeft = x; }
  $('.kas', root).hidden = !seek; root.classList.toggle('finds', !!tabs || seek);
  place(); run();
}
/** Whether what the player asked for here is in his hand now. */
export function came() { if (!wants || !root) return false; const c = whole().find(c => c.key === wants); if (!c || !c.on || c.new || c.done != null) return false; wants = ''; return true; }
/** What a hand at the window or a controller can do besides: only where there are more than can be seen at once. */
export const tools = () => (phone || list.some(c => c.add) ? '' : plus('import', '导入')) + (seek || whole().length > SEEK ? `<button class="ic" data-act="seek" title="搜索插件" aria-label="搜索插件">${sign(I.find, 25)}</button>` : '');
/** A swipe comes without an event: the row has followed the finger already. */
export function wheel(by) { step(by); }
/** Whoever goes on from a card that asks him, or that could not be fetched, does not want it; what is still coming goes on without him. */
function step(by) {
  const [l, c] = here(), to = Math.max(0, Math.min(l.length - 1, at + by)); if (to === at) return run();
  // The one that comes back is in the window at once, or a controller would not find it.
  if (to < at && pos === at) pos -= .13;
  if (!c.ours && (c.card || c.why || c.add && c.done == null)) { const key = l[to].key; adding = false; refuse(); at = to; chosen = key; } else { at = to; chosen = l[at].key; }
  const held = document.activeElement?.closest('.cd'); wants = open_ = ''; update(); if (held) $('.cd.mid', root)?.focus({ preventScroll: true });
}
function refuse() { if (!M.guests.now) return; M.guests.now = null; tell({ do: 'refuse' }); }

/** The row goes with the finger or the mouse, along the way on which the next card comes; let go, it goes on to the next one. Beyond its ends it gives a little. */
function drag(r) {
  const z = () => +$('#win').style.zoom || 1, way = () => { const [a, b] = E.see([G.x, G.y, deep(1)]); return [G.x - a, G.y - b]; };
  r.addEventListener('pointerdown', e => { if (!e.isPrimary || e.button || e.target.closest('input,.tabs,#tools')) return; hand = { id: e.pointerId, x: e.clientX, y: e.clientY, pos, v: 0, t: e.timeStamp, far: false, still: e.pointerType === 'mouse' ? 5 : 16 }; });
  r.addEventListener('pointermove', e => {
    if (hand?.id !== e.pointerId) return; const dx = (e.clientX - hand.x) / z(), dy = (e.clientY - hand.y) / z();
    if (!hand.far) { if (Math.hypot(e.clientX - hand.x, e.clientY - hand.y) <= hand.still) return; hand.far = true; hand.x = e.clientX; hand.y = e.clientY; hand.pos = pos; r.setPointerCapture(e.pointerId); return run(); }
    const [a, b] = way(), last = list.length - 1; let to = hand.pos + (dx * a + dy * b) / (a * a + b * b); if (to < 0) to /= 4; else if (to > last) to = last + (to - last) / 4;
    const dt = Math.max(1, e.timeStamp - hand.t); hand.v = hand.v * .6 + (to - pos) / dt * .4; hand.t = e.timeStamp; const was = Math.floor(pos); pos = to; if (calm.matches) { if (Math.floor(pos) !== was) fill(); place(); }
  });
  const up = e => { if (hand?.id !== e.pointerId) return; const h = hand; hand = null; if (!h.far) return; const v = e.timeStamp - h.t > 80 ? 0 : h.v, to = Math.max(0, Math.min(list.length - 1, Math.round(pos + v * 170))); if (to === at) run(); else step(to - at); };
  r.addEventListener('pointerup', up); r.addEventListener('pointercancel', up);
}
function look_() { seek = true; $('.kas', root).hidden = false; update(); $('.kas', root).focus(); }
export function key(e) {
  if (e.isComposing) return;
  if (e.target.matches('.kad input')) { if (e.key === 'Enter') DO.bring(); return; }
  if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') { if (e.target.matches('.kas') && find) return; e.preventDefault(); return step(e.key === 'ArrowLeft' ? -1 : 1); }
  if ((e.key === 'Home' || e.key === 'End') && !e.target.matches('input')) return step(e.key === 'Home' ? -at : list.length);
  if (e.key === 'Enter' && !e.target.closest('button')) return $('.klp .go,.klp .swt', root)?.click();
  // Whoever types looks for something.
  if (e.key.length === 1 && e.key !== ' ' && !e.ctrlKey && !e.altKey && !e.metaKey && !e.target.matches('input') && (seek || whole().length > SEEK)) look_();
}
export function input(e) { if (e.target.matches('.kas')) { find = e.target.value.trim(); tag = chosen = open_ = ''; at = pos = 0; update(); } else if (e.target.matches('.kad input')) { address = e.target.value; update(); } }
/** A press on nothing ends the search. */
export const beside = e => { if (seek && !e.target.closest('input')) shut(); };
/** False: nothing to shut here. */
export function shut() {
  const [, c] = here();
  if (c.add || c.card || c.done != null && !c.ours) { DO.refuse(); return true; } if (open_) { open_ = ''; update(); return true; }
  if (seek) { seek = false; find = $('.kas', root).value = ''; update(); return true; } if (tag) { DO.tab({ to: '' }); return true; } return false;
}

export const DO = {
  deal: (d, e, go) => {
    const [l, c] = here(), i = l.findIndex(c => c.key === d.key); if (i < 0 || c.none) return; if (i !== at) return step(i - at);
    if (c.add && !c.card) return $('.kad input', root)?.focus(); if (c.guest || c.card) { open_ = open_ ? '' : c.key; return update(); }
    if (c.on && !c.new) { if (c.p.choice || c.p.map || seats().find(s => s.id === c.key)?.fetch.some(f => f.whole)) { look(c.key); go('map'); } } else $('.klp .go,.klp .swt', root)?.click();
  },
  tab: d => { tag = d.to; chosen = open_ = ''; at = pos = 0; update(); $('.tabs .on', root)?.scrollIntoView({ block: 'nearest', inline: 'nearest' }); },
  seek: () => { if (seek) shut(); else look_(); },
  import: () => { adding = true; spot = at; tag = find = open_ = ''; seek = false; chosen = 'import'; update(); $('.kad input', root)?.focus({ preventScroll: true }); },
  take: () => {
    const [, c] = here(); if (c.none) return; wants = c.key;
    if (c.ours) { if (!c.has || c.new) { c.ours.done = 0; c.ours.why = null; tell({ do: 'get', id: c.key }); } else { c.ours.on = true; tell({ do: 'use', id: c.key, on: true }); } }
    else if (!c.has) tell({ do: 'add', how: 'community', community: c.key }); else if (c.new && c.on) tell({ do: 'add', how: 'id', id: c.key }); else { c.guest.on = true; tell({ do: 'use', id: c.key, on: true }); }
    update();
  },
  away: () => { const [, c] = here(); (c.ours || c.guest).on = false; wants = ''; tell({ do: 'use', id: c.key, on: false }); update(); },
  look: () => { M.shop.looks = true; M.shop.why = null; tell({ do: 'look' }); update(); },
  mend: () => tell({ do: 'renew', what: 'plugins' }),
  drop: (d, e, go) => { const [, c] = here(), id = c.bad ? c.bad.id : c.key; S.sure = { text: `删除「${c.name}」？`, small: '记录会留着', word: '删除', no: '留着', red: true, tell: { do: 'remove', id } }; go(); },
  /** From an address, or from a file that the window asks for. */
  bring: () => address.trim() ? tell({ do: 'add', how: 'repo', repo: address.trim() }) : tell({ do: 'add', how: 'file' }),
  accept: () => { const [, c] = here(); wants = c.card.id; address = open_ = ''; adding = false; M.guests.now = null; tell({ do: 'accept' }); update(); },
  refuse: () => { adding = false; wants = open_ = ''; refuse(); update(); },
};

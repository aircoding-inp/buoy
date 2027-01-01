// The routes of the game: the one the program makes, those of the player, those that others have published, and the ways to a new one.
// The chosen one is a band: it begins as the plate on which its name stands, climbs onto the piece of land that lies around it, and runs there from
// place to place. The others are strands with their names on them, which go under that land. How all of it lies in space is reckoned by space.js, and
// each thing is drawn once onto a canvas that then only moves.
import { $, $$, I, M, S, art, awake, dress, esc, phone, sign, tell } from './base.js';
import { hear, land, there } from './land.js';
import { another, follow, followed, km, read, routes, set, titled, trail, world } from './own.js';
import { tour } from './lead.js';
import { measure } from './trace.js';
import { stage } from './nav.js';
import { above, hull } from './space.js';
import { show } from './route.js';
import * as net from './commons.js';

const TAU = Math.PI * 2, MORE = '<g fill="currentColor" stroke="none"><circle cx="5" cy="12" r="2.300"/><circle cx="12" cy="12" r="2.300"/><circle cx="19" cy="12" r="2.300"/></g>';
/** `at`: the chosen one; `names`: what he types as its name; `find`: what he looks for, in the field that is there while he `asks`; `tab`: whose are
    seen; `was`: what each part of the page shows. */
let root, at = 0, first = false, names = null, known = null, find = '', asks = false, tab = '', menu = false, was = {};

/* ---- which there are ---- */
const program = c => c.key === 'auto' || c.key === 'high';
/** All of them in their order; the quick choice on the map has the same (lead.js). */
export function whole() {
  // One that he has taken stands among those of the others for as long as it is there.
  const theirs = net.others('routes'), there_ = new Set(theirs.map(o => o.id)), t = trail();
  const l = Object.entries(routes()).filter(([, r]) => r.stops.length && !there_.has(r.from)).map(([id, r]) => ({ key: id, r, name: titled(r) })).sort((a, b) => (b.r.at || 0) - (a.r.at || 0));
  return [{ key: 'auto', name: '自动路线' }, ...tour().heights ? [{ key: 'high', name: '先高后低' }] : [], ...t ? [{ key: 'trail', t, name: '上次走过的路' }] : [], ...l, ...theirs.map(o => ({ key: '@' + o.id, o, name: o.name || '路线' }))];
}
/** Whether he goes along it, and how many places it has. */
export const uses = c => { const now = followed(); return c.r ? c.key === now : c.o ? c.o.id === routes()[now]?.from : c.key === 'auto' && !now; };
export const count = c => c.o ? c.o.number : c.r || c.t ? (c.r || c.t).stops.filter(s => s.id).length : program(c) ? tour().left : 0;
const TABS = [['', '全部', () => true], ['mine', '我的', c => c.r || c.t], ['theirs', '大家的', c => c.o]];
function all() {
  const l = whole(); if (find) { const some = l.filter(c => (c.r || c.o) && net.hits(find, c, `route/${c.key}`)); return some.length ? some : [net.none(find, 'route')]; }
  const some = l.filter(TABS.find(t => t[0] === tab)[2]); if (some.length) return some; tab = ''; return l;
}
const ready = () => !!there() && !!land.all()?.area;
/** What is known of one: whether he follows it, its stops in order, and what is said of it. `key`: another whenever it runs another way. */
function about(c) {
  if (c.none) return { on: false, stops: [], facts: [], key: 'none' };
  const auto = program(c) && tour(c.key === 'high'), r = c.r || c.t, a = land.all();
  const stops = r ? r.stops : auto ? auto.places.map(p => ({ id: p.id, chart: a.charts[p.on[0]].id, x: p.x, y: p.y })) : c.o.line.length ? c.o.line.map(([x, y, jump]) => ({ chart: c.o.chart, x, y, how: jump ? 'teleport' : '' })) : [c.o];
  const on = uses(c), m = !auto && measure(stops, (r || c.o).loop, world), by = (c.r || c.o)?.by;
  // Of a long way only the beginning is known, so nobody knows how long all of it is.
  const long = auto ? auto.ready && auto.places.length === auto.left && auto.long : m.long, n = count(c), number = n || !r ? `${n} 处` : '';
  return { on, stops, loop: !!(r || c.o)?.loop, number, by, key: `${c.key} ${auto ? auto.places.map(p => p.i).join() : r ? JSON.stringify([r.stops, r.loop]) : c.o.line.length}`,
    facts: [on && '使用中', by, c.r?.after != null && `改自${c.r.after ? ' ' + c.r.after : '其他玩家'}`, number, long > 0 && km(long), c.r && net.stands(`route/${c.key}`)].filter(Boolean) };
}

/* ---- where everything stands, in the units of the design ---- */
const mix = (a, b, t) => a + (b - a) * t, soft = t => { t = Math.min(1, Math.max(0, t)); return t * t * (3 - 2 * t); }, f1 = n => +n.toFixed(1);
/** How wide a line is, in its own height: before the font is there nothing can be measured. */
const em = t => [...t].reduce((n, c) => n + (c > '⺀' ? 1 : /[A-Z@%&]/.test(c) ? .72 : /[ .,:;'!|il]/.test(c) ? .32 : .58), 0);
const clip = (t, room) => { if (em(t) <= room) return t; let s = ''; for (const c of t) { if (em(s + c) + 1 > room) break; s += c; } return em(s) < 2 ? '' : s.trim() + '…'; };
const bez = (a, b, c, d, n) => Array.from({ length: n + 1 }, (_, i) => { const t = i / n, u = 1 - t; return [0, 1].map(j => u ** 3 * a[j] + 3 * u * u * t * b[j] + 3 * u * t * t * c[j] + t ** 3 * d[j]); });
/** `X`: the left axis, `box`: what the route fills, `name`: where its name begins, `by`, `bh`, `bw`: the plate, as wide as the name needs it, which is
    written `fs` large and no wider than `wide`, `ny`: the line of the new ones, `t`, `d`: how the land leans, see above() in space.js. `alone`: there is
    no other route. */
function place(alone, title) {
  const W = S.W, H = S.H, ph = S.tall, more = W - 1216, free = ph ? (H - 866) * .36 : (H - 760) * .4, name = ph ? (alone ? 572 : 443) + free : (alone ? 327 : 274) + free, bh = ph ? 134 : 150, by = name - 12, n = em(title), slack = /[a-z]/i.test(title) ? 1.16 : 1.06, wide = ph ? 226 : 268;
  // In one line if it can be read there, or in two, or three.
  const one = Math.min(ph ? 34 : 42, wide / n), rows = one >= (ph ? 24 : 28) ? 1 : 2 * wide / n / slack < 19 ? 3 : 2, fs = rows < 2 ? one : rows < 3 ? Math.min(ph ? 22 : 24, 2 * wide / n / slack) : Math.max(15.5, Math.min(18.5, 3 * wide / n / slack)), bw = Math.round(Math.max(ph ? 214 : 250, (rows > 1 ? wide : n * fs) + (ph ? 74 : 82)));
  return { W, H, ph, alone, name, bh, by, bw, wide, rows, fs, X: ph ? 20 : 170, ny: ph ? Math.min(H - 42, alone ? by + bh + 106 : H) : H - 60, t: ph ? alone ? 32 : 44 : 47, d: ph ? alone ? 920 : 720 : 980,
    box: ph ? alone ? [29, 200, W - 29, 500 + free] : [41, 190, W - 41, 376 + free] : alone ? [626 + more * .4, 167, W - 62, H - 92] : [631 + more * .5, 284 + free * .6, W - 70, H - 108] };
}
/** Whether this point lies over the land, whose places have `l` around them and which reaches `pad` further. */
const over = (l, [x, y], pad) => { let is = false; for (let i = 0, j = l.length - 1; i < l.length; j = i++) {
  const [a, b] = l[i], [c, d] = l[j], t = Math.max(0, Math.min(1, ((x - a) * (c - a) + (y - b) * (d - b)) / ((c - a) ** 2 + (d - b) ** 2 || 1))); if (Math.hypot(a + (c - a) * t - x, b + (d - b) * t - y) < pad) return true;
  if (b > y !== d > y && x < (c - a) * (y - b) / (d - b) + a) is = !is;
} return is; };
/** How free the places lie at this scale, 1 for as free as there is, when each is as wide as `wide`. */
const thick = (l, k, lean, wide) => { let n = 0; l.forEach((p, i) => { let near = wide; for (let j = 0; j < i; j++) near = Math.min(near, Math.hypot(p.x - l[j].x, (p.y - l[j].y) * lean) * k); n += 1 - near / wide; }); return Math.exp(-n / l.length * 1.6); };
/** Where a way goes on of which only the first `n` are shown: as far as a quarter of what those take up, or null if that is all of it. */
function rest(l, n) {
  if (n >= l.length) return null; const size = Math.hypot(...['x', 'y'].map(k => { const v = l.slice(0, n).map(p => p[k]); return Math.max(...v) - Math.min(...v); })); let left = size * .24, p = l[n - 1]; const out = [p];
  for (const q of l.slice(n, n + 9)) { const d = Math.hypot(q.x - p.x, q.y - p.y), t = Math.min(1, left / (d || 1)); out.push({ x: mix(p.x, q.x, t), y: mix(p.y, q.y, t) }); left -= d; p = q; if (left <= 0) break; } return out;
}
/** The land before him, so near that the way fills the box, but no nearer than `near` pixels for a metre. It is turned a little: so that it fills it well, and
    the band comes to the first place without crossing the land. `some`: with how many of the stops that may be, of which the best is `n`. */
function lie(stops, g, near, some = [stops.length]) {
  const [x0, y0, x1, y1] = g.box, X = (x0 + x1) / 2, Y = (y0 + y1) / 2, lean = Math.cos(g.t * Math.PI / 180), full = g.ph ? 16 : 24, pad = g.ph ? 24 : 36; let best = null;
  for (const n of some) {
    const some_ = stops.slice(0, n), l = hull([...some_, ...rest(stops, n) || []].map(p => [p.x, p.y])), pts = l.length > 1 ? l : [[stops[0].x, stops[0].y]], xs = pts.map(p => p[0]), ys = pts.map(p => p[1]), cx = (Math.min(...xs) + Math.max(...xs)) / 2, cy = (Math.min(...ys) + Math.max(...ys)) / 2, size = Math.hypot(Math.max(...xs) - Math.min(...xs), Math.max(...ys) - Math.min(...ys)) || 1;
    // A part of a way is as good as it is even: neither crowded nor mostly the walk to the next place.
    const far = some.length > 1 ? Math.max(...some_.slice(1).map((p, i) => Math.hypot(p.x - some_[i].x, p.y - some_[i].y))) / size : 0, even = (1 - Math.min(.5, Math.abs(n - full) * .012 * (some.length > 1))) * (1 - Math.max(0, far - .4)) * thick(some_, Math.min(near, .8 * Math.hypot(x1 - x0, y1 - y0) / size), lean, g.ph ? 24 : 34) ** (some.length > 1);
    for (const deg of [0, -9, 9, -20, 20, -34, 34, -48, 48, -62, 62, -78, 78, -95, 95, -115, 115]) {
      const a = deg * Math.PI / 180, c = Math.cos(a), s = Math.sin(a), to = (x, y) => [(x - cx) * c - (y - cy) * s, (x - cx) * s + (y - cy) * c], q = pts.map(p => to(...p)), u = q.map(p => p[0]), v = q.map(p => p[1] * lean), w = Math.max(...u) - Math.min(...u) || 1, h = Math.max(...v) - Math.min(...v) || 1, fit = Math.min((x1 - x0) / w, (y1 - y0) / h), k = Math.min(fit, near), mx = (Math.max(...u) + Math.min(...u)) / 2, my = (Math.max(...v) + Math.min(...v)) / 2;
      const seen = ([x, y]) => [X + (x - mx) * k, Y + (y * lean - my) * k], land = q.map(seen), at = seen(to(stops[0].x, stops[0].y)), way = reach(at, g, Y + h * k / 2); let on = 0; for (let i = 1; i < way.length; i++) if (over(land, way[i], pad)) on += Math.hypot(way[i][0] - way[i - 1][0], way[i][1] - way[i - 1][1]);
      const good = even * (k / fit) ** .5 * fit * size / (x1 - x0) ** .5 * (1 - Math.abs(deg) * .004) * Math.exp(-Math.max(0, on - pad * 1.3) / (x1 - x0) * 5) * (1 - (at[0] - X + w * k / 2) / (w * k) * (g.ph ? .05 : .2)); if (!best || good > best.good) best = { good, a, to, cx, cy, n, p: q };
    }
  }
  const { a, to, cx, cy, n, p } = best; let s = Math.min(20, near, (x1 - x0) / 110), dx = 0, dy = 0, cam; for (let i = 0; i < 700; i++) {
    cam = above({ c: [0, 0], o: [X + dx, Y + dy], s, t: g.t, d: g.d }); const q = p.map(v => cam.see(...v)), a = Math.min(...q.map(v => v[0])), b = Math.max(...q.map(v => v[0])), c = Math.min(...q.map(v => v[1])), e = Math.max(...q.map(v => v[1]));
    if (q.some(v => !(v[2] > 0)) || b - a > x1 - x0 || e - c > y1 - y0) { s *= .98; continue; } const u = X - (a + b) / 2, v = Y - (c + e) / 2; dx += u * .6; dy += v * .6; if (Math.abs(u) + Math.abs(v) < 1) { best.free = Math.max(0, Math.min((x1 - x0 - b + a) / 2, (y1 - y0 - e + c) / 2 * 1.6)); break; }
  }
  return { a, to, cx, cy, n, s, cam, free: best.free || 0 };
}
/** Places that would lie on each other are moved apart, a little, and not out of the box. */
function apart(q, r, most, [x0, y0, x1, y1]) {
  const o = q.map(p => [...p]); for (let t = 0; t < 120; t++) {
    for (let i = 0; i < o.length; i++) for (let j = i + 1; j < o.length; j++) { const dx = o[j][0] - o[i][0], dy = o[j][1] - o[i][1], d = Math.hypot(dx, dy) || .1, n = (r(o[i][2]) + r(o[j][2])) * 1.06; if (d < n) { const k = (n - d) / d / 4; o[i][0] -= dx * k; o[i][1] -= dy * k; o[j][0] += dx * k; o[j][1] += dy * k; } }
    o.forEach((p, i) => { const dx = p[0] - q[i][0], dy = p[1] - q[i][1], d = Math.hypot(dx, dy); if (d > most) { p[0] = q[i][0] + dx / d * most; p[1] = q[i][1] + dy / d * most; } p[0] = Math.max(x0, Math.min(x1, p[0])); p[1] = Math.max(y0, Math.min(y1, p[1])); });
  }
  return o;
}
/** A walked way has no corners: a curve through all of them, `n` steps from one to the next. */
function curve(l, n) {
  const o = []; for (let i = 0; i < l.length - 1; i++) { const p0 = l[i - 1] || l[i], p1 = l[i], p2 = l[i + 1], p3 = l[i + 2] || p2, c = [0, 1].map(j => [p1[j], p1[j] + (p2[j] - p0[j]) * .2, p2[j] - (p3[j] - p1[j]) * .2, p2[j]]); for (let s = 0; s < n; s++) { const t = s / n, u = 1 - t; o.push([...c.map(c => u ** 3 * c[0] + 3 * u * u * t * c[1] + 3 * u * t * t * c[2] + t ** 3 * c[3]), mix(p1[2], p2[2], t)]); } }
  return [...o, l[l.length - 1]];
}
/** The band from the plate to where the way begins, `low`: how far down the land comes. */
function reach([x, y], g, low) {
  const mid = g.by + g.bh / 2, from = [g.X + g.bw - 8, mid], W = g.W; if (!g.ph) { const a = x - from[0]; return bez(from, [from[0] + a * .74, mid], [x - Math.max(57, a * .32), y + (mid - y) * .1], [x, y], 70); }
  if (x > W * .55) return bez(from, [W + 51, mid + 4], [W + 20, y + 113], [x, y], 70);
  const h = Math.min(low + 35, g.name - 16), m = [W * .55, h]; return [...bez(from, [W + 12, mid + 2], [W - 4, h + 6], m, 50), ...bez(m, [m[0] - (m[0] - 14) * .7, h - 5], [Math.min(25, x - 8), y + (h - y) * .45], [x, y], 34).slice(1)];
}
/** How much of its width the band has lost at `t` of its way: it leaves the plate without a corner. */
const narrows = t => soft(1 - (1 - t) ** 1.9);
/** Which places a line by somebody else goes through: it says only where they are. */
const met = new Map();
function through(c, stops) {
  const a = land.all(), key = `${S.game} ${c.key}`; if (!c.o) return stops.map(s => s.id && a.place.get(s.id));
  if (!met.has(key)) { const own = a.charts[a.chart.get(c.o.chart)]?.places || []; met.set(key, stops.map(s => own.find(p => Math.abs(p.x - s.x) + Math.abs(p.y - s.y) < 1.5)?.id)); }
  return met.get(key).map(id => id && a.place.get(id));
}
/** On which chart most of it lies, and how many metres one pixel of the finest picture of that is: 0 if it has none, undefined as long as nobody knows. */
function ground(stops) { const a = land.all(), n = new Map(); for (const s of stops) n.set(s.chart, (n.get(s.chart) || 0) + 1); return a.chart.get([...n].sort((x, y) => y[1] - x[1])[0]?.[0]); }
const grains = new Map();
function grain(chart) {
  // What a picture is called here is known only as long as somebody asks for it, so what was learned of it is kept.
  const name = land.all().charts[chart].picture, file = name && M.open.pictures[name], key = `${S.game} ${name}`, o = grains.get(key) || {}; if (!name) return 0;
  if (file && o.file !== file) { grains.set(key, o); o.file = file; fetch('shelf/' + file).then(r => r.json()).then(p => Math.min(...p.levels.map(l => l.per)), () => 0).then(per => { o.per = per > 0 && per < 1e9 ? per : 0; update(); }); }
  return o.per;
}
/** The route as it is seen. `runs`: points [x, y, half width], another run after each teleport; `spots`: the places that are shown; `thin`: the band from
    the plate to the first one. Of a long way of the program only the beginning is there, and `next` is how it goes on. Without a stop on any known ground null. */
function trace(c, i, g, chart, per) {
  const a = land.all(), own = a.charts[chart].in, of = through(c, i.stops); let l = i.stops.map((s, j) => ({ ...s, p: of[j] })).filter(s => world(s.chart) === own);
  // The program's own way begins where he stands, if that is near.
  const he = program(c) && M.open.here; if (he && world(he.on || he.chart) === own && Math.hypot(he.x - l[0].x, he.y - l[0].y) < 60) l.unshift({ x: he.x, y: he.y, he: true });
  const all = l, most = g.ph ? 26 : 38, L = lie(l, g, per ? 2.6 / per : 1e9, program(c) && l.length > 46 ? Array.from({ length: most - 9 }, (_, j) => j + 10) : undefined), next = rest(l, L.n); l = l.slice(0, L.n);
  const raw = l.map(p => L.cam.see(...L.to(p.x, p.y))), marked = l.filter(s => s.p).length, few = marked < 46 && l.length < 120, line = raw.reduce((s, p, i) => s + (i ? Math.hypot(p[0] - raw[i - 1][0], p[1] - raw[i - 1][1]) : 0), 0) || 1, room = (g.box[2] - g.box[0]) * (g.box[3] - g.box[1]);
  // The band is as thick as the way leaves room for, and the places as large.
  const base = few ? g.ph ? 3.4 : 5.2 : Math.min(g.ph ? 2 : 3, Math.max(g.ph ? 1.1 : 1.6, .06 * room / line)), wide = z => base * Math.min(1.4, Math.max(.65, z)), R = few ? Math.min(g.ph ? 13.8 : 19, (g.ph ? 64 : 99) / Math.sqrt(marked || 1)) : g.ph ? 8.8 : 12.4, size = z => R * Math.min(1.25, Math.max(.76, z)), put = few ? apart(raw, size, g.ph ? 13 : 21, g.box) : raw;
  const runs = [[]]; put.forEach((p, j) => { if (j && l[j].how === 'teleport') runs.push([]); runs[runs.length - 1].push(p); }); if (i.loop && l.length > 2 && l[0].how !== 'teleport') runs[runs.length - 1].push(put[0]);
  const spots = l.map((s, j) => ({ ...s, kind: s.p && a.kinds[s.p.kind], q: put[j], last: few && !next && j && j === l.length - 1 })).filter(s => s.p || s.he), shown = []; for (const s of [spots[0], spots[spots.length - 1], ...spots]) if (s && !shown.includes(s) && shown.every(k => Math.hypot(k.q[0] - s.q[0], k.q[1] - s.q[1]) > (few ? (size(k.q[2]) + size(s.q[2])) * .9 : g.ph ? 37 : 55))) shown.push(s);
  const bent = runs.map(r => curve(r, few ? 12 : l.length < 700 ? 4 : 1).map(p => [p[0], p[1], wide(p[2])])), t0 = bent[0][0], way = reach(t0, g, Math.max(...put.map(p => p[1]))), N = way.length - 1, x0 = way[0][0], x1 = Math.min(t0[0], Math.min(...put.map(p => p[0])) + 30), thin = way.map((p, i) => [p[0], p[1], mix(g.bh / 2, t0[2], narrows(g.ph ? i / N : Math.min(1, (p[0] - x0) / (x1 - x0))))]);
  return { chart, L, l, next: next && curve(next.map(p => L.cam.see(...L.to(p.x, p.y))), 12), ground: [...l, ...next || []], few, runs: bent, spots: shown, size, thin, g };
}

/* ---- the outline of the land ---- */
/** How far, in cells, each cell of a grid is from the nearest one that is `on`. */
function far(on, w, h) {
  const g = Float64Array.from(on, v => v ? 0 : 1e9), m = Math.max(w, h), f = new Float64Array(m), v = new Int32Array(m), z = new Float64Array(m + 1);
  const run = (o, step, n) => {
    for (let i = 0; i < n; i++) f[i] = g[o + i * step]; let k = 0; v[0] = 0; z[0] = -1e20; z[1] = 1e20;
    for (let q = 1; q < n; q++) { let s; while ((s = (f[q] + q * q - f[v[k]] - v[k] * v[k]) / (2 * q - 2 * v[k])) <= z[k]) k--; v[++k] = q; z[k] = s; z[k + 1] = 1e20; }
    k = 0; for (let q = 0; q < n; q++) { while (z[k + 1] < q) k++; g[o + q * step] = (q - v[k]) ** 2 + f[v[k]]; }
  };
  for (let x = 0; x < w; x++) run(x, w, h); for (let y = 0; y < h; y++) run(y * w, 1, w); return g.map(Math.sqrt);
}
/** The longest line around what is above 0 in a field of cells. */
function around(f, w, h) {
  const next = new Map(), spot = k => { const i = k >> 1, j = k & 1 ? i + w : i + 1, t = f[i] / (f[i] - f[j]); return [i % w + (k & 1 ? 0 : t), Math.floor(i / w) + (k & 1 ? t : 0)]; };
  for (let y = 0; y < h - 1; y++) for (let x = 0; x < w - 1; x++) { const i = y * w + x, c = [i, i + 1, i + w + 1, i + w].map(j => f[j] > 0), e = [i * 2, i * 2 + 3, (i + w) * 2, i * 2 + 1], ends = [0, 1, 2, 3].filter(j => c[j] !== c[(j + 1) % 4]); ends.forEach((j, n) => { if (c[j]) next.set(e[j], e[ends[(n + 1) % ends.length]]); }); }
  let best = []; for (let k of [...next.keys()]) { const l = []; while (next.has(k)) { l.push(spot(k)); const n = next.get(k); next.delete(k); k = n; } if (l.length > best.length) best = l; } return best;
}
/** The piece that is cut out: around the way, with its hollows filled, and along the coast where `dry` says which cells of the grid are land. */
function cut(r, dry) {
  const { L, ground: l, few, g } = r;
  const pad = ((few ? Math.min(L.free, g.ph ? 40 : 90) * .8 : 0) + (few ? g.ph ? 31 : 42 : g.ph ? 22 : 26)) / L.s, fill = (few ? g.ph ? 90 : 150 : g.ph ? 44 : 58) / L.s, pts = l.map(p => L.to(p.x, p.y)), xs = pts.map(p => p[0]), ys = pts.map(p => p[1]), m = pad + fill + 26 / L.s, x0 = Math.min(...xs) - m, y0 = Math.min(...ys) - m, W = Math.max(...xs) + m - x0, H = Math.max(...ys) + m - y0, u = Math.max(W, H) / 160, w = Math.ceil(W / u), h = Math.ceil(H / u), on = new Uint8Array(w * h);
  pts.forEach((p, i) => { const q = i && l[i].how !== 'teleport' ? pts[i - 1] : p, n = Math.ceil(Math.hypot(p[0] - q[0], p[1] - q[1]) / u) + 1; for (let k = 0; k <= n; k++) on[Math.floor((mix(q[1], p[1], k / n) - y0) / u) * w + Math.floor((mix(q[0], p[0], k / n) - x0) / u)] = 1; });
  const d = r.way || (r.way = far(on, w, h)), P = pad / u, F = fill / u, mask = dry?.(x0, y0, u, w, h); let f = r.all || (r.all = far(d.map(v => v > P + F ? 1 : 0), w, h).map(v => v - F));
  // A bay smaller than this is no coast; and he never walks on the edge.
  if (mask) { const b = F * .5, near = far(mask, w, h), c = far(near.map(v => v > b ? 1 : 0), w, h); f = f.map((v, i) => Math.max(Math.min(v, c[i] - b + 8 / L.s / u), P * .7 - d[i])); }
  // Without corners: each cell is the mean of those around it, twice.
  const R = Math.max(1, Math.round(8 / L.s / u)), mean = (n, lines, step, over) => { const o = new Float64Array(w * h); for (let l = 0; l < lines; l++) for (let i = 0; i < n; i++) { let s = 0; for (let k = -R; k <= R; k++) s += f[l * over + Math.min(n - 1, Math.max(0, i + k)) * step]; o[l * over + i * step] = s / (2 * R + 1); } f = o; };
  for (let i = 0; i < 2; i++) { mean(w, h, 1, w); mean(h, w, w, 1); } for (let i = 0; i < w * h; i++) if (i % w === 0 || i % w === w - 1 || i < w || i >= w * (h - 1)) f[i] = -1;
  return around(f, w, h).map(([x, y]) => [x0 + x * u, y0 + y * u]);
}

/* ---- what is drawn, each thing once ---- */
const blend = (a, b, t) => a.map((v, i) => Math.round(mix(v, b[i], t))), ink = (c, a = 1) => `rgba(${c.join(',')},${a})`;
/** What is white has a side in the colour of the game, and the band one in its own. */
function paints() {
  const c = dress(S.game), [mid, pb, dark, go, pale] = ['mid', 'pb', 'in', 'go', 'land'].map(n => new RegExp(`--${n}:(?:rgb\\()?([\\d ]+)`).exec(c)[1].trim().split(' ').map(Number));
  return { side: blend(blend(mid, pb, .34), dark, .06), lit: blend(mid, pb, .62), dusk: blend(dark, mid, .3), haze: blend(pb, [255, 255, 255], .2), land: blend(pale, pb, .25), go, low: blend(go.map(v => v * .72), [150, 80, 0], .18), sign: go.map(v => Math.round(v * .42)), dark };
}
/** A canvas over this part of the page, on which one draws in the units of the design. */
function sheet(x0, y0, x1, y1) {
  const K = Math.min(2, (devicePixelRatio || 1) * (+$('#win').style.zoom || 1)), x = Math.floor(x0), y = Math.floor(y0), w = Math.ceil(x1) - x, h = Math.ceil(y1) - y, e = document.createElement('canvas'), t = e.getContext('2d'); e.width = Math.ceil(w * K); e.height = Math.ceil(h * K); e.style.cssText = `left:${x}px;top:${y}px;width:${w}px;height:${h}px`;
  t.setTransform(K, 0, 0, K, -x * K, -y * K); t.lineJoin = t.lineCap = 'round'; t.imageSmoothingQuality = 'high'; return Object.assign(e, { t, K, x, y, w, h, cast: (color, blur, down = 0) => { t.shadowColor = color; t.shadowBlur = blur * K; t.shadowOffsetY = down * K; } });
}
/** The outline of a strand: points [x, y, half width], round at both ends; `th` lower, but by no more than it is thick there. */
function strand(l, th = 0, more = 0) {
  const L = [], Q = []; l.forEach((p, i) => { const a = l[i - 1] || p, b = l[i + 1] || p, d = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1, w = p[2] + more, nx = -(b[1] - a[1]) / d * w, ny = (b[0] - a[0]) / d * w, y = p[1] + (th && Math.min(th, p[2] * .5 + .5)); L.push([p[0] + nx, y + ny]); Q.push([p[0] - nx, y - ny]); });
  const r = l[0][2] + more, e = l[l.length - 1][2] + more, s = p => p.map(f1).join(' '); return `M${Q.map(s).join('L')}A${f1(e)} ${f1(e)} 0 0 1 ${s(L[L.length - 1])}L${L.reverse().map(s).join('L')}A${f1(r)} ${f1(r)} 0 0 1 ${s(Q[0])}z`;
}
/** Its side: the outline a few times, one below the other, so that it is closed in every direction. */
const side = (l, th) => new Path2D([.25, .5, .75, 1].map(k => strand(l, th * k)).join(''));
/** The way over the land as strokes, as thick as they are near. */
function stroke(t, l, color, down = 0, more = 0) {
  t.strokeStyle = color; let w = 0; for (let i = 1; i < l.length; i++) { const k = Math.max(.8, Math.round((l[i - 1][2] + l[i][2] + more) / .6) * .6); if (k !== w) { if (w) t.stroke(); t.beginPath(); t.moveTo(l[i - 1][0], l[i - 1][1] + down * l[i - 1][2]); t.lineWidth = w = k; } t.lineTo(l[i][0], l[i][1] + down * l[i][2]); } if (w) t.stroke();
}
/** Signs along the way that say where it goes: the first `next` from its beginning, and further apart where it is wide. */
function signs(t, l, next, color, free) {
  t.strokeStyle = color; let d = 0; for (let i = 1; i < l.length; i++) { const p = l[i - 1], q = l[i], s = Math.hypot(q[0] - p[0], q[1] - p[1]); d += s; if (d < next || s < .1 || !free(q)) continue; const k = Math.min(12, q[2] * .46); t.save(); t.translate(q[0], q[1]); t.rotate(Math.atan2(q[1] - p[1], q[0] - p[0])); t.lineWidth = Math.max(1.7, k * .5); t.beginPath(); t.moveTo(-k * .5, -k); t.lineTo(k * .5, 0); t.lineTo(-k * .5, k); t.stroke(); t.restore(); next = d + 25 + q[2] * 3.4; }
}
/** The plate with the name, `th` lower, and the band `thin` that grows out of it. */
const plaque = (g, thin, th = 0) => { const [x, y, r, e] = [g.X, g.by + th, 30, g.X + g.bw - (thin ? 6 : 30)]; return `M${x + r} ${y}H${e}${thin ? `V${y + g.bh}` : `a${r} ${r} 0 0 1 ${r} ${r}V${y + g.bh - r}a${r} ${r} 0 0 1 ${-r} ${r}`}H${x + r}a${r} ${r} 0 0 1 ${-r} ${-r}V${y + r}a${r} ${r} 0 0 1 ${r} ${-r}z`; };
/** `on`: he follows it, so it glows. Without a way there is only the plate. */
function band(thin, g, on) {
  const l = thin || [], xs = [g.X, g.X + g.bw, ...l.map(p => p[0])], ys = [g.by, g.by + g.bh, ...l.map(p => p[1])], e = sheet(Math.min(...xs) - 60, Math.min(...ys) - 60, Math.max(...xs) + 60, Math.max(...ys) + 70), { t } = e, c = paints(), th = g.ph ? 6 : 7.6, low = new Path2D([.25, .5, .75, 1].map(k => plaque(g, thin, th * k)).join('')), top = new Path2D(plaque(g, thin));
  if (thin) { low.addPath(side(thin, th)); top.addPath(new Path2D(strand(thin))); }
  if (on) { e.cast(ink(c.go, .95), 20); t.fillStyle = ink(c.go); t.fill(top); } e.cast(ink(c.dusk, .5), 11, 5); t.fillStyle = ink(c.low); t.fill(low); e.cast('transparent', 0); t.fillStyle = ink(c.go); t.fill(top);
  // Light on its upper edge.
  const shine = t.createLinearGradient(g.X + 20, 0, g.X + g.bw + 10, 0); [[0, 0], [.2, .8], [.6, .7], [1, 0]].forEach(([k, a]) => shine.addColorStop(k, `rgba(255,255,255,${a})`)); t.strokeStyle = shine; t.lineWidth = 1.8; t.beginPath(); t.moveTo(g.X + 20, g.by + 1.2); t.lineTo(g.X + g.bw - 2, g.by + 1.2); t.stroke();
  if (thin) signs(t, thin, 34, ink(c.sign, .85), p => p[2] < g.bh * .36); return e;
}
/** This picture of the ground, which lies there `at` [x, y, wide, high] in metres, turned as the land is: `w` by `h` pixels from x0, y0 on, `q` for a metre. */
function turned(e, at, L, x0, y0, q, w, h, filter = 'none', read = false) { const o = Object.assign(document.createElement('canvas'), { width: w, height: h }), t = o.getContext('2d', { willReadFrequently: read }); t.imageSmoothingQuality = 'high'; t.filter = filter; t.setTransform(q, 0, 0, q, -x0 * q, -y0 * q); t.rotate(L.a); t.translate(-L.cx, -L.cy); t.drawImage(e, ...at); return o; }
/** What of the picture is land: neither the empty part around it nor the one colour that takes most of the rest, if that is water or nothing. */
const dry = ({ full, bare, at: [x, y, a, b] }, L) => (x0, y0, u, w, h) => {
  // plate() leaves an edge around a picture without a ground.
  const px = (e, at) => turned(e, at, L, x0, y0, 1 / u, w, h, 'none', true).getContext('2d').getImageData(0, 0, w, h).data, m = 1 / .96, p = px(full, [x, y, a, b]), o = px(bare, [x - a * (m - 1) / 2, y - b * (m - 1) / 2, a * m, b * m]), n = new Map(), on = new Uint8Array(w * h);
  for (let i = 0; i < p.length; i += 4) { const id = (p[i] >> 4) << 8 | (p[i + 1] >> 4) << 4 | p[i + 2] >> 4; let c = n.get(id); if (!c) n.set(id, c = [0, 0, 0, 0, 0]); c[0]++; for (let j = 0; j < 3; j++) c[j + 1] += p[i + j]; if (o[i + 3] < 128 || Math.max(o[i], o[i + 1], o[i + 2]) < 44) c[4]++; }
  const top = [...n.values()].sort((x, y) => y[0] - x[0])[0], c = top.slice(1, 4).map(v => v / top[0]), sea = top[0] > w * h * .06 && (top[4] > top[0] * .5 || c[2] > c[0] + 18); let sum = 0;
  for (let i = 0, j = 0; i < on.length; i++, j += 4) if (o[j + 3] > 127 && !(sea && Math.hypot(p[j] - c[0], p[j + 1] - c[1], p[j + 2] - c[2]) < 34)) { on[i] = 1; sum++; }
  return sum > on.length * .16 && sum < on.length * .97 ? on : null;
};
/** Whether a map has no colour of its own: it is given that of the game. */
function grey(e) { const t = Object.assign(document.createElement('canvas'), { width: 24, height: 24 }).getContext('2d', { willReadFrequently: true }); t.drawImage(e, 0, 0, 24, 24); const d = t.getImageData(0, 0, 24, 24).data; let n = 0, s = 0; for (let i = 0; i < d.length; i += 4) if (d[i + 3] > 128) { n++; s += Math.max(d[i], d[i + 1], d[i + 2]) - Math.min(d[i], d[i + 1], d[i + 2]); } return n > 0 && s < n * 20; }
/** The piece of land with the way on it, as a thick thing. `plate`: the map there, if it has come. */
function slab(r, plate) {
  const { L, g } = r, c = paints(), rim = g.ph ? 4.4 : 6.4, deep = (g.ph ? 17 : 28) / Math.sin(g.t * Math.PI / 180), own = plate && cut(r, dry(plate, L)), l = own && own.length > 30 ? own : cut(r), top = l.map(p => L.cam.see(...p)), low = l.map(p => L.cam.see(...p, -deep)), n = l.length;
  const xs = top.map(p => p[0]), ys = top.map(p => p[1]), y0 = Math.min(...ys), y1 = Math.max(...ys), e = sheet(Math.min(...xs) - 46, y0 - 10, Math.max(...xs) + 46, Math.max(...low.map(p => p[1])) + 70), { t, K } = e, line = p => { const o = new Path2D(); p.forEach(q => o.lineTo(q[0], q[1])); o.closePath(); return o; }, edge = line(top);
  e.cast(ink(c.dusk, .55), 26, 26); t.fillStyle = ink(c.side); t.fill(line(low)); e.cast('transparent', 0);
  // Its side, piece by piece: lighter where it is turned to the light, and first what looks away.
  const walls = top.map((p, i) => { const q = top[(i + 1) % n], d = Math.hypot(q[0] - p[0], q[1] - p[1]) || 1; return { i, front: q[0] < p[0], y: p[1], tone: .5 + (q[1] - p[1]) / d * -.5 }; }).sort((a, b) => a.front - b.front || a.y - b.y); t.lineWidth = 1;
  for (const { i, tone } of walls) { const j = (i + 1) % n, k = blend(c.side, c.lit, tone), s = t.createLinearGradient(0, top[i][1], 0, low[i][1]); s.addColorStop(0, ink(k)); s.addColorStop(1, ink(blend(k, c.dusk, .16))); t.fillStyle = t.strokeStyle = s; t.beginPath(); for (const p of [top[i], top[j], low[j], low[i]]) t.lineTo(p[0], p[1]); t.closePath(); t.fill(); t.stroke(); }
  t.fillStyle = '#fff'; t.fill(edge);
  const m = sheet(e.x, e.y, e.x + e.w, e.y + e.h), s = m.t; s.fillStyle = ink(c.land); s.fill(edge);
  if (plate) {
    // Leaning back, each line of the picture is one line of the ground, only smaller the further away it is.
    const q = plate.full.width / plate.at[2], gx = l.map(p => p[0]), gy = l.map(p => p[1]), x = Math.min(...gx), y = Math.min(...gy), f = turned(plate.full, plate.at, L, x, y, q, Math.ceil((Math.max(...gx) - x) * q), Math.ceil((Math.max(...gy) - y) * q), `${plate.full.style.filter} saturate(1.15)`);
    s.globalCompositeOperation = 'source-atop'; for (let j = Math.max(0, Math.floor((y0 - e.y) * K)); j < Math.min(m.height, (y1 - e.y) * K); j++) { const v = e.y + j / K, a = L.cam.back(e.x, v), b = L.cam.back(e.x + e.w, v + 1 / K); s.drawImage(f, (a[0] - x) * q, (a[1] - y) * q, (b[0] - a[0]) * q, Math.max(1, (b[1] - a[1]) * q), e.x, v, e.w, 1.3 / K); }
  }
  if (plate && grey(plate.full)) { s.globalCompositeOperation = 'color'; s.fillStyle = ink(c.side, .42); s.fillRect(e.x, e.y, e.w, e.h); }
  s.globalCompositeOperation = 'destination-in'; s.fillStyle = '#000'; s.fill(edge); s.globalCompositeOperation = 'destination-out'; s.lineWidth = rim * 2; s.stroke(edge);
  // The light of the art lies on its far side.
  s.globalCompositeOperation = 'source-atop'; const z = s.createLinearGradient(0, y0, 0, y1); [[0, .36], [.25, .2], [.5, .11], [1, .05]].forEach(([k, a]) => z.addColorStop(k, ink(c.haze, a))); s.fillStyle = z; s.fillRect(e.x, e.y, e.w, e.h); s.strokeStyle = ink(c.dusk, .1); for (const k of [5, 9, 13]) { s.lineWidth = rim * 2 + k; s.stroke(edge); }
  t.drawImage(m, e.x, e.y, e.w, e.h);
  const th = r.few ? 1.3 : 1.1; for (const l of r.runs) { e.cast(ink(c.dusk, .5), 5, 3); stroke(t, l, ink(c.low), th); e.cast('transparent', 0); } for (const l of r.runs) stroke(t, l, ink(c.low), th * .5); for (const l of r.runs) stroke(t, l, ink(c.go));
  // How it goes on is only dots yet, each smaller than the one before.
  if (r.next) { const l = r.next, long = l.reduce((s, p, i) => s + (i ? Math.hypot(p[0] - l[i - 1][0], p[1] - l[i - 1][1]) : 0), 0), dot = (color, down) => { let d = 0, to = r.size(l[0][2]) + 9; t.fillStyle = color; for (let i = 1; i < l.length; i++) { d += Math.hypot(l[i][0] - l[i - 1][0], l[i][1] - l[i - 1][1]); if (d < to) continue; to = d + (g.ph ? 8 : 12); t.beginPath(); t.arc(l[i][0], l[i][1] + down, (g.ph ? 2.6 : 3.9) * (1 - d / long * .55), 0, TAU); t.fill(); } }; e.cast(ink(c.dusk, .5), 4, 2); dot(ink(c.low), 1.6); e.cast('transparent', 0); dot(ink(c.go), 0); }
  if (r.few) for (const l of r.runs) signs(t, l, 20, ink(c.sign, .85), p => r.spots.every(s => Math.hypot(s.q[0] - p[0], s.q[1] - p[1]) > r.size(s.q[2]) + 7));
  return Object.assign(e, { top });
}
/** The picture of a kind once it is here, and a pale ground for it in its own colour; `all`: it is a square without clear corners. */
const faces = new Map();
function face(k) {
  const key = `${S.game} ${k.id}`, had = faces.get(key), image = there()?.choice.groups.flatMap(g => g.kinds).find(o => o.id === k.id)?.image; if (had || !image) return had || { word: [...k.name][0] };
  const o = {}, e = new Image(); faces.set(key, o); e.onload = () => {
    const t = Object.assign(document.createElement('canvas'), { width: 16, height: 16 }).getContext('2d', { willReadFrequently: true }), sum = [0, 0, 0, 0]; let light = 0, own = 0; t.drawImage(e, 0, 0, 16, 16); const d = t.getImageData(0, 0, 16, 16).data;
    for (let i = 0; i < d.length; i += 4) { const v = d.slice(i, i + 3), a = d[i + 3] / 255 * (8 + Math.max(...v) - Math.min(...v)); sum[3] += a; v.forEach((c, j) => { sum[j] += c * a; }); own += d[i + 3]; light += d[i + 3] * (v[0] * .3 + v[1] * .59 + v[2] * .11); }
    const c = sum.slice(0, 3).map(v => v / (sum[3] || 1)), top = Math.max(...c, 1);
    // A picture that is light itself needs a deep one.
    o.pale = light / (own || 1) > 172 ? blend(c.map(v => v * .42), paints().dusk, .4) : blend(c.map(v => v / top * 236), [255, 255, 255], .3); o.e = e; o.all = d[3] > 200 && d[1023] > 200; clearTimeout(face.t); face.t = setTimeout(() => { if (now?.bed) dot(now); }, 60);
  }; e.src = `shelf/${encodeURI(image)}`; return o;
}
/** The places as beads, the last one in the colour of the band; and where the way begins at him, he. */
function beads(r) {
  const c = paints(), xs = r.spots.map(s => s.q[0]), ys = r.spots.map(s => s.q[1]), e = sheet(Math.min(...xs) - 40, Math.min(...ys) - 40, Math.max(...xs) + 40, Math.max(...ys) + 44), { t } = e, disc = (R, color, y = 0) => { t.beginPath(); t.arc(0, y, R, 0, TAU); t.fillStyle = color; t.fill(); };
  for (const s of [...r.spots].sort((a, b) => a.he ? 1 : b.he ? -1 : a.q[1] - b.q[1])) {
    const R = s.he ? r.g.ph ? 15 : 19 : r.size(s.q[2]) * (s.last ? 1.16 : 1); t.save(); t.translate(s.q[0], s.q[1] - R * .24);
    if (s.he) { const n = r.thin[r.thin.length - 6]; e.cast(ink(c.dusk, .5), 9, 4); disc(R, '#fff'); e.cast('transparent', 0); t.rotate(Math.atan2(s.q[1] - n[1], s.q[0] - n[0])); t.scale(R / 17, R / 17); t.fillStyle = ink(c.dark); t.fill(new Path2D('M12 0L-8 8.500L-4 0L-8-8.500z')); t.restore(); continue; }
    const f = face(s.kind); e.cast(ink(c.dusk, .55), 7, 3); disc(R, ink(s.last ? c.low : c.side), R * .2); e.cast('transparent', 0); disc(R, s.last ? ink(c.go) : '#fff'); disc(R * (s.last ? .78 : .86), s.last ? '#fff' : ink(f.pale || c.lit));
    if (f.e) { const k = f.all ? R * 1.74 / Math.min(f.e.naturalWidth, f.e.naturalHeight) : R * 1.5 / Math.max(f.e.naturalWidth, f.e.naturalHeight), a = f.e.naturalWidth * k, b = f.e.naturalHeight * k; if (f.all) { t.beginPath(); t.arc(0, 0, R * (s.last ? .78 : .86), 0, TAU); t.clip(); } t.drawImage(f.e, -a / 2, -b / 2, a, b); } else if (f.word) { t.fillStyle = ink(c.dark); t.font = `900 ${R}px "Noto Sans SC",sans-serif`; t.textAlign = 'center'; t.textBaseline = 'middle'; t.fillText(f.word, 0, R * .06); } t.restore();
  }
  return e;
}

/* ---- the piece that is seen ---- */
/** Those made last, the present one as `now`: `r` as trace() has it, `bed` and `dots` its two canvases, `done` when no more of the map comes. */
let pieces = new Map(), now = null, plate = null;
/** Takes away what stood in a part of the page, while something else comes. */
function leave(box, how = 'goes') { for (const e of [...box.children]) { if (e.classList.contains('goes')) e.remove(); else { e.classList.remove('comes', 'more'); e.classList.add(how); setTimeout(() => e.remove(), 420); } } }
const bring = (box, e, how) => { e.classList.remove('comes', 'more', 'goes'); if (how) e.classList.add(how); box.append(e); };
function enter(p, how) { bring($('.isl', root), p.bed, how); $('.hit', root).style.clipPath = `polygon(${p.bed.top.filter((_, i) => i % 5 === 0).map(q => `${f1(q[0])}px ${f1(q[1])}px`).join()})`; if (p.dots) bring($('.bds', root), p.dots, how); }
function dot(p) { const old = p.dots; p.dots = p.r.spots.length ? beads(p.r) : null; if (p === now && p.dots) { bring($('.bds', root), p.dots); old?.remove(); } }
function bake(p) {
  if (p !== now || !root) return; const old = p.bed; p.bed = slab(p.r, plate); if (!p.dots) dot(p);
  if (!old?.isConnected) return enter(p, 'comes'); enter({ ...p, dots: null }, 'more'); setTimeout(() => old.remove(), 300);
}
/** The map under the piece, drawn by ground.js again whenever one of its pictures has come. */
function fetched(p) {
  const { L, chart, ground: l } = p.r, xs = l.map(q => q.x), ys = l.map(q => q.y), m = ((p.r.few ? 58 : 40) + Math.min(L.free, 90) * .8) / L.s, x = Math.min(...xs) - m, y = Math.min(...ys) - m, w = Math.max(...xs) + m - x, h = Math.max(...ys) + m - y, q = Math.min(L.s * Math.min(2, (devicePixelRatio || 1) * (+$('#win').style.zoom || 1)) * 1.1, (S.tall ? 1300 : 1800) / Math.max(w, h));
  const make = q => Object.assign(document.createElement('canvas'), { width: Math.max(1, Math.round(w * q)), height: Math.max(1, Math.round(h * q)) }), own = plate = { full: make(q), bare: make(Math.min(q, 360 / Math.max(w, h))), at: [x, y, w, h] }, box = $('.plt', root), part = [x, x + w, y, y + h], eye = Object.assign(document.createElement('canvas'), { width: 24, height: 24 }).getContext('2d', { willReadFrequently: true }); let had = '', wait = 0, end = 0;
  // Only what has changed is worth another piece; and when nothing has for a while all of it is there.
  const look = () => { if (plate !== own || p !== now) return; eye.clearRect(0, 0, 24, 24); eye.drawImage(own.full, 0, 0, 24, 24); const d = eye.getImageData(0, 0, 24, 24).data, is = d.join(); if (!d.some(v => v) || is === had) return; had = is; bake(p); clearTimeout(end); end = setTimeout(() => { if (plate === own) { p.done = true; plate = null; box.textContent = ''; } }, 5000); };
  box.textContent = ''; box.append(own.bare, own.full); land.plate(own.bare, chart, part, false); land.plate(own.full, chart, part, false, () => { clearTimeout(wait); wait = setTimeout(look, 90); });
}
/** Another one comes as the old one goes. While he runs through many nothing is made until he stops. */
function piece(c, i, g) {
  const chart = ground(i.stops), per = chart === undefined ? 0 : grain(chart);
  // How near one may come the map itself says, which is asked for by drawing of it; it is not waited for long.
  if (per === undefined && (piece.since[S.game] = piece.since[S.game] || performance.now()) > performance.now() - 1200) { if (!$('.plt', root).firstChild) { const e = document.createElement('canvas'); e.width = e.height = 8; $('.plt', root).append(e); land.plate(e, chart, undefined, false); } clearTimeout(piece.ask); piece.ask = setTimeout(update, 1250); return null; }
  const key = `${S.game} ${land.all().places.length} ${i.key} ${g.alone} ${g.bw} ${per}`; if (now?.key === key) return now.r; const quick = performance.now() - piece.t < 260, start = !now; piece.t = performance.now();
  if (now) { leave($('.isl', root)); leave($('.bds', root)); } plate = null; $('.plt', root).textContent = ''; clearTimeout(piece.wait); clearTimeout(piece.bare); $('.hit', root).style.clipPath = 'polygon(0 0)';
  const p = now = pieces.get(key) || { key, r: chart === undefined ? null : trace(c, i, g, chart, per) }; pieces.delete(key); pieces.set(key, p); if (pieces.size > 5) pieces.delete(pieces.keys().next().value); if (!p.r) return null;
  if (p.bed) enter(p, start ? '' : 'comes'); if (p.done) return p.r;
  piece.wait = setTimeout(() => { if (p !== now || !root) return; fetched(p); if (!p.bed) piece.bare = setTimeout(() => { if (!p.bed) bake(p); }, 450); }, quick ? 200 : 40); return p.r;
}

piece.since = {};

/* ---- the others ---- */
/** The strands that are seen around the chosen one, `k` away from it; of what has no room left there are threads. `up` and `down`: how many those are. */
function rows(l, g) {
  const out = [], n = l.length - 1, u = g.ph ? 1 : .95; let up = 0, down = 0;
  const threads = (y, d, m, k) => { for (let i = 0; i < Math.min(m, g.ph ? 3 : 4); i++) { const h = Math.max(2.8, 7.6 - i * 1.6); y += d * h / 2; k += d; out.push({ k, y, h }); y += d * (h / 2 + 4.3); } };
  if (g.ph) {
    // All below it, in their order, and those that stand beside it there are among them.
    const rest = l.filter((_, i) => i !== at), y0 = g.by + g.bh + 35, end = g.ny - 25; let most = 0; while (most < n && y0 + most * 47 + 20 + (most + 1 < n ? 31 : 0) <= end) most++; const from = Math.max(0, Math.min(at - most + 1, n - most)); up = from; down = n - most - from;
    for (let i = 0; i < most; i++) out.push({ c: rest[from + i], k: i + 1, y: y0 + i * 47, h: 40.5 - Math.min(i, 5) * 1.5, fs: 18.4 - i * .4 }); threads(y0 + (most - 1) * 47 + 26, 1, up + down, most); return { out, up, down };
  }
  for (const d of [-1, 1]) {
    const end = d < 0 ? 131 : g.ny - 58, all = d < 0 ? at : n - at; let y = d < 0 ? g.by - 27 : g.by + g.bh + 35, i = 1; for (; i <= all; i++) { const h = Math.max(27, (40 - i * 2) * u); if ((end - y - d * h / 2) * d < (i < all ? 40 : 0)) break; out.push({ c: l[at + i * d], k: i * d, y, h, fs: Math.max(15.5, (20.5 - i * .8) * u) }); y += d * (h + 8.6); }
    threads(y - d * (Math.max(27, (40 - i * 2) * u) / 2 - .5), d, all - i + 1, (i - 1) * d); if (d < 0) up = all - i + 1; else down = all - i + 1;
  }
  return { out, up, down };
}
/** The band where nothing is known of the way. */
const bare = g => reach([g.box[0] + 30, (g.box[1] + g.box[3]) / 2], g, 0).map((p, i, l) => [...p, mix(g.bh / 2, 4, narrows(i / l.length))]);
/** Where the band is at `x`, and half its width there. */
function on(thin, x) { let j = 1; while (j < thin.length - 1 && thin[j][0] < x) j++; const a = thin[j - 1], b = thin[j], t = Math.min(1, Math.max(0, (x - a[0]) / (b[0] - a[0] || 1))); return [mix(a[1], b[1], t), mix(a[2], b[2], t)]; }
/** How far to the right there is room between the band and this height. */
const until = (thin, y, way) => { const p = thin.find(p => (y - p[1]) * way < p[2] + 5); return p ? p[0] - 12 : 1e4; };
/** Each keeps its own height until the chosen one is near, then runs beside it, and ends under the land where that begins. */
function lanes(rs, g, thin, title) {
  const X = g.X, t0 = thin[thin.length - 1], wide = Math.max(X + 200, ...rs.map(o => o.c ? o.end : 0)), over = (a, b) => { const h = Math.max(0, 6 - Math.abs(a - b)) / 6; return Math.max(a, b) + h * h * 1.5; }, out = new Map(); if (g.ph) return rs.map(o => {
    const l = [[X + o.h / 2, o.y, o.h / 2]], d = Math.abs(o.k), x = Math.max(205, Math.min(wide, g.W - 100)), y = g.by - 27 + d * 25; bez([x, o.y], [g.W - 35, o.y], [g.W + 4, o.y - (o.y - y) * .45], [g.W + 17, y], 44).forEach((p, j) => l.push([p[0], p[1], mix(o.h / 2, 3, soft(j / 44 * 1.15))])); return l;
  });
  const N = 90, x0 = X + 22, xb = t0[0] + 4, grid = Array.from({ length: N + 1 }, (_, j) => mix(x0, xb, j / N));
  for (const way of [-1, 1]) {
    let beside = grid.map(x => { const [y, w] = on(thin, x); return [x, y, w]; }), gap = 9;
    for (const o of rs.filter(o => o.k * way > 0).sort((a, b) => Math.abs(a.k) - Math.abs(b.k) || (a.y - b.y) * way)) {
      const xa = Math.min(xb - 120, Math.max(o.c ? o.end : 0, title)), end = t0[1] + way * (6 + out.size * 1.4);
      beside = grid.map((x, j) => { const t = Math.max(0, (x - xa) / (xb - xa)), h = mix(o.h / 2, 1, 1 - (1 - t) ** 2.1), q = beside[j]; return [x, way * over(way * mix(o.y, end, soft(t)), way * q[1] + q[2] + h + mix(gap, .5, soft(j / N * 1.3))), h]; });
      gap = 1.5; out.set(o, [[X + o.h / 2, beside[0][1], o.h / 2], ...beside.filter(p => p[0] > X + o.h / 2 + 1)]);
    }
  }
  return rs.map(o => out.get(o));
}
function rope(l, g, r, how) {
  const { out, up, down } = rows(l, g), thin = r?.thin || bare(g), last = thin[thin.length - 1], most = o => g.ph ? g.W - 100 : Math.max(g.X + 170, Math.min(last[0] - 130, until(thin, o.y - Math.sign(o.k) * o.h / 2, Math.sign(o.k)))); for (const o of out) if (o.c) { const i = about(o.c); o.on = i.on; const end = i.on ? '使用中' : i.number, room = most(o) - g.X - 34 - (end ? em(end) * 14 + 14 : 0), by = i.on || !i.by ? '' : clip(i.by, (room - Math.min(em(o.c.name) * o.fs, room * .62)) / 14 - 1);
    // The name comes first: of who made it there is as much as it leaves.
    o.sub = [by, end].filter(Boolean); o.by = i.by; const s = o.sub.reduce((n, t) => n + em(t) * 14 + 14, 20); o.w = Math.min(em(o.c.name) * o.fs + 1, most(o) - g.X - s); o.end = g.X + s + o.w + 8; }
  const key = JSON.stringify([out.map(o => [o.c?.key, o.c?.name, o.sub, f1(o.y)]), last, g.bw, up, down]); if (was.rope === key) return; was.rope = key;
  const box = $('.rope', root), had = box.contains(document.activeElement) && document.activeElement.dataset.key; leave(box, 'goes'); if (!out.length) return;
  const c = paints(), ys = out.flatMap(o => [o.y - o.h, o.y + o.h]), way = lanes(out, g, thin, g.X + g.bw - 10), e = sheet(g.X - 40, Math.min(...ys, ...way.flat().map(p => p[1])) - 24, Math.max(...way.map(p => p[p.length - 1][0])) + 12, Math.max(...ys, ...way.flat().map(p => p[1])) + 26), { t } = e, th = g.ph ? 4 : 4.8;
  out.map((o, i) => [o, way[i]]).sort((a, b) => Math.abs(b[0].k) - Math.abs(a[0].k)).forEach(([o, l]) => {
    const color = o.on ? c.low : c.side, top = new Path2D(strand(l)); if (o.on) { e.cast(ink(c.go), 13); t.fillStyle = ink(c.go); t.fill(new Path2D(strand(l, 3, 2))); }
    e.cast(ink(c.dusk, .3), 9, 4); t.fillStyle = ink(color); t.fill(side(l, th)); e.cast('transparent', 0); t.fillStyle = '#fff'; t.fill(top); t.lineWidth = 1; t.strokeStyle = ink(color, .55); t.stroke(top);
  });
  const div = document.createElement('div'), more = (n, to, l) => { if (!n || !l.length) return ''; const y = l.map(o => o.y), a = Math.min(...y) - 6, b = Math.max(...y) + 6, h = Math.max(b - a, g.ph ? 45 : 20); return `<button class="rmr" data-act="jump" data-to="${to}" style="top:${f1((a + b - h) / 2)}px;height:${f1(h)}px" title="还有 ${n} 条" aria-label="还有 ${n} 条"></button>`; }, thr = out.filter(o => !o.c);
  div.innerHTML = out.filter(o => o.c).map(o => `<button class="rnm" data-act="deal" data-key="${esc(o.c.key)}" style="top:${f1(o.y - (g.ph ? 23.5 : o.h / 2))}px;height:${f1(g.ph ? 47 : o.h)}px;width:${f1(o.end - g.X + 8)}px;font-size:${f1(o.fs)}px" ${em(o.c.name) * o.fs > o.w || o.by && !o.on && !o.sub.includes(o.by) ? `title="${esc([o.c.name, o.by].filter(Boolean).join('　'))}"` : ''}><b style="width:${f1(o.w + 2)}px">${esc(o.c.name)}</b>${o.sub.map(s => `<small>${esc(s)}</small>`).join('')}</button>`).join('') + (g.ph ? more(up + down, down ? l.indexOf(out.filter(o => o.c).pop()?.c) + 1 : 0, thr) : more(up, at - out.filter(o => o.c && o.k < 0).length - 1, thr.filter(o => o.k < 0)) + more(down, at + out.filter(o => o.c && o.k > 0).length + 1, thr.filter(o => o.k > 0)));
  div.prepend(e); div.style.setProperty('--by', `${how * 20}px`); bring(box, div, how === null ? '' : 'comes'); if (had) (($$('.rnm', div).find(b => b.dataset.key === had)) || $('.use', root))?.focus();
}

/* ---- the page ---- */
export function begin() { tell({ do: 'map', what: 'trail' }); first = true; names = null; menu = making = false; tab = ''; find = there() ? net.wished('routes') : ''; asks = !!find; update.key = ''; }
/** The art lies so that what counts in it is seen above the land. */
function scene() {
  const p = art(S.game), W = S.W, H = S.H, w = !p ? 0 : S.tall ? .55 * H * p.wide : Math.max(1.17 * W, .8 * H * p.wide), h = p && w / p.wide, in_ = (v, a, b) => Math.max(a, Math.min(b, v)); return p ? stage(S.tall ? [in_(W * .55 - p.x * w, W - w, 0), in_(H * .09 - p.y * h, H * .46 - h, 0), w] : [in_(W * .7 - p.x * w, W - w, W * .26), in_(H * .13 - p.y * h, H * .78 - h, 0), w], p) : stage();
}
export function draw(r) {
  root = r; was = {}; pieces = new Map(); now = plate = null;
  root.innerHTML = `${scene()}<div class="rope"></div><div class="rnew"></div><div class="isl"></div><div class="hit" data-act="edit" tabindex="-1" aria-hidden="true"></div><div class="lead"></div><div class="bds"></div><div class="rhd"></div><div class="top0"></div><div class="nav"><button class="ic" data-act="leave" title="返回" aria-label="返回">${sign(I.back, 28, 3)}</button><h1>路线</h1></div><div class="plt" hidden></div>`;
  // A finger draws the strands past the chosen one, on a phone the only way that hands know.
  let y = null; root.onpointerdown = e => { y = S.tall && e.isPrimary && e.target.closest('.rope') ? e.clientY : null; }; root.onpointercancel = () => { y = null; };
  root.onpointerup = e => { const n = y === null ? 0 : Math.round((y - e.clientY) / (47 * (+$('#win').style.zoom || 1))); y = null; if (n) wheel(n); };
  net.looks('routes'); motes(); if (find) { seek(); } update();
}
export function gone() { net.looks(''); clearTimeout(piece.wait); clearTimeout(piece.bare); clearTimeout(piece.ask); root = now = plate = null; }
/** What moves without end does so only while he looks. */
export const motes = () => root?.classList.toggle('live', awake());
const put = (sel, html) => { const e = $(sel, root); if (was[sel] === html) return null; e.innerHTML = was[sel] = html; return e; };
/** What the button of the band says, or '' where there is nothing to be done. */
function word(c, i) {
  if (names !== null) return '保存'; if (c.none) return c.again ? '重试' : c.to ? '去看看' : '';
  return c.o && net.online().takes === c.o.id ? '下载中' : i.on ? i.stops.length ? '修改' : '' : i.stops.length || c.key === 'auto' ? '用这条' : '';
}
/** What else can be done with it. */
function also(c, i) {
  const key = `route/${c.key}`, b = (act, word, more = '') => `<button data-act="${act}" ${more}>${word}</button>`; if (c.none || names !== null) return [];
  if (c.r) { const gives = c.r.from || c.r.by != null ? '' : net.gives(key), code = net.code(key); return [i.on ? '' : b('edit', '修改'), b('name', '改名'), gives === 'back' ? b('leave_', '收回') : gives ? b('publish', '分享') : '', code, b('give', '导出'), b('drop', '删除', 'class="red"')].filter(Boolean); }
  if (c.o) { const up = net.voice(c.o.id).up === true; return c.o.mine ? net.lies(c.o.mine) ? [b('leave_', '收回')] : [] : [c.o.been ? b('yes', `有用${up ? sign(I.tick, 18, 3) : ''}`, `data-id="${c.o.id}" aria-pressed="${up}"`) : '', b('bad', '举报', `data-id="${c.o.id}"`), c.o.who ? b('unsee', '屏蔽这个玩家', `data-who="${c.o.who}"`) : ''].filter(Boolean); }
  return i.on || !i.stops.length ? [] : [b('edit', '修改')];
}
export function update() {
  if (!root || !there()) return; hear(); if (!ready()) return;
  const l = all(), of = followed(), w = there().maps?.walk, from = routes()[of]?.from, old = update.key, went = at;
  if (first && read()) { first = false; update.key = ''; at = Math.max(0, l.findIndex(c => c.key === of || c.o && c.o.id === from)); }
  // What he has just walked is what he wants to see.
  if (w) known = new Set(l.map(c => c.key)); else if (known) { const i = l.findIndex(c => c.r && !known.has(c.key)); if (i > 0) { at = i; update.key = ''; known = null; } }
  // What is by others comes and goes while he looks: he stays at the one he is at.
  if (update.key && l[at]?.key !== update.key) { const was = routes()[update.key]?.from, i = l.findIndex(c => c.key === update.key || was && c.o?.id === was); if (i >= 0) at = i; }
  at = Math.max(0, Math.min(l.length - 1, at)); const c = l[at], i = about(c), g = place(l.length < 2, c.name), r = piece(c, i, g); update.key = c.key; if (old !== c.key) menu = false;
  const says = word(c, i), on = i.on && names === null, key_ = `${on} ${g.by} ${g.bw} ${r ? [r.thin.length, ...r.thin[r.thin.length - 1].map(f1)].join() : ''}`;
  rope(l, g, r, !old || was.rope === undefined ? null : Math.sign(at - went));
  if (was.lead !== key_) { const start = was.lead === undefined; was.lead = key_; const box = $('.lead', root); leave(box, 'goes'); bring(box, band(r?.thin, g, on), start ? '' : 'comes'); }
  const can = also(c, i), one = can.length === 1, h2 = names !== null ? `<input class="ren" value="${esc(names)}" maxlength="40" spellcheck="false" aria-label="名字">` : `<h2 class="${g.rows > 1 ? 'rt2' : ''}" style="font-size:${f1(g.fs)}px${g.rows > 1 ? `;width:${f1(g.wide)}px;-webkit-line-clamp:${g.rows}` : ''}" ${g.rows > 1 ? `title="${esc(c.name)}"` : ''}>${esc(c.name)}</h2>`;
  const e = put('.rhd', `<div class="plq" style="width:${g.bw}px;height:${g.bh}px" ${says && says !== '下载中' && names === null && !menu ? 'data-act="use"' : ''}><div class="rtl">${h2}${!can.length ? '' : one ? `<span class="one">${can[0]}</span>` : `<button class="ic" data-act="menu" title="更多" aria-label="更多" aria-expanded="${menu}">${sign(MORE, 26)}</button>${menu ? `<div class="shut" data-act="menu" tabindex="-1"></div><div class="rmn">${can.join('')}</div>` : ''}`}</div><p class="num">${i.facts.map(f => `<span${f.length > 9 ? ` title="${esc(f)}"` : ''}>${esc(f)}</span>`).join('')}</p>${says ? `<button class="use" data-act="use" ${says === '下载中' ? 'disabled' : ''}>${says}</button>` : ''}</div>`);
  root.style.setProperty('--name', `${g.by}px`); root.style.setProperty('--ny', `${g.ny}px`);
  if (e) { const t = $('.ren', e); if (t && document.activeElement !== t) { t.focus(); t.select(); } else if (menu) $('.rmn button', e).focus(); else if (update.back) $('.rtl .ic', e)?.focus(); update.back = false; }
  $('.hit', root).hidden = !(c.r || c.t || program(c) || i.on) || !r; heading(l); news(w, g, r);
}
/** Above them: whose are seen, or the field in which he looks for one. */
function heading(l) {
  root.classList.toggle('seeks', asks); if (asks) { const e = put('.top0', `<div class="rask">${sign(I.find, 24, 2.8)}${net.field(find)}<small class="num"></small><button class="ic" data-act="unfind" title="取消搜索" aria-label="取消搜索">${sign(I.x, 20, 2.6)}</button></div>`), n = find && !l[0].none ? `${l.length} 条` : ''; if (e) $('.find', e).focus(); const s = $('.rask small', root); if (s.textContent !== n) s.textContent = n; was['.top0'] = 'asks'; return; }
  const all = whole(), some = TABS.filter(t => all.some(t[2])); put('.top0', some.length > 2 || some.length === 2 && all.filter(some[1][2]).length < all.length ? `<div class="tabs">${some.map(([id, name]) => `<button class="${id === tab ? 'on' : ''}" data-act="tab" data-to="${id}" aria-pressed="${id === tab}">${name}</button>`).join('')}${search()}</div>` : search() && `<div class="tabs">${search()}</div>`);
}
/** A new one begins on a line that is only dots yet and goes under the land. `making`: the ways to one are open. */
let making = false;
function news(w, g, r) {
  const key = M.keys?.all.find(k => !k.plugin && k.id === 'walk')?.text, far = w && [km(w.far), w.places && `${w.places} 处`].filter(Boolean).join('　');
  const hint = !phone && key ? `title="${esc(key.replace(/\+(?=.)/g, ' '))}"` : '', e = put('.rnew', `${w ? `<button class="end rec" data-act="walk" ${hint}><i></i>结束录制${far ? `<small class="num">${far}</small>` : ''}</button>` : `<button class="end" data-act="make" aria-expanded="${making}"><b>${sign(I.plus, 22, 3.4)}</b>新路线</button>`}<svg fill="none" stroke="currentColor" stroke-width="4.300" stroke-linecap="round" stroke-dasharray="0 12.300"><path/></svg>${making && !w ? `<div class="veil0" data-act="make" tabindex="-1" aria-hidden="true"></div><div class="rmk"><button data-act="walk" ${hint}><i></i>录制</button><button data-act="draw">${sign(I.pen, 22, 2.4)}画一条</button><button data-act="add">${sign(I.take, 22, 2.4)}导入文件</button></div>` : ''}`), last = $('.end', root);
  if (e) news.x = last.offsetLeft + last.offsetWidth + 14; const x = g.X + news.x, low = !g.ph && r ? r.runs.flat().filter(p => p[0] > x + 70).reduce((a, b) => a && a[1] > b[1] ? a : b, null) : null, end = g.ph ? [g.W + 8 - x, -36] : low && [low[0] - x, low[1] - g.ny];
  const d = !end ? '' : g.ph ? `M0 0Q${f1(end[0] * .55)} 0 ${f1(end[0])} ${end[1]}` : `M0 0C${f1(end[0] * .45)} 0 ${f1(end[0] * .75)} ${f1(end[1] * .3)} ${f1(end[0])} ${f1(end[1])}`, line = $('.rnew>svg path', root); if (line.getAttribute('d') !== d) line.setAttribute('d', d);
}

/* ---- the player ---- */
/** To a friend, in a file. */
const file = c => ({ do: 'export', to: 'route', route: c.key, name: c.name });
const go_ = i => { at = i; update.key = ''; update(); }, chosen = () => all()[at];
const seek = () => { if (find && ready() && all()[0].none) net.seek(find); };
/** One that the program has made becomes one of his own, and he goes along it. */
const keep = (stops, name) => { const id = another(); set([['routes', id, { name, loop: false, stops, at: Date.now() }]]); follow(id); update.key = id; };
/** He goes along this one from now on. False: not yet, its order is still being reckoned. */
export function take(c) {
  if (c.key === 'auto') follow(''); else if (c.key === 'high') { const t = tour(true); if (!t.ready) return false; keep(t.places.map(spot), c.name); } else if (c.t) keep(c.t.stops, ''); else if (c.o) net.take('route', c.o.id); else follow(c.key); return true;
}
const spot = p => { const s = { id: p.id, chart: land.all().charts[p.on[0]].id, x: p.x, y: p.y }; if (p.z != null) s.z = p.z; return s; };
export const wheel = by => { if (names === null && ready() && !menu) go_(Math.max(0, Math.min(all().length - 1, at + by))); };
/** A press on nothing ends the search. */
export const beside = e => { if (asks && !e.target.closest('.rask')) { DO.unfind(); update(); } };
const search = () => !asks && names === null && ready() && (net.shared() || whole().length > 2) ? `<button class="ic" data-act="find" title="搜索" aria-label="搜索">${sign(I.find, 25)}</button>` : '';
export function input(e) { if (e.target.matches('.ren')) names = e.target.value; else if (e.target.matches('.find')) { find = e.target.value.trim(); names = null; seek(); go_(0); } }
export function shut() {
  if (making) { DO.make(); return true; } if (menu) { menu = false; update.back = true; update(); return true; } if (names !== null) { names = null; update.back = true; update(); return true; } if (!asks) return false;
  // Where nothing was found he is back at the one from which he went to look.
  const k = update.key === 'none' ? seek.from : update.key; asks = false; find = ''; go_(Math.max(0, all().findIndex(c => c.key === k))); return true;
}
export function key(e) {
  if (names !== null) { if (e.key === 'Enter' && !e.isComposing) DO.named(); return; } if (!ready()) return;
  if (menu) { const l = $$('.rmn button', root), i = l.indexOf(document.activeElement), by = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (by) l[(i + by + l.length) % l.length].focus(); return; }
  if (search() && e.key.length === 1 && e.key !== ' ' && !e.ctrlKey && !e.altKey && !e.metaKey) return DO.find();
  const by = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[e.key], typed = e.target.matches('.find') && find && /^(Arrow(Left|Right)|Delete)$/.test(e.key); if (typed) return;
  if (by) { e.preventDefault(); wheel(by); } else if (e.key === 'Enter' && !e.target.closest('button') && !e.isComposing) $('.use', root)?.click(); else if (e.key === 'Delete' && chosen().r) DO.drop({}, e);
}
export const DO = {
  ...net.DO, jump: d => { names = null; go_(+d.to); }, tab: d => { const k = update.key; tab = d.to; names = null; go_(Math.max(0, all().findIndex(c => c.key === k))); },
  find: () => { seek.from = update.key; asks = true; names = null; menu = false; update(); }, unfind: () => { menu = false; names = null; shut(); }, menu: () => { menu = !menu; update.back = !menu; update(); },
  deal: d => { const i = all().findIndex(c => c.key === d.key); if (i >= 0) { names = null; go_(i); } },
  bad: (d, e, go) => { menu = false; net.DO.bad(d, '这条路线', go); update(); }, yes: d => { net.DO.yes(d); update(); }, unsee: d => { menu = false; net.DO.unsee(d); update(); },
  /** What the band says: he goes along this one, or changes the one that he goes along. */
  use: (d, e, go) => {
    const c = chosen(), i = about(c); if (names !== null) return DO.named(); if (c.none) return net.went(c, go); if (i.on) return DO.edit(d, e, go);
    take(c); update();
  },
  edit: (d, e, go) => { const c = chosen(), i = about(c); if (c.none || !i.stops.length || c.o && !i.on) return; show(c.o ? followed() : c.key); go('route'); },
  make: () => { making = !making; update(); if (making) $('.rmk button', root)?.focus({ preventScroll: true }); },
  walk: () => { making = false; tab = ''; asks = false; find = ''; tell({ do: 'map', what: 'walk' }); update(); }, draw: (d, e, go) => { making = false; show(''); go('route'); },
  add: () => { making = false; tab = ''; asks = false; find = ''; known = new Set(all().map(c => c.key)); tell({ do: 'import', to: 'route' }); update(); },
  publish: (d, e, go) => { const c = chosen(); menu = false; update(); S.sure = { text: `分享「${c.name}」？`, ...net.signs_(), word: '分享', tell: { do: 'commons', what: 'publish', id: `route/${c.key}`, name: c.name } }; go(); },
  give: () => { menu = false; tell(file(chosen())); update(); },
  leave_: () => { const c = chosen(); menu = false; net.leave(c.o?.mine || `route/${c.key}`); update(); },
  name: () => { menu = false; names = chosen().name; update(); },
  named: () => { const c = chosen(), t = $('.ren', root)?.value.trim(); names = null; if (c.r && t) set([['routes', c.key, { ...c.r, name: t }]]); update.back = true; update(); },
  drop: (d, e, go) => { const c = chosen(); menu = false; update(); S.sure = { text: `删除「${c.name}」？`, small: '收集记录会留着', word: '删除', no: '留着', red: true, tell: { do: 'map', what: 'set', id: there().maps.now, of: [['routes', c.key, null]] } }; go?.(); },
};

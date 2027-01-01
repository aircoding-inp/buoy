// The player's own map, changed on the ground. The dial holds a kind: a click on free ground puts one down, and while places are chosen
// the dial says what they are. What is changed is seen at once; the host lays the whole map anew a while later, and then it is laid on again.
import { $, $$, I, M, S, esc, phone, round, settled, sign, tell } from './base.js';
import { hear, land, there } from './land.js';
import { another, his, mine, paint, pile, read, seek, set, steps, still } from './own.js';
import * as net from './commons.js';
import { pale } from './city.js';
import { into } from './route.js';
import * as lead from './lead.js';
import { back as under, lies, through } from './trace.js';

const TAU = Math.PI * 2, ICON = 36, SIX = 6;
/** Pixels: how near the hand has to be to a place; more for a finger. Metres: whoever is moved further has another height. */
const NEAR = 20, FINGER = 1.5, SAME = 8;
const UNDO = '<path d="M8 5L3 10l5 5M3 10h11a5.500 5.500 0 0 1 0 11h-3"/>';

let of = ''; const whose = () => `${S.game} ${there()?.maps?.now}`, before = steps();
/** Whether the map in use is still the one that is changed here, and one of his. */
export const fits = () => of === whose();
let root, hand = '', turn = 0, sel = new Set(), past = [], ahead = [], held = null, frame = false, sheet = false, page = 0, fresh = null, ground = null, first = true, /** Where one would be put down: the mouse is over free ground, or over the picture. */
  ghost = null;
/** What was changed since the page was opened, as it looks: laid on again whenever the host has read the map anew. */
let changed = new Map();
/** Which of the game's own that he has deleted he has touched. */
let dead = '';

/* ---- the places ---- */
const all = () => land.all(), place = id => all().place.get(id);
/** Also of one that is deleted. */
const lain = id => { const p = place(id); return !p ? null : { kind: all().kinds[p.kind].id, chart: all().charts[p.on[0]].id, x: p.x, y: p.y, name: p.name, tip: p.tip, photo: p.photo }; };
const look = id => place(id)?.cut ? null : lain(id);
/** One that he has put there himself, not one that the map or somebody else has. */
const made = his;
/** `[id, entry, look]` each: what his map says of it from now on, null for nothing, and how it is seen, null for gone. */
function change(list) {
  const m = mine(); done(list.map(([id, entry, see]) => ({ part: 'places', id, was: [m.places[id] ?? null, look(id)], is: [entry, see] })));
}
function done(step) { past.push(step); ahead.length = 0; lay(step, 'is'); }
function lay(step, side) {
  const seen = step.filter(s => s.part === 'places').map(s => [s.id, s[side][1]]); for (const [id, v] of seen) { if (v === undefined) changed.delete(id); else changed.set(id, v); if (!v || v.cut) sel.delete(id); }
  set(step.map(s => [s.part, s.id, s[side][0]])); if (seen.length || step.some(s => s.part === 'kinds')) land.alter(seen.filter(s => s[1] !== undefined), kinds_()); if (!kinds().some(k => k.id === hand)) { hand = kinds()[0]?.id || ''; turn = 0; } if (step.some(s => s.part === 'grounds')) grounds(); if (area) area = area.id && mine().areas[area.id] ? { ...area, corner: -1 } : null; land.redraw(); update();
}
function back(from, to, side) {
  const other = side === 'was' ? 'is' : 'was'; let s; do s = from.pop(); while (s && !s.every(o => still(mine()[o.part]?.[o.id] ?? null, o[other][0])));
  if (!s) return update(); to.push(s); held = null; lay(s, side);
  const p = s.map(o => o.part === 'places' ? o[side][1] || o[other][1] : o.part === 'areas' ? o[side][0] || o[other][0] : null).find(Boolean); if (p) seek(p.shape ? { chart: p.chart, x: p.shape[0][0], y: p.shape[0][1] } : p);
}
/** The entry with something else in it; what an entry of the game's own place does not say stays as the game has it. */
const but = (id, more) => ({ ...(mine().places[id] || (net.find(id) ? { was: spot(id) } : {})), ...more });
const spot = id => { const { kind, chart, x, y } = look(id), z = place(id).z; return { kind, chart, x, y, ...z != null && { z } }; };
/** Those of the game's own that he has taken off: only here can he still get at them. */
const lost = () => Object.entries(mine().places).filter(([id, e]) => e === false && !made(id)).map(([id]) => id);
/** Those of them that the map had when the host laid it. */
const buried = () => (all().cut || []).filter(p => mine().places[p.id] === false).map(({ id, kind, chart, x, y, name, tip, photo }) => [id, { kind, chart, x, y, name, tip, photo, cut: true }]);
/** Where the game has it, and as what. */
const at_first = (v, w) => ({ kind: w?.kind || v.kind, chart: w?.chart || v.chart, x: w?.x ?? v.x, y: w?.y ?? v.y });
/** The game says again what they are: the host lays the map anew without his change, and until then a moved one stands where it was. */
const as_was = ids => { said(); change(ids.map(id => { const w = mine().places[id]?.was, v = lain(id); return [id, null, v && (w || place(id).cut) ? { ...at_first(v, w), cut: false } : undefined]; })); };
const gone = id => made(id) || mine().only ? null : false;
const bury = id => { const v = look(id); return { ...v, ...at_first(v, mine().places[id]?.was), cut: true }; };
const remove = ids => { if (ids.length) change(ids.map(id => { const e = gone(id); return [id, e, e === null ? null : bury(id)]; })); };
const tenth = v => Math.round(v * 10) / 10;
function put([x, y]) {
  if (!hand) return; const [X, Y] = land.spot(x, y), id = another(), at = { kind: hand, chart: all().charts[land.where().chart].id, x: tenth(X), y: tenth(Y) };
  change([[id, at, { ...at, name: '', tip: '' }]]);
}
/** These are chosen from now on, or the one that he has deleted, or none. */
function choose(ids = [], id = '') { said(); sel = new Set(ids); dead = id; land.redraw(); update(); }
/** All of them by so many metres. */
function move(ids, dx, dy) {
  const far = Math.hypot(dx, dy) > SAME;
  change(ids.map(id => { const p = look(id), to = { x: tenth(p.x + dx), y: tenth(p.y + dy) }; return [id, but(id, { ...to, ...far && place(id).z != null ? { z: null } : {} }), { ...p, ...to }]; }));
}

/* ---- areas: whoever takes hold of the edge changes it, as with a route ---- */
/** While he goes round one, or has one before him: its corners, closed once the first is reached again. */
let mode = '', area = null;
const areas = () => Object.entries(mine().areas || {}).filter(([, a]) => a.chart === here());
const here = () => all().charts[land.where().chart].id;
const edge = () => held?.shape || (area?.id ? mine().areas[area.id]?.shape : area?.shape) || [];
function shape(l) { if (!area.id) { area.shape = l; land.redraw(); return update(); } const e = mine().areas[area.id]; done([{ part: 'areas', id: area.id, was: [e], is: [{ ...e, shape: l }] }]); }
/** All the way round: it is there from now on, and has a name that he can change. */
function close() {
  const names = new Set(Object.values(mine().areas || {}).map(a => a.name)); let n = 1; while (names.has(`区域 ${n}`)) n++;
  const id = another(), l = area.shape; area = { id, corner: -1 }; done([{ part: 'areas', id, was: [null], is: [{ name: `区域 ${n}`, chart: here(), shape: l }] }]);
}
function named() { const t = root && $('.nte input', root)?.value.trim(), e = area?.id && mine().areas[area.id]; if (e && t && t !== e.name) done([{ part: 'areas', id: area.id, was: [e], is: [{ ...e, name: t }] }]); }
const corner = ([x, y], finger) => { let best = -1, d = NEAR * (finger ? FINGER : 1); edge().forEach((p, i) => { const [a, b] = land.put(...p), n = Math.hypot(a - x, b - y); if (n < d) [best, d] = [i, n]; }); return best; };
/** Before which corner a new one goes that is pulled out of the edge here. */
function side([x, y], finger) {
  const l = edge().map(p => land.put(...p)); let best = -1, d = 9 * (finger ? FINGER : 1);
  l.forEach((p, i) => { const q = l[(i + 1) % l.length]; if (!area.id && i === l.length - 1) return; const a = q[0] - p[0], b = q[1] - p[1], t = Math.max(0, Math.min(1, ((x - p[0]) * a + (y - p[1]) * b) / (a * a + b * b || 1))), n = Math.hypot(p[0] + a * t - x, p[1] + b * t - y); if (n < d) [best, d] = [i + 1, n]; }); return best;
}
const inside = ([x, y], l) => { let is = false; for (let i = 0, j = l.length - 1; i < l.length; j = i++) if (l[i][1] > y !== l[j][1] > y && x < (l[j][0] - l[i][0]) * (y - l[i][1]) / (l[j][1] - l[i][1]) + l[i][0]) is = !is; return is; };
const rim = {
  grab(at, finger) { if (!area) return false; const i = corner(at, finger); if (i >= 0) { held = { i, from: at, finger, was: edge() }; return true; } const j = side(at, finger); if (j < 0) return false; held = { i: j, line: true, from: at, finger, was: edge() }; return true; },
  pull(at) { if (!held || !held.shape && Math.hypot(at[0] - held.from[0], at[1] - held.from[1]) < (held.finger ? 10 : 4)) return; held.shape = held.was.slice(); held.shape.splice(held.i, held.line ? 0 : 1, land.spot(...at).map(tenth)); land.redraw(); },
  let(at) { const h = held; held = null; if (h?.shape) shape(h.shape); else if (h && !area.id && !h.line && !h.i && area.shape.length > 2) close(); else { land.redraw(); update(); } },
  touch(at) {
    const p = land.spot(...at); if (area && !area.id) return shape([...area.shape, p.map(tenth)]);
    named(); const l = areas().filter(([, a]) => inside(p, a.shape)); if (l.length) area = { id: l[(l.findIndex(([id]) => id === area?.id) + 1) % l.length][0], corner: -1 }; else if (area) area = null; else area = { shape: [p.map(tenth)], corner: -1 };
    land.redraw(); update();
  },
  away(at) { const i = area ? corner(at, true) : -1, l = edge(); if (i < 0) return; if (l.length > (area.id ? 3 : 1)) shape(l.filter((_, j) => j !== i)); else if (!area.id) { area = null; land.redraw(); update(); } },
  over: at => !at ? '' : area && (corner(at) >= 0 || side(at) >= 0) ? 'grab' : 'crosshair',
};
function rims({ g, put, accent, font }) {
  g.lineJoin = 'round'; g.textAlign = 'center'; g.textBaseline = 'middle';
  for (const [id, a] of areas()) { if (id === area?.id) continue; path(g, put, a.shape, true); g.fillStyle = 'rgba(255,255,255,.07)'; g.fill(); g.lineWidth = 2; g.strokeStyle = 'rgba(255,255,255,.7)'; g.stroke(); label(g, put, a, font); }
  const l = area ? edge() : []; if (!l.length) return; path(g, put, l, !!area.id); if (area.id) { g.globalAlpha = .16; g.fillStyle = accent; g.fill(); g.globalAlpha = 1; }
  g.lineWidth = 8; g.strokeStyle = 'rgba(8,10,28,.6)'; g.stroke(); g.lineWidth = 4; g.strokeStyle = accent; g.stroke();
  l.forEach((p, i) => { const first = !i && !area.id, [x, y] = put(...p); g.beginPath(); g.arc(x, y, first && l.length > 2 ? 11 : 6, 0, TAU); g.fillStyle = first ? accent : '#fff'; g.fill(); g.lineWidth = first ? 3 : 2; g.strokeStyle = first ? '#fff' : '#14162c'; g.stroke(); });
}
const path = (g, put, l, whole) => { g.beginPath(); l.forEach((p, i) => { const [x, y] = put(...p); i ? g.lineTo(x, y) : g.moveTo(x, y); }); if (whole) g.closePath(); };
function label(g, put, a, font) { const n = a.shape.length, [x, y] = put(...[0, 1].map(i => a.shape.reduce((s, p) => s + p[i], 0) / n)); g.font = `700 15px ${font}`; g.lineWidth = 4; g.strokeStyle = 'rgba(8,10,28,.9)'; g.fillStyle = '#fff'; g.strokeText(a.name, x, y); g.fillText(a.name, x, y); }

/* ---- another picture as the ground: two of its points are put where they belong, and a third one shows how well it lies ---- */
/** The picture, and how it lies: `at` turns its pixels into metres, `[a, b, x, y]` for x' = a u - b v + x, y' = b u + a v + y. */
let sheet_ = null;
/** Pixels: the longest side of what is kept of it. */
const SIDE = 4096;
async function open_(file) {
  const e = await createImageBitmap(file).catch(() => null); if (!e || !root || !fits()) return tell({ do: 'say', text: '这张图打不开' });
  const [w, h] = land.size(), at = land.where(), k = Math.min(w * .7 / e.width, h * .7 / e.height) / at.k; sel = new Set(); dead = ''; area = null; frame = false; mode = 'ground'; lean();
  sheet_ = { e, at: [k, 0, at.x - e.width * k / 2, at.y - e.height * k / 2], pins: [] }; land.redraw(); update();
}
const pin = ([x, y], finger) => { let best = -1, d = 24 * (finger ? FINGER : 1); sheet_.pins.forEach((p, i) => { const [a, b] = land.put(...(p.to || lies(sheet_.at, p.on))), n = Math.hypot(a - x, b - y); if (n < d) [best, d] = [i, n]; }); return best; };
const on = at => { const [u, v] = under(sheet_.at, land.spot(...at)); return u >= 0 && v >= 0 && u <= sheet_.e.width && v <= sheet_.e.height ? [u, v] : null; };
/** Metres between where the third one is and where he says that it belongs. */
const off = () => { const p = sheet_?.pins[2]; if (!p?.to) return null; const [x, y] = lies(sheet_.at, p.on); return Math.hypot(p.to[0] - x, p.to[1] - y); };
const cloth = {
  grab(at, finger) { const i = pin(at, finger); if (i < 0 && (sheet_.pins.length || !on(at))) return false; held = { i, from: at, was: sheet_.at, finger }; return true; },
  pull(at) {
    if (!held || !held.by && Math.hypot(at[0] - held.from[0], at[1] - held.from[1]) < (held.finger ? 10 : 4)) return; held.by = true; const to = land.spot(...at), p = sheet_.pins, i = held.i; if (i >= 0) p[i].by = true;
    if (i === 2) p[2].to = to; else if (p.length < 2 || i < 0) { const from = i < 0 ? land.spot(...held.from) : lies(held.was, p[i].on), [a, b, x, y] = held.was; sheet_.at = [a, b, x + to[0] - from[0], y + to[1] - from[1]]; }
    else { const o = p[1 - i]; sheet_.at = through(o.on, lies(held.was, o.on), p[i].on, to); }
    land.redraw(); say_();
  },
  // Before the first pin the whole picture can be moved; whoever does not move it has touched it.
  let(at) { const h = held; held = null; if (h && h.i < 0 && !h.by) return cloth.touch(at); land.redraw(); update(); },
  touch(at) { const p = on(at); if (p && sheet_.pins.length < 3) { sheet_.pins.push({ on: p }); land.redraw(); update(); } },
  away(at) { const i = pin(at, true); if (i >= 0) { sheet_.pins.splice(i); land.redraw(); update(); } },
  over: at => !at ? '' : pin(at) >= 0 ? 'grab' : on(at) && sheet_.pins.length < 3 ? 'copy' : 'move',
};
function cover({ g, X, Y, k, accent, font }) {
  const { e, at: [a, b, x, y], pins } = sheet_; g.save(); g.globalAlpha = held?.by ? .5 : .72; g.imageSmoothingQuality = 'high'; g.transform(a * k, b * k, -b * k, a * k, X(x), Y(y)); g.drawImage(e, 0, 0); g.restore();
  g.textAlign = 'center'; g.textBaseline = 'middle';
  // The number stands above the spot, which stays free to be seen.
  const drop = (q, w, i) => { g.beginPath(); g.moveTo(q, w); g.lineTo(q - 8, w - 15); g.arc(q, w - 27, 14, Math.PI * .7, Math.PI * .3); g.lineTo(q, w); g.fillStyle = i < 2 ? accent : '#fff'; g.fill(); g.lineWidth = 2; g.strokeStyle = '#14162c'; g.stroke(); g.font = `900 15px ${font}`; g.fillStyle = '#14162c'; g.fillText(i + 1, q, w - 26); };
  if (ghost && !held && pins.length < 3) { g.globalAlpha = .6; drop(...ghost, pins.length); g.globalAlpha = 1; }
  pins.forEach((p, i) => {
    const is = lies(sheet_.at, p.on), [u, v] = [X(is[0]), Y(is[1])]; let [q, w] = [u, v]; if (p.to) { [q, w] = [X(p.to[0]), Y(p.to[1])]; g.beginPath(); g.moveTo(u, v); g.lineTo(q, w); g.lineWidth = 3; g.strokeStyle = accent; g.stroke(); g.beginPath(); g.arc(u, v, 5, 0, TAU); g.fillStyle = accent; g.fill(); }
    // One that has not been pulled to its place yet can be: arrows to all sides say it.
    if (!p.by) { g.beginPath(); for (const [a, b] of [[1, 0], [0, 1], [-1, 0], [0, -1]]) { g.moveTo(q + a * 13 - b * 5 - a * 5, w + b * 13 + a * 5 - b * 5); g.lineTo(q + a * 13, w + b * 13); g.lineTo(q + a * 13 + b * 5 - a * 5, w + b * 13 - a * 5 - b * 5); } g.lineWidth = 6; g.strokeStyle = '#14162c'; g.stroke(); g.lineWidth = 3; g.strokeStyle = '#fff'; g.stroke(); }
    drop(q, w, i);
  });
}
const say_ = () => { const n = sheet_.pins.length, d = off(); part('.nte', n < 2 ? '<p>点图上两处，拖到地图的同一处</p>' : d === null ? '' : `<p>误差 <b class="num">${d < 10 ? d.toFixed(1) : Math.round(d)}</b> 米</p>`); };
/** It is turned here once and for all, so that whoever draws it needs to know no more than its corners. */
async function lay_() {
  const { e, at } = sheet_, m = mine(), c = here(), l = [[0, 0], [e.width, 0], [e.width, e.height], [0, e.height]].map(p => lies(at, p)), x = Math.min(...l.map(p => p[0])), y = Math.min(...l.map(p => p[1])), w = Math.max(...l.map(p => p[0])) - x, h = Math.max(...l.map(p => p[1])) - y;
  const k = Math.min(1 / Math.hypot(at[0], at[1]), SIDE / Math.max(w, h)), v = Object.assign(document.createElement('canvas'), { width: Math.max(1, Math.round(w * k)), height: Math.max(1, Math.round(h * k)) }), t = v.getContext('2d');
  t.imageSmoothingQuality = 'high'; t.setTransform(at[0] * k, at[1] * k, -at[1] * k, at[0] * k, (at[2] - x) * k, (at[3] - y) * k); t.drawImage(e, 0, 0);
  const b = await new Promise(r => v.toBlob(r, 'image/webp', .86)), data = await new Promise(r => { const f = new FileReader(); f.onload = () => r(f.result.split(',')[1]); f.readAsDataURL(b); }); if (!root || !fits() || !sheet_) return;
  const id = another(), file = `g${id}x${b.size.toString(36)}.${b.type === 'image/webp' ? 'webp' : 'png'}`; tell({ do: 'map', what: 'picture', id: there().maps.now, file, data });
  const old = Object.entries(m.grounds || {}).filter(([, g]) => g.chart === c); sheet_ = null; mode = ''; lean();
  done([...old.map(([i, g]) => ({ part: 'grounds', id: i, was: [g], is: [null] })), { part: 'grounds', id, was: [null], is: [{ chart: c, file, x: tenth(x), y: tenth(y), w: tenth(w), h: tenth(h) }] }]);
}
/** What of it lies on each chart, as the ground wants it, until the host has laid it. */
function grounds() { for (const c of all().charts) { const l = Object.values(mine().grounds || {}).filter(g => g.chart === c.id).map(g => [`my/${there().maps.now}/${g.file}`, g.x, g.y, g.w, g.h]); if (l.length) c.over = l; else delete c.over; } }

/* ---- the kinds ---- */
/** His own ones, as the ground wants them: also those of which there is no place yet. */
const kinds_ = () => Object.entries(mine().kinds || {}).map(([id, k]) => ({ id, name: k.name, group: k.group || '我的', image: k.image || '' }));
/** Where on the shelf the picture of each kind lies, by the name that the map has for it. */
function faces() { const own = new Map(there().choice.groups.flatMap(g => g.kinds).filter(k => k.image).map(k => [k.id, k.image])), out = new Map(); for (const k of all().kinds) { const n = own.get(k.id) || M.open.pictures?.[k.image]; if (k.image && n) out.set(k.image, n); } return out; }
const image = id => { const n = faces().get(kind(id)?.image); return n ? `<img src="shelf/${encodeURI(n)}" alt="">` : `<u class="ini">${esc([...kind(id)?.name || ''][0] || '')}</u>`; };
const kind = id => all().kinds.find(k => k.id === id);
/** In the order of the map's own list, his own at the end. */
function kinds() {
  const own = new Map(kinds_().map(k => [k.id, k])), l = there().choice.groups.flatMap(g => g.kinds.map(k => ({ id: k.id, name: own.get(k.id)?.name || k.name, group: g.name }))), had = new Set(l.map(k => k.id));
  // One of his that he has just taken away is not one any more, though the host's map still has it.
  return [...l.filter(k => kind(k.id) && (own.has(k.id) || !/^[0-9a-f]{16}$/.test(k.id))), ...[...own.values()].filter(k => !had.has(k.id))];
}
/** Whether some place is of this kind. */
const used = id => { const i = kind(id)?.i; return all().places.some(p => !p.cut && p.kind === i); };
function take(id) {
  hand = id; const l = kinds(), i = l.findIndex(k => k.id === id); if (i < turn || i >= turn + SIX) turn = Math.max(0, i - 2);
  const other = [...sel].filter(s => look(s).kind !== id); if (other.length) change(other.map(s => [s, but(s, { kind: id }), { ...look(s), kind: id }])); else update();
}

/** The place that he comes to change, from the map, or nothing if it is the map; null: he comes from the list of maps. */
let from = null;
export const open = id => { from = id || ''; };
export const came = () => from !== null;
export function begin() {
  lead.begin(update); of = whose(); [past, ahead] = before(of); sel = new Set(); dead = ''; changed = new Map(); held = fresh = ground = null; frame = sheet = false; first = true; mode = ''; area = sheet_ = null; if (from) sel.add(from);
}
export function draw(r) {
  root = r; root.classList.add('map', 'own', 'edit'); draw.was = {};
  root.innerHTML = '<div class="land"></div><div class="lay"></div><div class="hud"><div class="mt"></div><div class="ins"></div><div class="whl"></div><div class="nte"></div><div class="rts"></div></div>';
  land.into($('.land', root)); lean(); land.hold(tool); update();
}
/** As on the map; only another picture is laid on it as it is seen from above. */
const lean = () => land.look(mode === 'ground' ? null : { only: -1 });
function gone_() { said(); land.hold(null); land.look(null); root = null; from = null; }
export { gone_ as gone };

const part = (name, html) => { const e = $(name, root); if (draw.was[name] !== html) { e.innerHTML = draw.was[name] = html; round_(e); } return e; };
/** The pictures of the kinds, each on the ground that it needs. */
const round_ = e => { for (const b of $$('.hub,.it,.kd i,.fc0 i,.fcs button', e)) pale(b, $('img', b)?.src); };
export function update() {
  if (!root || !there() || !fits()) return; net.looks(net.online().ours ? 'marks' : ''); hear(); const a = all(); if (!a?.area || !read()) return; root.classList.add('ready');
  if (ground !== a) { ground = a; land.alter([...buried(), ...changed], kinds_()); grounds(); }
  if (first) { first = false; const l = kinds(); hand = l.find(k => k.id === hand)?.id || l.find(k => land.on(kind(k.id).i))?.id || l[0]?.id || ''; turn = Math.max(0, l.findIndex(k => k.id === hand) - 2); }
  for (const id of sel) if (!look(id)) sel.delete(id);
  if (dead && (mine().places[dead] !== false || !place(dead)?.cut)) dead = '';
  const m = there().maps, name = m.maps.find(o => o.id === m.now)?.name || '';
  part('.mt', `<button class="ic" data-act="leave" title="返回" aria-label="返回">${sign(I.back, 28, 3)}</button><h1>${esc(name)}</h1>${past.length && !sheet ? `<span class="by0"><button class="ic" data-act="undo" title="撤回" aria-label="撤回">${sign(UNDO, 25)}</button></span>` : ''}`);
  floors(); dial(); note(); aside(); over();
  const n = sel.size; root.classList.toggle('drawn', !!mode); $('.rts', root).classList.toggle('one', !!mode && !(mode === 'ground' || area));
  if (mode === 'ground') part('.rts', `<button class="qt" data-act="mode">取消</button>${sheet_.pins.length > 1 ? '<button class="go" data-act="lay">完成</button>' : ''}`);
  else if (mode) part('.rts', `${area ? `<button class="qt" data-act="out">${area.id ? '删除' : '重画'}</button>` : ''}<button class="go" data-act="mode">完成</button>`);
  else if (dead) part('.rts', `${{ back: '<button class="qt" data-act="unshare">收回</button>', give: '<button class="qt" data-act="share">分享</button>' }[net.online().ours ? net.gives(told()) : ''] || ''}<button class="qt" data-act="revive">恢复</button>`);
  else part('.rts', n ? `${n > 1 ? `<b class="num">${n} 处</b>` : ''}${[...sel].some(id => !made(id) && mine().places[id]) ? '<button class="qt" data-act="as_was">恢复原样</button>' : ''}${n === 1 ? '<button class="qt" data-act="into">修改走法</button>' : ''}${round('out', I.bin, '删除')}` : `${lost().length ? `<button class="qt" data-act="found">恢复删除的 ${lost().length} 处</button>` : ''}<button class="swt ${frame ? 'on' : ''}" data-act="frame" role="checkbox" aria-checked="${frame}"><i>${sign(I.tick, 22, 3.6)}</i>框选</button>${phone || S.tall ? '' : '<button class="qt" data-act="mode" data-to="area">画区域</button>' + (Object.values(mine().grounds || {}).some(g => g.chart === here()) ? '<button class="qt" data-act="bare">恢复底图</button>' : '<label class="qt">换底图<input type="file" accept="image/png,image/jpeg,image/webp" hidden></label>')}`);
}
/** The pile of floors, and all of them at once when it is pressed. */
function floors() { const was = draw.was['.ins']; part('.ins', pile('data-act="quick" data-to="floors"')); if (draw.was['.ins'] !== was) paint(root); lead.floors(root); }
/** What a click puts down stands in the middle; the others lie around it. */
function dial() {
  const l = kinds(), N = Math.min(SIX, l.length), R = 236; turn = Math.max(0, Math.min(l.length - N, turn));
  const angle = i => 83 - (i - turn) * 66 / (SIX - 1), at = (r, a) => `left:${(r * Math.cos(a * Math.PI / 180)).toFixed(1)}px;bottom:${(r * Math.sin(a * Math.PI / 180)).toFixed(1)}px`, is = new Set([...sel].map(id => look(id).kind)), now = sel.size ? is.size === 1 ? [...is][0] : '' : hand;
  part('.whl', `<div class="wh"><i class="dsc"></i><i class="wll"></i><button class="hub" data-act="sheet" title="所有种类">${now ? image(now) : ''}<span>${esc(now ? kind(now)?.name || '' : '多个种类')}</span></button>${l.slice(turn, turn + N).map((k, j) => `<button class="it ${k.id === now ? 'on' : ''}" data-act="take" data-id="${esc(k.id)}" aria-pressed="${k.id === now}" aria-label="${esc(k.name)}" style="${at(R, angle(turn + j))};--p:${k.id === now ? 100 : 0}%"><i></i>${image(k.id)}<span>${esc(k.name)}</span></button>`).join('')}${l.length > N ? `<i class="arc" style="${at(290, 83 - turn / (l.length - N) * 66)}"></i>` : ''}</div>`);
}
/** That the one he has deleted is gone, as the others get it. */
const told = () => net.lies(`change/gone/${dead}`) ? `change/gone/${dead}` : `change/${dead}`;
/** Beside the one that is chosen: its picture and one sentence; of one that he has deleted what it was, and how that stands with the others. */
function note() {
  if (mode === 'ground') return say_();
  if (mode) { const e = $('.nte', root), v = area?.id && !held && mine().areas[area.id], key = v ? `area ${area.id}` : ''; if (draw.was['.nte'] !== key) { e.of = null; draw.was['.nte'] = key; e.innerHTML = v ? `<input value="${esc(v.name)}" maxlength="20" aria-label="名字" spellcheck="false">` : ''; } return; }
  const id = sel.size === 1 && !held ? [...sel][0] : null, v = id && look(id), e = $('.nte', root); if (e.of !== id) { said(); e.of = id; draw.was['.nte'] = null; }
  if (dead) { const p = place(dead); return part('.nte', `<p>${esc([p.name || all().kinds[p.kind].name, net.online().ours && net.stands(told())].filter(Boolean).join(' · '))}</p>`); }
  if (!v) return part('.nte', ''); const photo = v.photo && M.open.pictures?.[v.photo], key = `${id} ${photo}`; if (draw.was['.nte'] === key) return; draw.was['.nte'] = key; const had = $('textarea', e)?.value;
  e.innerHTML = `${photo ? `<div style="background-image:url('shelf/${encodeURI(photo)}')"></div>` : ''}<textarea maxlength="200" rows="2" placeholder="写说明" aria-label="说明" spellcheck="false">${esc(had ?? v.tip ?? '')}</textarea>`; tall_($('textarea', e));
}
/** The field is as high as what stands in it, up to six lines. */
const tall_ = e => { e.style.height = ''; e.style.height = `${Math.min(158, e.scrollHeight)}px`; };
export const input = e => { if (e.target.matches('.nte textarea')) tall_(e.target); };
/** It lies where it leaves free what it is about. */
function aside() {
  const e = $('.nte', root), id = dead || sel.size === 1 && [...sel][0], p = id && place(id); e.classList.remove('off'); if (!p || !e.firstChild) return;
  const [x, y] = land.put(p.x, p.y), l = e.offsetLeft, t = e.offsetTop; e.classList.toggle('off', x > l - 26 && x < l + e.offsetWidth + 26 && y > t - 26 && y < t + e.offsetHeight + 26);
}
/** What he has written, when he goes on to something else. */
function said() { const e = root && $('.nte', root), t = e && $('textarea', e)?.value.trim(), id = e?.of; if (!id || t === undefined || !fits()) return; const v = look(id); if (v && t !== (v.tip || '')) { draw.was['.nte'] = null; change([[id, but(id, { tip: t || null }), { ...v, tip: t }]]); } }

/* ---- all kinds, and one of his own ---- */
function sheets() { const out = new Map(); for (const k of kinds()) { const n = k.group || '其他'; if (out.has(n)) out.get(n).push(k); else out.set(n, [k]); } return [...out].map(([name, l]) => ({ name, l })); }
function over() {
  root.classList.toggle('over', sheet); const e = $('.lay', root); if (!sheet) { if (e.was) e.innerHTML = e.was = ''; return; }
  const out = sheets(); page = Math.max(0, Math.min(out.length - 1, page));
  // As large as they all find room; more than that are scrolled.
  const s = out[page], n = s.l.length + 1, w = S.tall ? S.W - 24 : S.W - 210, h = S.H - (S.tall ? 214 : 190), most = S.tall ? 150 : 200, least = S.tall ? 92 : 112; let size = 0, cols = 1; for (let c = 1; c <= n; c++) { const v = Math.min(most, w / c, h / Math.ceil(n / c) / 1.26); if (v > size + .5) [size, cols] = [v, c]; }
  if (size < least) { cols = Math.floor(w / least); size = w / cols; }
  const pics = [...faces()].slice(0, 200);
  const html = fresh ? `<div class="kns"><h1>${fresh.id ? '修改种类' : '新建种类'}</h1><div class="fc0"><i>${faces().get(fresh.image) ? `<img src="shelf/${encodeURI(faces().get(fresh.image))}" alt="">` : ''}</i><input value="${esc(fresh.name)}" maxlength="20" placeholder="名字" aria-label="名字" spellcheck="false"><div><button class="go" data-act="made">保存</button>${fresh.id && !used(fresh.id) ? '<button class="ln0" data-act="unkind">删除</button>' : ''}</div></div><div class="fcs">${pics.map(([i, src]) => `<button class="${i === fresh.image ? 'on' : ''}" data-act="face" data-id="${esc(i)}" aria-label="图标"><img src="shelf/${encodeURI(src)}" alt="" loading="lazy"></button>`).join('')}</div></div>`
    : `<div class="kns"><div class="tabs">${out.map((o, i) => `<button class="${i === page ? 'on' : ''}" data-act="jump" data-to="${i}" aria-pressed="${i === page}">${esc(o.name)}</button>`).join('')}</div><div class="itb"><div class="its" style="width:${Math.ceil(size * cols) + 1}px;--s:${size}px;--n:${Math.max(13, Math.min(21, size * .11))}px">${s.l.map(k => `<button class="kd ${k.id === hand ? 'on' : ''}" data-act="pick" data-id="${esc(k.id)}"><i>${image(k.id)}</i><span>${esc(k.name)}</span></button>`).join('')}<button class="kd" data-act="fresh"><i>${sign(I.plus, 34, 2.4)}</i><span>新建种类</span></button></div></div><div class="mks">${s.l.some(k => k.id === hand) && mine().kinds?.[hand] ? '<button class="ln0" data-act="rekind">修改种类</button>' : ''}</div></div>`;
  if (e.was !== html) { const t = $('.fc0 input', e)?.value; e.innerHTML = e.was = html; round_(e); $('.tabs .on', e)?.scrollIntoView({ inline: 'center', block: 'nearest' }); const i = $('.fc0 input', e); if (i) { if (t !== undefined) i.value = t; i.focus(); } }
}

/* ---- on the ground ---- */
let heaps = { key: '', l: [], cut: [] }, own = [], old = [];
/** Those of the kinds that he collects, of the one in his hand, and whatever he has touched; and as `cut` what he has deleted. */
function shown(v) {
  const a = all(), step = Math.round(Math.log2(v.k) * 2), key = `${v.chart} ${step} ${land.full()} ${hand} ${past.length} ${ahead.length} ${a.sum} ${a.places.length}`; if (heaps.key === key && heaps.a === a) return heaps;
  const h = kind(hand)?.i, k = 2 ** (step / 2), l = lost().map(place).filter(p => p?.cut && p.on.includes(v.chart));
  const laid = land.heap(a.charts[v.chart].places.filter(p => p.kind === h || land.on(p.kind) || changed.has(p.id)), k); return heaps = { key, a, l: laid, by: land.full() && new Map(laid.map(o => [o.p.id, o])), cut: land.heap(l, k) };
}
const hand_ = () => mode === 'ground' ? cloth : rim;
const tool = {
  draw(v) {
    if (sheet_) return cover(v);
    const { g, put, w, h } = v, half = ICON / 2 + 6, { l, cut } = shown(v); own = []; old = [];
    g.textAlign = 'left'; g.textBaseline = 'middle'; g.lineJoin = 'round'; g.font = `900 15px ${v.font}`;
    for (const o of cut) {
      const [x, y] = put(o.x, o.y); if (x < -half || y < -half || x > w + half || y > h + half) continue; old.push([o, x, y]); g.globalAlpha = .3; g.drawImage(v.icon(o.kind, ICON), x - half, y - half, half * 2, half * 2); g.globalAlpha = 1;
    }
    for (const o of l) {
      // Of a heap that is chosen from each one is seen: what the hand moves is never hidden among others.
      const free = o.n > 1 ? o.l.filter(p => !sel.has(p.id)) : o.l; if (!free.length || o.n === 1 && sel.has(o.p.id)) continue;
      const [x, y] = put(o.x, o.y); if (x < -half || y < -half || x > w + half || y > h + half) continue; own.push([o, x, y]);
      g.drawImage(v.icon(o.kind, ICON), x - half, y - half, half * 2, half * 2); if (free.length > 1) { g.lineWidth = 4; g.strokeStyle = 'rgba(0,0,0,.8)'; g.fillStyle = '#fff'; g.strokeText(free.length, x + 9, y + 15); g.fillText(free.length, x + 9, y + 15); }
    }
    const [dx, dy] = held?.by || [0, 0], many = sel.size > 60;
    for (const id of sel) { const p = place(id); if (!p?.on.includes(v.chart)) continue; const o = heaps.by && heaps.by.get(id) || p, [x, y] = put(o.x + dx, o.y + dy); if (x < -half || y < -half || x > w + half || y > h + half) continue; g.beginPath(); g.arc(x, y, many ? 14 : 23, 0, TAU); g.fillStyle = 'rgba(8,10,28,.55)'; g.fill(); g.lineWidth = many ? 2 : 3; g.strokeStyle = v.accent; g.stroke(); g.drawImage(v.icon(p.kind, many ? 22 : ICON), x - (many ? 17 : half), y - (many ? 17 : half), many ? 34 : half * 2, many ? 34 : half * 2); }
    if (dead && place(dead)?.on.includes(v.chart)) { const p = place(dead), [x, y] = put(p.x, p.y); g.beginPath(); g.arc(x, y, 23, 0, TAU); g.fillStyle = 'rgba(8,10,28,.55)'; g.fill(); g.lineWidth = 3; g.strokeStyle = v.accent; g.stroke(); g.globalAlpha = .5; g.drawImage(v.icon(p.kind, ICON), x - half, y - half, half * 2, half * 2); g.globalAlpha = 1; }
    rims(v);
    if (ghost && hand && !sel.size && !dead && !mode && !held) { g.globalAlpha = .6; g.drawImage(v.icon(kind(hand).i, ICON), ghost[0] - half, ghost[1] - half, half * 2, half * 2); g.globalAlpha = 1; }
    if (held?.box) { const [a, b] = held.box, x = Math.min(a[0], b[0]), y = Math.min(a[1], b[1]), W = Math.abs(a[0] - b[0]), H = Math.abs(a[1] - b[1]); g.fillStyle = v.accent; g.globalAlpha = .14; g.fillRect(x, y, W, H); g.globalAlpha = 1; g.lineWidth = 2; g.strokeStyle = v.accent; g.strokeRect(x, y, W, H); }
  },
  grab(at, finger) {
    if (mode) return hand_().grab(at, finger);
    if (frame || tool.shift) { held = { box: [at, at] }; return true; }
    const id = near(at, finger); if (!id) return false; held = { id, from: at, finger }; return true;
  },
  pull(at) {
    if (mode) return hand_().pull(at); if (!held) return; if (held.box) { held.box[1] = at; return land.redraw(); }
    if (!held.by && Math.hypot(at[0] - held.from[0], at[1] - held.from[1]) < (held.finger ? 10 : 4)) return; const a = land.spot(...held.from), b = land.spot(...at), by = [b[0] - a[0], b[1] - a[1]];
    if (!sel.has(held.id)) { said(); sel = new Set([held.id]); dead = ''; } const start = !held.by; held.by = by; land.redraw(); if (start) update();
  },
  let(at) {
    if (mode) return hand_().let(at); const h = held; held = null; if (!h) return;
    if (h.box) { const [a, b] = h.box, within = i => v => v >= Math.min(a[i], b[i]) && v <= Math.max(a[i], b[i]), is = [0, 1].map(within); frame = false; return choose(heaps.l.flatMap(o => o.l).filter(p => { const [x, y] = land.put(p.x, p.y); return is[0](x) && is[1](y); }).map(p => p.id)); }
    if (h.by) return move([...sel], ...h.by);
    choose(sel.size === 1 && sel.has(h.id) ? [] : [h.id]);
  },
  drop() { held = null; land.redraw(); update(); },
  touch(at, finger) {
    if (mode) return hand_().touch(at);
    const at_ = l => { let best = null, d = 26 * (finger ? 1.3 : 1); for (const [o, x, y] of l) { const n = Math.hypot(x - at[0], y - at[1]); if (n < d) [best, d] = [o, n]; } return best; }, live = at_(own), best = live || at_(old);
    if (best && best.n > 1) return land.open(best);
    if (best) { const { id } = best.l[(best.l.findIndex(p => sel.has(p.id) || p.id === dead) + 1) % best.l.length]; return live ? choose([id]) : choose([], id); }
    // A click beside what is chosen only lets it go.
    if (sel.size || dead) return choose();
    put(at);
  },
  over(at) {
    const how = mode ? hand_().over(at) : !at ? '' : frame ? 'crosshair' : near(at) ? 'grab' : [...own, ...old].some(([, x, y]) => Math.hypot(x - at[0], y - at[1]) < 26) ? 'pointer' : sel.size || dead ? '' : hand ? 'copy' : 'move';
    const f = how === 'copy' ? at : null; if (f || ghost) { ghost = f; land.redraw(); } return how;
  },
  away(at) { if (mode) return hand_().away(at); const id = near(at, true); if (id) remove(sel.has(id) ? [...sel] : [id]); },
};
/** The one that can be taken hold of here: chosen, or alone. */
function near([x, y], finger) {
  let best = null, d = NEAR * (finger ? FINGER : 1); const see = (id, a, b) => { const n = Math.hypot(a - x, b - y); if (n < d) [best, d] = [id, n]; };
  for (const id of sel) { const p = place(id); if (p?.on.includes(land.where().chart)) { const o = heaps.by && heaps.by.get(id) || p; see(id, ...land.put(o.x, o.y)); } } if (best) return best;
  for (const [o, a, b] of own) if (o.n === 1) see(o.p.id, a, b); return best;
}

/* ---- the player ---- */
addEventListener('keydown', e => { tool.shift = e.shiftKey; }); addEventListener('keyup', e => { tool.shift = e.shiftKey; });
export function shut() { if (lead.shut()); else if (fresh) fresh = null; else if (sheet) sheet = false; else if (sel.size || dead) { choose(); return true; } else if (mode === 'ground') { mode = ''; sheet_ = null; lean(); } else if (area) { named(); area = null; land.redraw(); } else if (mode) mode = ''; else if (frame) frame = false; else return false; update(); return true; }
export function wheel(by, e) { if (sheet) { const l = $(fresh ? '.fcs' : '.itb', root), far = l.scrollHeight - l.clientHeight; if (far > 2 && e.target && (by < 0 ? l.scrollTop > 1 : l.scrollTop < far - 1)) { if (!e.deltaY) l.scrollTop += by * 90; } else if (!fresh) { page += by; over(); } } else if (e.target.closest?.('.whl')) { turn += by; dial(); } }
export const swipe = (x, y, t) => { if (sheet && Math.abs(x) > 40) wheel(x > 0 ? -1 : 1, {}); else if (t.closest?.('.whl') && Math.abs(x) + Math.abs(y) > 30) { turn += (x - y > 0 ? -1 : 1) * 3; dial(); } };
export function key(e) {
  if (e.target.matches?.('input,textarea')) { if (e.key === 'Enter' && !e.isComposing && !e.shiftKey) { e.preventDefault(); if (fresh) DO.made(); else { named(); e.target.blur(); } } return; }
  if (lead.key(e)) return;
  const by = { ArrowUp: -1, ArrowLeft: -1, ArrowDown: 1, ArrowRight: 1 }[e.key]; if (sheet) { if (by) wheel(by, e); return; }
  if (e.ctrlKey && /^[zy]$/i.test(e.key)) { e.preventDefault(); return e.key.toLowerCase() === 'y' || e.shiftKey ? back(ahead, past, 'is') : back(past, ahead, 'was'); }
  if (e.key === 'Delete' || e.key === 'Backspace') return mode === 'ground' ? undefined : DO.out(); if (mode) { if (e.key === 'Enter' && area && !area.id && area.shape.length > 2) close(); return; }
  if (by && sel.size) { e.preventDefault(); const k = (e.shiftKey ? 10 : 1) / land.where().k; return move([...sel], /Left|Right/.test(e.key) ? by * k : 0, /Up|Down/.test(e.key) ? by * k : 0); }
  if (e.key === '+' || e.key === '=') land.zoom(1.5); else if (e.key === '-') land.zoom(1 / 1.5);
}
document.addEventListener('focusout', e => { if (root && e.target.matches?.('.nte textarea, .nte input')) settled(written); });
/** What he has written counts before anything else that he does. */
export function written() { said(); named(); }
document.addEventListener('change', e => { if (root && e.target.matches?.('.edit input[type=file]') && e.target.files[0]) open_(e.target.files[0]); });
export const DO = {
  /** How one gets there is worked on where routes are. */
  into: (d, e, go) => { into([...sel][0]); go('route'); },
  lay: () => lay_(), bare: () => done(Object.entries(mine().grounds).filter(([, g]) => g.chart === here()).map(([id, g]) => ({ part: 'grounds', id, was: [g], is: [null] }))),
  as_was: () => as_was([...sel].filter(id => !made(id) && mine().places[id])), found: () => as_was(lost()), revive: () => { const id = dead; as_was([id]); choose([id]); },
  share: (d, e, go) => { net.give(`change/${dead}`, go, '这处改动'); update(); }, unshare: () => { net.leave(`change/${dead}`); update(); },
  undo: () => back(past, ahead, 'was'), out: () => {
    // One of the game's stays before him: he may want to tell the others at once.
    if (!mode) { said(); const l = [...sel]; remove(l); return l.length === 1 && mine().places[l[0]] === false ? choose([], l[0]) : undefined; } if (!area) return; if (!area.id) { area = null; land.redraw(); return update(); }
    const id = area.id; area = null; done([{ part: 'areas', id, was: [mine().areas[id]], is: [null] }]);
  },
  mode: d => { said(); named(); sel = new Set(); dead = ''; frame = false; area = sheet_ = null; mode = d.to || ''; lean(); land.redraw(); update(); }, frame: () => { frame = !frame; update(); }, quick: lead.DO.quick, unquick: lead.DO.unquick, floor: d => { lead.shut(); choose(); land.see(+d.to); update(); },
  take: d => take(d.id), sheet: () => { said(); sheet = true; page = Math.max(0, sheets().findIndex(s => s.l.some(k => k.id === hand))); update(); }, pick: d => { sheet = false; take(d.id); }, jump: d => { page = +d.to; over(); },
  fresh: () => { fresh = { name: '', image: kind(hand)?.image || '' }; over(); }, face: d => { fresh.name = $('.fc0 input', root).value; fresh.image = d.id; over(); },
  /** A kind of his own, at once in his hand. */
  made: () => { const name = $('.fc0 input', root).value.trim(); if (!name) return; if (fresh.id) { const id = fresh.id, k = mine().kinds[id]; done([{ part: 'kinds', id, was: [k], is: [{ ...k, name, image: fresh.image }] }]); fresh = null; sheet = false; return update(); } const id = another(); done([{ part: 'kinds', id, was: [null], is: [{ name, group: '我的', image: fresh.image }] }]); fresh = null; sheet = false; take(id); },
  rekind: () => { const k = mine().kinds[hand]; fresh = { id: hand, name: k.name, image: k.image || '' }; over(); },
  unkind: () => { const id = fresh.id; fresh = null; hand = kinds().find(k => k.id !== id)?.id || ''; turn = 0; done([{ part: 'kinds', id, was: [mine().kinds[id]], is: [null] }]); },
};

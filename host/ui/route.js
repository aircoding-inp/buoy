// One route on the map. Whoever takes hold of the line changes it: pulled, it passes there; a stop let go on another place is exchanged
// for it, and on another number or another part of the line it comes there in the order; a place that is touched comes last, or where it costs least while the order is kept by the program. The reckoning is trace.js.
// The way into one place is worked on in the same manner: its points and at the end the place, which stays where it is.
import { $, I, S, esc, sign, handAt } from './base.js';
import { hear, land, sort, there } from './land.js';
import { another, follow, followed, km, led, mark as markOf, marks as marksOf, paint, pile, routes, set, titled, trail, ways, world } from './own.js';
import * as lead from './lead.js';
import { JUMP, SIGNS as DRAWN, TELEPORT } from './signs.js';
import { arranged, costs, heights, legs, measure, moved, place } from './trace.js';

const TAU = Math.PI * 2;
/** Pixels: how near the hand has to be to a stop, to the line, and to a place on which one is let go; more for a finger. */
const STOP = 16, LINE = 9, SNAP = 26, FINGER = 1.6;
/** Pixels from the side of the window from which on the ground moves on under a stop that is held, and how many a second for each of them. */
const EDGE = 48, DRIFT = 12;
const HOW = { up: '往上走', down: '往下走', jump: '跳下去', hook: '用钩爪', door: '从门进去', teleport: '传送过去' };
const SIGNS = { up: DRAWN.up.d, down: DRAWN.down.d, jump: JUMP, hook: DRAWN.hook.d, door: DRAWN.door.d, teleport: TELEPORT };
const UNDO = '<path d="M8 5L3 10l5 5M3 10h11a5.500 5.500 0 0 1 0 11h-3"/>';

/** The game and the map that the route belongs to: another one can come to the front at any time. */
let of = ''; const whose = () => `${S.game} ${there()?.maps?.now}`;
export const fits = () => of === whose();
/** `to`: the place whose way that is, or nothing for a route; `came`: as which one it was asked for. */
let root, want = null, waits = '', came = '', to = '', id = '', name = '', at = 0, who = {}, kept = '', stops = [], loop = false, past = [], ahead = [], sel = -1, wake = 0;
/** What the hand holds: a stop, or the line before one; and how the route is as long as it is held. `to`: its number in the line now. */
let held = null, light = null, hint = null, finger = false;
/** Which one the page is to show: its id, 'auto' and 'high' for the program's own ways, 'trail' for where he went last, '' for an empty one. */
export const show = r => { want = r; };
/** Or how one gets into this place. */
export const into = place => { want = { to: place }; };

/* ---- the route itself ---- */
const now = () => held?.stops || stops;
const stop = (p, how) => { const a = land.all(), c = p.on.includes(land.where().chart) ? land.where().chart : p.on[0], s = { id: p.id, chart: a.charts[c].id, x: p.x, y: p.y }; if (p.z != null) s.z = p.z; if (how) s.how = how; return s; };
const chart = s => land.all().chart.get(s.chart);
/** Whose it is: `by` and `from` of one by another player, `after` of one of his own that he has made out of such a one. */
const theirs = () => who.by != null || !!who.from;
/** Whether the program keeps the order; then `hand` has them as he put them there, which is how they stand again when he switches that off. */
let sorts = false, hand = null;
/** Every change goes through here, so that each can be taken back. What he changes of another's is one of his own from then on, beside that. */
function change(next, round = loop, on = sorts, by = hand) {
  past.push([stops, loop, theirs() ? { id, at, who } : null, sorts, hand]); ahead = []; [sorts, hand] = [on, on ? by : null];
  if (theirs()) { who = { after: who.by || '' }; id = another(); at = Date.now(); }
  [stops, loop] = [next, round]; light = null; later();
}
function back(from, to) { const o = from.pop(); if (!o) return; to.push([stops, loop, o[2] && { id, at, who }, sorts, hand]); [stops, loop, , sorts, hand] = o; if (o[2]) ({ id, at, who } = o[2]); sel = -1; light = null; later(); update(); }
/** Into the shortest order. It belongs to what he has just done, and is taken back with that. */
function tidy() { const was = stops, round = loop; sort('route', { stops, loop }, l => { if (!root || !sorts || stops !== was || loop !== round) return; l = arranged(stops, l, loop); if (l.every((s, i) => s === stops[i])) return; stops = l; sel = -1; later(); update(); }); }
/** As he put them there; what he never put there by itself stays behind the one before it. */
function asput() {
  const key = s => `${s.id || ''} ${s.chart} ${s.x} ${s.y}`, is = new Map(stops.map(s => [key(s), s])), l = [...new Set((hand || []).map(s => is.get(key(s))))].filter(Boolean);
  stops.forEach((s, i) => { if (!l.includes(s)) l.splice(i ? l.indexOf(stops[i - 1]) + 1 : 0, 0, s); }); return arranged(stops, l.map(s => stops.indexOf(s)), loop);
}
const later = () => { land.redraw(); clearTimeout(wake); wake = setTimeout(keep, 500); };
const lot = () => to ? ways() : routes(), mark = () => `${of.split(' ')[0]} ${to ? 'to ' + to : id}`;
/** What of it goes to the disk. A way without a point is none. */
function entry() {
  const l = stops.map(s => JSON.parse(JSON.stringify(s))); if (!to) return { name, loop, ...sorts && { sorts }, stops: l, at, ...who }; if (l.length < 2) return null;
  const { id: place, how, ...end } = l.pop(); return { to: place, ...end, spots: l, at, ...how && { how }, ...who.by != null && { by: who.by } };
}
/** As it is now, to the disk; one that was never changed leaves nothing there. */
function keep() {
  clearTimeout(wake); wake = 0; if (!there() || !fits()) return;
  // Back at a way that others have walked, which is no entry of his: what he had made of it goes.
  if (!id && (!stops.length || !past.length && want !== 'follow')) { if (kept) set([['ways', kept, null]]); kept = ''; return; }
  if (!id) { id = another(); at = at || Date.now(); }
  const e = entry(), part = to ? 'ways' : 'routes'; if (said(lot()[id]) !== said(e)) set([[part, id, e]]);
  // He goes on along the copy as along the other one before; and back at that one there is no copy any more.
  if (kept && kept !== id) { if (!to && followed() === kept) follow(id); if ((!e || theirs()) && lot()[kept]) set([[part, kept, null]]); }
  kept = id; steps.set(mark(), { past, ahead, hand, as: said(e) });
}
/** What it says, whoever wrote it. */
const said = e => e ? JSON.stringify([e.name || e.how || '', !!e.loop, !!e.sorts, (e.stops || e.spots).map(s => [s.id || s.lamp, s.chart, s.x, s.y, s.z, s.how])]) : '';
/** What can be taken back of each route, also after he was elsewhere. */
const steps = new Map();

export function begin() {
  lead.begin(update); to = want?.to || ''; of = whose(); heaps = { key: '' }; const own = w => w.by == null;
  // Of several ways to a place the one that the guide takes too: his own, else the newest.
  const r = to ? Object.entries(lot()).filter(w => w[1].to === to).sort(([, a], [, b]) => own(b) - own(a) || (b.at || 0) - (a.at || 0))[0]?.[0] : want === null ? followed() : want, e = (r === 'trail' ? trail() : lot()[r]) || null; came = r || ''; want = null; waits = ['auto', 'high'].includes(r) ? r : ''; clearTimeout(wake); wake = 0;
  [id, name, at, stops, loop] = e ? [r, e.name || '', e.at || 0, e.stops || e.spots, !!e.loop] : ['', '', 0, [], false]; if (r === 'trail') id = ''; if (to) stops = [...stops, stop(land.all().place.get(to), e?.how)]; who = e ? { by: e.by, from: e.from, after: e.after } : {}; kept = id;
  const had = steps.get(mark()), same = had && had.as === said(e); past = same ? had.past : []; ahead = same ? had.ahead : []; sorts = !to && !!e?.sorts; hand = sorts ? same && had.hand || stops : null; sel = -1; held = light = hint = null;
  begin.first = true; comes();
}
/** What is not there at once: the program's own way, and into a place where he has written none down the way that others have walked. */
function comes() {
  if (id || past.length || to && stops.length > 1 || !to && !waits) return; const w = to && led()[to], t = waits && lead.tour(waits === 'high');
  if (w) { stops = [...w.spots, { ...stops[0], how: w.how }]; who = { by: '', walked: true }; }
  else if (t?.ready) { const a = land.area(), own = a === null ? t.places : t.places.filter(p => p.area === a || land.all().areas[p.area].up === a); stops = (own.length > 1 ? own : t.places).map(p => stop(p)); waits = ''; }
  else return; if (root) whole();
}
export function draw(r) {
  root = r; root.classList.add('map', 'own'); draw.was = {};
  root.innerHTML = '<div class="land"></div><div class="hud"><div class="mt"></div><div class="ins"></div><div class="hgt"><p class="num"></p><canvas data-act="spot"></canvas></div><div class="rts"></div><div class="how"></div></div>';
  land.into($('.land', root)); land.look({ only: -1 }); land.hold(tool);
  if (begin.first) { begin.first = false; whole(); }
  const c = $('.hgt canvas', root); c.onpointermove = c.onpointerdown = e => glance(handAt(e, c)[0] / c.clientWidth); c.onpointerleave = () => { light = null; land.redraw(); profile(); };
  update();
}
/** All of it in sight, on the chart where most of it lies. */
function whole() {
  if (!stops.length) return;
  const n = new Map(); for (const s of stops) n.set(s.chart, (n.get(s.chart) || 0) + 1);
  const c = land.all().chart.get([...n].sort((a, b) => b[1] - a[1])[0][0]); if (c === undefined) return; if (land.where().chart !== c) land.see(c);
  const l = stops.filter(s => world(s.chart) === land.all().charts[c].in), xs = l.map(s => s.x), ys = l.map(s => s.y), m = Math.max(40, (Math.max(...xs) - Math.min(...xs)) * .1); land.sight([Math.min(...xs) - m, Math.max(...xs) + m, Math.min(...ys) - m, Math.max(...ys) + m * 2]);
}
export function gone() { if (wake) keep(); land.hold(null); land.look(null); root = null; }

/* ---- around the map ---- */
const put = (sel_, html) => { const e = $(sel_, root); if (draw.was[sel_] !== html) e.innerHTML = draw.was[sel_] = html; return e; };
/** The pile of floors; what is chosen from is drawn by `lead`. */
function floors() { const was = draw.was['.ins']; put('.ins', pile('data-act="quick" data-to="floors"')); if (draw.was['.ins'] !== was) paint(root); }
export function update() {
  if (!root || !there() || !fits()) return; hear(); if (!land.all()?.area) return; root.classList.add('ready'); comes();
  put('.mt', `<button class="ic" data-act="leave" title="返回" aria-label="返回">${sign(I.back, 28, 3)}</button>${to ? `<h1>${esc(called_(stops[stops.length - 1]))}</h1>` : `<button class="wd" data-act="quick" data-to="routes" title="换路线" aria-expanded="${lead.is('routes')}"><h1>${esc(titled({ name, stops: now(), at: at || Date.now() }))}</h1>${sign(I.open, 22, 3)}</button>`}${past.length ? `<span class="by0"><button class="ic" data-act="undo" title="撤回" aria-label="撤回">${sign(UNDO, 25)}</button></span>` : ''}`);
  facts(); floors(); picker(); profile();
  const on = !!id && followed() === id;
  put('.rts', to ? stops.length > 1 && !who.walked ? '<button class="qt" data-act="clear">删除</button>' : '' : stops.length > 1 ? `<button class="swt ${loop ? 'on' : ''}" data-act="loop" role="checkbox" aria-checked="${loop}"><i>${sign(I.tick, 22, 3.6)}</i>回到起点</button><button class="swt ${sorts ? 'on' : ''}" data-act="order" role="checkbox" aria-checked="${sorts}"><i>${sign(I.tick, 22, 3.6)}</i>自动排序</button><button class="go ${on ? 'off' : ''}" data-act="go">${on ? '不走了' : '走这条'}</button>` : '');
  to ? lead.floors(root) : lead.others(root, present);
}
/** Whether that is the one that is seen here. */
const present = c => c.o ? !!id && routes()[id]?.from === c.o.id : c.key === (id || came);
function facts() {
  const l = now(), m = measure(l, loop, world), n = m.climbs === null ? m.floors && `换层 ${m.floors} 次` : m.climbs && `上下 ${m.climbs} 次`;
  put('.hgt p', l.length > +!!to ? [!to && `${m.places} 处`, m.long && km(m.long), n].filter(Boolean).map(t => `<span>${t}</span>`).join('') : waits ? '' : `<span>${to ? '还没有走法' : '还没有地点'}</span>`);
}
/** What stands there: a place, or his sign. */
function called_(s) { const p = s.id && land.all().place.get(s.id); return p ? p.name || land.all().kinds[p.kind].name : s.lamp && markOf(s.lamp)?.words || ''; }
/** The place itself, at the end of its way: nothing moves it here or takes it out. */
const fixed = i => !!to && i === stops.length - 1;
/** Around the stop that is chosen: how one comes there, and away with it. */
function picker() {
  const s = stops[sel], e = $('.how', root); if (!s || held || !sel && fixed(sel)) { put('.how', ''); return; }
  const first = !sel && !loop, what = s.how ? HOW[s.how] : called_(s);
  put('.how', `<i${first ? ' class="low"' : ''}></i>${first ? '' : Object.keys(HOW).map((h, i, l) => { const a = (270 - (i + 1) * 360 / (l.length + 1)) / 180 * Math.PI; return `<button class="${s.how === h ? 'on' : ''}" data-act="how" data-how="${h}" title="${HOW[h]}" aria-label="${HOW[h]}" style="left:${(62 * Math.cos(a)).toFixed(1)}px;top:${(-62 * Math.sin(a)).toFixed(1)}px">${sign(`<path d="${SIGNS[h]}"/>`, 22, 2.4)}</button>`; }).join('')}${fixed(sel) ? '' : `<button class="out" data-act="out" title="移除" aria-label="移除">${sign(I.x, 20, 2.6)}</button>`}${what ? `<b>${esc(what)}</b>` : ''}`);
  const [x, y] = seen(s); e.style.transform = `translate(${x}px,${y}px)`;
}

/* ---- how high ---- */
let high = null;
function profile() {
  const l = now(), h = high = l.length > 1 ? heights(l, loop, world) : null, c = $('.hgt canvas', root); c.hidden = !h; if (!h) return;
  const w = c.clientWidth, H = c.clientHeight, k = Math.min(3, (devicePixelRatio || 1) * (Number($('#win').style.zoom) || 1)); if (!w) return;
  if (c.width !== Math.round(w * k)) { c.width = Math.round(w * k); c.height = Math.round(H * k); }
  const t = c.getContext('2d'); t.setTransform(k, 0, 0, k, 0, 0); t.clearRect(0, 0, w, H);
  const zs = h.at.map(p => p[1]), low = Math.min(...zs), wide = Math.max(12, Math.max(...zs) - low), X = d => 2 + d / (h.long || 1) * (w - 4), Y = z => H - 8 - (z - low) / wide * (H - 18), a = getComputedStyle(root).getPropertyValue('--a').trim();
  t.beginPath(); h.at.forEach(([d, z], i) => i ? t.lineTo(X(d), Y(z)) : t.moveTo(X(d), Y(z))); t.lineJoin = 'round'; t.lineWidth = 2.5; t.strokeStyle = a; t.stroke();
  t.lineTo(X(h.long), H); t.lineTo(X(0), H); t.closePath(); const f = t.createLinearGradient(0, 0, 0, H); f.addColorStop(0, a); f.addColorStop(1, 'transparent'); t.globalAlpha = .3; t.fillStyle = f; t.fill(); t.globalAlpha = 1;
  const at_ = light ? light.d : sel >= 0 ? h.at[sel]?.[0] : null; if (at_ === null || at_ === undefined) return;
  const j = Math.max(1, h.at.findIndex(p => p[0] >= at_)), [p, q] = [h.at[j - 1], h.at[j] || h.at[j - 1]], z = p[1] + (q[1] - p[1]) * (q[0] > p[0] ? (at_ - p[0]) / (q[0] - p[0]) : 0);
  t.beginPath(); t.arc(Math.min(w - 6, Math.max(6, X(at_))), Y(z), 4.5, 0, TAU); t.fillStyle = '#fff'; t.fill(); t.strokeStyle = '#14162c'; t.stroke();
}
/** That far along the way: the spot lights up on the map. */
function glance(share) {
  if (!high) return; const d = Math.max(0, Math.min(1, share)) * high.long, j = Math.max(1, high.at.findIndex(p => p[0] >= d)), p = high.at[j - 1], q = high.at[j], l = now(), a = l[p[2]], b = l[q[2]], f = q[0] > p[0] ? (d - p[0]) / (q[0] - p[0]) : 0;
  light = { d, x: a.x + (b.x - a.x) * f, y: a.y + (b.y - a.y) * f, chart: f < .5 ? a.chart : b.chart }; land.redraw(); profile();
}

/* ---- on the ground ---- */
let heaps = { key: '' };
/** The places that could still be put in, where they are not in it: those of the kinds that he collects, also what he has. */
function rest(v) {
  const a = land.all(), step = Math.round(Math.log2(v.k) * 2), key = `${v.chart} ${step} ${land.full()} ${there()?.maps?.now} ${a.sum}`; if (heaps.key === key && heaps.of === stops) return heaps.l;
  const own = new Set(stops.map(s => s.id)), free = p => !own.has(p.id), all = a.charts[v.chart].places, k = 2 ** (step / 2);
  // Side by side each keeps its spot, whether it is in the route or not: what he goes to press next does not move away.
  const laid = land.full() ? land.heap(all.filter(p => land.on(p.kind) || own.has(p.id)), k) : null, l = all.filter(p => land.on(p.kind) && free(p));
  return (heaps = { key, of: stops, all: l, l: laid ? laid.filter(o => free(o.p)) : land.heap(l, k), by: laid && new Map(laid.map(o => [o.p.id, o])) }).l;
}
/** Where a stop or a place is seen. */
const seen = s => { const o = s.id && heaps.by?.get(s.id) || s; return land.put(o.x, o.y); };
let spots = [];
const tool = {
  draw(v) {
    const { g, put, w, h } = v, l = now(), a = land.all(), in_ = a.charts[v.chart].in, half = 21;
    // What could be put in is only there; what belongs to the route stands out.
    g.globalAlpha = to || l.length ? .5 : 1; g.textAlign = 'left'; g.textBaseline = 'middle'; g.lineJoin = g.lineCap = 'round'; g.font = `900 13px ${v.font}`; g.lineWidth = 4; g.strokeStyle = 'rgba(0,0,0,.8)'; g.fillStyle = '#fff';
    if (to) for (const [, o] of lamps()) disc(g, ...put(o.x, o.y).slice(0, 2), DRAWN[o.sign]?.d);
    else for (const o of rest(v)) { const [x, y] = put(o.x, o.y); if (x < -half || y < -half || x > w + half || y > h + half) continue; g.drawImage(v.icon(o.kind, 30), x - half, y - half, half * 2, half * 2); if (o.n > 1) { g.strokeText(o.n, x + 8, y + 13); g.fillText(o.n, x + 8, y + 13); } }
    g.globalAlpha = 1;
    if (tool.adds && !held) { const [x, y] = put(tool.adds.x, tool.adds.y); g.beginPath(); g.arc(x, y, 22, 0, TAU); g.lineWidth = 3; g.strokeStyle = v.accent; g.stroke(); g.drawImage(v.icon(tool.adds.kind, 36), x - 24, y - 24, 48, 48); }
    if (hint?.kind !== undefined) { const [x, y] = put(hint.x, hint.y); g.drawImage(v.icon(hint.kind, 36), x - 24, y - 24, 48, 48); }
    // The line: on this floor in full, on another one faint, and broken where he is taken.
    const at_ = l.map(s => { const c = chart(s); return c !== undefined && a.charts[c].in === in_ ? [...seen(s).slice(0, 2), c === v.chart || a.charts[v.chart].places.length && s.id && a.place.get(s.id)?.on.includes(v.chart)] : null; }), kinds = [[], [], []];
    for (const [i, j] of legs(l, loop)) { const p = at_[i], q = at_[j]; if (p && q) kinds[l[j].how === 'teleport' ? 2 : p[2] && q[2] ? 0 : 1].push([p, q]); }
    const run = (list, color, thick, alpha) => { if (!list.length) return; g.beginPath(); let last = null; for (const [p, q] of list) { if (last !== p) g.moveTo(p[0], p[1]); g.lineTo(q[0], q[1]); last = q; } g.globalAlpha = alpha; g.strokeStyle = color; g.lineWidth = thick; g.stroke(); g.globalAlpha = 1; };
    run(kinds[1], '#080a1c', 6, .4); run(kinds[1], v.accent, 3, .45); g.setLineDash([2, 9]); run(kinds[2], '#080a1c', 7, .5); run(kinds[2], v.accent, 4, 1); g.setLineDash([]); run(kinds[0], '#080a1c', 10, .6); run(kinds[0], v.accent, 5, 1);
    // Which way it goes, where there is room to say it.
    g.beginPath(); for (const [p, q] of kinds[0]) { const d = Math.hypot(q[0] - p[0], q[1] - p[1]); if (d < 74) continue; const x = (p[0] + q[0]) / 2, y = (p[1] + q[1]) / 2, i = (q[0] - p[0]) / d, j = (q[1] - p[1]) / d; g.moveTo(x - i * 4 - j * 5, y - j * 4 + i * 5); g.lineTo(x + i * 3, y + j * 3); g.lineTo(x - i * 4 + j * 5, y - j * 4 - i * 5); } g.strokeStyle = '#14162c'; g.lineWidth = 2.5; g.stroke();
    marks(v, l, at_);
    // Its number goes with the hand, while the place stays where it is.
    if (held?.to !== undefined) { const [x, y] = held.at; g.beginPath(); g.arc(x, y, 18, 0, TAU); g.fillStyle = v.accent; g.fill(); g.lineWidth = 3; g.strokeStyle = '#fff'; g.stroke(); g.font = `900 16px ${v.font}`; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillStyle = '#14162c'; g.fillText(l.slice(0, held.to + 1).filter(s => s.id).length, x, y + 1); }
    if (light && world(light.chart) === in_) { g.beginPath(); const [x, y] = put(light.x, light.y); g.arc(x, y, 9, 0, TAU); g.fillStyle = '#fff'; g.fill(); g.lineWidth = 4; g.strokeStyle = v.accent; g.stroke(); }
    const s = stops[sel]; if (s && root) { const e = $('.how', root), [x, y] = seen(s); e.style.transform = `translate(${x}px,${y}px)`; }
  },
  grab([x, y], touch) {
    finger = touch; const k = touch ? FINGER : 1, i = near(x, y, STOP * k); if (i >= 0) { held = { i, x, y, stops, moved: false }; return true; }
    const j = online(x, y, LINE * k); if (j < 0) return false; held = { i: j, x, y, stops, line: true, moved: false }; return true;
  },
  pull([x, y]) {
    if (!held || !held.line && fixed(held.i) || !held.moved && Math.hypot(x - held.x, y - held.y) < (finger ? 10 : 4)) return;
    held.moved = true; held.at = [x, y]; if (!held.line && !drift) drift = requestAnimationFrame(edge);
    held.to = held.line ? undefined : among(x, y); if (held.to !== undefined) { hint = null; held.stops = moved(stops, held.i, held.to, loop); land.redraw(); return soon(); }
    hint = snap(x, y); const was = held.line ? null : stops[held.i];
    const s = hint && !to ? stop(hint, was && !was.id ? was.how : undefined) : point(x, y, was?.how);
    held.stops = stops.slice(); held.stops.splice(held.i, held.line ? 0 : 1, s); land.redraw(); soon();
  },
  let() {
    const h = held; held = null; const on = hint; hint = null; if (!h) return;
    if (!h.moved) { if (!h.line) { sel = sel === h.i ? -1 : h.i; } else sel = -1; }
    // A place stays where it is: it can only be exchanged for another one.
    // Whoever gives one another number keeps the order himself from then on.
    else if (h.line || on || h.to !== undefined || !stops[h.i].id) { change(h.stops, loop, sorts && h.to === undefined); sel = -1; }
    land.redraw(); update();
  },
  drop() { held = hint = null; land.redraw(); update(); },
  touch([x, y], touch) {
    if (to && sel < 0) { finger = touch; hint = snap(x, y); const l = stops.slice(); l.splice(-1, 0, point(x, y)); hint = null; change(l); return update(); }
    let best = null, d = 24 * (touch ? 1.3 : 1); for (const o of heaps.l || []) { const [a, b] = land.put(o.x, o.y), n = Math.hypot(a - x, b - y); if (n < d) [best, d] = [o, n]; }
    if (!best) { if (sel >= 0) { sel = -1; land.redraw(); update(); } return; }
    if (best.n > 1) return land.open(best);
    const s = stop(best.p), l = stops.slice(); l.splice(to || sorts ? place(stops, s, loop, costs(world, there().way?.costs)) : l.length, 0, s); change(l, loop, sorts, hand && [...hand, s]); sel = -1; if (sorts) tidy(); update();
  },
  over(p) {
    const line = p && online(p[0], p[1], LINE) >= 0, i = p ? near(p[0], p[1], STOP) : -1, o = p && !to && i < 0 && !line && (heaps.l || []).find(o => { const [a, b] = land.put(o.x, o.y); return Math.hypot(a - p[0], b - p[1]) < 24; }) || null, adds = o?.n === 1 ? o : null;
    if (adds !== tool.adds) { tool.adds = adds; land.redraw(); } if (!p) return '';
    if (i !== tool.at) { tool.at = i; land.redraw(); }
    return i >= 0 || line ? 'grab' : adds ? 'copy' : o ? 'pointer' : to ? 'crosshair' : 'move';
  },
  away([x, y]) { const i = near(x, y, STOP * 1.3); if (i >= 0) take(i); },
};
/** Which number in the line the place that he holds would have if he let it go here: that of the one he is on, or between the two whose way he
    is on. Undefined where it would stay what it was. A point that is only passed has no number: it goes where he pulls it. */
function among(x, y) {
  const i = held.i, k = finger ? FINGER : 1; if (!stops[i].id) return;
  const in_ = land.all().charts[land.where().chart].in; let best = -1, d = STOP * k;
  stops.forEach((s, j) => { if (j === i || world(s.chart) !== in_) return; const [a, b] = seen(s), n = Math.hypot(a - x, b - y); if (n < d) [best, d] = [j, n]; });
  if (best >= 0) return best;
  // Between two only where no other place is meant.
  const p = snap(x, y); if (p) { const [a, b] = land.put(p.x, p.y); if (Math.hypot(a - x, b - y) < STOP * k) return; }
  const j = online(x, y, LINE * k); if (j < 0 || j === i || j === i + 1 || !i && j === stops.length) return; const to = j > i ? j - 1 : j; return to === i ? undefined : to;
}
/** At the side of the window the ground moves on, as far as the route goes, so that its other end comes within reach. */
let drift = 0;
function edge(t) {
  drift = 0; if (!held?.moved || held.line || !root) return;
  const [x, y] = held.at, [w, h] = land.size(), at = land.where(), by = (v, most) => v < EDGE ? v - EDGE : v > most - EDGE ? v - most + EDGE : 0, far = Math.min(50, t - (held.t || t)) / 1000 * DRIFT / at.k; held.t = t;
  const go = (axis, n) => { if (!n) return; const all = stops.map(s => s[axis]), to = at[axis] + n * far; if (n < 0 ? to > Math.min(...all) : to < Math.max(...all)) at[axis] = to; }, was = [at.x, at.y];
  go('x', by(x, w)); go('y', by(y, h)); drift = requestAnimationFrame(edge); if (at.x !== was[0] || at.y !== was[1]) tool.pull(held.at);
}
/** What is said beside the map follows once in a picture, however fast the hand is. */
let due = false; const soon = () => { if (due) return; due = true; requestAnimationFrame(() => { due = false; if (root) { facts(); picker(); profile(); } }); };
function take(i) { if (fixed(i)) return; const l = stops.slice(); l.splice(i, 1); change(l); sel = -1; tool.at = -1; update(); }
/** A point of the way, on a sign of his if there is one. */
function point(x, y, how) {
  const [X, Y] = land.spot(x, y), at = v => Math.round(v * 10) / 10, s = hint ? { chart: hint.chart, x: hint.x, y: hint.y, ...hint.z != null && { z: hint.z }, lamp: hint.lamp } : { chart: land.all().charts[land.where().chart].id, x: at(X), y: at(Y) }; if (how) s.how = how; return s;
}
/** The signs on this chart. */
const lamps = () => { const c = land.all().charts[land.where().chart].id; return marksOf().filter(([, l]) => l.chart === c); };
function disc(g, x, y, d) { g.beginPath(); g.arc(x, y, 14, 0, TAU); g.fillStyle = 'rgba(8,10,28,.85)'; g.fill(); if (d) { g.save(); g.translate(x - 9, y - 9); g.scale(.75, .75); g.lineWidth = 3; g.strokeStyle = '#fff'; g.stroke(new Path2D(d)); g.restore(); } }
/** The numbers count places. Where they would lie on each other a point is enough. */
function marks(v, l, at_) {
  const { g } = v, taken = new Set(), few = [], cell = (x, y) => `${Math.round(x / 26)} ${Math.round(y / 26)}`; let n = 0; spots = [];
  const list = l.map((s, i) => { if (s.id) n++; return { s, i, n, at: at_[i] }; }).filter(o => o.at && o.at[0] > -30 && o.at[1] > -30 && o.at[0] < v.w + 30 && o.at[1] < v.h + 30), active = held?.moved ? held.to ?? held.i : sel;
  for (const o of list) spots.push([o.i, o.at[0], o.at[1]]);
  // From afar they would lie on each other: the line alone says more, and where it begins.
  let long = 0, steps = 0; for (let i = 1; i < l.length; i++) if (at_[i] && at_[i - 1]) { long += Math.hypot(at_[i][0] - at_[i - 1][0], at_[i][1] - at_[i - 1][1]); steps++; } const dense = l.length > 20 && long / (steps || 1) < 34;
  const rank = o => o.i === active || o.i === tool.at ? 0 : !o.i ? 1 : o.s.how ? 2 : o.s.id ? 3 : 4; list.sort((a, b) => rank(a) - rank(b) || a.i - b.i);
  for (const o of list) { const c = cell(o.at[0], o.at[1]), [x, y] = [Math.round(o.at[0] / 26), Math.round(o.at[1] / 26)]; o.big = (o.s.id || o.s.how || o.s.lamp) && (to || rank(o) < 2 || o.s.id && land.full() || !dense && ![-1, 0, 1].some(i => [-1, 0, 1].some(j => taken.has(`${x + i} ${y + j}`)))); if (o.big) taken.add(c); few.push(o); }
  g.textAlign = 'center'; g.textBaseline = 'middle';
  for (const o of few.reverse()) {
    const [x, y, here] = o.at, first = !o.i, on = o.i === active; g.globalAlpha = here ? 1 : .55; g.beginPath();
    if (!o.big && dense) { g.arc(x, y, 1.8, 0, TAU); g.fillStyle = '#14162c'; g.fill(); continue; }
    if (!o.big) { g.arc(x, y, o.s.id ? 4.5 : 5.5, 0, TAU); g.fillStyle = o.s.id ? '#fff' : v.accent; g.fill(); g.lineWidth = 2; g.strokeStyle = '#14162c'; g.stroke(); continue; }
    if (fixed(o.i) && !o.s.how) { g.drawImage(v.icon(land.all().place.get(to).kind, 36), x - 24, y - 24, 48, 48); continue; }
    if (o.s.lamp && !o.s.how) { disc(g, x, y, DRAWN[markOf(o.s.lamp)?.sign]?.d); g.beginPath(); g.arc(x, y, 14, 0, TAU); g.lineWidth = 3; g.strokeStyle = v.accent; g.stroke(); continue; }
    g.arc(x, y, first || on ? 16 : 13, 0, TAU); g.fillStyle = first ? v.accent : '#fff'; g.fill(); if (first || on) { g.lineWidth = 3; g.strokeStyle = first ? '#fff' : v.accent; g.stroke(); }
    if (o.s.how) { g.save(); g.translate(x - 8, y - 8); g.scale(16 / 24, 16 / 24); g.lineWidth = 3.4; g.strokeStyle = '#14162c'; g.stroke(new Path2D(SIGNS[o.s.how])); g.restore(); }
    else { g.font = `900 ${o.n > 99 ? 11 : 14}px ${v.font}`; g.fillStyle = '#14162c'; g.fillText(o.n, x, y + 1); }
  }
  g.globalAlpha = 1;
  // What it is, under the mouse; the chosen one says it itself.
  const o = list.find(o => o.i === tool.at), p = o && !held && o.i !== sel && o.s.id && land.all().place.get(o.s.id); if (p) { g.font = `700 14px ${v.font}`; g.lineWidth = 4; g.strokeStyle = 'rgba(8,10,28,.9)'; g.fillStyle = '#fff'; const t = p.name || land.all().kinds[p.kind].name; g.strokeText(t, o.at[0], o.at[1] + 28); g.fillText(t, o.at[0], o.at[1] + 28); }
}
const near = (x, y, most) => { let best = -1, d = most; for (const [i, a, b] of spots) { const n = Math.hypot(a - x, b - y); if (n < d) [best, d] = [i, n]; } return best; };
/** Before which stop a new one goes that is pulled out of the line here. */
function online(x, y, most) {
  const in_ = land.all().charts[land.where().chart].in, at_ = stops.map(s => world(s.chart) === in_ ? seen(s) : null); let best = -1, d = most;
  for (const [i, j] of legs(stops, loop)) { const p = at_[i], q = at_[j]; if (!p || !q || stops[j].how === 'teleport') continue; const a = q[0] - p[0], b = q[1] - p[1], t = Math.max(0, Math.min(1, ((x - p[0]) * a + (y - p[1]) * b) / (a * a + b * b || 1))), n = Math.hypot(p[0] + a * t - x, p[1] + b * t - y); if (n < d) [best, d] = [i + 1, n]; }
  return best;
}
/** The place on which it would be let go here, or on the way to one the sign. */
function snap(x, y) {
  if (to) { let best = null, d = SNAP * (finger ? 1.3 : 1); for (const [i, l] of lamps()) { const [a, b] = land.put(l.x, l.y), n = Math.hypot(a - x, b - y); if (n < d) [best, d] = [{ lamp: i, chart: l.chart, x: l.x, y: l.y, z: l.z }, n]; } return best; }
  let best = null, d = SNAP * (finger ? 1.3 : 1); for (const p of heaps.all || []) { const [a, b] = seen(p), n = Math.hypot(a - x, b - y); if (n < d) [best, d] = [p, n]; } return best;
}

/* ---- the player ---- */
export function shut() { if (lead.shut()) { update(); return true; } if (sel < 0) return false; sel = -1; land.redraw(); update(); return true; }
export function key(e) {
  if (lead.key(e)) return;
  if (e.ctrlKey && /^[zy]$/i.test(e.key)) { e.preventDefault(); return e.key.toLowerCase() === 'y' || e.shiftKey ? back(ahead, past) : back(past, ahead); }
  if ((e.key === 'Delete' || e.key === 'Backspace') && stops[sel]) return take(sel);
  const by = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
  if (by && stops.length) { e.preventDefault(); sel = sel < 0 ? by > 0 ? 0 : stops.length - 1 : (sel + by + stops.length) % stops.length; go_(stops[sel]); }
  else if (e.key === '+' || e.key === '=') land.zoom(1.5); else if (e.key === '-') land.zoom(1 / 1.5);
}
/** Brings a stop into sight, if it is not. */
function go_(s) { const c = chart(s); if (c !== undefined && c !== land.where().chart && !(s.id && land.all().place.get(s.id)?.on.includes(land.where().chart))) land.see(c); const [x, y] = land.put(s.x, s.y), [w, h] = land.size(); if (x < 90 || y < 110 || x > w - 90 || y > h - 150) land.nearer(s, 1); land.redraw(); update(); }
export const DO = {
  quick: lead.DO.quick, unquick: lead.DO.unquick,
  /** Another one comes into the place of this one, which is kept. */
  take: d => { const c = lead.whole().find(c => c.key === d.key); lead.shut(); if (!c || present(c)) return update(); if (wake) keep(); show(c.o ? followed() : c.key); begin(); begin.first = false; whole(); land.redraw(); update(); },
  undo: () => back(past, ahead), out: () => take(sel),
  how: d => { const s = stops[sel], l = stops.slice(); l[sel] = { ...s, how: s.how === d.how ? undefined : d.how }; change(l); update(); },
  loop: () => { change(stops, !loop); if (sorts) tidy(); update(); },
  clear: () => { change(stops.slice(-1)); sel = -1; update(); },
  order: () => { if (sorts) change(asput(), loop, false); else { change(stops, loop, true, stops); tidy(); } sel = -1; update(); },
  floor: d => { lead.shut(); land.see(+d.to); update(); },
  spot: () => { if (light) go_(light); },
  go: () => { if (followed() === id && id) follow(''); else { want = 'follow'; keep(); want = null; follow(id); } update(); },
};

// One mark on the map: what it says and what can be done with it, and below that what is said to it. A new one, and one of his own that he changes, is
// written in the same field as all that is written to a place, and above that stands what it is: a sign, or something to collect that the map lacks,
// which is a place like all others from then on. It lies on the map as that is; with nothing chosen he is back there.
import { $, $$, I, S, esc, round, sign } from './base.js';
import { hear, land, there } from './land.js';
import { another, mark as own_, marks, mine, read, seek, set, steps, still } from './own.js';
import { SIGNS } from './signs.js';
import * as net from './commons.js';
import { pale } from './city.js';

const TAU = Math.PI * 2, NAMES = Object.keys(SIGNS), NEW = ' ';
/** Pixels: how near the hand has to be. Metres: whoever is moved further has another height. */
const NEAR = 24, SAME = 8;
/** As many characters as maps.rs keeps. */
const MOST = 40, GETS = ['在屋顶上', '在屋里', '在地下', '在柜子上', '在墙后面', '要先开机关', '要先打败敌人', '要用钩爪上去'];
const UNDO = '<path d="M8 5L3 10l5 5M3 10h11a5.500 5.500 0 0 1 0 11h-3"/>';

let of = ''; const whose = () => `${S.game} ${there()?.maps?.now}`, before = steps();
/** `sel`: the mark that is chosen, NEW for one that is not put down yet; `fresh`: how that one is to be, or how he changes one of his own, with an `item`
    if it is something to collect. */
let root, sel = '', fresh = null, bare = false, past = [], ahead = [], held = null, /** A picture that somebody has put there, over all. */ large = '', /** What he comes for. */ come = null, /** What he has put down last. */ last = {};
/** With nothing chosen, or on another map, there is nothing to see here. */
export const fits = () => of === whose() && !!(sel || come);
let left = () => {}; export const onleft = f => { left = f; };

/** Those of others go by `@` and their number, until he has changed one himself. */
const theirs = id => id[0] === '@', all = () => mine().places || {}, 
  /** By somebody else, and changed or taken away here. One that is only about to be put down is his. */
  foreign = id => { const e = all()[id]; if (id === NEW || theirs(id)) return false; const o = net.find(id); return e ? !!e.was : e === false || !!o && !o.own; };
/** What he has changed of another's is there only as long as that is, where it is known what is there: whom he does not see says nothing here either. */
const read_ = (id, m) => { const o = m && foreign(id) && net.find(id); return m && (o !== undefined || !net.list('marks').length) && { ...m, words: m.words ?? o?.words ?? '', photo: m.photo ?? o?.photo, by: o?.by }; };
const mark = id => id === NEW ? fresh : theirs(id) ? look(net.find(id.slice(1))) : read_(id, own_(id));
const look = o => o && { ...o, sign: o.kind.slice(5) };
const hides = o => o.spoils && !o.been && !o.mine && !bare;

/** The one that is chosen, as he sees it now. */
const one = () => fresh || sel && mark(sel);

/* ---- the marks ---- */
/** As the map has it. What is by somebody else says how it was. */
const entry = l => { const { sign: s, words, at, by, been, up, down, more, says, id, lost, ...e } = l; return { ...e, kind: `sign.${s}`, tip: words }; };
/** `[id, mark]` each, null for one that is taken away; each step can be taken back. */
function change(list) {
  list = list.map(([id, m]) => {
    if (!theirs(id) && !foreign(id)) return [id, m && entry(m)]; const o = net.find(id.replace('@', '')), was = all()[id]?.was || { kind: o.kind, ...stands(o), grid: o.grid };
    return [id.replace('@', ''), !!m && { ...stands(m), was }];
  });
  const step = list.map(([id, e]) => [id, all()[id] ?? null, e]); past.push(step); ahead.length = 0; lay(step, 2);
}
function lay(step, i) { set(step.map(s => ['places', s[0], s[i]])); if (theirs(sel) && own_(sel.slice(1))) sel = sel.slice(1); else if (sel !== NEW && !mark(sel)) sel = net.find(sel) ? '@' + sel : ''; land.redraw(); update(); }
function back(from, to, i) {
  let s; do s = from.pop(); while (s && !s.every(o => still(all()[o[0]] || null, o[3 - i] || null)));
  if (!s) return update(); to.push(s); if (sel !== NEW) fresh = null; if (!sel) sel = s[0][0]; lay(s, i); const l = mark(sel); if (l) seek(l);
}
function choose(id) {
  sel = id; bare = false; large = ''; net.plain(); if (id !== NEW) { fresh = null; called = false; } tool.free = !!id;
  if (!id) { const at = land.where(); land.nearer(at, 1); return left(); }
  const l = mark(id); if (l.chart !== here()) land.see(land.all().chart.get(l.chart)); aim(l); land.redraw(); update();
}
/** Into the middle of what the window beside it leaves free, near enough to know the spot again. */
function aim(l) { const k = land.where().k, by = Math.max(1, 1.2 / k); land.nearer({ x: l.x + (S.tall ? 0 : 200 / (k * by)), y: l.y + (S.tall ? land.size()[1] * .2 / (k * by) : 0) }, by); }
const here = () => land.all().charts[land.where().chart].id;
function out(id) { if (id !== NEW) change([[id, null]]); choose(''); }

/** From the map: a mark by its number, or `{chart, x, y}` where he wants a new one. */
/** `key`: he has called it with the key in the game: the mark is his as soon as he stands there, and leaving keeps it as it is. */
let called = false;
export const open = (to, key = false) => { come = to; called = key; };
export function begin() { of = whose(); [past, ahead] = before(of); sel = ''; fresh = held = null; bare = false; large = ''; }
export function draw(r) {
  root = r; root.classList.add('map', 'own'); draw.was = {};
  root.innerHTML = '<div class="land"></div><div class="lay"></div><div class="hud"><div class="mt"></div><div class="stc"></div></div>';
  land.into($('.land', root)); land.hold(tool); update();
}
export function gone() { tool.free = false; land.hold(null); root = null; sel = ''; come = null; }

const part = (name, html) => { const e = $(name, root); if (draw.was[name] !== html) e.innerHTML = draw.was[name] = html; return e; };
const drawn = (n, size, wide) => sign(`<path d="${SIGNS[n].d}"/>`, size, wide);
export function update() {
  net.looks(net.online().ours ? 'marks' : ''); if (!root || !there() || !fits()) return; hear(); if (!land.all()?.area || !read()) return; root.classList.add('ready');
  if (come) { const c = come; if (c.chart) { come = null; return begun(c.chart, c.x, c.y); } const id = mark(c) ? c : !own_(c) && net.find(c) && `@${c}`; if (id) { come = null; return choose(id); } if (net.online().looks && !net.list('marks').length) return; come = null; return left(); }
  if (sel && !mark(sel)) { sel = ''; fresh = null; tool.free = false; return left(); }
  part('.mt', `<button class="ic" data-act="leave" title="返回" aria-label="返回">${sign(I.back, 28, 3)}</button><h1>${sel === NEW ? '放标记' : fresh ? '改标记' : '标记'}</h1>${past.length ? `<span class="by0"><button class="ic" data-act="undo" title="撤回" aria-label="撤回">${sign(UNDO, 25)}</button></span>` : ''}`);
  root.classList.toggle('whole', !!large); part('.lay', large && `<div class="full" data-act="small" style="background-image:url('${large}')"></div>`); says();
}
/** A new one here, or the one that is not put down yet somewhere else. */
function begun(chart, x, y) { const was = sel === NEW ? fresh : { sign: NAMES[0], words: '', ...last }; fresh = { ...was, chart, x: Math.round(x * 10) / 10, y: Math.round(y * 10) / 10 }; if (sel === NEW) { aim(fresh); land.redraw(); update(); } else choose(NEW); }
const stands = l => ({ chart: l.chart, x: l.x, y: l.y, ...l.z != null && { z: l.z } });
const BACK = '<button class="qt" data-act="hide">收回</button>';
/** What he can do with it as a whole: his own is shared as it is, what he has changed of another's as a proposal. */
const shares = () => foreign(sel) ? { back: BACK, give: '<button class="go" data-act="share">分享</button>' }[net.gives(changes())] || '' : { back: BACK, give: round('share', I.share, '分享') }[net.gives(`mark/${sel}`)] || '';
const changes = () => ['at', 'kind', 'gone'].map(w => `change/${w}/${sel}`).find(net.lies) || `change/${sel}`;
function says() {
  const l = one(), e = $('.stc', root); if (!l || held) return part('.stc', '');
  if (!$('.top', e)) { e.innerHTML = '<div class="top"></div><div class="bd"></div>'; draw.was['.stc'] = null; e.top = null; }
  const top = html => { const t = $('.top', e); if (e.top !== html) { t.innerHTML = e.top = html; for (const b of $$('.kds button', t)) pale(b, $('img', b)?.getAttribute('src')); } }, his = !theirs(sel) && !foreign(sel);
  if (fresh) return writes(l, top, $('.bd', e));
  const of = theirs(sel) ? sel.slice(1) : net.known(sel), src = theirs(sel) ? l.photo && net.photo(l.id) : foreign(sel) ? '' : net.beside(l.photo), view = src ? `<div class="pcv" style="background-image:url('${src}')"></div>` : '';
  net.lay($('.bd', e), hides(l) ? '' : net.board({ of, to: theirs(sel) ? sel.slice(1) : sel, kind: `sign.${l.sign}`, ...stands(l), loud: of[0] !== '@' && (!his || net.out(`mark/${sel}`)) }), sel);
  if (!his) {
    const v = net.voice(l.id), by = esc(['大家的标记', l.by, foreign(sel) && net.stands(changes())].filter(Boolean).join(' · '));
    if (hides(l)) return top('<p><button class="hid" data-act="bare">含剧透，点开看</button></p>');
    return top(`${view}<div class="who"><small>${by}</small>${theirs(sel) && !net.lies(l.mine) ? net.flag(l) : ''}</div><p>${esc(l.words)}${net.times(l) && `<small class="num">${net.times(l)}</small>`}</p>${foreign(sel) ? `<div class="bt"><button class="qt" data-act="as_was">恢复原样</button>${shares()}</div>` : net.lies(l.mine) ? `<div class="bt">${BACK}</div>` : !l.been ? '' : `<div class="bt">${round('vote', net.UP, '有用', `data-up="1" aria-pressed="${v.up === true}"`, v.up === true ? 'lit0' : '')}${round('vote', `<g transform="rotate(180 12 12)">${net.UP}</g>`, '没用', `data-up="0" aria-pressed="${v.up === false}"`, v.up === false ? 'lit0' : '')}</div>`}`);
  }
  const at = net.stands(`mark/${sel}`), can = shares();
  // Whether it gives something away only others have to know, so it stands with the button that shows it to them.
  top(`${view}${at ? `<small>${esc(at)}</small>` : ''}<p>${esc(l.words)}</p><div class="bt">${round('edit', I.pen, '编辑')}${can}${round('out', I.bin, '删除')}${can ? `<button class="swt ${l.spoils ? 'on' : ''}" data-act="spoils" role="checkbox" aria-checked="${!!l.spoils}"><i>${sign(I.tick, 22, 3.6)}</i>含剧透</button>` : ''}</div>`);
}
/** All kinds of this map, those that he collects first. */
function kinds() { const of = new Map(land.all().kinds.map(k => [k.id, k])), l = there().choice.groups.flatMap(g => g.kinds).filter(k => of.has(k.id)); return [...l.filter(k => k.on), ...l.filter(k => !k.on)].map(k => ({ ...k, i: of.get(k.id).i })); }
/** What it is, a sign or what the map lacks, one among the others; and the field. One that lies there stays a sign. */
function writes(l, top, bd) {
  const e = $('.kds', root), far = e?.scrollTop || 0, cell = (by, on, name, image) => `<button data-act="pick" ${by} class="${on ? 'on' : ''}" aria-pressed="${on}" title="${esc(name)}"><i>${image}</i><span>${esc(name)}</span></button>`, fits = l.item || l.sign;
  top(`<div class="kds">${NAMES.map(n => cell(`data-sign="${n}"`, n === fits, SIGNS[n].name, sign(`<path d="${SIGNS[n].d}"/>`, 27, 2.4))).join('')}${sel !== NEW ? '' : kinds().map(k => cell(`data-id="${esc(k.id)}"`, k.id === fits, k.name, k.image ? `<img src="shelf/${encodeURI(k.image)}" alt="" loading="lazy">` : `<u class="ini">${esc([...k.name][0])}</u>`)).join('')}</div>`); $('.kds', root).scrollTop = far;
  net.lay(bd, net.writing({ act: 'put', word: sel === NEW ? '放标记' : '保存', most: MOST, text: l.words, loud: sel === NEW && net.talks(), src: net.beside(l.photo), ...l.item ? { hint: '怎么拿到它', says: GETS } : { hint: SIGNS[l.sign].says[0], says: SIGNS[l.sign].says } }), `+${sel}`);
}

/* ---- on the ground ---- */
const made = new Map();
/** Drawn once: many hundred of them are laid down at every frame. */
function picture(key, size, f) {
  const k = Math.min(3, (devicePixelRatio || 1) * (Number($('#win').style.zoom) || 1)), n = `${key} ${size} ${k}`; let c = made.get(n);
  if (!c) { c = document.createElement('canvas'); c.width = c.height = Math.ceil(size * k); const g = c.getContext('2d'); g.scale(k, k); f(g, size / 2); made.set(n, c); }
  return c;
}
const disc = (n, r, color) => picture(`${n} ${color}`, r * 2 + 12, (g, m) => {
  g.beginPath(); g.arc(m, m, r, 0, TAU); g.shadowColor = 'rgba(0,0,0,.6)'; g.shadowBlur = 6; g.fillStyle = color; g.fill(); g.shadowBlur = 0; if (!SIGNS[n]) return;
  const k = r * 1.32 / 24; g.translate(m - 12 * k, m - 12 * k); g.scale(k, k); g.lineWidth = 2.8; g.lineCap = g.lineJoin = 'round'; g.strokeStyle = '#14162c'; g.stroke(new Path2D(SIGNS[n].d));
});
/** All marks of a chart as the map shows them: his own, those of others as he has them, and theirs. */
function on(c) { const l = marks().filter(([id, o]) => o.chart === c && mark(id)), m = all(); for (const o of net.on(c)) if (m[o.id] === undefined) l.push(['@' + o.id, look(o)]); return l; }
/** Away from this page: where those of a chart lie; and of one what it is called, what its maker says and shows, and where what is said to it belongs. One
    that gives something away is none of them. */
export const around = c => on(c).filter(([, l]) => !hides(l)).map(([id, l]) => ({ id, ...stands(l) }));
export function told(id) {
  const l = mark(id); if (!l || hides(l)) return null; const far = theirs(id), his = !far && !foreign(id), of = far ? id.slice(1) : net.known(id);
  return { name: SIGNS[l.sign]?.name || '标记', words: l.words, by: his ? '' : l.by || '玩家', src: far ? l.photo && net.photo(l.id) : foreign(id) ? '' : net.beside(l.photo), at: { of, to: far ? id.slice(1) : id, kind: `sign.${l.sign}`, ...stands(l), loud: of[0] !== '@' && (!his || net.out(`mark/${id}`)) } };
}
/** Only those that somebody cannot find, if he wants that. */
let some = null; export const only = s => { some = s; };
/** On the map: small, one for each spot that has room, and the rest as dots. From `afar`, where only numbers stand, they would lie over those. */
let seen = [];
export function quiet({ g, put, w, h, k, chart, afar }) {
  if (afar) return seen = [];
  const c = land.all().charts[chart].id, taken = new Set(), out = [], near = 34; seen = []; g.fillStyle = '#fff'; g.globalAlpha = .75; g.beginPath();
  for (const [id, o] of on(c).sort((a, b) => (b[1].at || 0) - (a[1].at || 0))) {
    if (id === sel || held?.id === id || some && !some.has(id.replace('@', ''))) continue;
    const [x, y] = put(o.x, o.y); if (x < -9 || y < -9 || x > w + 9 || y > h + 9) continue;
    // By where it is on the ground, so that nothing changes while the map is moved.
    const i = Math.floor(o.x * k / near), j = Math.floor(o.y * k / near); let free = true; for (let a = -1; a < 2; a++) for (let b = -1; b < 2; b++) if (taken.has(`${i + a} ${j + b}`)) free = false;
    seen.push([id, x, y]); if (!free) { g.moveTo(x + 2, y); g.arc(x, y, 2, 0, TAU); continue; }
    taken.add(`${i} ${j}`); out.push([{ sign: id }, x, y, o]);
  }
  g.fill(); g.globalAlpha = .92; for (const [, x, y, o] of out) { const s = 9 * 2 + 12; g.drawImage(disc(o.sign, 9, '#fff'), x - s / 2, y - s / 2, s, s); } g.globalAlpha = 1;
  return out;
}
/** What somebody cannot find has a question at it. */
export function sought({ g, put, w, h, chart, accent, font, afar }) {
  const l = net.sought(); if (!l.size || afar) return; const a = land.all(), c = a.charts[chart].id;
  g.font = `900 13px ${font}`; g.textAlign = 'center'; g.textBaseline = 'middle';
  for (const id of l.keys()) {
    const p = a.place.get(id), o = !p || p.cut ? net.find(id) : null; if (p && !p.cut ? !p.on.includes(chart) || land.got(p.i) : o?.chart !== c) continue;
    const [u, v] = put((p || o).x, (p || o).y), x = u + 13, y = v - 13; if (x < -9 || y < -9 || x > w + 9 || y > h + 9) continue;
    g.beginPath(); g.arc(x, y, 9, 0, TAU); g.fillStyle = accent; g.fill(); g.fillStyle = '#14162c'; g.fillText('?', x, y + .5);
  }
}
const tool = {
  free: false, calm: true,
  draw({ g, X, Y, accent, icon }) {
    const now = held?.at, l = one(); if (!l) return; const r = now ? 22 : 34, s = r * 2 + 12, o = now ? { ...l, ...now } : l; if (o.chart !== here()) return;
    g.drawImage(disc(l.item ? '' : l.sign, r, accent), X(o.x) - s / 2, Y(o.y) - s / 2, s, s); if (l.item) { const k = kinds().find(k => k.id === l.item), n = r * 1.5; if (k) g.drawImage(icon(k.i, Math.round(n)), X(o.x) - n / 2, Y(o.y) - n / 2, n, n); }
  },
  grab(at, finger) { if (near(at, finger) !== sel) return false; held = { id: sel, from: at, finger }; return true; },
  pull(at) {
    const h = held; if (!h) return; const by = [at[0] - h.from[0], at[1] - h.from[1]]; if (!h.at && Math.hypot(...by) < (h.finger ? 10 : 4)) return;
    const start = !h.at, l = one(), k = land.where().k; h.at = { x: Math.round((l.x + by[0] / k) * 10) / 10, y: Math.round((l.y + by[1] / k) * 10) / 10 }; land.redraw(); if (start) update();
  },
  let() {
    const h = held; held = null; if (!h?.at) return; const was = one(), l = { ...was, ...h.at }; if (Math.hypot(l.x - was.x, l.y - was.y) > SAME) delete l.z;
    if (fresh) { fresh = l; land.redraw(); update(); } else change([[h.id, l]]); aim(l);
  },
  drop() { held = null; land.redraw(); update(); },
  touch(at) {
    const id = near(at, true); if (id === sel) return; if (id) return choose(id); if (sel !== NEW) return choose('');
    begun(here(), ...land.spot(...at));
  },
  over: at => !at ? '' : near(at) ? 'grab' : sel === NEW ? 'copy' : '',
  away() {},
};
function near([x, y], finger) {
  const l = one(); if (l) { const [a, b] = land.put(l.x, l.y); if (Math.hypot(a - x, b - y) < 38) return sel; }
  let best = '', d = NEAR * (finger ? 1.4 : 1); for (const [id, a, b] of seen) { const n = Math.hypot(a - x, b - y); if (n < d) [best, d] = [id, n]; } return sel === NEW ? '' : best;
}

/* ---- the player ---- */
export function shut() { if (large) { large = ''; update(); } else if (fresh && sel !== NEW) { stop(); } else if (sel === NEW && called && fresh) DO.put({ quiet: true }, null, () => {}); else if (sel) choose(''); else return false; return true; }
export function key(e) {
  if (large) return;
  if (e.target.matches?.('.wr input')) { if (e.key === 'Enter' && !e.isComposing) $('.snd', root).click(); return; }
  if (e.ctrlKey && /^[zy]$/i.test(e.key)) { e.preventDefault(); return e.key.toLowerCase() === 'y' || e.shiftKey ? back(ahead, past, 2) : back(past, ahead, 1); }
  if (sel && !theirs(sel) && (e.key === 'Delete' || e.key === 'Backspace')) return out(sel);
  if (sel === NEW && e.key === 'Enter' && e.target.tagName !== 'BUTTON') return $('.snd', root).click();
  if (e.key === '+' || e.key === '=') land.zoom(1.5); else if (e.key === '-') land.zoom(1 / 1.5);
}
export function input(e) { if (fresh && e.target.matches('.wr input')) fresh.words = e.target.value; }
/** What he was changing stays as it was. */
function stop() { fresh = null; net.plain(); land.redraw(); update(); }
export const DO = {
  ...net.BOARD,
  undo: () => back(past, ahead, 1), out: () => out(sel),
  share: (d, e, go) => { net.give(foreign(sel) ? `change/${sel}` : `mark/${sel}`, go, foreign(sel) ? '这处改动' : undefined); update(); },
  hide: () => { net.leave(theirs(sel) ? mark(sel).mine : foreign(sel) ? `change/${sel}` : `mark/${sel}`); update(); },
  as_was: () => { const id = sel; if (net.lies(changes())) net.leave(`change/${sel}`); past.push([[id, all()[id], null]]); ahead.length = 0; lay(past[past.length - 1], 2); if (!sel) left(); },
  /** Another sign, or kind; what he has written stays. */
  pick: d => { const { sign: s, item, ...l } = fresh; fresh = { ...l, sign: d.sign || s || NAMES[0], ...d.id && { item: d.id } }; land.redraw(); update(); },
  edit: () => { fresh = { ...mark(sel) }; net.plain(); update(); },
  spoils: () => { const l = mark(sel); change([[sel, { ...l, spoils: l.spoils ? undefined : true }]]); },
  vote: d => { net.judge(sel.slice(1), d.up === '1'); update(); }, bare: () => { bare = true; update(); },
  large: d => { large = net.photo(d.id); update(); }, small: () => { large = ''; update(); },
  bad: (d, e, go) => net.DO.bad(d, '这个标记', go),
  unframe: () => { fresh.photo = undefined; update(); },
  /** It stays before him; what is to be collected is a place from now on, and shown as one. Whom it is for he has said. */
  put: (d, e, go) => {
    const words = fresh.words.replace(/\s+/g, ' ').trim(), id = sel === NEW ? another() : sel, photo = net.keep(id, 1)?.[0] || fresh.photo, { item: kind, ...l } = { ...fresh, words, photo }, loud = sel === NEW && !d.quiet && net.aloud(); called = false; if (sel === NEW) net.rest({ to: id, kind: kind || l.sign, chart: l.chart, x: l.x, y: l.y }); fresh = null; net.plain();
    if (sel !== NEW) { l.words = l.words || SIGNS[l.sign].says[0]; if (JSON.stringify(l) !== JSON.stringify(mark(sel))) change([[sel, l]]); else update(); return; }
    last = kind ? { sign: l.sign, item: kind } : { sign: l.sign }; l.made = Date.now(); l.words = l.words || (kind ? '' : SIGNS[l.sign].says[0]);
    if (kind) { const at = { kind, chart: l.chart, x: l.x, y: l.y }; set([['places', id, { ...at, made: l.made, ...words && { tip: words }, ...photo && { photo } }]]); land.alter([[id, { ...at, name: '', tip: words }]]); sel = ''; tool.free = false; left(id); } else { sel = id; change([[id, l]]); }
    if (loud && (!kind || !/^[0-9a-f]{16}$/.test(kind))) net.give(`mark/${id}`, go, kind ? '这个收集物' : undefined);
  },
};

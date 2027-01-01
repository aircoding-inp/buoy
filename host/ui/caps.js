// The record of what he has collected, as a collection of bottle caps: one for each kind and each area, whose edge fills as he gets on, and which is gold
// once he has all of it. The largest one is the one he looks at, at first that of the whole game. Beside them lies what was collected when.
import { $, $$, I, M, S, art, called, esc, game, oneof, round, sign, tell } from './base.js';
import { holder, land, there } from './land.js';
import { image, pale, regions, seeks, shows, update, walked } from './city.js';
import { who } from './people.js';

/** `sel`: '' for all, a kind by `k` and its id, an area by `a` and its number; `by`: which caps lie there, or `log` for what was collected when; `log`: the day of it that is read. */
let sel = '', by = 'kinds', log = null;
export const begin = () => { sel = ''; log = null; if (by === 'log') by = 'kinds'; };
/** False: nothing to shut here. */
export const shut = () => { if (!sel) return false; sel = ''; return true; };
const plain = t => t.replace(/·/g, ' ');

/* ---- a cap ---- */
/** As many as the cap of a bottle has. */
const TEETH = 21, TAU = Math.PI * 2;
/** Drawn once in the colours of the game: of plain metal, only its edge in colour, and of gold. */
let made = '';
function metal(root) {
  const s = getComputedStyle($('#win')), v = n => s.getPropertyValue(`--${n}`).trim(), key = ['pa', 'pb', 'mid', 'in', 'deep', 'go'].map(v).join(); if (made === key && root.style.getPropertyValue('--c0')) return; made = key;
  const rgb = (n, a = 1) => `rgb(${v(n)} / ${a})`, tones = [[['#fff', '#eef2f7', '#cfd8e3'], ['#fff', rgb('pa')], 'rgb(96 112 134 / .42)'], [[rgb('mid'), rgb('mid'), rgb('in')], null, rgb('deep', .55)], [['#fff3c4', v('go'), '#c98a12'], ['#fffdf4', '#ffeaa6'], 'rgb(140 84 0 / .5)']];
  tones.forEach(([rim, face, line], n) => {
    const e = document.createElement('canvas'), t = e.getContext('2d'), R = 210; e.width = e.height = 480; t.translate(240, 236);
    t.beginPath(); for (let i = 0; i <= TEETH * 16; i++) { const a = i / (TEETH * 16) * TAU, r = R * (.935 + .065 * Math.abs(Math.sin(a * TEETH / 2))); t.lineTo(Math.cos(a) * r, Math.sin(a) * r); } t.closePath();
    const g = t.createLinearGradient(-R * .6, -R, R * .6, R); rim.forEach((c, i) => g.addColorStop(i / 2, c)); if (face) { t.shadowColor = rgb('deep', .42); t.shadowBlur = 20; t.shadowOffsetY = 11; } t.fillStyle = g; t.fill(); t.shadowColor = 'transparent';
    // The folds between its teeth, each with its light beside it.
    t.lineCap = 'round'; for (let i = 0; i < TEETH; i++) for (const [by, c, w] of [[0, line, 7], [.045, 'rgb(255 255 255 / .6)', 5]]) { const a = i / TEETH * TAU + by; t.beginPath(); t.moveTo(Math.cos(a) * R * .83, Math.sin(a) * R * .83); t.lineTo(Math.cos(a) * R * .925, Math.sin(a) * R * .925); t.lineWidth = w; t.strokeStyle = c; t.stroke(); }
    t.beginPath(); t.arc(0, 0, R * .775, 0, TAU);
    if (face) { const f = t.createLinearGradient(0, -R * .8, 0, R * .8); face.forEach((c, i) => f.addColorStop(i, c)); t.fillStyle = f; t.fill(); t.lineWidth = 6; const l = t.createLinearGradient(0, -R * .8, 0, R * .8); l.addColorStop(0, line); l.addColorStop(1, 'rgb(255 255 255 / .9)'); t.strokeStyle = l; t.stroke(); }
    else { t.globalCompositeOperation = 'destination-out'; t.fill(); }
    root.style.setProperty(`--c${n}`, `url(${e.toDataURL()})`);
  });
}
/** `n`: collected, and all; `face`: what is on it. */
const cap = ([got, all], face) => `<i class="cp ${all && got >= all ? 'full' : got ? '' : 'bare'}" style="--p:${all ? (got / all).toFixed(4) : 0}turn"><u></u>${face}</i>`;
const part = ([got, all]) => { const p = all ? got / all * 100 : 0; return `${!p || p >= 10 || p === Math.floor(p) ? Math.floor(p) : Math.max(.1, Math.floor(p * 10) / 10)}%`; };
const poster = () => { const a = art(S.game); return a ? `<s style="background-image:${esc(a.url)};background-size:${(230 * a.wide).toFixed(1)}% 230%;background-position:${at(a.x, 2.3 * a.wide)} ${at(a.y, 2.3, .4)}"></s>` : `<s>${image('', called(game().name)[1] || game().name)}</s>`; };
/** So that this part of a picture, `k` times as large as the cap, lies in its middle. */
const at = (x, k, to = .5) => `${Math.max(0, Math.min(1, (x * k - to) / Math.max(.01, k - 1))) * 100}%`;

/* ---- what is counted ---- */
/** What grows again is never complete; a kind that most do not want counts once he wants it. */
const counts = (k, on) => !k.again && (!k.aside || on[k.i]);
const sum = (l, all = land.all()) => l.reduce((n, c, i) => counts(all.kinds[i], all.want.any) ? [n[0] + c[0], n[1] + c[1]] : n, [0, 0]);
const whole = () => sum(land.tally(null));
function kinds() { const all = land.all(), l = land.tally(null), of = new Map(all.kinds.map(k => [k.id, k])); return there().choice.groups.map(g => ({ name: g.name, l: g.kinds.map(k => ({ id: `k${k.id}`, name: k.name, image: k.image, of: of.get(k.id) })).filter(k => k.of && counts(k.of, all.want.any) && l[k.of.i][1]).map(k => ({ ...k, n: l[k.of.i] })) })).filter(g => g.l.length); }
function areas() { const all = land.all(), l = all.worlds.map(w => ({ name: w.name || (w.top !== null ? plain(all.areas[w.top].name) : ''), l: regions(w.i).map(a => ({ id: `a${a}`, name: plain(all.areas[a].name), a, n: sum(land.tally(a)) })).filter(a => a.n[1]) })).filter(g => g.l.length); return l.length > 1 ? l : l.map(g => ({ ...g, name: '' })); }
/** All that he has collected, the newest first; of the one cap only, if he looks at one. */
function gained() {
  const all = land.all(), own = sel[0] === 'a' ? new Set(land.under(+sel.slice(1))) : null;
  return (there().choice.recent || []).map(r => ({ at: r.at, p: all.place.get(r.id) })).filter(({ p }) => p && !p.cut && (!own || own.has(p.area)) && (sel[0] !== 'k' || all.kinds[p.kind].id === sel.slice(1)));
}
const midnight = t => { const d = new Date(t); d.setHours(0, 0, 0, 0); return d.getTime(); };
const day = t => { if (!t) return '更早'; const n = Math.round((midnight(Date.now()) - t) / 864e5), d = new Date(t); return n < 1 ? '今天' : n < 2 ? '昨天' : `${n < 300 ? '' : `${d.getFullYear()} 年 `}${d.getMonth() + 1} 月 ${d.getDate()} 日`; };
const clock = t => { const d = new Date(t); return `${d.getHours()}:${String(d.getMinutes()).padStart(2, '0')}`; };
function days() { const l = new Map(); for (const g of gained()) { const d = g.at ? midnight(g.at) : 0; if (!l.has(d)) l.set(d, []); l.get(d).push(g); } return [...l].sort((a, b) => b[0] - a[0]); }

/* ---- the page ---- */
const face = (o, size = 120) => o.a === undefined ? image(o.image, o.name) : `<canvas width="${size}" height="${size}" data-of="${o.a}"></canvas>`;
/** An area as the map shows it, drawn once it is seen. */
let eyes = null;
function faces(box) {
  eyes?.disconnect(); eyes = new IntersectionObserver(l => { for (const { target: e, isIntersecting } of l) if (isIntersecting) { eyes.unobserve(e); ground(e, +e.dataset.of); } });
  for (const e of $$('canvas', box)) if (e.closest('.bigc')) ground(e, +e.dataset.of); else eyes.observe(e);
  for (const e of $$('.cp', box)) { const i = $('img', e); if (i) pale(e, i.getAttribute('src')); }
}
function ground(e, a) {
  const all = land.all(), own = new Set(land.under(a)), n = new Map(); for (const p of all.places) if (own.has(p.area) && !p.cut) { const c = all.worlds[all.charts[p.on[0]].in].main.i; if (!n.has(c)) n.set(c, []); n.get(c).push(p); }
  const [c, l] = [...n].sort((a, b) => b[1].length - a[1].length)[0] || []; if (!l) return; const [x0, x1, y0, y1] = land.around(l), r = Math.max(30, x1 - x0, y1 - y0) * .5, x = (x0 + x1) / 2, y = (y0 + y1) / 2; land.plate(e, c, [x - r, x + r, y - r, y + r], false, true);
}
/** The one he looks at, and where the rest of it is. */
function large(all) {
  const o = all.find(o => o.id === sel); if (sel && !o) sel = '';
  const n = o ? o.n : whole(), a = land.all(), left = n[1] - n[0], l = gained(), today = l.filter(g => g.at >= midnight(Date.now()) && counts(a.kinds[g.p.kind], a.want.any)).length, last = l.find(g => g.at);
  let rest = [];
  if (!o) rest = all.filter(o => o.n[1] > o.n[0] && o.n[0] >= o.n[1] * .8).sort((a, b) => a.n[1] - a.n[0] - b.n[1] + b.n[0]).slice(0, 3).map(o => `<button data-act="cap" data-id="${esc(o.id)}">${o.a === undefined ? `<i>${image(o.image, o.name)}</i>` : ''}${esc(o.name)}<b class="num">差 ${o.n[1] - o.n[0]}</b></button>`);
  else if (o.a === undefined) rest = a.worlds.flatMap(w => regions(w.i)).map(i => [i, land.tally(i)[o.of.i]]).map(([i, [got, n]]) => [i, n - got]).filter(r => r[1]).sort((a, b) => b[1] - a[1]).slice(0, 6).map(([i, n]) => `<button data-act="rest" data-to="${i}" data-id="${esc(o.of.id)}">${esc(plain(a.areas[i].name))}<b class="num">${n}</b></button>`);
  else rest = there().choice.groups.flatMap(g => g.kinds).map(k => [k, a.kinds.find(q => q.id === k.id)]).filter(([, q]) => q && counts(q, a.want.any)).map(([k, q]) => [k, land.tally(o.a)[q.i]]).map(([k, [got, n]]) => [k, n - got]).filter(r => r[1]).sort((a, b) => a[1] - b[1]).slice(0, 6).map(([k, n]) => `<button data-act="rest" data-to="${o.a}" data-id="${esc(k.id)}"><i>${image(k.image, k.name)}</i>${esc(k.name)}<b class="num">${n}</b></button>`);
  const own = !o && who(), head = !o ? '差一点就集齐' : left ? `还差 ${left}` : '';
  return `<div class="bigc" data-key="${sel}">${cap(n, o ? face(o, 400) : poster())}</div><h2 class="${o && o.name.length > 8 ? 'long' : ''}">${o ? esc(o.name) : part(n)}</h2><p class="num"><b>${n[0]}</b> / ${n[1]}${o && last ? `<span>最近 ${esc(day(midnight(last.at)))} ${clock(last.at)}</span>` : !o && today ? `<span>今天 +${today}</span>` : ''}</p>${own ? `<button class="acc0" data-act="people" title="换账号看">${esc(own.name)}</button>` : ''}${rest.length ? `<h3>${head}</h3><div class="rst">${rest.join('')}</div>` : ''}`;
}
/** What he has collected when: the days at one side, and all of the one that he reads. */
function book() {
  const l = days(), at = l.find(d => d[0] === log) || l[0], all = land.all(), most = Math.max(1, ...l.map(d => d[1].length)), src = new Map(there().choice.groups.flatMap(g => g.kinds).map(k => [k.id, k.image]));
  return `<div class="lg0">${!at ? '<p class="non">还没有收集过</p>'
    : `<div class="days">${l.map(([t, g]) => `<button data-act="day" data-to="${t}" class="${t === at[0] ? 'on' : ''}" aria-pressed="${t === at[0]}"><b>${day(t)}</b><span class="num">${g.length}</span><i style="width:${(g.length / most * 100).toFixed(1)}%"></i></button>`).join('')}</div>`
    + `<div class="ents"><div class="hed"><b>${day(at[0])}</b><span class="num">${at[1].length} 个${at[0] ? `　${clock(at[1][at[1].length - 1].at)} – ${clock(at[1][0].at)}` : ''}</span>${round('walked', I.land, '在地图上看', `data-to="${at[0]}"`)}</div>${at[1].map(({ at, p }) => { const k = all.kinds[p.kind]; return `<button data-act="visit" data-id="${esc(p.id)}"><i>${image(src.get(k.id), k.name)}</i><span><b>${esc(p.name || k.name)}</b><small>${esc([p.at || plain(all.areas[p.area]?.name || ''), all.charts[p.on[0]].floor].filter(Boolean).join(' '))}</small></span>${at ? `<time class="num">${clock(at)}</time>` : ''}</button>`; }).join('')}</div>`}</div>`;
}
/** The badge that it opens from: the cap of the whole game. */
export function badge(root, on) {
  const e = $('.bdg', root), n = whole(), html = `<button data-act="caps" title="收集册" aria-label="收集册，已收集 ${n[0]} / ${n[1]}">${cap(n, poster())}<b class="num">${part(n)}</b><span>已收集</span></button>`; metal(root); e.classList.toggle('off', !on); if (e.was !== html) e.innerHTML = e.was = html;
}
export function lay(root, on) {
  const e = $('.cpg', root); if (!on) { if (e.was) { e.innerHTML = e.was = ''; eyes?.disconnect(); } return; }
  const ks = kinds(), as = areas(), now = by !== 'areas' || !as.length ? ks : as, all = now.flatMap(g => g.l), full = all.filter(o => o.n[0] >= o.n[1]).length, put = (n, html) => { const b = $(n, e), far = [...$$('.wll0,.days,.ents', b)].map(x => x.scrollTop); if (b.was === html) return; const day = b.day; b.innerHTML = b.was = html; b.day = log; $$('.wll0,.days,.ents', b).forEach((x, i) => { x.scrollTop = x.className === 'ents' && day !== log ? 0 : far[i] || 0; }); faces(b); };
  if (!e.was) { e.was = 'on'; e.innerHTML = '<div class="one0"></div><div class="try0"></div>'; }
  put('.one0', large(all.some(o => o.id === sel) ? all : sel ? [...ks, ...as].flatMap(g => g.l) : all));
  put('.try0', `<header>${oneof('caps_by', [['kinds', '种类'], ...as.length ? [['areas', '地区']] : [], ['log', '记录']], by)}<span class="num">${by === 'log' ? `<button class="sg_w" data-act="import">导入进度</button>${there().choice.export ? '<button class="sg_w" data-act="export">导出进度</button>' : ''}` : `集齐 <b>${full}</b> / ${all.length}`}</span></header>${by === 'log' ? book() : `<div class="wll0">${now.map(g => `${now.length > 1 && g.name ? `<h3>${esc(g.name)}</h3>` : ''}<div>${g.l.map(o => `<button data-act="cap" data-id="${esc(o.id)}" class="${o.id === sel ? 'on' : ''}" aria-pressed="${o.id === sel}" title="${esc(o.name)}">${cap(o.n, face(o))}<span>${esc(o.name)}</span><small class="num">${o.n[0]} / ${o.n[1]}</small></button>`).join('')}</div>`).join('')}</div>`}`);
}
/** What his record is called as a file: the game, whose it is, when, and how far it is. Only plain letters, for any system and any way to send it. */
function called_(t = new Date()) {
  const a = who(), two = n => String(n).padStart(2, '0'), own = a && (/^[\w -]{1,24}$/.test(a.name) ? a.name.trim().replace(/ +/g, '_') : `account${a.id.replace(/\D/g, '')}`), [got, n] = whole();
  return ['Buoy', S.game, own, `${t.getFullYear()}${two(t.getMonth() + 1)}${two(t.getDate())}`, two(t.getHours()) + two(t.getMinutes()), `${got}of${n}`].filter(Boolean).join('-');
}
export const DO = {
  import: () => tell({ do: 'import', plugin: holder().id }),
  export: () => { const p = there(); tell({ do: 'export', plugin: p.id, file: p.choice.export, name: called_() }); },
  cap: d => { sel = sel === d.id ? '' : d.id; if (sel && by !== (sel[0] === 'k' ? 'kinds' : 'areas')) by = sel[0] === 'k' ? 'kinds' : 'areas'; update(); },
  /** What he has collected of the cap he looks at, if he looks at one. */
  caps_by: d => { by = d.to; if (by !== 'log') sel = ''; update(); },
  /** What is left of a kind in an area, on the map. */
  rest: d => { const k = land.all().kinds.find(k => k.id === d.id); seeks(k.name, +d.to); },
  day: d => { log = +d.to; update(); },
  visit: d => { shows(d.id); update(); },
  walked: d => { const l = days().find(o => o[0] === +d.to); if (l) walked(l[1].map(g => g.p.id), day(l[0])); },
};

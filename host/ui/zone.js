// What is said at the place where he is, all of it from the top: the map's own photo and tip first, then what players say, and below that
// where he writes himself, with the pictures that he makes with the key. On a PC the window lies on the game for it, small, at the right, and
// takes what he types; the key again or Escape takes it away. On a phone it fills the page.
import { $, I, M, S, esc, phone, sign, tell } from './base.js';
import { hear, land, there } from './land.js';
import * as net from './commons.js';
import * as mark from './mark.js';
import { his, read } from './own.js';
import { signed } from './sign.js';

/** Metres: what lies further from him than this is not where he is. */
const NEAR = 40;
/** A picture that he made so shortly before he came goes along without a press: he made it for this. */
const FRESH_MS = 600_000;
/** So long the map may take to be here after the key. */
const WAIT_MS = 8000;
const PLANE = '<path fill="currentColor" d="M3.500 11.200L20.500 3.500 15 20.500 11 13z"/>';

/** `of`: the place or mark, `sign`: whether it is a mark; `was`: the page that he left for it. */
let root = null, now = null, large = '', seen = new Set(), wait = null, far = 0, whole = () => {};
/** He needs the whole window for something: a name, before what he says is for all. */
export const onwhole = f => { whole = f; };
export const on = () => !!now;
/** The place, as the map has it now; nothing once it is gone. */
const place = () => now && (now.sign ? mark.told(now.of) : land.place(now.of));
export const fits = () => !!there() && !!place();

/* ---- which place ---- */
const apart = (a, b) => Math.hypot(a.x - b.x, a.y - b.y, a.z != null && b.z != null ? a.z - b.z : 0);
/** The one he is led to, if he is near it; else the nearest place or mark. `c`: the chart he is on, as the places count them; null: nothing is near. */
export function choose(led, places, marks, c, spot) {
  if (led && !led.cut && led.on.includes(c) && apart(led, spot) <= NEAR) return { of: led.id };
  const all = [...places.filter(p => !p.cut && p.on.includes(c)).map(p => ({ of: p.id, d: apart(p, spot) })), ...marks.map(m => ({ of: m.id, sign: true, d: apart(m, spot) }))];
  const o = all.filter(o => o.d <= NEAR).sort((x, y) => x.d - y.d)[0]; return o ? { of: o.of, ...o.sign && { sign: true } } : null;
}
/** undefined: the map is not here yet. */
function nearest(spot) {
  const a = hear() && read() && land.all(); if (!a?.area) return undefined; const c = a.chart.get(spot.chart);
  return c === undefined ? null : choose(a.led, a.places, mark.around(spot.chart), c, spot);
}
/** He has pressed the key in the game. `lay(on)`: the page goes there or comes back; `none()`: nothing is near him. */
export function call(spot, lay, none) {
  clearTimeout(wait?.t); wait = null;
  if (now) return leave(lay);
  const go = until => {
    const o = there() ? nearest(spot) : null;
    if (o === undefined && Date.now() < until) { wait = { t: setTimeout(() => go(until), 120) }; return; }
    if (!o) return none();
    const at = Date.now(); now = { ...o, was: S.view }; large = ''; far = 0;
    // What he has made just before is what he wants to show.
    seen = new Set(net.shots().map(s => s.file)); net.pick(net.shots().filter(s => s.file && at - s.at < FRESH_MS).slice(0, net.MOST_PICS).map(s => s.file));
    lay(true);
  };
  go(Date.now() + WAIT_MS);
}
export function leave(lay) { if (!now) return; const was = now.was; now = null; large = ''; root = null; net.pick([]); lay(false, was); }

/* ---- what is seen ---- */
const TONES = ['#2f7fd6', '#d2577a', '#2c9a83', '#8a63d2', '#c9762b', '#4b6cb7', '#3c9a4e'];
const head = (name, key) => `<i class="zh" style="background:${TONES[[...key].reduce((n, c) => (n * 31 + c.charCodeAt(0)) >>> 0, 7) % TONES.length]}">${esc([...name][0] || '')}</i>`;
const thumbs = l => l.length ? `<span class="zt">${l.map(p => `<button data-act="large" ${p.id ? `data-id="${p.id}"` : `data-src="${esc(p.src || '')}"`} aria-label="放大" ${p.src ? `style="background-image:url('${p.src}')"` : ''}></button>`).join('')}</span>` : '';
/** The map's own: what it shows of the place and says of it. */
function first(p) {
  if (now.sign) return p.words || p.src ? [{ head: head(p.by || '我', p.by || ''), by: p.by || net.online().name || '我', words: [p.words], pics: p.src ? [{ src: p.src }] : [] }] : [];
  const pics = [...p.real ? [{ src: p.photo }] : [], ...p.photos].filter(o => o.src).map(o => ({ src: `shelf/${encodeURI(o.src)}` })), words = [p.way, p.tip, p.told, ...p.photos.map(o => o.text)].filter(Boolean), code = p.code?.length ? p.code.join(' ') : '';
  return pics.length || words.length || code ? [{ head: `<i class="zh map">${sign(I.land, 17, 2.2)}</i>`, by: p.photos.find(o => o.by)?.by || net.source(), code, words, pics }] : [];
}
function list(p, at) {
  const heart = s => s.can ? `<button class="zg ${s.up ? 'on' : ''}" data-act="good" data-id="${s.id}" title="有用" aria-label="有用" aria-pressed="${!!s.up}">${sign(I.heart, 19, 2.2)}</button>` : '', gone = s => s.drop ? `<button class="zx" data-act="${s.drop}" data-id="${s.id}" title="删除" aria-label="删除">${sign(I.x, 13, 2.6)}</button>` : '';
  const row = s => `<article>${s.head || (s.mine ? '<i class="zh me">我</i>' : head(s.by, s.who || s.by))}<small>${esc(s.by)}${s.note ? `<em>${esc(s.note)}</em>` : ''}</small>${s.code ? `<b>${esc(s.code)}</b>` : ''}${(s.words || []).map(w => `<p>${esc(w)}</p>`).join('')}${thumbs(s.pics || [])}${heart(s)}${gone(s)}</article>`;
  return [...first(p), ...net.entries(at)].map(row).join('');
}
/** Three places for pictures: those that go along, and beside them how one is made. */
function writes(at) {
  const all = net.shots(), on_ = net.picked(), key = M.keys?.all.find(k => !k.plugin && k.id === 'shot')?.text, loud = at.loud && !net.online().game?.off;
  const slots = Array.from({ length: net.MOST_PICS }, (_, i) => { const s = all.find(s => s.file === on_[i]); return s ? `<button class="zs on" data-act="attach" data-file="${s.file}" style="background-image:url('shelf/${s.src}')" title="不附这张" aria-label="不附这张">${sign(I.x, 12, 3)}</button>` : '<i class="zs"></i>'; }).join('');
  const how = phone ? `每条最多附 ${net.MOST_PICS} 张` : key ? `按 <b>${esc(key)}</b> 截取当前画面<br>每条最多附 ${net.MOST_PICS} 张` : '';
  return `<div class="zp">${slots}<small>${how}</small></div><div class="zi"><input maxlength="${net.MOST}" aria-label="实景提示" spellcheck="false" autocomplete="off">${loud ? net.forwhom() : ''}<button class="zd" data-act="send" title="发送" aria-label="发送">${sign(PLANE, 22, 1.8)}</button></div>`;
}
function lay(e, html) { if (e && e.was !== html) { e.innerHTML = e.was = html; return true; } return false; }
export function draw(r) {
  root = r; r.innerHTML = `<section class="zn"><header><h2>实景提示</h2><span></span><button class="zc" data-act="zone_off" title="关闭" aria-label="关闭">${sign(I.x, 18, 2.4)}</button></header><div class="zl"></div><footer></footer><div class="zf"></div></section>`; update();
}
export function update() {
  // What others have said comes with their marks, and is read anew whenever there is more.
  net.looks(net.online().ours ? 'marks' : ''); net.list('marks'); hear(); read(); const p = place(); if (!root || !p) return;
  const at = now.sign ? p.at : { of: net.known(p.id), to: p.id, kind: p.kind.id, chart: land.all().charts[p.on[0]].id, x: p.x, y: p.y, z: p.z, loud: net.talks() && (!his(p.id) || net.out(`mark/${p.id}`)) };
  at.loud = net.spoken(at);
  // A picture that he makes while it is open goes along.
  const fresh = net.shots().filter(s => s.file && !seen.has(s.file)); for (const s of fresh.reverse()) { seen.add(s.file); net.pick([...net.picked(), s.file].slice(0, net.MOST_PICS)); }
  lay($('header span', root), esc(now.sign ? p.name : [p.name || p.kind.name, p.area?.name].filter(Boolean).join(' · ')));
  const l = $('.zl', root); far = l.scrollTop; if (lay(l, list(p, at))) l.scrollTop = far;
  const f = $('footer', root), i = $('input', f), had = i?.value || '', held = i && i === document.activeElement, sel = held && [i.selectionStart, i.selectionEnd];
  if (lay(f, writes(at))) { const n = $('input', f); n.value = had; if (held || !phone) { n.focus({ preventScroll: true }); if (sel) n.setSelectionRange(...sel); } }
  lay($('.zf', root), large ? `<button data-act="small" style="background-image:url('${large}')" aria-label="缩小"></button>` : ''); root.classList.toggle('whole', !!large);
}
export function gone() { root = null; net.looks(''); }
export function shut() { if (large) { large = ''; update(); return true; } return false; }
export function key(e) { if (e.key === 'Enter' && !e.isComposing && e.target.matches('.zi input')) DO.send(); }
export const DO = {
  ...net.BOARD,
  large: d => { const src = d.id ? net.photo(d.id) : d.src; if (src) { large = src; update(); } }, small: () => { large = ''; update(); },
  send: () => { const i = $('.zi input', root), t = i.value.trim(); i.value = ''; net.send(t); update(); },
  /** For all: that needs a name, which he gives in the whole window. */
  aloud: d => { if (d.to && !signed()) return whole(() => net.BOARD.aloud(d)); net.BOARD.aloud(d); update(); },
  good: d => { if (!signed()) return whole(() => net.BOARD.good(d)); net.BOARD.good(d); update(); },
};

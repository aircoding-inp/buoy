// How much room each game takes on the disk, and what of it he can spare. One ring says it for the game that is looked at: what its maps have
// fetched, the pictures he has made of it, and its plugins. Beside it these three by name, and under the one that is chosen what it is made of.
import { $, I, M, S, called, esc, game, mb, oneof, sign, tell } from './base.js';
import { air, set } from './nav.js';
import * as maps from './maps.js';

let root, at = '', part = 'maps', /** Pictures he has ticked, by their files; and one that is seen large. */ picked = new Set(), large = '';
const TONES = { maps: '#1c3a63', shots: '#f6a93b', plugins: '#3e9c73' }, NAMES = { maps: '地图', shots: '截图', plugins: '插件' }, ROUND = 2 * Math.PI * 170;
export const of = () => game(at) ? at : S.game || M.games[0]?.id || '';
export function begin() { at = S.game; part = 'maps'; picked = new Set(); large = ''; tell({ do: 'shots', what: 'weigh' }); }
export function gone() { tell({ do: 'shots', what: 'leave' }); }
const weighed = id => (M.weighed || []).find(g => g.game === id);
/** What the maps of a game have fetched, kind by kind. Of the open game the program knows more: what did not come and what is on its way, `i` in `maps.stock()`. */
function kinds(id) {
  const live = M.open?.game === id ? maps.stock() : [], l = (weighed(id)?.parts || []).map(p => { const i = live.findIndex(s => s.f?.plugin === p.part && s.p.name === p.name); return i < 0 ? p : { ...p, ...live[i].p, i }; });
  live.forEach((s, i) => { if (s.o) l.push({ ...s.p, i }); });
  // What the open game could fetch stands there before any of it is here; of another game only what lies on the disk. A kind that comes whole
  // with the map he chooses has no row until then: there is nothing of it, and nothing to press.
  return l.filter(p => p.bytes || p.here || p.failed || p.busy || p.i != null && !p.whole);
}
const shots = id => weighed(id)?.shots || [];
const sums = id => ({ maps: kinds(id).reduce((n, p) => n + p.bytes, 0), shots: shots(id).reduce((n, s) => n + s.bytes, 0), plugins: weighed(id)?.plugins || 0 });
const room = n => !n ? '' : n < 1e8 ? mb(n) : `${Math.round(n / 1e6)} MB`;
const picture = g => g.ground === 'none' || !g.picture ? g.art || '' : g.picture, ground = p => p ? `style="background-image:url('shelf/${encodeURI(p)}')"` : 'class="bare"';
const DAY = 864e5, day = t => { const d = new Date(t), n = Math.round((new Date().setHours(0, 0, 0, 0) - new Date(t).setHours(0, 0, 0, 0)) / DAY); return n <= 0 ? '今天' : n === 1 ? '昨天' : `${d.getMonth() + 1} 月 ${d.getDate()} 日`; };

export function draw(r) {
  root = r; draw.is = {};
  root.innerHTML = `${air(true)}<div class="sto"><div class="sto-d"></div><div class="sto-g"></div><div class="sto-s"></div><div class="sto-l"></div></div><div class="lay"></div>${set('store')}`; update();
}
function put(of, html) {
  if (draw.is[of] === html) return;
  const e = $(of, root), had = e.contains(document.activeElement) && document.activeElement, key = had && [had.dataset.act, had.dataset.to || had.dataset.file || had.dataset.of], y = e.scrollTop;
  e.innerHTML = draw.is[of] = html; e.scrollTop = y; if (key) [...e.querySelectorAll(`[data-act="${key[0]}"]`)].find(b => (b.dataset.to || b.dataset.file || b.dataset.of) === key[1])?.focus({ preventScroll: true });
}
/** A kind of what a map has fetched: a leaf of its paper, what it is, how much of it is here, and what he can do with it. */
function leaf(p, n) {
  const done = p.all != null && p.here >= p.all, busy = p.busy && !done, count = p.all == null ? p.here || '' : `${p.here} / ${p.all}`, does = (act, d, name) => `<button class="ic" data-act="${act}" data-of="${n}" title="${name}" aria-label="${name}">${sign(d, 22)}</button>`;
  const says = done ? '已下完' : busy ? `正在下载 ${count}` : count && `已下 ${count}`;
  return `<div class="sto-m"><i ${ground(picture(game(of())))}></i><div><b>${esc(p.name)}</b><small class="num">${says}${p.failed ? `<em>${p.failed} 个没下到</em><button class="sto-re" data-act="retry" data-of="${n}" title="重试" aria-label="重试">${sign(I.again, 17, 2.4)}</button>` : ''}</small>`
    + `<span class="num">${room(p.bytes)}${p.i == null || p.whole || done ? '' : busy ? does('halt', I.stop, '停止') : does('whole', I.fetch, '全部下载')}${p.whole || !(p.here || p.bytes) ? '' : does('spare', I.bin, '删除')}</span>${busy && p.all ? `<u><i style="width:${(p.here / p.all * 100).toFixed(1)}%"></i></u>` : ''}</div></div>`;
}
/** What the maps of a game have fetched, leaf by leaf. */
export const leaves = id => kinds(id).map(leaf).join('');
export function update() {
  const now = of(), g = game(now); if (!g) return; const n = sums(now), all = n.maps + n.shots + n.plugins, l = shots(now);
  picked = new Set([...picked].filter(f => l.some(s => s.file === f))); if (large && !l.some(s => s.src === large)) large = '';
  let from = 0; const arcs = Object.keys(NAMES).map(k => { const len = all ? n[k] / all * ROUND : 0, a = `<circle cx="190" cy="190" r="170" stroke="${TONES[k]}" stroke-dasharray="${Math.max(0, len - 3).toFixed(1)} ${ROUND.toFixed(1)}" stroke-dashoffset="${(-from).toFixed(1)}"/>`; from += len; return len > 3 ? a : ''; }).join('');
  put('.sto-d', `<svg viewBox="0 0 380 380" aria-hidden="true"><circle cx="190" cy="190" r="170" class="none"/>${arcs}</svg><i ${ground(picture(g))}></i><p><b class="num">${room(all) || '0 MB'}</b>${esc(called(g.name)[1])}</p>`);
  // Only games that take room stand there, and the one he looks at.
  const held = M.games.filter(g => g.id === now || Object.values(sums(g.id)).some(Boolean));
  put('.sto-g', held.length > 1 ? held.map(g => `<button data-act="turn" data-to="${esc(g.id)}" class="${g.id === now ? 'on' : ''}" aria-pressed="${g.id === now}" title="${esc(called(g.name)[1])}" aria-label="${esc(called(g.name)[1])}"><i ${ground(picture(g))}></i></button>`).join('') : '');
  put('.sto-s', oneof('part', Object.keys(NAMES).map(k => [k, NAMES[k], `<u style="background:${TONES[k]}"></u>`, room(n[k])]), part, '', '存储'));
  const days = []; for (const s of l) { const d = day(s.at); if (days[days.length - 1]?.[0] !== d) days.push([d, []]); days[days.length - 1][1].push(s); }
  const size = l.filter(s => picked.has(s.file)).reduce((n, s) => n + s.bytes, 0);
  put('.sto-l', part === 'maps' ? leaves(now)
    : part === 'shots' ? days.map(([d, l]) => `<h3>${d}</h3><div class="sto-p">${l.map(s => { const on = picked.has(s.file); return `<span class="${on ? 'on' : ''}"><button class="pk" data-act="large" data-file="${s.file}" style="background-image:url('shelf/${s.src}')" aria-label="放大"></button><button class="tk" data-act="tick" data-file="${s.file}" role="checkbox" aria-checked="${on}" title="选中" aria-label="选中">${sign(I.tick, 14, 3.6)}</button></span>`; }).join('')}</div>`).join('')
      + (picked.size ? `<p class="sto-b">已选 ${picked.size} 张<span class="num">${room(size)}</span><button class="ic" data-act="toss" title="删除" aria-label="删除">${sign(I.bin, 22)}</button></p>` : '') : '');
  root.classList.toggle('whole', !!large); const lay = $('.lay', root), html = large ? `<div class="full" data-act="small" style="background-image:url('shelf/${large}')"></div>` : ''; if (lay.was !== html) lay.innerHTML = lay.was = html;
}
export function shut() { if (large) large = ''; else if (picked.size) picked = new Set(); else return false; update(); return true; }
const kind = d => kinds(of())[d.of];
/** The same as the open game's page knows it, with the plugin's word on fetching. */
const live = d => maps.stock()[kind(d)?.i];
/** What is told of a kind: to the plugin whose data it is, or of the pictures of players to the program. With `now` the page shows at once what will come of it, without waiting for the answer. */
function says(s, what, now = true) {
  if (now) Object.assign(s.o || s.p, s.o ? { all: { on: true }, again: { failed: 0 }, stop: { on: false }, drop: { here: 0, bytes: 0, failed: 0, on: false } }[what] : { all: { busy: true }, again: { busy: true, failed: 0 }, stop: { busy: false }, drop: { here: 0, bytes: 0, failed: 0, busy: false } }[what]);
  return s.o ? { do: 'commons', what: 'pictures', value: what } : { do: 'data', plugin: s.f.plugin, name: s.p.name, what };
}

export const DO = {
  turn: d => { if (d.to !== of()) { at = d.to; picked = new Set(); update(); } }, part: d => { part = d.to; update(); },
  large: d => { large = shots(of()).find(s => s.file === d.file)?.src || ''; update(); }, small: () => { large = ''; update(); },
  tick: d => { picked.has(d.file) ? picked.delete(d.file) : picked.add(d.file); update(); },
  toss: (d, e, go) => { S.sure = { text: `删除 ${picked.size} 张截图？`, word: '删除', red: true, tell: { do: 'shots', what: 'drop', game: of(), files: [...picked] } }; go(); },
  /** All of a kind, or again what did not come: after what the game needs just now. Whoever asks for it lets the plugin fetch. */
  whole: (d, e, go, what = 'all') => { const s = live(d); if (!s) return; if (s.f && !s.f.on) { s.f.on = true; tell({ do: 'fetch', plugin: s.f.plugin, on: true }); } tell(says(s, what)); update(); },
  retry: (d, e, go) => DO.whole(d, e, go, 'again'),
  /** What is on its way still comes. */
  halt: d => { const s = live(d); if (!s) return; tell(says(s, 'stop')); update(); },
  /** Of the open game the program that fetches it takes it away; of another one the files go as they lie. */
  spare: (d, e, go) => {
    const p = kind(d), s = live(d); if (!p) return;
    S.sure = { text: `删除「${p.name}」？`, small: '要用时会再下载', word: '删除', red: true, ...s ? { tell: says(s, 'drop', false), done: () => { says(s, 'drop'); tell({ do: 'shots', what: 'weigh' }); } } : { tell: { do: 'shots', what: 'spare', plugin: p.plugin, part: p.part, name: p.name } } }; go();
  },
};

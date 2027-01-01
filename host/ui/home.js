// The page of a game: its picture, the others as strips beside it, and its plugins as cards in hand, the same cards as in their box, see deck.js.
import { $, $$, I, M, S, art, awake, called, come, esc, game, handAt, letters, look, mb, percent, phone, seats, sign, tell } from './base.js';
import { first_ } from './city.js';
import { inhand } from './deck.js';
import { love, order } from './games.js';

/** How far a strip leans over the whole height, and what is between two. */
const SLANT = 92, GAP = 7;
const poly = (a, b) => `polygon(${a + SLANT / 2}px 0,${b + SLANT / 2}px 0,${b - SLANT / 2}px 100%,${a - SLANT / 2}px 100%)`;
/** How many games stand beside the one that is seen; where there are more a last strip leads to all of them. */
const BESIDE = 8;
/** So many cards at least, if there is something to be had; how wide one is, and the axis on which the first stands, as in the box. */
const HAND = 3, WIDE = 220, AXIS = 170;
const keys = p => (M.keys?.all || []).filter(k => k.plugin === p.id);
let soon = null, root, middle = 0, over = '', shown = '', mouse = 0;

/** A strip between two places, and its picture so that what counts is in its middle, there where it is: the strip leans. */
export function place(e, id, a, b) {
  e.style.clipPath = poly(a, b);
  const p = art(id), h = S.H * 1.04;
  for (const im of $$('.im', e)) {
    if (!p) { im.style.cssText = `width:${S.W}px;height:${S.H}px;top:0`; im.classList.add('bare'); continue; }
    const [cl, cr] = S.cut, w = Math.max(h * p.wide, S.W + cl + cr), tall = w / p.wide, y = Math.min(0, Math.max(S.H - tall, S.H * .4 - p.y * tall)), mid = (a + b) / 2 + SLANT * (.5 - (y + p.y * tall) / S.H), x = Math.min(Math.max(-cl, a - SLANT / 2), Math.max(Math.min(S.W + cr, b + SLANT / 2) - w, mid - p.x * w));
    im.classList.remove('bare'); im.dataset.x = x;
    im.style.cssText = `width:${w}px;height:${tall}px;top:${y}px;background-image:${p.url};transform:translateX(${x}px)`;
  }
}
const more = () => M.games.length > BESIDE + 1;
/** In his order, if he has one; else, where there are too many, those for which he has something come first. */
const strips = () => { const l = M.games.filter(g => g.id !== S.game), has = g => g.plugins.some(q => q.there); return [S.game, ...drag ? drag.l : (more() ? (M.ordered ? l : [...l.filter(has), ...l.filter(g => !has(g))]).slice(0, BESIDE - 1) : l).map(g => g.id)]; };
/** All of them, each of which does this. */
const boards = act => M.games.map(g => `<div class="strip" data-act="${act}" data-to="${esc(g.id)}" role="button" tabindex="0" aria-label="${esc(g.name)}"><div class="im"></div><span class="vn">${esc(called(g.name)[1])}</span></div>`).join('');
/** Where the cards have room. */
const room = () => S.tall ? S.W : S.W - (M.games.length > 7 ? 500 : M.games.length > 1 ? 300 : 40);

const lay = () => row(root, strips(), over, more());
/** The first of `all` is seen large and the others stand beside it; `over`: this one makes itself wider; `add`: a last strip leads to all of them.
    What is kept of it: between which two places each stands. */
function row(root, all, over, add_) {
  for (const e of $$('.strip[data-to]', root)) e.hidden = !all.includes(e.dataset.to);
  const of = id => $(`.strip[data-to="${CSS.escape(id)}"]`, root), add = add_ && $('.strip.add', root), shade = $('.shade', root), n = all.length - 1; row.at = [];
  if (S.tall) return tall(all, of, add, shade);
  const thin = n > 6 ? 36 : n > 3 ? 60 : 78, [cl, cr] = S.cut; let r = S.W + SLANT / 2 + 8;
  if (add) { place(add, '', r - 108, r + cr); $('.vn', add).style.left = `${r - 103}px`; r -= 108 + GAP; }
  for (let i = n; i > 0; i--) {
    // The last one leans out of the window, so it is wider by that.
    const e = of(all[i]), last = i === n && !add, w = thin + (over === all[i] ? 52 : 0) + (last ? SLANT * .6 : 0);
    place(e, all[i], r - w, r + (last ? cr : 0)); $('.vn', e).style.left = `${(last ? r - w + (w - SLANT * .6) / 2 : r - w / 2) - 49}px`; row.at[i - 1] = r - w; r -= w + GAP;
  }
  if (!n && !add) r = S.W + SLANT + cr;
  place(of(all[0]), all[0], -SLANT - cl, r); shade.style.clipPath = poly(-SLANT, r + cl);
}
/** Its picture as high as this, over what is between two places. */
export function lie(e, id, a, b, top, high) {
  const p = art(id);
  for (const im of $$('.im', e)) {
    im.classList.toggle('bare', !p);
    if (!p) { im.style.cssText = `width:${S.W}px;height:${high}px;top:${top}px`; continue; }
    const w = Math.max(high * p.wide, b - a), x = Math.min(a, Math.max(b - w, (a + b) / 2 - p.x * w));
    im.dataset.x = x; im.style.cssText = `width:${w}px;height:${w / p.wide}px;top:${top}px;background-image:${p.url};transform:translateX(${x}px)`;
  }
}
/** On a phone the others are a band below. */
function tall(all, of, add, shade) {
  const { W, H } = S, rest = [...all.slice(1), ...add ? ['+'] : []], n = rest.length, B = n ? 128 : 0, most = Math.max(n, 1), w = (W + 16) / most, main = of(all[0]), h = H - B + 20;
  main.style.clipPath = shade.style.clipPath = n ? `polygon(0 0,100% 0,100% ${H - B - 14}px,0 ${H - B + 6}px)` : 'none';
  lie(main, all[0], 0, W, 0, h);
  rest.forEach((id, i) => {
    const e = id === '+' ? add : of(id), a = -8 + i * w + 3, b = a + w - 6, s = Math.min(11, w / 5), y = x => H - B + 12 - 20 * x / W;
    if (id !== '+') row.at[i] = a;
    e.style.clipPath = `polygon(${a + s}px ${y(a + s)}px,${b + s}px ${y(b + s)}px,${b - s}px 100%,${a - s}px 100%)`;
    if (id === '+') $('.vn', e).style.cssText = `left:${(a + b) / 2 - 16}px;top:${H - B / 2 - 32}px;bottom:auto`; else lie(e, id, a, b, H - B - 18, B + 50);
  });
}

/* ---- his own order ---- */
/** The press on a strip, and once the mouse has gone GO pixels, or a finger has been held for HOLD, the strip that goes along with it: the others make room.
    `l`: how they stand now. `moved`: this press has dragged one, and then it opens nothing. */
const GO = 8, HOLD = 350; let press = null, drag = null, moved = false;
function lift() { drag = { id: press.id, l: strips().slice(1) }; over = press.id; moved = true; try { root.setPointerCapture(press.by); } catch { /* It has just been let go. */ } root.classList.add('sorts'); lay(); }
function pull(e) {
  const [x, y] = handAt(e, root), at = S.tall ? x : x - SLANT * (.5 - y / S.H), i = Math.max(0, row.at.filter(a => a <= at).length - 1); if (drag.l[i] === drag.id) return;
  drag.l = drag.l.filter(id => id !== drag.id); drag.l.splice(i, 0, drag.id); lay();
}
function drop(keep) {
  clearTimeout(press?.timer); press = null; if (!drag) return; const l = drag.l; drag = null; over = ''; root.classList.remove('sorts');
  // The one that is seen keeps its place among them, and so do those that have no strip.
  if (keep && l.join() !== strips().slice(1).join()) { const left = [...l, ...M.games.map(g => g.id).filter(id => id !== S.game && !l.includes(id))]; order(M.games.map(g => g.id === S.game ? g.id : left.shift())); }
  if (root.isConnected) update();
}
function sorts() {
  root.onpointerdown = e => {
    if (!e.isPrimary) return; drop(false); moved = false; const id = e.target.closest?.('.strip:not(.main)')?.dataset.to; if (!id || e.button || M.games.length < 3) return;
    press = { id, by: e.pointerId, mouse: e.pointerType === 'mouse', x: e.clientX, y: e.clientY }; if (!press.mouse) press.timer = setTimeout(lift, HOLD);
  };
  root.onpointermove = e => {
    if (e.pointerId !== press?.by) return;
    if (!drag) { const far = Math.hypot(e.clientX - press.x, e.clientY - press.y); if (!e.buttons || !press.mouse && far > GO + 2) return drop(false); if (!press.mouse || far <= GO) return; lift(); }
    pull(e);
  };
  root.onpointerup = e => { if (e.pointerId === press?.by) drop(true); }; root.onpointercancel = e => { if (e.pointerId === press?.by) drop(false); };
  root.addEventListener('click', e => { if (moved && e.detail) { moved = false; e.preventDefault(); e.stopPropagation(); } }, true); root.oncontextmenu = e => { if (press || moved) e.preventDefault(); };
}
export const gone = () => drop(false);

/* ---- the cards in hand ---- */

/** Those that he has and that are on; and where these are few, those that are off and what else there is for the game. */
function cards() {
  const l = game()?.plugins || [], here = l.filter(q => q.there && q.on), far = l.filter(q => !q.there), busy = far.filter(q => q.done != null || q.why);
  return [...here, ...busy, ...[...l.filter(q => q.there && !q.on), ...far.filter(q => !busy.includes(q))].slice(0, Math.max(0, HAND - here.length - busy.length))];
}
const seat = q => seats().find(s => s.id === q.id);
/** The part of it that has something to show: what it is about, or what it says of itself. */
const front = q => { const l = seat(q)?.parts || []; return l.find(p => p.choice || p.map) || l.find(p => p.home) || l[0]; };
/** What a card says instead of its number. */
function state(q) {
  if (!q.there) return q.done != null ? { number: `${percent(q.done)}%`, note: '下载中', done: q.done } : q.early ? { sign: '更新 Buoy', does: 'buoy' } : q.why ? { sign: '没下完', note: '继续下载', does: 'gain', why: q.why, done: 0 } : { sign: '下载', note: q.size ? mb(q.size) : '', does: 'gain', done: 0 };
  if (!q.on) return { sign: '启用', does: 'use' };
  const s = seat(q), bad = s?.parts.find(p => p.stage === 'stopped'), home = s?.parts.find(p => p.home)?.home;
  // Between two lists nothing is missing for a moment.
  const f = s?.fetch.find(f => f.missing || f.on == null && f.whole) || !home && !q.home && s?.fetch.find(f => f.on && f.got != null && s.parts.some(p => p.id === f.plugin && p.stage === 'starts'));
  if (bad) return { sign: '已停止', note: '重试', does: 'again', of: bad.id, why: bad.why };
  if (f && !f.on) return { sign: '选地图', does: 'map' };
  if (f) return f.why ? { sign: '地图没下完', note: '继续下载', does: 'again', of: f.plugin, why: f.why, wait: f } : come(f) === undefined ? { sign: '下载中' } : { number: `${percent(come(f))}%`, note: '下载中', done: come(f) };
  const [number, note] = home ? [home.number, home.note] : q.home?.slice(1) || [];
  return { number, note };
}
/** One that collects can be begun at once, or seen on its map. */
const both = (q, s) => { const l = seat(q); return q.there && q.on && (s.does === 'map' || !s.does && !!l && l.parts.some(p => p.choice) && (l.parts.some(p => p.map) || l.fetch.some(f => f.whole))); };
/* Filled, for they stand on a picture: a folded map, an album, and a way with its aim. */
const SIGNS = { card0: '<path d="M1.500 5.200L8 2.500v16.300L1.500 21.500zM9.500 2.500l5 2.700v16.300l-5-2.700zM16 5.200l6.500-2.700v16.300L16 21.500z"/>', book: '<path d="M11 5.200C8.700 3.600 5.600 3 1.800 3v15.600c3.800 0 6.900.6 9.200 2.200zM13 5.200c2.300-1.600 5.400-2.200 9.200-2.200v15.600c-3.800 0-6.900.6-9.200 2.200z"/><path d="M4.600 11.200l2 2 3-3.800" fill="none" stroke="#fff" stroke-width="1.900" stroke-linecap="round" stroke-linejoin="round"/>', ways: '<path d="M5.500 21.500a3.500 3.500 0 1 1 0-7 3.500 3.500 0 0 1 0 7zM18.500 2a4.800 4.800 0 0 0-4.800 4.800c0 3.400 4.800 7.700 4.800 7.700s4.800-4.300 4.800-7.700A4.800 4.800 0 0 0 18.500 2z"/><path d="M9 18h7.500a3 3 0 0 0 0-6h-7a3 3 0 0 1 0-6H11" fill="none" stroke="currentColor" stroke-width="2.800" stroke-linecap="round" stroke-dasharray="3.200 3.800"/>' };
/** What floats above a card that he goes to: its map, the collection and the routes. */
const floats = (p, s) => { if (!both(p, s)) return ''; const l = [['card0', '地图'], ...s.does ? [] : [['book', '收集册'], ['ways', '路线']]]; return `<div class="flt"><svg class="lns" width="240" height="62" viewBox="0 0 240 62" fill="none">${['stroke="#fff" stroke-width="6.500"', 'class="ln"'].map(a => `<g ${a} stroke-linecap="round">${l.map((_, i) => { const x = 120 + (i - (l.length - 1) / 2) * 78; return `<path d="M120 58C120 ${x === 120 ? 40 : 26} ${x} ${x === 120 ? 30 : 46} ${x} ${x === 120 ? 10 : 18}"/>`; }).join('')}</g>`).join('')}<circle cx="120" cy="56" r="6.500" fill="#fff"/><circle cx="120" cy="56" r="3.800" class="ld0"/></svg>${l.map(([act, name], i) => `<button data-act="${act}" data-id="${esc(p.id)}" aria-label="${name}" data-tip="${name}" style="--d:${i * 45}ms;--at:${(i - (l.length - 1) / 2) * 78}px;--up:${i % 2 || l.length < 2 ? 50 : 38}px"><svg width="27" height="27" viewBox="0 0 24 24" fill="currentColor">${SIGNS[act]}</svg></button>`).join('')}</div>`; };
/** The first lies in front and the next ones behind it, so that of each its name is seen: EDGE of the last one, LEAST of any, and only of one that
    shows MUCH more than its name. */
const EDGE = 66, LEAST = 34, MUCH = 112, ALL = { key: 'all', name: '全部插件', tag: 'tool', p: {}, has: true, on: true };
function hand() {
  const box = $('.hand', root), free = S.tall ? 172 : room() - AXIS - WIDE - EDGE, all = cards().slice(0, Math.floor(free / LEAST) + 1), n = Math.max(1, all.length), edge = all.length ? EDGE : 0, w = Math.min(S.tall ? 94 : 150, free / Math.max(1, n - 1)), turn = Math.min(2, 12 / n);
  const at = (i, more = 0) => { const q = i - (n - 1) / 2; return `--x:${q * w + more - (S.tall ? edge / 2 : 0)}px;--y:${q * q * 13 / Math.max(4, n)}px;--r:${q * turn + more / 40}deg;--i:${more ? 0 : n - i};--cut:${i && !more ? WIDE - w : 0}px`; };
  // On a phone they stand on the band of the other games, or on the edge of the window where there are none.
  middle = S.tall ? S.W / 2 : AXIS + WIDE / 2 + (n - 1) * w / 2; box.style.left = `${S.tall ? middle / .8 : middle}px`; box.style.bottom = S.tall ? `${M.games.length > 1 ? 180 : 46}px` : phone ? '64px' : '';
  const row = inhand(box, WIDE, () => { if (root.isConnected) hand(); }), of = e => row.of(e.dataset.id) || ALL, said = s => `<u class="num">${s.sign ? `<em>${esc(s.sign)}</em>` : esc(s.number ?? '')}${s.note && (s.sign || s.number != null) ? `<small>${esc(s.note)}</small>` : ''}</u>`;
  const html = all.map((p, i) => {
    const s = state(p);
    return `<div class="cd ${i ? w < MUCH ? 'behind thin' : 'behind' : ''}" role="button" tabindex="0" data-act="card" data-id="${esc(p.id)}" title="${esc(s.why || '')}" aria-label="${esc(p.name)}" style="${at(i)}"><div class="in">${row.face(row.of(p.id), said(s))}</div>${floats(p, s)}</div>`;
  }).join('') + `<div class="cd more" role="button" tabindex="0" data-act="deck" aria-label="全部插件" style="${at(n - 1, edge)}">${row.face(ALL, '')}${game()?.plugins.some(q => q.new) ? '<i class="new"></i>' : ''}</div>`;
  if (html !== hand.was || !box.firstChild) { const on = document.activeElement?.closest?.('.hand .cd')?.dataset.id; box.innerHTML = hand.was = html; if (on) $(`.cd[data-id="${CSS.escape(on)}"]`, box)?.focus({ preventScroll: true }); }
  for (const e of $$('.cd', box)) row.paint(e, of(e), of(e) !== ALL || !edge);
}
/* ---- */

export function draw(r) {
  root = r; over = ''; shown = '';
  hand.was = null;
  root.innerHTML = `${boards('to')}<div class="strip add" data-act="games" role="button" tabindex="0" title="全部游戏" aria-label="全部游戏"><span class="vn">全部游戏</span></div><div class="shade"></div><canvas class="motes"></canvas><div class="ttl"></div><div class="lov"></div><div class="hand"></div>`;
  draw.of = every(); sorts();
  root.onmouseover = e => { const s = e.target.closest('.strip'), id = s && !s.classList.contains('main') ? s.dataset.to || '' : ''; if (!drag && id !== over && !S.tall) { over = id; lay(); } };
  update();
}
const every = () => M.games.map(g => g.id).sort().join();
export function update() {
  if (draw.of !== every()) return draw(root);
  $('.strip.add', root).hidden = !more();
  if (shown !== S.game) {
    const first = !shown; shown = S.game; if (!first) soon = null;
    for (const e of $$('.strip', root)) { const main = e.dataset.to === S.game; e.classList.toggle('main', main); e.tabIndex = main ? -1 : 0; }
    const [small, big] = called(game()?.name || ''), size = Math.min(S.tall ? 60 : 78, (S.tall ? Math.min(300, S.H - 520) : 400) / Math.max(1, [...big].length));
    $('.ttl', root).innerHTML = `<h1 style="${esc(letters(S.game))};font-size:${size}px">${esc(big)}</h1>${small ? `<span>${esc(small)}</span>` : ''}`; const h = $('.ttl', root); like.top = h.offsetTop + h.offsetHeight;
    const box = $('.hand', root); box.classList.remove('deal'); void box.offsetWidth; box.classList.add('deal');
    if (first) root.classList.add('still');
    lay(); void root.offsetWidth; root.classList.remove('still');
    motes();
  } else lay();
  hand(); like();
  const p = soon && front({ id: soon[0] }); if (p && p.stage !== 'starts') { const [id, go] = soon; soon = null; pages({ id }, !!p.choice, go); }
}

/** Below its name whether it is his favourite, with which Buoy opens. */
function like() { const e = $('.lov', root), html = love(S.game); if (like.was !== html || !e.firstChild) e.innerHTML = like.was = html; e.style.top = `${like.top + 14}px`; }

/** A few sparks that drift up. They stand still whenever nobody looks. */
let turn = 0;
export function motes() {
  cancelAnimationFrame(turn); turn = 0;
  const c = root && $('.motes', root); if (!c || !c.isConnected) return;
  const x = c.getContext('2d'), { W, H } = S, color = getComputedStyle(root).getPropertyValue('--a').trim() || '#fff';
  c.width = W; c.height = H;
  if (motes.of !== W + 'x' + H) { motes.of = W + 'x' + H; motes.all = Array.from({ length: Math.round(W * H / 34000) }, (_, i) => ({ x: i * 197 % W, y: i * 331 % H, s: 2 + i % 5, v: .24 + i % 4 * .18, t: i })); }
  let last = 0;
  const paint = now => {
    turn = 0;
    if (!c.isConnected) return;
    // Thirty times a second is enough for something this slow.
    if (now - last > 30) {
      last = now; x.clearRect(0, 0, W, H); x.fillStyle = color;
      for (const p of motes.all) {
        p.y -= p.v; p.x += Math.sin(p.t += .024) * .5; if (p.y < -10) p.y = H + 10;
        x.globalAlpha = .35 + .45 * Math.abs(Math.sin(p.t * 2)); x.beginPath();
        for (let i = 0; i < 8; i++) { const r = i % 2 ? p.s * .32 : p.s * 1.7, a = i * Math.PI / 4; x.lineTo(p.x + Math.cos(a) * r, p.y + Math.sin(a) * r); }
        x.fill();
      }
    }
    if (awake()) turn = requestAnimationFrame(paint);
  };
  paint(performance.now() + 1e3);
}
/** The picture follows the mouse a little. */
export function lean(x) {
  if (S.tall || !awake() || Math.abs(x - mouse) < .01) return;
  mouse = x; const im = $('.strip.main .im', root); if (im && im.dataset.x) im.style.transform = `translateX(${+im.dataset.x - (x - .5) * 14}px) scale(1.012)`;
}

/** What belongs to a plugin: where it is begun at once, if that can be, its panels and its keys. */
function pages(p, kit, go) {
  S.of = 'plugin'; S.kit = kit; look(p.id);
  if (kit) return go('quick'); const s = seat(p); if (s?.panels.length || s?.parts.some(q => q.settings?.length)) go('screen'); else if (!phone && keys(p).some(k => k.press)) go('ring');
}
export const DO = {
  /** Its map, and on that what he has of each kind. */
  card0: (d, e, go) => { look(d.id); go('map'); }, book: (d, e, go) => { look(d.id); first_('caps'); go('map'); }, ways: (d, e, go) => { look(d.id); go('routes'); },
  /** To its pages. */
  card: (d, e, go) => {
    const p = cards().find(p => p.id === d.id), s = p && state(p), f = p && front(p); if (!p) return;
    if (s.does === 'buoy') return go('buoy');
    if (s.does === 'gain') { p.done = 0; p.why = null; tell({ do: 'get', id: p.id }); return update(); }
    if (!p.there) return;
    if (both(p, s)) return pages(p, true, go);
    if (s.does === 'use') { p.on = true; tell({ do: 'use', id: p.id, on: true }); return update(); }
    if (s.does === 'again') { if (s.wait) s.wait.why = null; tell({ do: 'again', in: p.id, plugin: s.of }); return s.wait && update(); }
    // Which map is asked on its own page. A part without one has not started and does not say yet that it has one.
    if (s.does === 'map' || f?.choice || f?.map) { look(p.id); return go('map'); }
    // It has only just been begun: as soon as it says that it has one.
    if (!f || f.stage === 'starts') { soon = [p.id, go]; return; }
    pages(p, false, go);
  },
};
/** From one card to the next, and on to the other games beside them. */
export function key(e) {
  const by = { ArrowLeft: -1, ArrowRight: 1 }[e.key], l = [...$$('.hand .cd', root), ...$$('.strip:not(.main)', root).filter(e => !e.hidden)], i = l.indexOf(document.activeElement); if (!by || !l.length) return;
  e.preventDefault(); l[i < 0 ? 0 : Math.max(0, Math.min(l.length - 1, i + by))].focus({ preventScroll: true });
}

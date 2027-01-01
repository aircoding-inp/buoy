// All games: their art on tall boards that stand one behind the other. The one he is at turns towards him; on a phone they lie one before the other.
// They stand in the player's own order, if he has made one by dragging them: the first is his favourite and has the heart, and with it Buoy opens.
import { $, $$, I, M, S, art, called, dress, esc, handAt, round, tell } from './base.js';
import { air, nav } from './nav.js';
import { eye } from './space.js';

/** So many are seen at once; the wheel brings the rest. */
const MOST = 12, RAD = Math.PI / 180;
/** How far a mouse goes until it drags, how far a finger may tremble, and how long it is held until then. */
const GO = 8, STILL = 10, HOLD = 350;
let root, over = '', from = 0;
/** The press on a board; the board that it drags, with the order that is being tried; whether this press has dragged one: then it opens nothing. */
let press = null, drag = null, moved = false;

const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
const put = (l, order) => { const at = g => order.indexOf(g.id) + 1 || 1e6; return l.sort((a, b) => at(a) - at(b)); };
/** All of them as they stand now. */
const list = () => drag ? put([...M.games], drag.ids) : M.games, ids = () => list().map(g => g.id);
const seen = () => { const all = list(); from = clamp(from, 0, Math.max(0, all.length - MOST)); return all.slice(from, from + MOST); };
/** Which of them stands open: the one he is at, else the game he comes from. */
const at = all => Math.max(0, all.findIndex(g => g.id === (over || S.game)));
const boards = all => { const of = new Map($$('.gms .strip', root).map(e => [e.dataset.game, e])); return all.map(g => of.get(g.id)); };

export function begin() { from = Math.max(0, M.games.findIndex(g => g.id === S.game) - MOST / 2); }
export function draw(r) {
  end(false); root = r; over = '';
  root.innerHTML = `<div class="gms"></div>${S.game ? nav('games') : ''}`;
  const to = e => { const id = e.target.closest?.('.strip')?.dataset.game; if (id && id !== over && !S.tall && !drag) { over = id; lay(); } };
  // A board that comes under a mouse that rests is not chosen; the controller says it by a mouseover of its own.
  root.onmousemove = e => { if (e.movementX || e.movementY) to(e); }; root.onmouseover = e => { if (!e.isTrusted) to(e); }; root.addEventListener('focusin', to);
  root.onpointerdown = e => {
    if (!e.isPrimary) return; end(false); moved = false;
    const id = e.target.closest?.('.strip')?.dataset.game; if (!id || e.button || e.target.closest('.hrt')) return;
    press = { id, by: e.pointerId, mouse: e.pointerType === 'mouse', x: e.clientX, y: e.clientY, at: handAt(e, root) };
    if (!press.mouse) press.timer = setTimeout(lift, HOLD);
  };
  root.onpointermove = e => {
    if (e.pointerId !== press?.by) return;
    if (!drag) {
      const far = Math.hypot(e.clientX - press.x, e.clientY - press.y);
      if (!e.buttons || !press.mouse && far > STILL) return end(false);
      if (!press.mouse || far <= GO || !lift()) return;
    }
    drag.at = handAt(e, root); move();
  };
  root.onpointerup = e => { if (e.pointerId === press?.by) end(true); }; root.onpointercancel = e => { if (e.pointerId === press?.by) end(false); };
  root.addEventListener('click', e => { if (moved && e.detail) { e.preventDefault(); e.stopPropagation(); } }, true); root.oncontextmenu = e => { if (press || moved) e.preventDefault(); };
  update();
}
export function update() {
  if (drag && !M.games.some(g => g.id === drag.id)) end(false);
  const all = seen(), box = $('.gms', root);
  if (!all.length) {
    const s = M.shop, wait = s.looks || !s.known && !s.why, html = `${air()}<div class="cfg0"><h2 class="long" title="${esc(wait ? '' : s.why || '')}">${wait ? '正在加载' : '游戏列表没加载出来'}</h2>${wait ? '' : '<div class="acts"><button class="go" data-act="look">重试</button></div>'}</div>`;
    if (box.was !== html) box.innerHTML = box.was = html;
    return;
  }
  if (box.was !== 'boards') { box.was = 'boards'; box.innerHTML = '<div class="flr0"></div>'; }
  // Those that stay glide to their new places; a new one is there at once.
  const es = $$('.strip', box); for (const e of es) if (!all.some(g => g.id === e.dataset.game)) e.remove();
  box.insertAdjacentHTML('beforeend', all.filter(g => !es.some(e => e.dataset.game === g.id)).map(g => `<div class="strip" data-act="enter" data-game="${esc(g.id)}" role="button" tabindex="0" aria-label="${esc(g.name)}"><div class="bod"><div class="pi0"></div><h2>${esc(called(g.name)[1])}</h2></div>${round('heart', I.heart, '最喜欢', `data-game="${esc(g.id)}"`, 'hrt')}</div>`).join(''));
  lay(); line();
}
/** The keyboard goes through them as they stand in the page. They are put into line once they have come to rest: what is moved there does not glide. */
function line() {
  clearTimeout(line.timer); line.timer = setTimeout(() => {
    const box = $('.gms', root), on = document.activeElement; if (drag || !box.isConnected || box.was !== 'boards') return;
    boards(seen()).forEach((e, i) => { const now = $$('.strip', box)[i]; if (e && now !== e) box.insertBefore(e, now); });
    if (on !== document.activeElement && root.contains(on)) on.focus({ preventScroll: true });
  }, 600);
}

/* ---- his own order ---- */

/** The one order there is: what it does not name follows as it was. */
export function order(l) { put(M.games, l); M.ordered = l.length; tell({ do: 'order', games: l }); }
function arrange(l) { order(l); update(); }
/** Where a board stands while it is the open one, along the way that it is dragged. */
const slots = n => S.tall ? heap(n).slots : Array.from({ length: n }, (_, j) => row(n, j).xs[j]);
function lift() {
  const all = seen(), i = all.findIndex(g => g.id === press.id), along = press.at[S.tall ? 1 : 0]; if (i < 0 || M.games.length < 2) return end(false);
  moved = true; over = press.id;
  drag = { id: press.id, ids: ids(), at: press.at, since: performance.now(), grip: clamp(along - slots(all.length)[i], 12, S.tall ? 400 : row(all.length, i).w - 12), timer: setInterval(() => { if (drag.push && M.games.length > MOST) { from += drag.push; move(); } }, 320) };
  try { root.setPointerCapture(press.by); } catch { /* It has just been let go. */ }
  move(); return true;
}
function move() {
  const l = slots(seen().length), want = drag.at[S.tall ? 1 : 0] - drag.grip, a = l[0] - 14, b = l[l.length - 1] + 14, j = l.reduce((n, v, i) => Math.abs(v - want) < Math.abs(l[n] - want) ? i : n, 0);
  drag.to = clamp(want, a, b); drag.push = want < a ? -1 : want > b ? 1 : 0;
  const rest = ids().filter(i => i !== drag.id); rest.splice(from + j, 0, drag.id); drag.ids = rest; update();
}
/** The hand is gone, or takes it back. False: nothing was dragged. */
function end(keep) {
  clearTimeout(press?.timer); press = null; if (!drag) return false;
  const now = ids(); clearInterval(drag.timer); drag = null;
  if (keep && now.join() !== ids().join()) arrange(now); else if (root.isConnected) update();
  return true;
}
export const shut = () => end(false), gone = () => { end(false); }, dragged = () => moved;
/** Without an order made by hand the heart is all there is to it, and goes as it came. In one it is the first place. */
export function favour(id) {
  const all = M.games.map(g => g.id), own = M.ordered > 1;
  // Where he has put them in order one is always the first: only another heart takes that from it.
  if (!first(id)) order(own ? [id, ...all.filter(i => i !== id)] : [id]); else if (!own) order([]);
}
export const first = id => !!M.ordered && M.games[0].id === id;
/** The heart of one, wherever that is seen. */
export const love = id => M.games.length < 2 ? '' : round('love', I.heart, first(id) ? '最喜欢' : '设为最喜欢', `data-id="${esc(id)}" aria-pressed="${first(id)}"`, 'hrt');
function hearts(all, es) {
  const first = M.ordered || drag && ids().join() !== M.games.map(g => g.id).join() ? list()[0].id : '';
  all.forEach((g, i) => { const b = $('.hrt', es[i]), on = g.id === first; b.hidden = M.games.length < 2; b.setAttribute('aria-pressed', on); b.title = !on ? '设为最喜欢' : M.ordered > 1 ? '最喜欢' : '取消最喜欢'; });
}

/* ---- where they stand ---- */

/** The picture of one, at least as high as this, over so much of the board from `left` on, moved so that what counts in it comes to `x`, `y` of that. */
function hang(e, id, high, w, h, x, y, left = 0) {
  const p = art(id), im = $('.pi0', e); if (!p) { im.removeAttribute('style'); return; }
  const wide = Math.max(high * p.wide, w), tall = wide / p.wide, of = (at, all, part, to) => Math.min(0, Math.max(part - all, to - at * all));
  im.style.cssText = `width:${wide}px;height:${tall}px;background-image:${p.url};transform:translate(${(left + of(p.x, wide, w, x)).toFixed(1)}px,${of(p.y, tall, h, y).toFixed(1)}px)`;
}
/** On the PC, if the `k`th of `n` stands open. */
function row(n, k) {
  const { W, H } = S, left = S.game ? 142 : 46, area = W - left - 40, h = Math.min(H - 134, 680), turn = 36 * RAD, thin = Math.cos(turn), w = n === 1 ? Math.min(area, h * 1.5) : n < 4 ? Math.min(h * .8, (area - 14 * (n - 1)) / n) : h * .53, out = n > 3 ? w * .7 : w, P = 1700, ox = W / 2;
  // All is reckoned as it is seen: how much of the last one, and from there where each stands in the depth.
  const deep = i => 26 + Math.min(6, Math.abs(i - k)) * 14, ends = left + area, last = n < 4 || k === n - 1 ? w : (w * thin - (ends - ox) * w * Math.sin(turn) / P) / (1 + deep(n - 1) / P);
  // The one that stands open is seen whole, and the last one too, for nothing stands before it.
  const by = k && n > 3 ? 20 : 0, s = n < 4 ? w + 14 : Math.min(out + 10, (area - by - w - (k < n - 1 ? last : 0)) / (n - (k < n - 1 ? 2 : 1))), whole = n < 4 ? n * w + (n - 1) * 14 : by + (k < n - 1 ? last - s : 0) + (n - 1) * s + w, xs = []; let x = left + Math.max(0, (area - whole) / 2);
  for (let i = 0; i < n; i++) { xs.push(x); x += i === k && n > 3 ? w + 4 : i === k - 1 ? s + by : s; }
  return { h, w, s, P, ox, turn, deep, xs };
}
function lay() {
  const all = seen(), es = boards(all), n = all.length, k = at(all); if (!n || es.some(e => !e)) return;
  hearts(all, es); if (S.tall) return pile(all, es, n);
  const { h, w, s, P, ox, turn, deep, xs } = row(n, k), foot = S.H - 50, see = eye({ P, ox, oy: S.H * .5 }), there = (X, z) => ox + (X - ox) * (1 + z / P);
  all.forEach((g, i) => {
    const e = es[i], up = held(e, g.id), on = i === k || n < 4, a = on ? 0 : turn, z = on ? 0 : deep(i);
    e.classList.toggle('on', on); e.style.cssText = `${dress(g.id)};width:${w}px;height:${h}px;z-index:${up ? n + 1 : i + 1};transform:${see.plane([there(up ? drag.to : xs[i], z), foot - h, -z], [Math.cos(a), 0, -Math.sin(a)], [0, 1, 0])}`;
    // Only its left part is seen of one that others stand before.
    const part = on || i === n - 1 ? w / 2 : s / Math.cos(a) / 2 + 4; hang(e, g.id, h * .86, w, h * .86, part, h * .34);
    const name = $('h2', e), letters = [...name.textContent].length, size = on ? Math.min(56, h * .3 / letters) : Math.min(n > 9 ? 26 : 31, 200 / letters); name.style.cssText = `font-size:${size}px;transform:translateX(${on ? 0 : (Math.min(s, 110) - 9 - size * 1.3) / Math.cos(a) / 2 - 17}px) scaleX(${on ? 1 : 1 / Math.cos(a)})`;
    $('.hrt', e).style.top = '';
  });
}
/** Whether it is the one that is dragged. It comes to the hand, and from then on keeps to it. */
function held(e, id) { const up = drag?.id === id; e.classList.toggle('held', up); e.classList.toggle('firm', up && performance.now() - drag.since > 150); return up; }
/** On a phone each lies a little under the next, leaning back. `plane` lays one there, also between two places; `slots`: where their upper edges are seen;
    `bare`: how much of one lies open above the next. */
function heap(n) {
  const { W, H } = S, w = W - 32, P = 1100, lean = 24 * RAD, oy = H * .42, last = n < 4 ? Math.min(420, H * .48) : Math.min(290, H * .34), see = eye({ P, ox: W / 2, oy });
  // The furthest one begins right under the heading, as it is seen.
  const far = (n - 1) * 14 + last * Math.sin(lean), top = oy + ((S.game ? 78 : 60) - oy) * (P + far) / P, s = n > 1 ? Math.min(210, (H - top - last - 22) / (n - 1)) : 0, h = Math.max(last + 20, s + 60);
  const edge = i => [18, top + i * s, (n - 1 - i) * -14 - h * Math.sin(lean)], plane = i => see.plane(edge(i), [1, 0, 0], [0, Math.cos(lean), Math.sin(lean)]);
  const slots = Array.from({ length: n }, (_, i) => see.see(edge(i))[1]), bare = i => { const [, y, z] = edge(i), to = slots[i + 1] - oy; return (to * (P - z) - (y - oy) * P) / (P * Math.cos(lean) + to * Math.sin(lean)); };
  return { w, h, s, plane, slots, bare };
}
function pile(all, es, n) {
  const { w, h, s, plane, slots: l, bare } = heap(n);
  all.forEach((g, i) => {
    // The one that is dragged lies on all others and is no higher than what is seen of them.
    const e = es[i], up = held(e, g.id), last = i === n - 1 && !up, high = up ? Math.min(h, s + 24) : h, j = up ? clamp(l.filter(y => y <= drag.to).length - 1, 0, n - 2) : 0;
    e.classList.add('on'); e.classList.toggle('last', last);
    e.style.cssText = `${dress(g.id)};width:${w}px;height:${high}px;z-index:${up ? n + 1 : i + 1};transform:${plane(up ? j + (drag.to - l[j]) / (l[j + 1] - l[j]) : i)}`;
    if (last) hang(e, g.id, h, w, h, w * .6, h * .45); else hang(e, g.id, h, w * .8, h, w * .46, s * .66, w * .2); $('h2', e).style.cssText = `font-size:${Math.min(27, s * .42 || 27)}px`;
    $('.hrt', e).style.top = `${i === n - 1 ? 14 : Math.min(14, (bare(i) - 44) / 2)}px`;
  });
}
export function wheel(by) { if (M.games.length <= MOST) return; from += by; if (drag) move(); else update(); }
export function key(e) {
  const by = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -1, ArrowDown: 1 }[e.key], all = seen(), es = boards(all).filter(Boolean); if (!by || !es.length || drag) return; e.preventDefault();
  const now = es.indexOf(document.activeElement);
  // With Shift the board itself goes one place on.
  if (e.shiftKey && now >= 0) { const l = ids(), i = from + now, j = clamp(i + by, 0, l.length - 1); if (i === j) return; l.splice(j, 0, ...l.splice(i, 1)); from = clamp(from, j - MOST + 1, j); return arrange(l); }
  es[Math.max(0, Math.min(es.length - 1, (now < 0 ? at(all) : now) + by))].focus({ preventScroll: true });
}
export const DO = {
  enter: (d, e, go) => go('home', d.game),
  heart: d => { over = d.game; from = first(over) ? from : 0; favour(over); update(); },
  look: () => { M.shop.looks = true; M.shop.why = null; tell({ do: 'look' }); update(); },
};

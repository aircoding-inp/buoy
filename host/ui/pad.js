// The window by a controller: a frame that goes to the nearest thing in the direction that is pressed, and on the map the map itself,
// pushed under a ring in the middle. The browser reads the controller, which is right here, as the window is in front. What it does over
// the game is read by the program, see live/pad.rs.
import { $, $$, M } from './base.js';
import { land } from './land.js';
import { carry } from './screen.js';

/** Buttons by the numbers that browsers and keys.rs give them, as each maker calls them. */
const REST = ['↑', '↓', '←', '→'], NAMES = {
  xbox: ['A', 'B', 'X', 'Y', 'LB', 'RB', 'LT', 'RT', '⧉', '☰', 'L3', 'R3', ...REST],
  playstation: ['×', '○', '□', '△', 'L1', 'R1', 'L2', 'R2', '分享', '选项', 'L3', 'R3', ...REST],
  switch: ['B', 'A', 'Y', 'X', 'L', 'R', 'ZL', 'ZR', '−', '＋', 'L3', 'R3', ...REST],
};
/** How the buttons of one press are written: those that are held come first. */
const ORDER = [4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3];
/** The one that was there last says it when none is there. */
let last = 'xbox';
const buttons = () => NAMES[last = [M.keys?.pad, used && kind].find(k => NAMES[k]) || last];
export const said = press => ORDER.filter(b => press >> b & 1).map(b => buttons()[b]).join('+');

/** What can be pressed. Not the frame of the window itself, and of a pile only the one in the middle. */
const ALL = 'button,[data-act],input,select,textarea', NOT = '.dim,.strip.main,path,h1,[tabindex="-1"],[data-act=min],[data-act=close],.cd.big:not(.mid),.pl:not(.mid) canvas', PILE = '.cd.big,.pl canvas';
/** How long a direction is held until it goes on by itself, and how fast then; pixels in a second over the map. */
const WAIT = 380, AGAIN = 120, SPEED = 850;

let how = null, used = false, now = null, view = '', edge = false, came = 0, moved = false, before = 65535, held = '', since = 0, at = 0, timer = 0, sum = null;
/** Whether he carries a panel about: pressed once it is chosen, pressed again it goes along until the next press. */
let lifted = false;
const drop = stays => { if (lifted) { lifted = false; carry.drop(stays); } };
let frame, ring, hint;

/** Its own sizes as those of the window: browsers before 128 measure in those of the page. */
function measure() { const w = $('#win').getBoundingClientRect().width || innerWidth, u = innerWidth / w; return { u, z: +$('#win').style.zoom || 1 }; }
/** Where it is seen. Of a strip that is what its picture is cut to. */
function box(e) {
  const { u, z } = measure(), r = e.getBoundingClientRect(), cut = e.matches('.strip') && e.style.clipPath;
  if (!cut || cut === 'none') return [r.left * u, r.top * u, r.width * u, r.height * u];
  const p = [...cut.matchAll(/(-?[\d.]+)(px|%)?\s+(-?[\d.]+)(px|%)?/g)].map(m => [m[2] === '%' ? m[1] * r.width * u / 100 : m[1] * z, m[4] === '%' ? m[3] * r.height * u / 100 : m[3] * z]), of = (i, from, most) => p.map(q => Math.max(0, Math.min(most, from + q[i])));
  // It leans: half way down it is half way between its corners.
  const x = of(0, r.left * u, innerWidth).sort((a, b) => a - b), y = of(1, r.top * u, innerHeight).sort((a, b) => a - b), a = (x[0] + x[1]) / 2, b = (x[2] + x[3]) / 2, c = (y[0] + y[1]) / 2, d = (y[2] + y[3]) / 2;
  return [a, c, b - a, d - c];
}
/** Whether any of it lies open: what is under a question or under another page does not. */
function open(e) {
  if (!e.isConnected) return false;
  const [x, y, w, h] = box(e); if (w < 4 || h < 4) return false;
  return [[.5, .5], [.12, .5], [.88, .5], [.5, .12]].some(([a, b]) => { const t = document.elementFromPoint(x + w * a, y + h * b); return t && (e.contains(t) || t.contains(e) && t.closest(ALL) === e); });
}
const all = () => $$(ALL, $('#win')).filter(e => !e.matches(NOT) && !e.disabled && open(e)).map(e => { const [x, y, w, h] = box(e); return { e, x: x + w / 2, y: y + h / 2 }; });
const name = e => e.tagName + JSON.stringify(e.dataset);
const far = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);
const scene = () => `${how.view()} ${$('.page')?.dataset.of || ''}`;
/** On another page he begins anew, and on a map with the map. */
function arrive() { const v = scene(); if (view === v) return; if (view.split(' ')[0] !== v.split(' ')[0]) edge = false; view = v; lifted = false; came = performance.now(); moved = false; now = null; }
/** Where he is: what he was at, the same made anew, or what is nearest to where it was. On another page what it is about. */
function here(l = all()) {
  arrive();
  // While a page comes its cards still fly in: until he moves he is at what it is about.
  const old = performance.now() - came < 700 && !moved ? null : now;
  const pile = l.find(o => o.e.matches(PILE));
  return old && (l.find(o => o.e === old.e) || old.pile && pile || l.find(o => name(o.e) === old.name) || l.reduce((a, o) => !a || far(o, old) < far(a, old) ? o : a, null))
    || ['.dlg .go', '.l-pop .on', PILE, '.wrds .go', '.pinb .go', '.l-go', '.kds .on', '.kds button', '.wll0 button', '.kd', '.hand .cd', '.strip', '.k-cap', '.go'].map(s => l.find(o => o.e.matches(s))).find(Boolean) || l[0] || null;
}
function stand(o) {
  const old = now?.e; now = o && { ...o, name: name(o.e), pile: o.e.matches(PILE) };
  // The strips of other games open under the mouse.
  if (now && old !== now.e) now.e.dispatchEvent(new MouseEvent('mouseover', { bubbles: true }));
}

/** The ground, if that is what he sees in the middle of the window, and nothing on it waits for his word. */
function ground() {
  const c = $('.land canvas'); if (!c || $('.page')?.dataset.of === 'one' || $('.stc')?.firstChild) return null;
  const r = c.getBoundingClientRect(), { u } = measure(); return document.elementFromPoint((r.left + r.width / 2) * u, (r.top + r.height * .56) * u) === c ? c : null;
}
const map = () => edge ? null : ground();

function show() {
  if (!frame) for (const n of ['frm', 'aim', 'pads']) { const e = document.createElement('div'); e.className = n; e.hidden = true; $('#win').append(e); if (n === 'frm') frame = e; else if (n === 'aim') ring = e; else hint = e; }
  arrive(); const c = used && map(), { u, z } = measure(), put = (e, l) => { const t = l.map((v, i) => `${['left', 'top', 'width', 'height'][i]}:${v.toFixed(1)}px`).join(';'); if (e.was !== t) e.style.cssText = e.was = t; };
  if (used && !c && !(now && (moved || performance.now() - came > 700) && open(now.e) && !now.e.matches(NOT))) stand(here());
  const e = used && !c && now?.e, plain = e && !e.matches('.strip,.cd,.pl canvas'), glow = e && !plain && (e.closest('.pl') || e);
  for (const o of $$('.foc')) if (o !== glow) o.classList.remove('foc'); if (glow) glow.classList.add('foc');
  frame.hidden = !plain; ring.hidden = !c; hint.hidden = !c || !!$('.tst');
  if (plain) {
    const [x, y, w, h] = box(e), s = getComputedStyle(e), r = s.borderTopLeftRadius, own = r.endsWith('%') ? 999 : parseFloat(r) || 0;
    frame.hidden = w > innerWidth * .9 && h > innerHeight * .9; put(frame, [x / z - 5, y / z - 5, w / z + 10, h / z + 10]); frame.style.borderRadius = `${own ? own + 5 : 8}px`; frame.classList.toggle('held', lifted); Object.assign(now, { x: x + w / 2, y: y + h / 2 });
  }
  if (c) {
    const [x, y] = land.aim(), r = c.getBoundingClientRect(); put(ring, [r.left * u / z + x, r.top * u / z + y]); ring.classList.toggle('on', Math.hypot(x - r.width * u / z / 2, y - r.height * u / z / 2) > .5);
    const n = buttons(), yes = n[agree()], html = [[yes, '选中'], [n[3], '切到按钮'], [`${n[6]} ${n[7]}`, '缩放']].map(([k, t]) => `<kbd>${k}</kbd><span>${t}</span>`).join('');
    if (hint.was !== html) hint.innerHTML = hint.was = html;
  }
}
/** On those of Nintendo A lies at the right, and B, which goes back, below. */
let kind = 'xbox';
const agree = () => (M.keys?.pad || kind) === 'switch' ? 1 : 0;

function go(dx, dy) {
  if (map()) return;
  const l = all(), c = here(l); if (!c) return; moved = true;
  if (!now) return stand(c);
  // A pile turns; its floors lie one below the other.
  const e = c.e, up = e.matches('.pl canvas'), turn = up ? dy : dx;
  if (e.matches(PILE) && turn) { stand(c); return how.turn(turn, e); }
  if (e.matches('[type=range]') && dx) { dx > 0 ? e.stepUp(10) : e.stepDown(10); for (const t of ['input', 'change']) e.dispatchEvent(new Event(t, { bubbles: true })); return stand(c); }
  let best = null, d = Infinity;
  for (const o of l) { const x = o.x - c.x, y = o.y - c.y, along = x * dx + y * dy, across = Math.abs(x * dy + y * dx), n = along + 2.4 * across + (across > 3 * along ? 1e4 : 0); if (along > 8 && n < d) [best, d] = [o, n]; }
  // Where nothing more is in this direction, there may be more on the next sheet.
  if (best) stand(best); else { stand(c); how.turn(dx || dy, e); }
}
function press() {
  if (map()) return land.press();
  if (lifted) return drop(true);
  const c = here(); if (!c) return; stand(c); const e = c.e;
  if (e.matches('.pan.on') && carry.take()) { lifted = true; return; }
  if (e.matches('select')) { e.selectedIndex = (e.selectedIndex + 1) % e.length; e.dispatchEvent(new Event('change', { bubbles: true })); } else if (e.matches('textarea,input:not([type=range])')) e.focus(); else e.click();
}

/** What all controllers say together: one that a helper shows twice is one. */
function read() {
  let bits = 0, x = 0, y = 0, near = 0, any = false; const strong = (a, b) => Math.abs(b) > Math.abs(a) ? b : a;
  for (const g of navigator.getGamepads?.() || []) if (g?.connected && g.mapping === 'standard') {
    any = true; kind = /054c|dualsense|dualshock|playstation/i.test(g.id) ? 'playstation' : /057e|pro controller/i.test(g.id) ? 'switch' : 'xbox';
    g.buttons.slice(0, 16).forEach((b, i) => { if (b.pressed) bits |= 1 << i; });
    x = strong(x, g.axes[0] || 0); y = strong(y, g.axes[1] || 0); near = strong(near, (g.buttons[7]?.value || 0) - (g.buttons[6]?.value || 0));
  }
  return any ? { bits, x, y, near } : null;
}
function tick() {
  timer = 0; const g = !document.hidden && document.hasFocus() && read();
  if (!g) { rest(); before = 65535; return; }
  const t = performance.now(), dt = Math.min(.05, (t - at) / 1e3), fresh = g.bits & ~before; at = t; before = g.bits;
  // An action wants its press: all that is down together when the first of them is let go. What was down already does not count.
  if (how.awaits()) {
    if (!sum) { sum = { skip: g.bits, down: 0 }; } sum.skip &= g.bits; const down = g.bits & ~sum.skip;
    if (sum.down & ~down) { const all = sum.down; sum = null; how.takes(all); } else sum.down = down;
    begin(); show(); return next(16);
  }
  sum = null; const on = b => fresh >> b & 1;
  let busy = false;
  const long = Math.hypot(g.x, g.y), dx = (g.bits >> 15 & 1) - (g.bits >> 14 & 1), dy = (g.bits >> 13 & 1) - (g.bits >> 12 & 1), stick = long > .2, pull = Math.abs(g.near) > .08;
  // The first press only shows where he is.
  const was = used;
  if (dx || dy || stick && long > .5 || pull && map() || on(agree()) || on(1 - agree()) || on(3)) begin();
  if (used) {
    if (map()) {
      held = '';
      const v = dx || dy ? [dx, dy] : stick ? [g.x * long, g.y * long] : null;
      if (v) { busy = true; land.pan(v[0] * SPEED * dt, v[1] * SPEED * dt); } if (pull) { busy = true; land.zoom(Math.exp(g.near * 1.9 * dt)); }
    } else if (lifted) {
      const v = dx || dy ? [dx, dy] : stick ? [g.x * long, g.y * long] : null; held = ''; if (v) { busy = true; carry.by(v[0] * SPEED * dt, v[1] * SPEED * dt); }
    } else {
      const d = dx || dy ? dx ? [dx, 0] : [0, dy] : stick && long > .55 ? Math.abs(g.x) > Math.abs(g.y) ? [Math.sign(g.x), 0] : [0, Math.sign(g.y)] : null, k = `${d || ''}`;
      if (k !== held) { held = k; since = t + WAIT; if (d) go(...d); } else if (d && t > since) { since = t + AGAIN; go(...d); }
    }
    if (on(3) && !lifted) { edge = !edge && !!ground(); now = null; }
    if (on(agree()) && (was || map())) press();
    if (on(1 - agree())) { if (lifted) drop(false); else if (edge && ground()) edge = false; else { edge = false; how.leave(); } }
    show();
  }
  next(busy ? 0 : 30);
}
function begin() { if (!used) { used = true; now = null; edge = false; } }
const next = ms => { if (timer) return; timer = 1; if (ms) setTimeout(tick, ms); else requestAnimationFrame(tick); };
/** Whoever takes the mouse or the keys has laid it down. */
const rest = () => { if (used) { drop(true); used = false; show(); } };

/** `h`: `view()` names what is seen, `leave()` goes back, `turn(by, e)` turns what has more than it shows, `awaits()` says whether the page wants the next press itself, and `takes(press)` gets it. */
export function walk(h) {
  how = h; const look = () => { before = 65535; at = performance.now(); if (read()) next(30); };
  addEventListener('gamepadconnected', () => { at = performance.now(); next(30); }); addEventListener('focus', look); document.addEventListener('visibilitychange', look);
  document.addEventListener('pointerdown', rest); document.addEventListener('keydown', rest); document.addEventListener('mousemove', e => { if (e.movementX || e.movementY) rest(); }); look();
}

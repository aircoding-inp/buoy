// What a plugin's card shows: the pictures of what it is about, and behind them a scene that is drawn for it alone.
import { S, dress } from './base.js';

/** Up to five pictures of what a function is about, what is still to be had of it first. */
export const pictures = p => { const all = (p.choice?.groups || []).flatMap(g => g.kinds).filter(k => k.image); return [...all.filter(k => k.on && k.left), ...all.filter(k => !(k.on && k.left))].slice(0, 5).map(k => k.image); };
/** A number that a name always gives again. */
export const seed = t => [...t].reduce((a, c) => Math.imul(a ^ c.charCodeAt(), 16777619) >>> 0, 2166136261);

/* ---- a drawn scene ---- */
/** The colours of a game by their names in dress(), each as [red, green, blue]. */
export const colors = (of, names) => Object.fromEntries(names.map(n => [n, new RegExp(`--${n}:(?:rgb\\()?([\\d ]+)`).exec(of)[1].trim().split(' ').map(Number)]));
export const mix = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t), WHITE = [255, 255, 255];
export const css = (c, a = 1) => `rgba(${c.map(Math.round).join(',')},${a})`;
const WIDE = 300, HIGH = 420, FINE = 1.7;
/** Four times of a day: the sky from above to its edge, its clouds in the light and in the shade, the land far and near, and the light itself. */
const DAYS = [
  { sky: [[52, 122, 226], [116, 186, 248], [226, 243, 255]], lit: [255, 255, 255], dim: [150, 190, 236], far: [150, 194, 232], near: [46, 92, 134], sun: [255, 250, 226] },
  { sky: [[70, 74, 172], [214, 128, 176], [255, 212, 158]], lit: [255, 226, 204], dim: [160, 108, 176], far: [200, 138, 176], near: [72, 50, 112], sun: [255, 232, 176] },
  { sky: [[16, 26, 88], [46, 82, 184], [150, 186, 246]], lit: [150, 178, 234], dim: [52, 78, 158], far: [84, 116, 192], near: [14, 24, 66], sun: [236, 240, 255] },
  { sky: [[104, 156, 232], [206, 198, 240], [255, 232, 214]], lit: [255, 246, 240], dim: [172, 168, 220], far: [188, 186, 228], near: [84, 96, 156], sun: [255, 244, 222] },
];
/** At which of them each of the kinds is at home, and what stands far off on its land, as paths on the line of the hill at 0. `glow`: what is lit in it, `ring`: what is drawn in the sky. */
const box = (x, w, h) => `M${x - w / 2} 9V${-h}H${x + w / 2}V9z`, roof = (x, w, y, h) => `M${x - w / 2} ${-y}L${x} ${-y - h}L${x + w / 2} ${-y}z`, ball = (x, y, r) => `M${x - r} ${y}a${r} ${r} 0 1 1 ${2 * r} 0a${r} ${r} 0 1 1 ${-2 * r} 0z`, tower = (x, w, h, k = 1.5) => box(x, w, h) + roof(x, w * 1.36, h, w * k), tree = (x, s, y = 0) => `M${x - s * .05} ${y + 4}V${y - s * .6}H${x + s * .05}V${y + 4}z${ball(x, y - s * .72, s * .34)}${ball(x - s * .26, y - s * .52, s * .24)}${ball(x + s * .27, y - s * .54, s * .23)}${ball(x + s * .12, y - s * .92, s * .2)}${ball(x - s * .16, y - s * .9, s * .17)}${ball(x + s * .36, y - s * .74, s * .15)}${ball(x - s * .4, y - s * .66, s * .14)}`, lamp = (x, y, w = 2.4, h = 4.4) => `M${x} ${-y}h${w}v${h}h${-w}z`;
const SWORD = 'M-4.500 8V-70H4.500V8zM-15-69h30v-6h-30zM-2.600-96h5.200v24h-5.200zM-4.500-97a4.500 4.500 0 1 1 9 0a4.500 4.500 0 1 1-9 0z';
const LAND = {
  collect: [0, () => ({ d: tower(-46, 11, 24) + tower(-27, 15, 44) + tower(-4, 19, 74) + tower(18, 14, 52) + tower(37, 12, 32) + box(-4, 104, 14) + tree(-68, 24) + tree(66, 28), glow: lamp(-7, 62) + lamp(-29, 34) + lamp(15, 42) + lamp(-2, 42) + lamp(34, 22) })],
  fight: [1, r => ({ blades: [[-52, .62, -16], [6, .94, 6], [58, .5, 15], [-20, .4, 10], [32, .34, -12]].map(([x, s, t]) => [x + r() * 8, s, t]), d: '' })],
  puzzle: [2, () => ({ d: `${box(-44, 11, 78)}${box(44, 11, 78)}M-62 -78H62V-87H-62z${box(-78, 11, 46)}M-83.500 -46l4 -7 3 4 4 -6v9z${box(80, 11, 30)}M74.500 -30l5 -6 6 6z`, ring: true, glow: ball(0, -40, 4) })],
  build: [3, () => ({ d: tree(4, 104) + tree(-62, 30) + tree(64, 38) + tree(-40, 18), glow: '' })],
  timer: [2, () => ({ d: `${tower(-34, 20, 34)}${tower(36, 22, 46)}${box(0, 30, 92)}M-20 -92H20V-122H-20z${roof(0, 50, 122, 38)}`, glow: ball(0, -107, 10) + lamp(-8, 74, 4, 8) + lamp(-8, 52, 4, 8) + lamp(31, 36) })],
  count: [0, r => { const l = [[-84, 17, 34], [-62, 20, 56], [-38, 21, 48], [-13, 23, 84], [15, 24, 112], [44, 22, 74], [70, 20, 52]].map(([x, w, h]) => [x, w, h + r() * 14]); return { d: l.map(([x, w, h]) => `${box(x, w, h)}M${x - 1} ${-h}v-10h2v10z`).join(''), glow: l.map(([x, w, h]) => { let s = ''; for (let y = h - 8; y > 6; y -= 8) for (const d of [-.3, 0, .28]) if (r() > .5) s += lamp(x + w * d - 1, y, 2, 3.4); return s; }).join('') }; }],
  tool: [1, () => ({ d: `${box(0, 62, 34)}M-36 -34a36 36 0 0 1 72 0zM-14 -50L-44 -98L-34 -104L-2 -58z${box(-50, 24, 22)}${roof(-50, 34, 22, 14)}${tree(54, 30)}`, glow: lamp(-16, 24, 4, 8) + lamp(-4, 24, 4, 8) + lamp(8, 24, 4, 8) })],
  rest: [3, () => ({ isles: [[-6, -70, 1], [84, -128, .5], [-86, -138, .36]], d: '' })],
};
const ISLE = `M-58 0Q-40 10-34 26Q-24 30-18 52Q-8 74 0 84Q6 62 16 50Q30 44 34 24Q50 14 58 0z${tower(6, 15, 34)}${tree(-28, 46, 2)}${tree(30, 32, 2)}`;
const drawn = new Map();
/** The picture of a card that has none of its own: sky and land in the colours of the game, by what the plugin is for, and for each `key` another one. */
export function scene(kind, key) {
  const of = dress(S.game), id = `${kind} ${key} ${of}`, had = drawn.get(id); if (had) return had;
  const { mid, deep, go } = colors(of, ['mid', 'deep', 'go']), n = seed(`${S.game} ${key}`), [home, stands] = LAND[kind] || LAND.rest; let a = n; const r = () => { a = Math.imul(a ^ a >>> 15, 2246822519) + 0x6d2b79f5 | 0; return ((a ^ a >>> 13) >>> 0) / 4294967296; }; r();
  // Every other one of a kind has another time of the day, or many of them would be one picture. All of them lean to the colour of the game.
  const d = DAYS[n >>> 5 & 1 ? home : (home + 1 + (n >>> 7) % 3) % 4], grey = c => (c[0] * 2 + c[1] * 5 + c[2]) / 8, own = (c, k = .3) => mix(c, mid.map(v => v + grey(c) - grey(mid)), k), [high, half, low] = d.sky.map(c => own(c)), lit = own(d.lit, .1), dim = own(d.dim), far = own(d.far, .42), near = own(d.near, .5), night = d === DAYS[2], lamps = night || d === DAYS[1];
  const e = document.createElement('canvas'); e.width = WIDE * FINE; e.height = HIGH * FINE; const t = e.getContext('2d', { willReadFrequently: true }); t.scale(FINE, FINE);
  const down = (y0, y1, ...s) => { const l = t.createLinearGradient(0, y0, 0, y1); s.forEach(([c, a = 1], i) => l.addColorStop(i / (s.length - 1), css(c, a))); return l; }, soft = (x, y, R, c, a, at = 0) => { const g = t.createRadialGradient(x, y, R * at, x, y, R); g.addColorStop(0, css(c, a)); g.addColorStop(1, css(c, 0)); t.fillStyle = g; t.fillRect(x - R, y - R, R * 2, R * 2); };
  const ROAD = 262 + r() * 16, sx = 50 + r() * 130, sy = 70 + r() * 70, side = sx < 120 ? 1 : -1;
  t.fillStyle = down(0, ROAD + 10, [high], [half], [low]); t.fillRect(0, 0, WIDE, HIGH);
  if (night) { for (let i = 0; i < 90; i++) { const x = r() * WIDE, y = r() * 220, s = .35 + r() ** 4 * 1.5; t.fillStyle = css(WHITE, (.35 + r() * .6) * (1 - y / 260)); t.beginPath(); t.arc(x, y, s, 0, 7); t.fill(); } }
  soft(sx, sy, 170, mix(low, d.sun, .6), night ? .3 : .5); soft(sx, sy, 62, d.sun, night ? .4 : .6);
  const R = night ? 20 : 15; soft(sx, sy, R * 1.3, mix(d.sun, WHITE, .7), 1, .68);
  // High up the wind has drawn them out.
  t.save(); t.filter = `blur(${2.2 * FINE}px)`; t.rotate(-.12 * side); for (let i = 0; i < 9; i++) { t.fillStyle = css(lit, .1 + r() * (night ? .1 : .2)); t.beginPath(); t.ellipse(r() * WIDE, 20 + r() * 110, 40 + r() * 80, 1.5 + r() * 4, 0, 0, 7); t.fill(); } t.restore();
  // A cloud that towers: small balls where it ends above, large ones below, each bright on the side of the light and the more in the shade the lower it is.
  const cloud = (cx, foot, w, h, k) => {
    const l = [], s = r() * 9; for (let u = -1; u < 1; u += .07) { const top = h * (1 - Math.abs(u) ** 2.2) * (.62 + .38 * Math.abs(Math.sin(u * 4.3 + s))) + 5 * k; for (let y = 0; y < top;) { const v = y / h, R = (23 - 14 * y / top) * k * (.7 + r() * .6) * (1 - Math.abs(u) * .4); l.push([cx + (u + (r() - .5) * .09) * w, foot - y, R, v, y / top]); y += R * .6; } }
    l.sort((a, b) => b[3] - a[3] + (r() - .5) * .1); for (const [x, y, R, v, q] of l) { const c = mix(dim, lit, Math.min(1, .3 + .75 * q)), g = t.createRadialGradient(x - side * R * .42, y - R * .5, R * .1, x - side * R * .08, y - R * .1, R); g.addColorStop(0, css(mix(c, lit, .75), .95)); g.addColorStop(.55, css(c, .9)); g.addColorStop(.8, css(mix(c, dim, .25), .55)); g.addColorStop(1, css(c, 0)); t.fillStyle = g; t.beginPath(); t.arc(x, y, R * 1.05, 0, 7); t.fill(); }
    t.fillStyle = down(foot - h * .36, foot + 24, [low, 0], [low, .9], [low, 0]); t.fillRect(cx - w * 1.5, foot - h * .36, w * 3, h * .36 + 24);
  };
  t.globalAlpha = night ? .62 : 1; cloud(side > 0 ? 224 : 76, ROAD - 26, 104, 108 + r() * 40, 1.15); cloud(side > 0 ? 60 : 236, ROAD - 14, 90, 46 + r() * 26, .8); t.globalAlpha = 1;
  // Land behind land, each darker than the one before, and mist between them.
  const line = (y, high, rough) => { const s = [r() * 9, r() * 9, r() * 9]; return x => y - high * (.5 + .3 * Math.sin(x / 46 + s[0]) + .2 * Math.sin(x / 19 + s[1]) * rough) - rough * 5 * Math.abs(Math.sin(x / 9 + s[2])) - rough * 2.2 * Math.abs(Math.sin(x / 3.7 + s[1])); }, land = (f, a, b, to) => { t.beginPath(); t.moveTo(-5, HIGH + 5); for (let x = -5; x <= WIDE + 5; x += 1.5) t.lineTo(x, f(x)); t.lineTo(WIDE + 5, HIGH + 5); t.closePath(); t.fillStyle = down(ROAD - 70, to, [a], [b]); t.fill(); };
  land(line(ROAD - 6, 62, 1), mix(far, half, .3), mix(low, far, .2), ROAD + 6); land(line(ROAD + 6, 34, .8), far, mix(low, far, .35), ROAD + 22);
  const on = ROAD + 14, x0 = 92 + r() * 40, tone = mix(near, far, .46), hill = x => on + 10 - 18 * Math.exp(-(((x - x0) / 95) ** 2)) + 3 * Math.sin(x / 31), it = stands(r);
  // What stands there has the light along its edge.
  const stand = (shape, x, y, s = 1, turn = 0) => { const p = new Path2D(shape); for (const [c, dx] of [[mix(d.sun, tone, lamps ? .35 : .5), -1.1 * side], [null, 0]]) { t.save(); t.translate(x + dx, y - (c ? .8 : 0)); t.rotate(turn * Math.PI / 180); t.scale(s, s); t.fillStyle = c ? css(c, .9) : down(-120, 30, [mix(tone, near, .25)], [mix(tone, far, .3)]); t.fill(p); t.restore(); } };
  if (it.ring) { t.save(); t.translate(x0, on - 96); t.globalCompositeOperation = 'lighter'; soft(0, 0, 100, mix(go, WHITE, .3), lamps ? .34 : .08); t.strokeStyle = css(mix(go, WHITE, .62), .9); for (const [R, w] of [[74, 2.2], [66, .9], [26, 1.3]]) { t.lineWidth = w; t.beginPath(); t.arc(0, 0, R, 0, 7); t.stroke(); } for (const q of [0, 1]) { t.beginPath(); for (let i = 0; i < 4; i++) { const v = (i * 90 + q * 45) * Math.PI / 180; t.lineTo(66 * Math.cos(v), 66 * Math.sin(v)); } t.closePath(); t.lineWidth = 1.2; t.stroke(); } t.restore(); }
  for (const [x, y, s] of it.isles || []) stand(ISLE, x0 + x, on + y, s);
  if (it.d) stand(it.d, x0, on); if (it.glow) { t.save(); t.translate(x0, on); const p = new Path2D(it.glow); if (lamps) { t.shadowColor = css(go); t.shadowBlur = 7 * FINE; t.fillStyle = css(mix(go, WHITE, .45)); t.fill(p); } t.fillStyle = lamps ? css(mix(go, WHITE, .45)) : css(mix(near, deep, .2), .5); t.fill(p); t.restore(); }
  land(hill, mix(tone, far, .3), mix(tone, near, .5), ROAD + 60); for (const [x, s, q] of it.blades || []) stand(SWORD, x0 + x, hill(x0 + x) + 2, s, q);
  t.fillStyle = down(ROAD - 40, ROAD + 46, [low, 0], [low, .34], [low, 0]); t.fillRect(0, ROAD - 40, WIDE, 86);
  const shore = line(ROAD + 46, 20, .25); land(x => shore(x) + 14, mix(near, tone, .35), mix(near, deep, .5), HIGH);
  // Light falls through all of it, and something drifts in it.
  t.save(); t.globalCompositeOperation = 'lighter'; t.translate(sx, sy); for (let i = 0; i < 4; i++) { t.save(); t.rotate((-.5 + i * .34 + r() * .1) * side); const g = t.createLinearGradient(0, 0, 0, 330); g.addColorStop(0, css(d.sun, 0)); g.addColorStop(.3, css(d.sun, night ? .05 : .11)); g.addColorStop(1, css(d.sun, 0)); t.fillStyle = g; t.beginPath(); t.moveTo(-5, 0); t.lineTo(5, 0); t.lineTo(26, 330); t.lineTo(-20, 330); t.fill(); t.restore(); } t.restore();
  for (let i = 0; i < 16; i++) soft(r() * WIDE, 190 + r() * 220, 1.5 + r() * 3.5, mix(go, WHITE, .5), .25 + r() * .5, .2);
  if (drawn.size > 60) drawn.clear(); drawn.set(id, e); return e;
}

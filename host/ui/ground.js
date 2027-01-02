// The ground of a game with all its places, on a canvas that outlives the page around it. The places come from the file that `map@1`
// names, the pictures one by one as they are seen; see `map@1` and `picture` in interface/names.md. What stands around it is city.js.
// It is seen in two ways: flat, as the pages see it that work on it; and on the map page as a thick thing that lies in space, drawn by the graphics
// card (`relief`), with its marks level on top. See `look`.
import { calm, handAt } from './base.js';
import { above } from './space.js';
import { spread } from './trace.js';

const TAU = Math.PI * 2, FONT = '"Noto Sans SC","Microsoft YaHei UI",sans-serif';
/** Pixels: the longest side of the picture of a whole chart, and of a small one. */
const WHOLE = 3000, SMALL = 700;
/** Pixels: an icon, how far apart two are; and the share of the window from which on an area is seen by what lies in it. */
const ICON = 36, APART = 62, OPEN = .44, CLOCK = 9;
/** How many places of the way lead. */
const AHEAD = 12;
/** Metres: streets belong to nobody, so the cover reaches that far over the edge of an area. The same in plugins/collect/src/ground.rs. */
const STREET = 32;
/** The strongest colour of the water around a map at least; and how bright the middle of a map has to be, and how much brighter it is made at most:
    it is a picture to look at, as the game shows it. */
const LEAST = 84, CLEAR = 104, LIFT = 1.35;
/** How much lies over what he has not seen, a cell of it and one at its edge, and over the ground above or below a floor. */
const MIST = .2, RIM = .75, UNDER = .74;

/** Whoever goes on zooming out at the end, by so much and without a pause of so many milliseconds, wants to see more than this map. */
const BEYOND = 1.5, PAUSE = 700;
/** Degrees: how far the land is leant back, and how far while one place is looked at. */
const BACK = 34, LOW = 56;
/** Pixels: a knob that stands on the land. */
const KNOB = 38;
/** Where in the window what is looked at lies. */
const MID = [.5, .5];

// ---- the land as a thing

/** Cells: how much free room there is around the grid on which the outline of a land is found. */
const ROOM = 26;
/** Cells: how far the thing reaches over its land as a whole, and over how many its field falls: nearer by the white rim is drawn in from there,
    or it would be a beach. Pixels: how wide it is seen then. */
const WIDE = 7, FALL = 12, BRIM = 10;
/** The mean of what lies up to `r` beside each cell. */
function blur(a, w, h, r) {
  const b = new Float32Array(w * h), c = new Float32Array(w * h), k = 1 / (2 * r + 1), s = new Float32Array(w);
  for (let y = 0; y < h; y++) { const o = y * w; let n = 0; for (let x = -r; x <= r; x++) n += a[o + Math.min(w - 1, Math.max(0, x))]; for (let x = 0; x < w; x++) { b[o + x] = n * k; n += a[o + Math.min(w - 1, x + r + 1)] - a[o + Math.max(0, x - r)]; } }
  for (let y = -r; y <= r; y++) { const o = Math.min(h - 1, Math.max(0, y)) * w; for (let x = 0; x < w; x++) s[x] += b[o + x]; }
  for (let y = 0; y < h; y++) { const o = y * w, p = Math.min(h - 1, y + r + 1) * w, q = Math.max(0, y - r) * w; for (let x = 0; x < w; x++) { c[o + x] = s[x] * k; s[x] += b[p + x] - b[q + x]; } }
  return c;
}
/** The same more than once, with a rest after each. */
function* blurs(a, w, h, ...by) { for (const r of by) { a = blur(a, w, h, r); yield; } return a; }
/** As `from` of an array, which takes ten times as long over half a million cells. */
const make = (T, a, f) => { const n = a.length, b = new T(n); for (let i = 0; i < n; i++) b[i] = f(a[i], i); return b; };
const byte = a => make(Uint8Array, a, v => Math.max(0, Math.min(255, v * 255)));
/** Of each cell how far the nearest one is that is set, in cells. */
function* away(is, w, h) {
  const N = w * h, d = new Float32Array(N), D = Math.SQRT2; for (let i = 0; i < N; i++) d[i] = is[i] ? 0 : 1e6;
  for (let y = 0; y < h; y++) { if (!(y & 255)) yield; for (let x = 0, i = y * w; x < w; x++, i++) { let v = d[i]; if (!v) continue; if (x) v = Math.min(v, d[i - 1] + 1); if (y) { v = Math.min(v, d[i - w] + 1); if (x) v = Math.min(v, d[i - w - 1] + D); if (x < w - 1) v = Math.min(v, d[i - w + 1] + D); } d[i] = v; } }
  for (let y = h - 1; y >= 0; y--) { if (!(y & 255)) yield; for (let x = w - 1, i = y * w + x; x >= 0; x--, i--) { let v = d[i]; if (!v) continue; if (x < w - 1) v = Math.min(v, d[i + 1] + 1); if (y < h - 1) { v = Math.min(v, d[i + w] + 1); if (x) v = Math.min(v, d[i + w - 1] + D); if (x < w - 1) v = Math.min(v, d[i + w + 1] + D); } d[i] = v; } }
  yield; return d;
}
/** Which cells of a picture are land. In steps, for it takes longer than a frame may. `cut`: the picture has clear parts, and those are what is
    left out; else that is the one colour which it ends in, as far as that goes on, and the blue of its water. Of one that ends in black only what is
    drawn is land, and of one that is streets on a dark ground and nothing else what lies along them. A picture that ends in many colours,
    or falls to pieces, or whose places would then lie in the water, is land up to its edges. `pins`: the cells that places lie on. */
function* outline(px, w, h, clear, pins) {
  const N = w * h, near = (a, b, d) => (a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2 < d * d, beside = i => { const x = i % w; return [x ? i - 1 : -1, x < w - 1 ? i + 1 : -1, i - w, i + w < N ? i + w : -1]; };
  let edge = null, water = null, dev = null, v = null, far = 0, cut = clear;
  {
    const n = new Map(), rim = new Map(), id = p => (px[p] >> 4) << 8 | (px[p + 1] >> 4) << 4 | px[p + 2] >> 4, open = i => i < 0 || px[i * 4 + 3] < 30; let all = 0, ends = 0;
    for (let i = 0; i < N; i += 7) { const p = i * 4; if (px[p + 3] < 250) continue; all++; const k = id(p); let c = n.get(k); if (!c) n.set(k, c = [0, 0, 0, 0]); c[0]++; for (let j = 0; j < 3; j++) c[j + 1] += px[p + j]; }
    yield; for (let i = 0; i < N; i++) if (px[i * 4 + 3] >= 30 && (open(i % w ? i - 1 : -1) || open(i % w < w - 1 ? i + 1 : -1) || open(i - w) || open(i + w < N ? i + w : -1))) { ends++; const k = id(i * 4); rim.set(k, (rim.get(k) || 0) + 1); }
    const l = [...n.values()].map(([m, ...c]) => ({ m, c: c.map(x => x / m) })).sort((a, b) => b.m - a.m), last = [...rim].map(([k, m]) => ({ m, c: [k >> 8, k >> 4 & 15, k & 15].map(x => x * 16 + 8) })).sort((a, b) => b.m - a.m), E = last[0]?.c;
    if (E && last.reduce((s, o) => s + (near(o.c, E, 40) ? o.m : 0), 0) > ends * .45) edge = l.find(o => near(o.c, E, 20))?.c || E;
    // What is black where it ends was never drawn, also where more than that is clear.
    far = edge && Math.max(...edge) < 64 ? 13 : 34; if (clear && !(edge && Math.max(...edge) < 30)) edge = null;
    water = clear ? null : l.find(({ m, c }) => c[2] > c[0] + 20 && Math.max(...c) > 36 && m > all * .02 && !(edge && near(c, edge, 16)))?.c || null;
    yield;
    // How plain it is around each cell, and which colour that has.
    if (!clear || edge) { dev = new Float32Array(N); v = []; const full = make(Float32Array, new Uint8Array(N), (_, i) => px[i * 4 + 3] < 30 ? 0 : 1), part = yield* blurs(full, w, h, 2);
    for (let j = 0; j < 3; j++) { const a = new Float32Array(N), b = new Float32Array(N); for (let i = 0; i < N; i++) { const x = px[i * 4 + j] * full[i]; a[i] = x; b[i] = x * x; } const m = yield* blurs(a, w, h, 2), q = yield* blurs(b, w, h, 2); for (let i = 0; i < N; i++) { const k = part[i] || 1; m[i] /= k; dev[i] += Math.max(0, q[i] / k - m[i] * m[i]); } v.push(m); yield; } }
  }
  const color = i => [v[0][i], v[1][i], v[2][i]], off = (i, c) => Math.max(Math.abs(px[i * 4] - c[0]), Math.abs(px[i * 4 + 1] - c[1]), Math.abs(px[i * 4 + 2] - c[2])); let is = null, out = null, none = null, plain = false, by = '';
  // The dark ground that most of it is, if all the rest are streets.
  const ground = common(px, N), black = !!edge && Math.max(...edge) < 30 && !(water && Math.max(...water) < 90);
  for (const how of clear ? [edge && 'drawn', ground && 'along', 'cut'].filter(Boolean) : [black && 'drawn', water && 'water', !black && edge && Math.max(...edge) < 64 && 'drawn', edge && 'edge', ground && 'along', 'all'].filter(Boolean)) {
    by = how; cut = how === 'along' || clear && how !== 'drawn'; out = new Uint8Array(N); let land;
    if (how === 'along') {
      let all = 0, n = 0; const on = new Uint8Array(N); for (let i = 0; i < N; i++) if (px[i * 4 + 3] > 200) { all++; if (Math.max(px[i * 4], px[i * 4 + 1], px[i * 4 + 2]) - Math.max(...ground) > 25) on[i] = 1; }
      const near_ = make(Uint8Array, yield* away(on, w, h), d => d > 13 ? 1 : 0); yield; const d = yield* away(near_, w, h); for (let i = 0; i < N; i++) if (d[i] > 8 && px[i * 4 + 3] > 23) n++; else out[i] = 1; yield;
      // Where that is nearly all of it, its ground is what one walks on.
      if (n < all * .04 || n > all * .7) continue;
    }
    else if (how === 'drawn') {
      // What is only hinted at is the dark around it a little lighter; but there are maps all of which is so.
      const M = Math.max(...edge), dull = new Uint8Array(N); none = new Float32Array(N); let n = 0, faint = 0, seen = 0;
      for (let i = 0; i < N; i++) { if (px[i * 4 + 3] < 30) { out[i] = 1; continue; } seen++; if (off(i, edge) < 26) { out[i] = none[i] = 1; continue; } n++; const [x, y, z] = color(i); if (Math.max(x, y, z) - M < 48 && Math.abs(x - y - edge[0] + edge[1]) < 6 && Math.abs(y - z - edge[1] + edge[2]) < 6) { dull[i] = 1; faint++; } }
      yield; if (n < seen * .12 || faint > n * .3) continue; for (let i = 0; i < N; i++) if (dull[i]) out[i] = none[i] = 1;
      // A river is part of the land, though it is as dark as what lies around: only what is wide is left out.
      const d = yield* away(make(Uint8Array, out, x => 1 - x), w, h), core = make(Uint8Array, d, (v, i) => v > 7 || px[i * 4 + 3] < 24 ? 1 : 0); yield; const e = yield* away(core, w, h); for (let i = 0; i < N; i++) if (e[i] > 7.5) out[i] = none[i] = 0; yield;
    } else if (how === 'cut') for (let i = 0; i < N; i++) out[i] = px[i * 4 + 3] < 24 ? 1 : 0;
    else if (how === 'all') for (let i = 0; i < N; i++) out[i] = px[i * 4 + 3] < 30 ? 1 : 0;
    else {
      const top = water && Math.max(...water), wet = c => { const k = top / Math.max(c[0], c[1], c[2], 1); return c[2] > c[0] + 12 && (top > 110 ? near(c, water, 22) : k > .58 && k < 2.4 && near(c.map(x => x * k), water, top * .17) || near(c, water, 46)); };
      const sea = new Float32Array(N), next = []; none = new Float32Array(N);
      for (let i = 0; i < N; i++) { if (!(i & 0x1ffff)) yield; const c = color(i); if (px[i * 4 + 3] < 30 || edge && near(c, edge, far * .8)) out[i] = none[i] = 1; else if (how === 'water' && dev[i] < 170 && wet(c)) out[i] = sea[i] = 1; if (out[i]) next.push(i); }
      yield;
      if (edge) while (next.length) for (const j of beside(next.pop())) if (j >= 0 && !out[j] && dev[j] < 140 && near(color(j), edge, far * 1.3)) { out[j] = none[j] = 1; next.push(j); }
      yield;
      // Between the water and where there is nothing the picture draws an edge of its own.
      if (how === 'water') { const R = Math.round(Math.max(w, h) / 80), a = yield* blurs(sea, w, h, R), b = yield* blurs(none, w, h, R); for (let i = 0; i < N; i++) if (a[i] > .12 && b[i] > .12) out[i] = 1; yield; }
    }
    land = make(Float32Array, out, x => 1 - x);
    if (!cut && how !== 'all') { const a = yield* blurs(land, w, h, 2), b = yield* blurs(make(Float32Array, a, x => x > .99 ? 1 : 0), w, h, 3); for (let i = 0; i < N; i++) if (b[i] < .01) land[i] = 0; yield; }
    land = yield* blurs(land, w, h, 1, 1);
    is = make(Uint8Array, land, x => x > .5 ? 1 : 0); const seen = new Uint8Array(N), pin = new Uint8Array(N); for (const i of pins) pin[i] = 1; let line = 0, done = 0;
    for (let i = 0; i < N; i++) if (!seen[i]) {
      const k = is[i], q = [i]; let ends = false, has = !!cut, long = 0, drawn = 0, side = 0; seen[i] = 1;
      for (let m = 0; m < q.length; m++) { const c = q[m]; if (!(++done & 0xffff)) yield; if (pin[c]) has = true; if (!cut) drawn += dev[c]; const x = c % w; side |= (x ? 0 : 1) | (x < w - 1 ? 0 : 2) | (c < w ? 4 : 0) | (c >= N - w ? 8 : 0); for (const j of beside(c)) if (j < 0) ends = true; else if (is[j] !== k) long++; else if (!seen[j]) { seen[j] = 1; q.push(j); } }
      // What nothing lies on is land only if something is drawn there, and it is more than a line. Small lakes are no holes.
      // Paper all around the map is no land either.
      if (k ? q.length < N * .7 && !has && pins.length > 20 && [7, 11, 13, 14, 15].includes(side) || q.length < (has ? 9 : N * .0002) || !has && (q.length * 2 / long < 8 || drawn / q.length < 30) : !ends && (q.length < N * (cut ? .0004 : .002) || how === 'edge' && q.length * 2 / long < 14)) for (const c of q) is[c] = 1 - k; else if (k) line += long;
    }
    yield;
    if (!cut && how !== 'all') { const wide = how === 'edge', a = yield* blurs(new Float32Array(is), w, h, wide ? 7 : 3), b = yield* blurs(make(Float32Array, a, x => x > .3 ? 1 : 0), w, h, wide ? 6 : 2); for (let i = 0; i < N; i++) if (b[i] > .99 && !(how === 'water' && none?.[i])) is[i] = 1; yield; }
    if (cut || (plain = how === 'all')) break;
    const area = is.reduce((s, x) => s + x, 0), wide = yield* blurs(new Float32Array(is), w, h, 4); let on = 0; for (const i of pins) if (wide[i] > .02) on++;
    if (how === 'edge' && area > N * .85) { if (ground) continue; plain = true; }
    if (area > N * .004 && line / Math.sqrt(area) < 30 && on >= pins.length * .72) break;
    yield;
  }
  const W = w + 2 * ROOM, H = h + 2 * ROOM, wide = new Float32Array(W * H), at = i => (Math.floor(i / w) + ROOM) * W + i % w + ROOM; let shaped = !cut || by === 'along';
  // Where nothing but the files of the picture ends it, its corners are round.
  if (plain || !cut && !edge || cut && is.reduce((s, x) => s + x, 0) > N * .93) { const a = new Float32Array(W * H); for (let i = 0; i < N; i++) a[at(i)] = is[i]; const b = yield* blurs(a, W, H, 9, 9); for (let i = 0; i < N; i++) is[i] = b[at(i)] > .5 ? 1 : 0; shaped = true; yield; }
  // A place that lies in the water has its own small piece of it; elsewhere beside the land one of paper.
  const round = i => { const l = [], x = i % w, y = Math.floor(i / w); for (let a = -3; a < 4; a++) for (let b = -3; b < 4; b++) if (a * a + b * b < 14 && x + b >= 0 && x + b < w && y + a >= 0 && y + a < h) l.push(i + a * w + b); return l; }, lone = pins.filter(i => !is[i]); if (by === 'water') for (const i of lone) for (const j of round(i)) if (px[j * 4 + 3] > 23 && !none[j]) is[j] = 1;
  // The thing itself is a little larger than its land, and has no sharp corners.
  let x0 = w, x1 = 0, y0 = h, y1 = 0, sum = 0, n = 0, alike = 0;
  for (let i = 0; i < N; i++) if (is[i]) { wide[at(i)] = 1; const x = i % w, y = Math.floor(i / w); if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; if (px[i * 4 + 3] > 200) { sum += px[i * 4] * .3 + px[i * 4 + 1] * .59 + px[i * 4 + 2] * .11; n++; if (edge && near([px[i * 4], px[i * 4 + 1], px[i * 4 + 2]], edge, 30)) alike++; } }
  for (const i of lone) for (const j of round(i)) wide[at(j)] = 1;
  yield; const field = byte(make(Float32Array, yield* blurs(yield* away(wide, W, H), W, H, 2, 1), d => .5 + (WIDE - d) / (2 * FALL))), body = make(Uint8Array, field, v => v > 127 ? 1 : 0), cast = byte(yield* blurs(new Float32Array(body), W, H, 9, 9));
  // Beside its shape the colour of the water there, by which the picture tells its coast more finely than the grid does.
  const deep = new Uint8Array(W * H); { const d = yield* away(make(Uint8Array, is, x => 1 - x), w, h); for (let i = 0; i < N; i++) deep[at(i)] = 255 * Math.min(1, Math.max(0, (d[i] - 3.5) / 2)); } yield;
  const mask = new Uint8Array(W * H * 4), soft = !shaped ? null : yield* blurs(new Float32Array(is), w, h, 1);
  if (!shaped) mask.fill(255);
  else if (cut && by !== 'along') for (let i = 0; i < N; i++) mask.set([255, 0, 255, soft[i] * 255], at(i) * 4);
  else {
    const o = make(Float32Array, is, (x, i) => x || px[i * 4 + 3] < 30 ? 0 : 1), m = yield* blurs(o, w, h, 9), c = []; for (let j = 0; j < 3; j++) { c.push(yield* blurs(make(Float32Array, o, (x, i) => x * px[i * 4 + j]), w, h, 9)); }
    const base = edge || water || [0, 0, 0]; for (let i = 0; i < N; i++) { const p = at(i) * 4; for (let j = 0; j < 3; j++) mask[p + j] = m[i] > .004 ? c[j][i] / m[i] : base[j]; mask[p + 3] = soft[i] * 255; }
  }
  return { by, print: by === 'along' || n && sum / n < 60 ? tones(px, is, N, by === 'along' ? ground : null) : null, none: by === 'water' && edge && Math.max(...edge) < 64 && alike < n * .08 ? [...edge.map(v => v / 255), 1] : [0, 0, 0, 0], W, H, body, field, cast, deep, mask, shaped, box: [x0, x1 + 1, y0, y1 + 1], light: n ? sum / n : 160 };
}
/** The dark colour that makes up most of a picture, if one does. */
function common(px, N) {
  const n = new Uint32Array(512); let all = 0; for (let i = 0; i < N; i += 3) if (px[i * 4 + 3] > 200) { all++; n[(px[i * 4] >> 5) << 6 | (px[i * 4 + 1] >> 5) << 3 | px[i * 4 + 2] >> 5]++; } const top = n.indexOf(Math.max(...n)); if (n[top] < all * .5 || Math.max(top >> 6, top >> 3 & 7, top & 7) > 1) return null;
  const c = [0, 0, 0]; let m = 0; for (let i = 0; i < N; i += 3) if (px[i * 4 + 3] > 200 && ((px[i * 4] >> 5) << 6 | (px[i * 4 + 1] >> 5) << 3 | px[i * 4 + 2] >> 5) === top) { m++; for (let j = 0; j < 3; j++) c[j] += px[i * 4 + j]; } return c.map(v => v / m);
}
/** What of a picture that is nearly black is ground, and what is its strongest line, as shares of white; nothing if it has colours of its own. */
function tones(px, is, N, ground) {
  const n = new Uint32Array(256); let all = 0, tint = 0; for (let i = 0; i < N; i++) if (is[i] && px[i * 4 + 3] > 200) { const a = px[i * 4], b = px[i * 4 + 1], c = px[i * 4 + 2], m = Math.max(a, b, c); n[m]++; all++; tint += m - Math.min(a, b, c); } if (!all || tint / all > 14) return null;
  let low = 0, high = 255; for (let i = 1; i < 90; i++) if (n[i] > n[low]) low = i; for (let s = 0; high > 1 && (s += n[high]) < all * .015; high--); return [ground ? Math.max(...ground) / 255 : low / 255, Math.max(high, low + 24) / 255];
}
/** The side of a thing whose edge is where this field crosses its middle: for each piece of it x, y, how far down, and where it looks, of two triangles.
    What looks away is never seen. */
function side(f, W, H, step = 2) {
  const out = [], at = (x, y) => f[y * W + x] - 127.5, cut = (a, b) => a / (a - b), v = (x, y) => f[Math.min(H - 1, Math.max(0, Math.round(y))) * W + Math.min(W - 1, Math.max(0, Math.round(x)))];
  // Each end of a piece looks where the field falls, the same for the piece beside it: so the side stays whole when it is drawn in.
  const looks = ([x, y]) => { const a = v(x - 2, y) - v(x + 2, y), b = v(x, y - 2) - v(x, y + 2), m = Math.hypot(a, b) || 1; return [a / m, b / m]; };
  for (let y = 0; y + step < H; y += step) for (let x = 0; x + step < W; x += step) {
    const a = at(x, y), b = at(x + step, y), c = at(x + step, y + step), d = at(x, y + step), n = (a > 0) + (b > 0) + (c > 0) + (d > 0); if (!n || n === 4) continue;
    const l = []; if (a > 0 !== b > 0) l.push([x + step * cut(a, b), y]); if (b > 0 !== c > 0) l.push([x + step, y + step * cut(b, c)]); if (c > 0 !== d > 0) l.push([x + step * (1 - cut(c, d)), y + step]); if (d > 0 !== a > 0) l.push([x, y + step * (1 - cut(d, a))]);
    if (a + b - c - d < -.2 * Math.hypot(a + d - b - c, a + b - c - d)) continue;
    for (let i = 0; i + 1 < l.length; i += 2) { const [p, q] = [l[i], l[i + 1]], n = looks(p), m = looks(q); for (const [e, z, o] of [[p, 0, n], [q, 0, m], [p, 1, n], [q, 0, m], [q, 1, m], [p, 1, n]]) out.push(e[0] + .5, e[1] + .5, z, o[0], o[1]); }
  }
  return new Float32Array(out);
}

const SEEN = `uniform vec4 lens,view;vec4 seen(vec2 p,float z){float w=1.-(p.y*lens.x+z*lens.y)/lens.z;return vec4((view.x*w+p.x)*view.z-w,w-(view.y*w+p.y*lens.y-z*lens.x)*view.w,w-.1,w);}`;
const FLAT = `precision highp float;attribute vec2 q;uniform vec4 rect,part,over;uniform float z;varying vec2 u,f;varying float far;${SEEN}void main(){gl_Position=seen(rect.xy+q*rect.zw,z);u=part.xy+q*part.zw;f=over.xy+q*over.zw;far=gl_Position.w;}`;
const HEAD = `#ifdef GL_FRAGMENT_PRECISION_HIGH\nprecision highp float;\n#else\nprecision mediump float;\n#endif\nuniform vec3 paper;uniform float pale,alpha;`;
const SHADERS = {
  // A picture on the ground. `soft`: half of how wide an edge is in the field, `rim`: where in it the picture ends, `dodge`: how much lighter it is made.
  // `print`: a picture that is nearly black lies there as if it were printed: its ground in the colour `land`, its lines in `ink`.
  pic: [FLAT, `${HEAD}varying vec2 u,f;varying float far;uniform sampler2D pic,field,mask;uniform float soft,rim,key,dodge,lift,night;uniform vec3 tint,print,land,ink;uniform vec4 none;void main(){vec4 p=texture2D(pic,u);if(p.a<.004)discard;vec3 c=p.rgb/p.a;float a=p.a*smoothstep(rim-soft,rim+soft,texture2D(field,f).r);
    float in_=0.;if(key>.5){vec4 s=texture2D(mask,f);in_=texture2D(field,f).b;float b=4.*s.a*(1.-s.a);a*=clamp(smoothstep(.2,.8,s.a)+(smoothstep(.05,.16,distance(c,s.rgb))-.5)*b*1.1,0.,1.);}
    a*=mix(1.,smoothstep(.06,.13,distance(c,none.rgb)+.2*in_),none.a);if(print.z>.5){float v=max(c.r,max(c.g,c.b));c=v<print.x?mix(land,vec3(1.),.5*(print.x-v)/print.x):mix(land,ink,.8*smoothstep(0.,1.,(v-print.x)/(print.y-print.x)));}else{c=min(c/(1.-dodge),1.);c=clamp(mix(vec3(dot(c,vec3(.3,.59,.11))),c,1.+lift+.3*night)*(1.+lift),0.,1.);}c=mix(c,c*c*(3.-2.*c),.55*night)*tint;c=mix(c,paper,max(pale,.62*smoothstep(1.25,3.2,far)));gl_FragColor=vec4(c,1.)*a*alpha;}`],
  // One colour in a shape: the thing's own top, or its shadow.
  tone: [FLAT, `${HEAD}varying vec2 f;uniform sampler2D field;uniform vec3 tint;uniform float soft,rim,below;void main(){vec4 s=texture2D(field,f);float a=below>.5?s.g:smoothstep(rim-soft,rim+soft,s.r);gl_FragColor=vec4(mix(tint,paper,pale),1.)*a*alpha;}`],
  side: [`precision highp float;attribute vec3 p;attribute vec2 n;uniform vec4 at;uniform float z,shift;varying float v;varying vec2 m;${SEEN}void main(){gl_Position=seen(at.xy+(p.xy-n*shift)*at.z,z-p.z*at.w);v=p.z;m=n;}`, `${HEAD}varying float v;varying vec2 m;uniform vec3 tint;void main(){float k=1.1-.24*v-.09*m.x-.05*(1.-m.y);vec3 c=mix(tint*k,vec3(1.),.75*(1.-smoothstep(0.,.1,v)));gl_FragColor=vec4(mix(c,paper,pale),1.)*alpha;}`],
  lamp: [`precision highp float;attribute vec3 p;uniform vec4 at;uniform vec2 size;varying float k;${SEEN}void main(){gl_Position=seen(at.xy+p.xy*at.z,0.);k=p.z;gl_PointSize=clamp(size.x*(.9+.1*min(p.z,4.))/gl_Position.w,2.,120.);}`, `${HEAD}varying float k;uniform vec2 size;void main(){float r=length(gl_PointCoord-.5)*2.;if(r>1.)discard;float m=min(1.,size.y+.14*(k-1.)),g=r<.3?mix(.9,.36,r/.3):mix(.36,0.,(r-.3)/.7),c=1.-smoothstep(.1,.17,r);vec3 h=mix(vec3(1.,.8,.36),vec3(1.,.68,.22),min(1.,r*1.6));float a=max(g*m,c*.94);gl_FragColor=vec4(mix(h,vec3(1.,.96,.84),c),1.)*a*alpha;}`],
};
/** Draws in space with the graphics card, or is nothing where there is none: then `thing_flat` draws it. What it has lost it makes again from what
    is asked of it: `keep(of, make)` gives what was made for this thing. */
function relief(canvas, redraw) {
  const how = { alpha: true, antialias: true, failIfMajorPerformanceCaveat: true, powerPreference: 'low-power' }, gl = canvas.getContext('webgl2', how) || canvas.getContext('webgl', how); if (!gl) return null;
  const two = !!gl.texStorage2D, most = gl.getParameter(gl.MAX_TEXTURE_SIZE); let made = new WeakMap(), P = {}, quad = null, aniso = null, now = null, lost = false, gen = 0;
  function start() {
    made = new WeakMap(); P = {}; now = null; gen++; aniso = gl.getExtension('EXT_texture_filter_anisotropic');
    for (const [name, two_] of Object.entries(SHADERS)) {
      const p = gl.createProgram(); [gl.VERTEX_SHADER, gl.FRAGMENT_SHADER].forEach((t, i) => { const s = gl.createShader(t); gl.shaderSource(s, two_[i]); gl.compileShader(s); gl.attachShader(p, s); }); ['q', 'p', 'n'].forEach((a, i) => gl.bindAttribLocation(p, i ? i - 1 : 0, a)); gl.linkProgram(p);
      const at = {}; for (let i = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS) - 1; i >= 0; i--) { const u = gl.getActiveUniform(p, i); at[u.name] = gl.getUniformLocation(p, u.name); } P[name] = { p, at, name };
    }
    quad = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, quad); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW); gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }
  canvas.addEventListener('webglcontextlost', e => { e.preventDefault(); lost = true; }); canvas.addEventListener('webglcontextrestored', () => { lost = false; start(); redraw(); }); start();
  /** A texture of a picture, or of cells with their width and height. */
  function texture(from, w, h) {
    const t = gl.createTexture(), W = w || from.naturalWidth || from.width, H = h || from.naturalHeight || from.height, whole = !w && (two || !(W & W - 1) && !(H & H - 1)); gl.bindTexture(gl.TEXTURE_2D, t);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, !w);
    if (w) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, from); else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, from);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, whole ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR);
    if (whole) { gl.generateMipmap(gl.TEXTURE_2D); if (aniso) gl.texParameteri(gl.TEXTURE_2D, aniso.TEXTURE_MAX_ANISOTROPY_EXT, 6); } return t;
  }
  const keep = (of, make) => { let t = made.get(of); if (!t) made.set(of, t = make()); return t; };
  function use(name, set) {
    const { p, at } = P[name]; if (now !== name) { gl.useProgram(p); now = name; gl.uniform4f(at.lens, ...eye.lens); gl.uniform4f(at.view, ...eye.view); gl.uniform3f(at.paper, ...eye.paper); }
    let unit = 0; for (const k in set) { const v = set[k], u = at[k]; if (u === undefined) continue; if (typeof v === 'number') gl.uniform1f(u, v); else if (v instanceof WebGLTexture) { gl.activeTexture(gl.TEXTURE0 + unit); gl.bindTexture(gl.TEXTURE_2D, v); gl.uniform1i(u, unit++); } else gl[`uniform${v.length}f`](u, ...v); }
  }
  let eye = null;
  return {
    most, texture, keep, get lost() { return lost || gl.isContextLost(); }, get gen() { return gen; }, free: t => gl.deleteTexture(t),
    drop: of => { const t = made.get(of); if (t instanceof WebGLTexture) gl.deleteTexture(t); made.delete(of); },
    /** Begins a picture of so many real pixels, of a window of w by h, seen so. */
    begin(W, H, w, h, { o, t, d }, paper) {
      if (canvas.width !== W || canvas.height !== H) { canvas.width = W; canvas.height = H; } gl.viewport(0, 0, W, H); gl.depthMask(true); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT); now = null;
      eye = { lens: [Math.sin(t * Math.PI / 180), Math.cos(t * Math.PI / 180), d, 0], view: [o[0], o[1], 2 / w, 2 / h], paper };
    },
    flat(name, set) { use(name, set); gl.disable(gl.DEPTH_TEST); gl.bindBuffer(gl.ARRAY_BUFFER, quad); gl.enableVertexAttribArray(0); gl.disableVertexAttribArray(1); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0); gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4); },
    /** Its sides, or its lamps: numbers that stay with the card. */
    many(name, list, set) {
      if (!list.length) return; use(name, set); const lamps = name === 'lamp', wide = lamps ? 12 : 20; gl.bindBuffer(gl.ARRAY_BUFFER, keep(list, () => { const b = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, list, gl.STATIC_DRAW); return b; }));
      gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, wide, 0); if (lamps) { gl.disable(gl.DEPTH_TEST); gl.disableVertexAttribArray(1); gl.drawArrays(gl.POINTS, 0, list.length / 3); return; }
      gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 2, gl.FLOAT, false, wide, 12); gl.enable(gl.DEPTH_TEST); gl.clear(gl.DEPTH_BUFFER_BIT); gl.drawArrays(gl.TRIANGLES, 0, list.length / 5);
    },
  };
}


export function ground({ tell, changed, beyond, tapped = () => false }) {
  const canvas = document.createElement('canvas'), g = canvas.getContext('2d'), sheet = document.createElement('canvas'), solid = document.createElement('canvas');
  // The light it lies in: that of the game.
  solid.style.background = 'radial-gradient(60% 50% at 22% 82%,rgb(var(--pa)),rgb(var(--pa)/0)),linear-gradient(rgb(var(--pa)) 6%,rgb(var(--pb)) 46%,rgb(var(--land)/.55)),rgb(var(--pb))';
  let all = null, file = '', edition = '', plugin = '', now = null, names = {}, asked = '', skin = { accent: '#fff', ink: '20 22 44', paper: '244 245 251', mist: [222, 226, 240], mid: '120 130 170' }, veil = null, dirty = false, first = true, chosen = null, serial = 0, counted = '', seen = [];
  /** The chart that is seen, the point in the middle, and pixels for a metre; of each chart where it was left. */
  let at = { chart: 0, x: 0, y: 0, k: 1, o: MID, low: 0 }, flight = null;
  /** What the page wants to see: the kinds that come back or the others, places with these words, a way, where the player is. */
  let mode = false, high = 0, find = '', line = null, here = null, leads = '';
  /** What the player works with on this ground: it draws in place of the marks, and gets his hand first. See `hold`. */
  let tool = null, grabbed = null, corner = 0;
  /** What always lies there, small, below the marks: `draw` gives each as `[{sign: id}, x, y]`, `touch` gets the id of the one he wants, and
      `over` draws on the marks. */
  let signs = null, only = null;
  /** What the page itself shows of the plugin's pictures, the last so many: the map does not draw them, and asks for them all the same. */
  const ASKS = 24, asks = new Set();
  const left = new Map(), images = new Map(), wants = new Set(), plates = new Set(), icons = new Map(), plans = new Map(), whole = new Map(), words = new Map(), seas = new Map();

  const bits = t => Uint8Array.from(atob(t), c => c.charCodeAt(0)), has = i => !!(now.bits[i >> 3] & 128 >> (i & 7)) && !(now.until[all.places[i].id] <= Date.now());
  /** Milliseconds after which one of this kind has grown again, 0 if nobody knows; as `every` in data.rs of plugins/collect. */
  const grows = k => k.again ? ({ day: 24, week: 168 }[k.every] || (k.every > 0 ? k.every : 0)) * 36e5 : 0;
  const scale = () => Math.min(devicePixelRatio || 1, 2) * (Number(document.getElementById('win').style.zoom) || 1);
  /** A picture of the plugin's, or null as long as it is not there. */
  function picture(name) {
    if (!name) return null;
    wants.add(name);
    const n = names[name]; if (!n) return null;
    let i = images.get(name);
    if (!i || i.of !== n) { i = Object.assign(new Image(), { of: n }); i.onload = () => i.decode().catch(() => {}).then(() => { i.ready = true; redraw(); }); i.src = 'shelf/' + n; }
    // The one used last stands last, so that the oldest go first.
    images.delete(name); images.set(name, i);
    if (images.size > 400) images.delete(images.keys().next().value);
    return i.ready ? i : null;
  }
  function redraw() { if (!dirty) { dirty = true; requestAnimationFrame(paint); } }

  // ---- what there is

  async function load(name) {
    const d = await (await fetch('shelf/' + name)).json();
    if (name !== file) return;
    const ids = l => new Map(l.map((e, i) => [e.id, i])), charts = ids(d.charts), kinds = ids(d.kinds), areas = ids(d.areas);
    const aerial = new Map(d.charts.filter(c => c.aerial).map(c => [c.id, c.picture]));
    // As `around` in data.rs of plugins/collect.
    const around = p => aerial.has(p.chart) ? `${aerial.get(p.chart)}#${(p.x - 40).toFixed(1)},${(p.y - 22.5).toFixed(1)},80,45,o` : '';
    d.places = d.places.map((p, i) => ({ ...p, photo: p.photo || around(p), i, kind_: p.kind, kind: kinds.get(p.kind), area: areas.get(p.area), on: [charts.get(p.floor ?? p.chart)], also: (p.or || []).map(c => charts.get(c)) }));
    d.areas.forEach(a => { a.up = areas.get(a.in); a.kids = []; }); d.areas.forEach((a, i) => { if (a.up !== undefined) d.areas[a.up].kids.push(i); });
    d.kinds.forEach((k, i) => { k.i = i; k.grows = grows(k); });
    d.charts.forEach((c, i) => { c.i = i; c.of = c.area === undefined ? null : areas.get(c.area); c.pile = null; c.places = []; });
    for (const p of d.places) for (const c of p.on) d.charts[c].places.push(p);
    d.chart = charts; d.place = new Map(d.places.map(p => [p.id, p]));
    // Charts of one world have the same metres. The one that is no floor of an area is what one sees first.
    const by = new Map(); for (const c of d.charts) { const w = String(c.world ?? ''); if (!by.has(w)) by.set(w, []); by.get(w).push(c); }
    const lies = c => c.under || c.stack || c.of !== null;
    d.worlds = [...by.values()].map(charts => { const flat = charts.filter(c => !lies(c)).sort((a, b) => b.places.length - a.places.length); return { charts, main: flat[0] || charts[0], piles: [] }; });
    // Those that lie above each other, in the order of the file: from the top. A stack is one, else the floors of an area are.
    for (const w of d.worlds) {
      const by = new Map(); for (const c of w.charts) if (c !== w.main) { const key = c.stack ? 's' + c.stack : c.of !== null ? 'a' + c.of : 'c' + c.id; if (!by.has(key)) by.set(key, []); by.get(key).push(c); }
      w.piles = [...by.values()].map(l => ({ charts: l, name: (l[0].name || d.areas[l[0].of]?.name || l[0].floor || '').replace(/·/g, ' ') })); for (const o of w.piles) for (const c of o.charts) c.pile = o;
      // Some have no ground: nothing lies on it.
      w.bare = w.piles.length > 0 && !w.main.places.length;
    }
    d.worlds.forEach((w, i) => { w.i = i; for (const c of w.charts) c.in = i; const n = new Map(); for (const c of w.charts) for (const p of c.places) { const a = top(d, p.area); n.set(a, (n.get(a) || 0) + 1); } const [most] = [...n].sort((a, b) => b[1] - a[1]); w.top = most ? most[0] : null; });
    d.doors = doors(d); d.names = (d.names || []).map(n => ({ ...n, c: charts.get(n.chart) })).filter(n => n.c !== undefined);
    // The same ground with other places on it stays as it is seen: his own map is laid anew after every change.
    const old = all, same = !!old && old.charts.length === d.charts.length && old.charts.every((c, i) => c.id === d.charts[i].id && c.floor === d.charts[i].floor && c.picture === d.charts[i].picture), it = same && chosen !== null ? old.places[chosen]?.id : null;
    all = d; veil = null; icons.clear(); serial++; chosen = it ? d.place.get(it)?.i ?? null : null;
    for (const w of d.worlds) w.name = named(w);
    if (!same) { gone = null; at = { ...at, chart: 0 }; whole.clear(); shed(); first = true; left.clear(); flight = null; }
  }
  const top = (d, a) => { while (d.areas[a].up !== undefined) a = d.areas[a].up; return a; };
  /** What a world is called: as its chart is, or as where most of its places are; nothing if there is only this one. */
  function named(w) {
    if (w.main.name && !/^\d+$/.test(w.main.name)) return w.main.name;
    const n = new Map(); for (const p of w.main.places) n.set(p.area, (n.get(p.area) || 0) + 1);
    const [most] = [...n].sort((a, b) => b[1] - a[1]); if (!most) return w.main.name || '';
    return most[1] > w.main.places.length * .6 ? all.areas[most[0]].name : all.worlds.length > 1 ? '大世界' : '';
  }
  /** The ways in and out: from a lamp or a place onto a floor or another map, and from there back again. */
  function doors(d) {
    const spots = new Map([...(d.lamps || []).map(l => [l.id, { x: l.x, y: l.y, c: d.chart.get(l.floor ?? l.chart) }]), ...d.places.map(p => [p.id, { x: p.x, y: p.y, c: p.on[0] }])]), areas = new Map(d.areas.map((a, i) => [a.id, i])), out = new Map();
    const put = (c, o) => { const key = `${c} ${o.x} ${o.y}`; if (!out.has(key)) out.set(key, { ...o, c }); };
    for (const l of d.links || []) {
      const [a, b] = l.one || spots.has(l.from) ? [l.from, l.to] : [l.to, l.from], s = spots.get(a); if (!s || s.c === undefined || spots.has(b)) continue;
      const area = areas.get(b), charts = area !== undefined ? d.charts.filter(c => c.of === area) : d.chart.has(b) ? [d.charts[d.chart.get(b)]] : []; if (!charts.length || charts.some(c => c.i === s.c)) continue;
      put(s.c, { x: s.x, y: s.y, to: charts.map(c => c.i) });
      if (!l.one) for (const c of charts) if (c.in === d.charts[s.c].in) put(c.i, { x: s.x, y: s.y, to: [s.c] });
    }
    return [...out.values()];
  }
  /** A floor's name, and which one it is, if its name says so. */
  function floor(c) {
    const f = c.floor || '', o = '零一二三四五六七八九十', m = /^(B|-|地下)?\s*(\d+|[一二三四五六七八九十]+)\s*[层楼Ff]?$/.exec(f), n = m && (o.indexOf(m[2]) > 0 ? o.indexOf(m[2]) : +m[2]);
    return { chart: c.i, name: c.pile ? f || c.pile.name : '地面', no: m && n ? (m[1] ? -n : n) : null, area: c.pile ? c.pile.name : null, left: c.left || 0 };
  }
  /** Where a pile lies: what its floors take up, or what lies on them. */
  function lies(o) {
    if (o.at) return o.at; const own = o.charts.filter(c => c.within).map(extent), l = o.charts.flatMap(c => c.places), b = own.length ? own : l.length ? [around(l)] : o.charts.map(extent);
    const [x0, x1, y0, y1] = [Math.min(...b.map(e => e[0])), Math.max(...b.map(e => e[1])), Math.min(...b.map(e => e[2])), Math.max(...b.map(e => e[3]))], is = { x: (x0 + x1) / 2, y: (y0 + y1) / 2, wide: Math.max(x1 - x0, y1 - y0) };
    if (own.length || l.length) o.at = is; return is;
  }
  /** The pile that he is on, or the one nearest to the middle; where there are many, only one that is not too small there. */
  function pile() {
    const c = all.charts[at.chart], l = all.worlds[c.in].piles; if (c.pile || !l.length) return c.pile;
    const [w, h] = size(), few = l.length < 7, near = l.map(o => { const e = lies(o); return [o, Math.hypot(e.x - at.x, e.y - at.y) * at.k, e.wide * at.k]; }).filter(([, d, wide]) => few || d < Math.min(w, h) * .45 && wide > Math.min(w, h) * .08).sort((a, b) => a[1] - b[1])[0];
    return near ? near[0] : null;
  }
  /** The floors to choose from: those that lie above each other here, and the ground between them. The highest first. */
  function floors() {
    const o = all && pile(); if (!o) return null;
    const w = all.worlds[o.charts[0].in], l = o.charts.map(floor); if (w.bare) return l;
    // Beside the ground stands what lies around there, not on all of the map.
    if (!o.home) { const n = new Map(); for (const c of o.charts) for (const p of c.places) n.set(p.area, (n.get(p.area) || 0) + 1); const of = o.charts[0].of, [most] = [...n].sort((a, b) => b[1] - a[1]); let a = of !== null ? all.areas[of].up : most?.[0]; o.home = a === undefined ? null : under_area(a); }
    const ground = floor(w.main); if (o.home) ground.left = (w.main.shows || []).reduce((n, p) => n + (o.home.has(p.area) && !p.maybe ? p.count || 1 : 0), 0);
    l.splice(o.charts.reduce((n, c, i) => c.above ? i + 1 : n, 0), 0, ground); return l;
  }

  /** Of each area which kinds are wanted there, or null if it is none of those that he collects in. What lies within goes with it, unless it is one itself. */
  function wanted() {
    const set = l => { const s = new Set(l); return all.kinds.map(k => s.has(k.id)); }, any = set(now.kinds), picks = new Map(now.picks.map(p => [p.area, set(p.kinds)]));
    const of = all.areas.map((_, i) => { if (!picks.size) return any; for (let a = i; a !== undefined; a = all.areas[a].up) { const l = picks.get(all.areas[a].id); if (l) return l; } return null; });
    return { any, of: a => a === undefined ? any : of[a] };
  }
  /** How much there is to do: on each world for each area with what lies in it, and on each chart; and what is drawn. */
  function count() {
    if (!all || !now) return;
    const want = wanted(), on = want.any, off = all.areas.map((_, i) => !want.of(i)), q = find.toLowerCase();
    const cn = all.charts.map(c => !!q && !!c.pile && `${c.pile.name} ${c.floor || ''}`.toLowerCase().includes(q)), kn = all.kinds.map(k => !!q && k.name.toLowerCase().includes(q)), an = all.areas.map(a => !!q && a.name.toLowerCase().includes(q));
    const area = all.worlds.map(() => all.areas.map(() => [0, 0])), hits = [], left = [0, 0]; let sum = 0;
    for (const c of all.charts) { c.left = 0; c.shows = []; c.gone = []; }
    // Floors that look alike are told apart by nobody: the one place that he is led to is seen on each of them where he may be.
    const led = all.place.get(leads), mine_ = here && all.chart.get(here.on || here.chart); for (const p of [all.led, led]) if (p) p.on = [p.on[0]]; all.led = led || null; if (led?.also?.includes(mine_)) led.on = [led.on[0], mine_];
    for (const p of all.places) {
      if (p.cut) continue;
      const got = has(p.i), k = all.kinds[p.kind], ours = !!k.again === mode, n = p.count || 1, own = area[all.charts[p.on[0]].in], for_ = want.of(p.area), goes = !!for_ && for_[p.kind];
      if (!got && goes && !p.maybe) { sum += n; left[k.again ? 1 : 0] += n; }
      if (only) { if (only.has(p.id) && !got) { for (const c of p.on) all.charts[c].shows.push(p); } continue; }
      if (q) {
        if (got || !(kn[p.kind] || an[p.area] || cn[p.on[0]] || `${p.name || ''}${p.at || ''}${p.way || ''}${p.tip || ''}`.toLowerCase().includes(q))) continue;
        hits.push(p); for (const c of p.on) all.charts[c].shows.push(p); continue;
      }
      if (!(for_ || on)[p.kind] || !ours) continue;
      for (let a = p.area; a !== undefined; a = all.areas[a].up) { if (p.maybe) break; own[a][0] += got ? n : 0; own[a][1] += n; }
      if (got && k.grows && goes) for (const c of p.on) all.charts[c].gone.push(p);
      if (!got && goes) { if (!p.maybe) all.charts[p.on[0]].left += n; for (const c of p.on) all.charts[c].shows.push(p); }
    }
    Object.assign(all, { off, want, area, sum, left, hits, named: q ? all.names.filter(n => n.text.toLowerCase().includes(q)) : [] }); serial++;
    // What grows again is there again by itself; the clock of a PC that slept has gone on meanwhile, so it is looked at now and then.
    clearTimeout(count.t); let next = Infinity; for (const id in now.until) if (now.until[id] > Date.now()) next = Math.min(next, now.until[id]);
    if (next < Infinity) count.t = setTimeout(() => { count(); redraw(); changed(); }, Math.min(next - Date.now() + 20, 6e4));
  }

  /** Places as the player changes them, before the host has laid his map anew: `[id, place]` each, with null for one that is gone, or `cut` in
      one that is gone and has to be known where it lay. What is not said of one stays. Kinds that are not there yet come first, as `kinds`. A place keeps its number, for what is collected goes by it. */
  function alter(list, kinds = []) {
    if (!all) return;
    for (const k of kinds) { const o = all.kinds.find(o => o.id === k.id); if (o) Object.assign(o, k); else all.kinds.push({ ...k, i: all.kinds.length }); }
    const kind = new Map(all.kinds.map(k => [k.id, k.i])), touched = new Set();
    for (const [id, v] of list) {
      let p = all.place.get(id);
      if (p && !p.cut) for (const c of p.on) touched.add(c);
      if (!v) { if (p) p.cut = true; continue; }
      if (!p) { p = { id, i: all.places.length, photo: '', on: [0], also: [], area: 0 }; all.places.push(p); all.place.set(id, p); }
      const { kind: k, chart: c, cut = false, ...rest } = v; Object.assign(p, rest, { cut });
      if (k !== undefined && kind.has(k)) p.kind = kind.get(k);
      if (c !== undefined && all.chart.has(c) && all.charts[p.on[0]].id !== c) p.on = [all.chart.get(c)];
      // The area of the nearest one, until the host says it.
      if (v.x !== undefined) { let d = Infinity; for (const o of all.charts[p.on[0]].places) { const n = Math.hypot(o.x - p.x, o.y - p.y); if (o !== p && !o.cut && n < d) { d = n; p.area = o.area; } } }
      for (const c of p.on) touched.add(c);
    }
    if (touched.size) { const own = new Map([...touched].map(c => [c, []])); for (const p of all.places) if (!p.cut) for (const c of p.on) own.get(c)?.push(p); for (const [c, l] of own) { all.charts[c].places = l; all.charts[c].wide = null; } }
    count(); redraw();
  }

  // ---- where one is

  const open_at = () => { const [w, h] = size(); return Math.max(w, h) * OPEN; };
  /** Asked once for each picture: the page would be laid out anew each time. */
  let sized = null;
  const size = () => { const e = canvas.parentNode; return sized || (e ? [e.clientWidth, e.clientHeight] : [0, 0]); };
  const widths = new Map(), width = (t, font) => { const k = font + t; let w = widths.get(k); if (w === undefined) { if (widths.size > 5000) widths.clear(); g.font = `${font} ${FONT}`; widths.set(k, w = g.measureText(t).width); } return w; };
  /** The edges of some places, without the few that lie far from all others. */
  function around(places) {
    const edge = key => { const v = Float64Array.from(places, p => p[key]).sort(), n = v.length, cut = Math.floor(n * .01); return [v[cut], v[n - 1 - cut]]; };
    return [...edge('x'), ...edge('y')];
  }
  /** The edges of most of them: a few that lie far across the water are no reason to look at the water. */
  function most_of(places) {
    let l = places; for (const key of ['x', 'y', 'x', 'y']) {
      const v = l.map(p => p[key]).sort((a, b) => a - b), n = v.length, all_ = v[n - 1] - v[0]; let cut = null, side = 0;
      for (let i = 1; i < n; i++) if (Math.min(i, n - i) < n * .25 && v[i] - v[i - 1] > all_ * .22) { cut = (v[i] + v[i - 1]) / 2; side = i < n / 2 ? 1 : -1; } if (cut !== null) l = l.filter(p => (p[key] - cut) * side > 0);
    } return around(l);
  }
  /** At least a good part of its chart around a few places: of two in one corner nobody would see where that is. */
  const roomy = ([x0, x1, y0, y1], [a0, a1, b0, b1], part = .75) => { const wide = (a, b, from, to) => { const m = Math.min(to - from, Math.max((to - from) * part, b - a)), x = Math.min(to - m / 2, Math.max(from + m / 2, (a + b) / 2)); return m > b - a ? [x - m / 2, x + m / 2] : [a, b]; }; return [...wide(x0, x1, a0, a1), ...wide(y0, y1, b0, b1)]; };
  /** The edges of what is drawn of a chart, or of what lies on it. */
  function extent(c) {
    if (c.within) { const [x, y, w, h] = c.within; return [x, x + w, y, y + h]; }
    const plan = picture_plan(c.i), l = plan?.levels[0]?.tiles, box = whole.get(`${c.i} ${WHOLE}`)?.box;
    if (box) return [box[0], box[0] + box[2], box[1], box[1] + box[3]];
    if (plan?.within) { const [x, y, w, h] = plan.within; return [x, x + w, y, y + h]; }
    if (l?.length && l[0].length > 3) return [Math.min(...l.map(t => t[1])), Math.max(...l.map(t => t[1] + t[3])), Math.min(...l.map(t => t[2])), Math.max(...l.map(t => t[2] + t[4]))];
    if (l?.length) { const p = picture(l[0][0]), per = plan.levels[0].per; if (p) return [l[0][1], l[0][1] + p.naturalWidth * per, l[0][2], l[0][2] + p.naturalHeight * per]; }
    return c.places.length ? around(c.places) : [-50, 50, -50, 50];
  }
  function sight([x0, x1, y0, y1], most = 12) {
    if (lean()) { const s = fill([x0, x1, y0, y1], frame(true)); return { ...s, k: Math.min(most, s.k) }; }
    // On a phone held upright the scale of the floors takes the right edge, the bar the top and the dial the bottom.
    const [w, h] = size(), wide = Math.max(x1 - x0, 60), high = Math.max(y1 - y0, 60), tall = w < h, edge = tall ? 56 : 0, top = tall ? 100 : 0, foot = tall ? corner * .8 : 0, k = Math.min(most, (w - edge) * .84 / wide, (h - top - foot) * (tall ? .9 : .8) / high);
    return { x: (x0 + x1) / 2 + edge / 2 / k, y: (y0 + y1) / 2 + (foot - top) / 2 / k, k };
  }
  /** The window is always full of map: what it shows can be no larger than the ground of the chart, and never lies beside it. On a window
      that is much wider than the map, or much higher, all of it matters more; a phone held upright shows a part. Only the corner under the dial
      may lie beside it, nearer by, on a floor or on a phone: what is at that end of the map could never be seen else. */
  function held(goal, chart = at.chart) {
    if (lean()) {
      // The land in space lies in the light around it: only its middle never leaves the window.
      const s = stage(chart), b = s.box, a = s.all, k = Math.max(Math.min(goal.k, closest(chart)), a.k * .94), in_ = (v, from, to, off) => { const m = (to - from) / 2 * Math.min(1, a.k / k) ** 1.5, d = off * a.k / k; return Math.min(to - m + d, Math.max(from + m + d, v)); };
      return { ...goal, k, x: in_(goal.x, b[0], b[1], a.x - (b[0] + b[1]) / 2), y: in_(goal.y, b[2], b[3], a.y - (b[2] + b[3]) / 2) };
    }
    const c = all.worlds[all.charts[chart].in].main, [w, h] = size(); if (!w || !picture_plan(c.i)?.levels[0]?.tiles.length) return goal;
    const [x0, x1, y0, y1] = extent(c), a = w / (x1 - x0), b = h / (y1 - y0), full = Math.max(a, b), least = w < h || full < Math.min(a, b) * 1.3 ? full : Math.min(a, b), k = Math.max(goal.k, least);
    const in_ = (v, from, to, half) => to - from > half * 2 ? Math.min(to - half, Math.max(from + half, v)) : (from + to) / 2;
    const off = corner * .8 / k * (chart === c.i && w >= h ? Math.min(1, (k / least - 1) * 2) : 1);
    return { ...goal, k, x: in_(goal.x, x0 - off, x1, w / 2 / k), y: in_(goal.y, y0, y1 + off, h / 2 / k) };
  }
  /** The chart that the player is on. */
  const stood = () => here && all.charts[all.chart.get(here.on || here.chart) ?? all.chart.get(here.chart)];
  /** As much of these places as there is room for: around the player, if it is not all. */
  function whole_of(places, chart) {
    if (lean()) {
      const s = stage(chart), [w, h] = size(), he = stood(), mid = key => places.map(p => p[key]).sort((a, b) => a - b)[places.length >> 1];
      return held(w < h ? { ...s.home, x: he?.in === all.charts[chart].in ? here.x : mid('x') } : s.home, chart);
    }
    const s = sight(around(places)), k = held({ ...at, ...s }, chart).k, he = stood();
    return held(k > s.k * 1.05 && he && he.in === all.charts[chart].in ? { ...s, x: here.x, y: here.y } : s, chart);
  }
  /** What is looked at may stand in the middle also where the ground ends. */
  const loose = () => chosen !== null || !!tool?.free;
  function to(goal, chart = at.chart, area = null) {
    if (chosen === null) goal = { o: MID, low: 0, ...goal }; if (!loose()) goal = held({ ...at, ...goal }, chart);
    if (chart !== at.chart) { left.set(at.chart, { ...at, o: MID, low: 0 }); at = { ...at, ...goal, chart }; flight = null; veil = null; }
    else if (calm.matches || document.hidden) { Object.assign(at, goal); flight = null; }
    else flight = { from: { ...at }, to: { ...at, ...goal }, t: performance.now(), ms: goal.low !== undefined && goal.low !== at.low ? 640 : 420 };
    gone = area; redraw(); changed();
  }
  function fly_on() {
    if (!flight) return;
    const t = Math.min(1, (performance.now() - flight.t) / flight.ms), e = 1 - (1 - t) ** 3, { from, to } = flight, k = from.k * (to.k / from.k) ** e;
    // The point that both have in common stays, or it would seem to swing.
    const f = Math.abs(to.k - from.k) < 1e-6 ? e : (1 / k - 1 / from.k) / (1 / to.k - 1 / from.k);
    if (t < 1) { Object.assign(at, { k, x: from.x + (to.x - from.x) * f, y: from.y + (to.y - from.y) * f, o: mix(from.o, to.o, e), low: from.low + (to.low - from.low) * e }); redraw(); } else { Object.assign(at, to); flight = null; changed(); }
  }
  /** What the player wants to collect, on the chart where most of it lies, or where he is. */
  function begin() {
    if (!size()[0]) return;
    first = false;
    const on = all.charts.filter(c => c.shows?.length).sort((a, b) => b.shows.length - a.shows.length)[0] || all.worlds[0].main, own = stood(), c = own?.pile ? own : entry(all.worlds[(own || on).in]);
    at = { ...at, chart: c.i }; settle(); setTimeout(changed);
  }
  /** All of the present chart, or of the one area, as long as he has not moved it. */
  function settle() { const c = all.charts[at.chart], a = raised(), l = gone !== null && a === null ? within_(gone, c) : []; at = l.length ? { ...at, ...held(view_of(gone, c, l)) } : a !== null ? { ...at, ...held(sight(around(within_(a, c)))) } : { ...at, ...whole_of(c.shows?.length ? c.shows : c.places.length ? c.places : [{ x: 0, y: 0 }], c.i) }; settle.at = { ...at }; }
  const settled = () => !!settle.at && !flight && ['x', 'y', 'k', 'chart'].every(n => settle.at[n] === at[n]);
  /** Where one comes onto a world: on its ground, or where it has none on the floor with the most to do. */
  const entry = w => w.bare ? most(w.piles.flatMap(o => o.charts)) : w.main, most = l => l.reduce((a, b) => (b.left || 0) > (a.left || 0) ? b : a);
  /** That one of the world he is in. */
  const gate = () => entry(all.worlds[all.charts[at.chart].in]).i;
  function see(chart) { let c = all?.charts[chart]; if (!c) return; if (c === all.worlds[c.in].main) c = entry(all.worlds[c.in]); chart = c.i; chosen = null; const l = left.get(chart); to(l || sight(!c.places.length ? extent(c) : lean() ? roomy(around(c.places), stage(chart).box) : around(c.places)), chart); if (!l) settle.at = { ...at }; }
  /** Goes to where these are, places or whatever says its `chart`: on this chart if one of them lies there, to all of them, or where the window
      cannot show all to the one nearest their middle. `calmly`: stays if one is in sight already. */
  function reach(places, calmly) {
    const [w, h] = size(), on = (p, c) => p.on ? p.on.includes(c.i) : p.chart === c.id, n = all.charts.map(c => places.filter(p => on(p, c)).length), chart = n[at.chart] ? at.chart : n.indexOf(Math.max(...n)); if (!n[chart]) return;
    const l = places.filter(p => on(p, all.charts[chart])), sees = v => { const E = eye({ ...at, ...v }); return l.some(p => { const [x, y] = E.see(p.x, p.y); return Math.abs(x - w / 2) < w / 2 - 40 && Math.abs(y - h / 2) < h / 2 - 60; }); };
    if (calmly && chart === at.chart && sees(aimed())) return;
    const [x0, x1, y0, y1] = around(l), v = held({ ...at, ...sight([x0 - 150, x1 + 150, y0 - 150, y1 + 150]) }, chart), far = p => Math.hypot(p.x - v.x, p.y - v.y);
    chosen = null; to(sees(v) ? v : { ...v, ...(({ x, y }) => ({ x, y }))(l.reduce((a, b) => far(b) < far(a) ? b : a)) }, chart);
  }
  const world = () => all.charts[at.chart].in;
  /** What there is of each kind in an area with all that lies in it, or with null anywhere: collected, and all. `but`: areas that count for themselves. */
  function tally(a, but = []) {
    if (tally.key !== serial) {
      const of = all.areas.map(() => null), rest = new Map(); tally.key = serial; tally.of = of; tally.rest = rest;
      for (const p of all.places) { if (p.cut || p.maybe) continue; const l = p.area === undefined ? rest : of[p.area] || (of[p.area] = new Map()), n = p.count || 1, c = l.get(p.kind) || [0, 0]; if (has(p.i)) c[0] += n; c[1] += n; l.set(p.kind, c); }
    }
    const sum = all.kinds.map(() => [0, 0]), add = l => { if (l) for (const [k, [got, n]] of l) { sum[k][0] += got; sum[k][1] += n; } };
    if (a === null) { tally.of.forEach(add); add(tally.rest); } else { const less = new Set(but.flatMap(b => [...under_area(b)])); for (const i of under_area(a)) if (!less.has(i)) add(tally.of[i]); }
    return sum;
  }
  /** What an area says of itself: all that belongs to it, also what lies in another world, as 层岩巨渊 does of 璃月. */
  const amount = a => { const [got, n] = all.area.reduce(([g, n], w) => [g + w[a][0], n + w[a][1]], [0, 0]); return { n: n - got, all: n }; };
  const under_area = a => { const s = new Set([a]), go = i => all.areas[i].kids.forEach(k => { s.add(k); go(k); }); go(a); return s; };
  /** The area that he went to, until he moves the map himself: at the edge of the map its middle is not that of the window. */
  let gone = null;
  const aimed = () => flight ? flight.to : at;
  /** To an area, on the present chart if it lies there. */
  const within_ = (a, c) => { const own = under_area(a); return c.places.filter(p => own.has(p.area)); };
  function view_of(a, c, l) {
    const e = most_of(l), s = sight(lean() ? roomy(e, stage(c.i).box, l.length === c.places.length ? .9 : .3) : e), wide = Math.max(e[1] - e[0], e[3] - e[2], 60);
    // Near enough that it opens.
    return { ...s, k: Math.min(12, lean() ? view.only != null ? s.k : Math.max(s.k, c.pile ? 0 : open_at() * .92 / wide, stage(c.i).day * 1.02) : Math.max(s.k, open_at() * 1.1 / wide)) };
  }
  function fly(a) {
    const of = c => within_(a, c); let c = all.charts[at.chart], l = of(c);
    if (!l.length) { c = all.charts.map(c => [c, of(c).length]).sort((a, b) => b[1] - a[1])[0][0]; l = of(c); if (!l.length) return; }
    to(view_of(a, c, l), c.i, a); settle.at = { ...aimed() };
  }

  // ---- seen in space

  /** How the page wants it seen: null is the flat map, else leant back with one area raised out of the rest, or none. A place that is chosen is looked
      at from low down. `o`: where in the window the point `at` is, `low`: how far down the eye has come. */
  let view = null, space, mood = { dusk: 0, up: 0, there: 0, t: 0 }, piece = null, lamps = null, before = null;
  const slabs = new Map(), late = new Map(), cards = new Map(), fresh = [];
  /** Whether it is the land on the map page; whether the graphics card draws it: where none does it lies there flat, cut out of the same picture. */
  const lean = () => !!view, strong = () => !!space && !space.lost, sm = (a, b, v) => { const t = Math.min(1, Math.max(0, (v - a) / (b - a))); return t * t * (3 - 2 * t); }, mix = (a, b, k) => a.map((v, i) => v + (b[i] - v) * k), rgb = t => t.split(' ').map(v => v / 255);
  /** Whoever looks at the ground from here. */
  function eye(v = at) {
    const [w, h] = size(); if (!lean()) return above({ c: [v.x, v.y], o: [w / 2, h / 2], s: v.k });
    const o = v.o || MID, low = v.low || 0, s = stage(v.chart), t = !strong() ? 0 : (w < h ? BACK - 2 : BACK) - 16 * sm(Math.log2(s.home.k * 5), Math.log2(s.home.k * 24), Math.log2(v.k));
    return Object.assign(above({ c: [v.x, v.y], o: [o[0] * w, o[1] * h], s: v.k, t: strong() ? t + (LOW - t) * low : 0, d: Math.max(w, h) * (1.5 - .73 * low) }), { o: [o[0] * w, o[1] * h], t: strong() ? t + (LOW - t) * low : 0, d: Math.max(w, h) * (1.5 - .73 * low) });
  }
  /** The ground under a point of the window; above the horizon that near it. */
  function ground_at(E, x, y) { return E.back(x, E.t ? Math.max(y, E.o[1] - .8 * E.d / Math.tan(E.t * Math.PI / 180)) : y); }
  /** The place where a box of the ground fills this part of the window, seen leant back. */
  function fill(b, [l, u, r, d], both = true) {
    // One place alone has an extent too.
    b = [0, 2].flatMap(i => { const m = (b[i] + b[i + 1]) / 2, d = Math.max(b[i + 1] - b[i], 60) / 2; return [m - d, m + d]; });
    const [w, h] = size(), t = !strong() ? 0 : w < h ? BACK - 2 : BACK, D = Math.max(w, h) * 1.5; let c = [(b[0] + b[1]) / 2, (b[2] + b[3]) / 2], k = Math.min((r - l) / (b[1] - b[0]), (d - u) / (b[3] - b[2]));
    for (let i = 0; i < 8; i++) {
      const E = above({ c, o: [w / 2, h / 2], s: k, t, d: D }), p = [[b[0], b[2]], [b[1], b[2]], [b[0], b[3]], [b[1], b[3]]].map(q => E.see(...q)), xs = p.map(q => q[0]), ys = p.map(q => q[1]), x0 = Math.min(...xs), x1 = Math.max(...xs), y0 = Math.min(...ys), y1 = Math.max(...ys);
      const m = E.back(w / 2, h / 2), n = E.back(w / 2 + (x0 + x1 - l - r) / 2, h / 2 + (y0 + y1 - u - d) / 2); c = [c[0] + n[0] - m[0], c[1] + n[1] - m[1]]; k *= Math.min(2, Math.max(.5, both ? Math.min((r - l) / (x1 - x0), (d - u) / (y1 - y0)) : Math.max(...[(d - u) / (y1 - y0)])));
    }
    return { x: c[0], y: c[1], k, o: MID, low: 0 };
  }
  const frame = (few, [w, h] = size()) => w < h ? [w * .05, h * (few ? .22 : .2), w * .95, h * (few ? .78 : .84)] : few ? [w * .07, h * .19, w * .86, h * .84] : [w * .07, h * .16, w * .92, h * .95];
  /** Of a chart: all of its land, how it is seen as a whole, how small it may get, and from where on it is day: as soon as most of its areas are
      large enough to be looked into. */
  function stage(chart) {
    const c = all.charts[chart], s = slabs.get(chart), [w, h] = size(), key = `${w} ${h} ${serial} ${s?.shape ? s.box : extent(c)}`; if (c.stage?.key === key) return c.stage;
    const box = s?.shape ? s.box : extent(c), all_ = fill(box, frame()), home = w < h ? fill(box, frame(), false) : all_; if (w < h) home.k = Math.min(home.k * 1.25, all_.k * 3.4);
    let l = [], next = all.areas.map((a, i) => i).filter(i => all.areas[i].up === undefined); const e = c.wide || (c.wide = wide(c));
    // One alone says nothing: then what lies in it.
    for (let i = 0; i < 4; i++) { l = next.filter(a => e.has(a) && all.area?.[c.in][a][1]); if (l.length !== 1) break; next = all.areas[l[0]].kids; }
    const k = l.map(a => open_at() * .9 / e.get(a).wide).sort((a, b) => a - b)[l.length >> 1];
    return c.stage = { key, box, all: all_, home, areas: l.length > 1 && !c.pile ? l : [], day: l.length > 1 && !c.pile ? Math.max(k, home.k * 1.2) : 0 };
  }
  /** From afar it lies in dusk, and what is left are lights on it. */
  const dusk = (v = at) => lean() && !find && !only && !line && chosen === null && view.only == null && v.k < stage(v.chart).day;
  /** How near it may be looked at: no nearer than its picture says anything, where it has one. */
  const closest = chart => { const per = picture_plan(chart)?.levels.slice(-1)[0]?.per, c = all.charts[chart]; return Math.min(24, per ? Math.max(2.4 / per, stage(chart).home.k * 2.5) : c.picture ? 24 : Math.max(6, stage(chart).home.k * 2.5)); };
  /** The area that stands out of the rest, if it lies on this chart. */
  const raised = () => { const c = all.charts[at.chart], a = view?.only; return lean() && a != null && chosen === null && !c.pile && (c.wide || (c.wide = wide(c))).has(a) ? a : null; };

  /** What the thing is cut from: the picture of a chart as it is here so far, with the place it takes; null if it has none, nothing as long as it is not here. */
  function source(chart) {
    const c = all.charts[chart], plan = picture_plan(chart), l = plan?.levels[0]?.tiles, over = (c.over || []).filter(o => picture(o[0])); let s = null;
    if (l?.length && l[0].length < 4) { const [p, v] = [...plan.levels].reverse().map(v => [picture(v.tiles[0][0]), v]).find(e => e[0]) || []; if (p) { const [, x, y] = v.tiles[0], w = p.naturalWidth * v.per, h = p.naturalHeight * v.per; s = { of: p.src, e: shrunk(p), x, y, w, h, rest: 0, tiles: [['', x, y, w, h]] }; if (!s.e) return undefined; } }
    else if (l?.length) { const o = overview(chart, plan.levels[0], WHOLE), still = performance.now() - o.last > 1500; if (!o.rest.length || still && o.rest.length < l.length) s = { of: o.of, e: o.e, x: o.x, y: o.y, w: o.w, h: o.h, rest: o.rest.length, tiles: l.filter(t => !o.rest.includes(t)) }; else if (!still) { clearTimeout(source.t); source.t = setTimeout(redraw, 1600); } }
    if (!s && (c.picture || c.over?.length) && !over.length) return undefined;
    return { of: '', rest: 0, tiles: [], ...s, over, within: plan?.within };
  }
  /** A picture made as small as it is seen from afar, beside the page, one after another; null as long as that takes. A floor and the ground under it
      are asked for in the same frame, so more than one is kept. */
  const small = new Map(); let busy = false;
  function shrunk(p) {
    const k = Math.min(size()[0] < 600 ? 2048 : WHOLE, space?.most || 4096) / Math.max(p.naturalWidth, p.naturalHeight); if (k >= 1) return p;
    const had = small.get(p.src); if (had) { small.delete(p.src); small.set(p.src, had); return had; } if (busy) return null; busy = true;
    const done = b => { busy = false; small.set(p.src, b); if (small.size > 3) small.delete(small.keys().next().value); redraw(); }; fetch(p.src).then(r => r.blob()).then(b => createImageBitmap(b, { resizeWidth: Math.round(p.naturalWidth * k), resizeHeight: Math.round(p.naturalHeight * k), resizeQuality: 'high' })).then(done, () => done(p)); return null;
  }
  /** Lets go of the thing that this chart is, or of all: of what lies on the graphics card the browser takes care only some time later. */
  function shed(chart) {
    for (const [k, o] of [...slabs]) if (chart === undefined || k === chart) { slabs.delete(k); for (const t of [o.shape?.rg, o.shape?.mask, o.far?.e, ...[...o.areas.values()].map(a => a?.rg)]) if (t) space?.drop(t); }
  }
  /** The thing that a chart is, made when it is first seen and again when more of its picture has come; null as long as there is nothing to see. */
  function slab(chart) {
    // What does not come soon is a plain plate until it does.
    let s = slabs.get(chart), src = source(chart); if (src !== undefined) late.delete(chart); else if (s) { if (!s.job) return s.shape ? s : null; } else { if (!late.has(chart)) { late.set(chart, performance.now()); setTimeout(redraw, 3100); } if (performance.now() - late.get(chart) < 3000) return null; src = { of: 'none', rest: 0, tiles: [], over: [] }; }
    const key = src && `${src.rest} ${src.over.length}`;
    if (src && (!s || s.of !== src.of || s.key !== key)) { s = Object.assign(s || {}, { of: src.of, key, areas: new Map() }); slabs.delete(chart); slabs.set(chart, s); s.job = bake(chart, src, s); if (slabs.size > 6) shed(slabs.keys().next().value); }
    if (s.job) { const t = performance.now(); do if (s.job.next().done) { s.job = null; s.areas.clear(); mood.new = true; break; } while (performance.now() - t < (mood.there < .5 ? 13 : 7)); redraw(); }
    return s.shape ? s : null;
  }
  function* bake(chart, src, s) {
    const c = all.charts[chart], boxes = [...src.w ? [src.within || [src.x, src.y, src.w, src.h]] : [], ...src.over.map(o => o.slice(1))];
    // Without a picture it is a plain plate, as large as what lies on it.
    if (!boxes.length) { const [x0, x1, y0, y1] = c.places.length ? around(c.places) : extent(c), m = Math.max(x1 - x0, y1 - y0, 60) * .14; boxes.push([x0 - m, y0 - m, x1 - x0 + 2 * m, y1 - y0 + 2 * m]); }
    const x = Math.min(...boxes.map(b => b[0])), y = Math.min(...boxes.map(b => b[1])), W = Math.max(...boxes.map(b => b[0] + b[2])) - x, H = Math.max(...boxes.map(b => b[1] + b[3])) - y, unit = Math.max(W, H) / (size()[0] < 600 ? 544 : 768), w = Math.ceil(W / unit / 2) * 2, h = Math.ceil(H / unit / 2) * 2;
    const e = Object.assign(document.createElement('canvas'), { width: w, height: h }), t = e.getContext('2d', { willReadFrequently: true }), put = (p, [a, b, c, d]) => t.drawImage(p, (a - x) / unit, (b - y) / unit, c / unit, d / unit); t.imageSmoothingQuality = 'high'; let cut = true;
    if (src.w) {
      // Where no file of the picture lies nothing is said of what is there; clear parts within them are.
      for (const [, a, b, c, d] of src.tiles) t.fillRect((a - x) / unit, (b - y) / unit, c / unit, d / unit); const full = t.getImageData(0, 0, w, h).data; t.clearRect(0, 0, w, h); yield;
      if (src.within) { const [a, b, c, d] = src.within; t.save(); t.beginPath(); t.rect((a - x) / unit, (b - y) / unit, c / unit, d / unit); t.clip(); } put(src.e, [src.x, src.y, src.w, src.h]); if (src.within) t.restore();
      const px = t.getImageData(0, 0, w, h).data; let n = 0, clear = 0, a = w, b = 0, c = h, d = 0; for (let i = 3, y = 0; y < h; y++) for (let x = 0; x < w; x++, i += 4) if (px[i] > 23) { if (x < a) a = x; if (x > b) b = x; if (y < c) c = y; d = y; }
      for (let y = c; y <= d; y++) for (let x = a; x <= b; x++) { const i = (y * w + x) * 4 + 3; if (full[i] > 200) { n++; if (px[i] < 24) clear++; } } cut = clear > n * .03; yield;
    } else if (!src.over.length) { t.fillStyle = `rgb(${skin.paper.split(' ').join(',')})`; t.fillRect(0, 0, w, h); }
    for (const [name, ...b] of src.over) { const p = picture(name); if (p) put(p, b); }
    const px = t.getImageData(0, 0, w, h).data, pins = c.places.map(p => [Math.floor((p.x - x) / unit), Math.floor((p.y - y) / unit)]).filter(([a, b]) => a > 1 && b > 1 && a < w - 2 && b < h - 2).map(([a, b]) => b * w + a); yield;
    const o = yield* outline(px, w, h, cut, [...new Set(pins)]), rg = new Uint8Array(o.W * o.H * 4); for (let i = 0; i < o.field.length; i++) { rg[i * 4] = o.field[i]; rg[i * 4 + 1] = o.cast[i]; rg[i * 4 + 2] = o.deep[i]; }
    const low = side(o.field, o.W, o.H); yield;
    // What is seen of it from afar, no larger than the card takes well.
    const top = src.w && space ? Math.min(Math.max(src.e.naturalWidth || src.e.width, src.e.naturalHeight || src.e.height), size()[0] < 600 ? 2048 : WHOLE, space.most) : 0; let far = null;
    if (top) { const k = top / Math.max(src.w, src.h), a = Math.round(src.w * k), b = Math.round(src.h * k); if (src.e.width === a && src.e.height === b && !src.e.src) far = src.e; else { far = Object.assign(document.createElement('canvas'), { width: a, height: b }); const g = far.getContext('2d'); g.imageSmoothingQuality = 'high'; g.drawImage(src.e, 0, 0, a, b); } space.drop(far); }
    yield; const b = o.box;
    Object.assign(s, { shape: { ...o, rg, side: low, unit, x: x - ROOM * unit, y: y - ROOM * unit, w: o.W * unit, h: o.H * unit }, far: far && { e: far, x: src.x, y: src.y, w: src.w, h: src.h, k: top / Math.max(src.w, src.h) }, dodge: src.w && !o.print ? Math.min(dark(px) / 255, Math.max(0, 1 - o.light / 100)) : 0, box: b[1] > b[0] ? [x + b[0] * unit, x + b[1] * unit, y + b[2] * unit, y + b[3] * unit] : [x, x + W, y, y + H], near: null });
  }
  /** The piece of a thing that is one area: by its own line, else as far as its places are the nearest ones. */
  function part(chart, s, a) {
    if (s.areas.has(a)) return s.areas.get(a);
    const c = all.charts[chart], o = s.shape, W = o.W / 2, H = o.H / 2, N = W * H, u = o.unit * 2, shape = edge(a, c); let is = new Float32Array(N);
    if (shape) { const e = Object.assign(document.createElement('canvas'), { width: W, height: H }), t = e.getContext('2d', { willReadFrequently: true }); t.beginPath(); for (const [x, y] of shape) t.lineTo((x - o.x) / u, (y - o.y) / u); t.fill(); const px = t.getImageData(0, 0, W, H).data; for (let i = 0; i < N; i++) is[i] = px[i * 4 + 3] / 255; }
    else {
      if (!s.near) {
        const of = new Int32Array(N).fill(-1), X = c.places.map(p => (p.x - o.x) / u), Y = c.places.map(p => (p.y - o.y) / u); c.places.forEach((p, i) => { const x = Math.floor(X[i]), y = Math.floor(Y[i]); if (x > 0 && y > 0 && x < W - 1 && y < H - 1 && !p.cut) of[y * W + x] = i; });
        const d = (n, x, y) => (X[n] - x) ** 2 + (Y[n] - y) ** 2, pass = (from, to, by, l) => { for (let j = from[1]; j !== to[1]; j += by) for (let i = from[0]; i !== to[0]; i += by) { const m = j * W + i; let b = of[m], q = b < 0 ? Infinity : d(b, i, j); for (const v of l) { const n = of[m + v]; if (n >= 0 && n !== b) { const e = d(n, i, j); if (e < q) { q = e; b = n; } } } of[m] = b; } };
        pass([1, 1], [W - 1, H - 1], 1, [-1, -W, -W - 1, 1 - W]); pass([W - 2, H - 2], [0, 0], -1, [1, W, W + 1, W - 1]); pass([1, 1], [W - 1, H - 1], 1, [-1, -W, 1 - W]); s.near = of;
      }
      const own = under_area(a); for (let i = 0; i < N; i++) if (s.near[i] >= 0 && own.has(c.places[s.near[i]].area)) is[i] = 1;
    }
    is = blur(blur(is, W, H, 2), W, H, 2); for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) is[y * W + x] = is[y * W + x] > .5 && o.body[y * 2 * o.W + x * 2] ? 1 : 0;
    const f = byte(blur(blur(is, W, H, 1), W, H, 2)), g = byte(blur(blur(is, W, H, 4), W, H, 4)), rg = new Uint8Array(N * 4); for (let i = 0; i < N; i++) { rg[i * 4] = f[i]; rg[i * 4 + 1] = g[i]; }
    const is_ = { ...o, W, H, rg, side: side(f, W, H, 1), unit: u }; s.areas.set(a, is_); if (s.areas.size > 8) s.areas.delete(s.areas.keys().next().value); return is_;
  }
  /** A picture, or a piece of one that is too large for one, on the card; null as long as it is not there. They are unpacked beside the page, and a few come with each frame. */
  function card(name, p, cut) {
    const key = cut ? `${name} ${cut}` : name; let c = cards.get(key);
    if (!c || c.of !== p.src || c.t && c.gen !== space.gen) { c = { of: p.src, t: null, key, room: (cut ? cut[2] * cut[3] : p.naturalWidth * p.naturalHeight) * 5.4 }; const n = c; (cut ? sheet_(p).then(b => createImageBitmap(b, ...cut)) : unpacked(p)).then(b => { if (cards.get(key) !== n) return b.close(); n.b = b; fresh.push(n); redraw(); }, () => {}); }
    cards.delete(key); cards.set(key, c); return c.t;
  }
  /** What it is made of; from the file, for then it is unpacked beside the page. */
  const unpacked = p => fetch(p.src).then(r => r.blob()).then(b => createImageBitmap(b)).catch(() => createImageBitmap(p));
  /** Of a large one all pieces come from one, that goes when none has been asked for a while. */
  function sheet_(p) { const l = sheet_.l; if (l?.of !== p.src) { l?.b.then(b => b.close(), () => {}); sheet_.l = { of: p.src, b: unpacked(p) }; } clearTimeout(sheet_.t); sheet_.t = setTimeout(() => { sheet_.l?.b.then(b => b.close(), () => {}); sheet_.l = null; }, 9000); return sheet_.l.b; }
  /** Bytes that the pieces on the card may take. */
  const budget = () => size()[0] < 600 ? 9e7 : 3e8;
  function unpack() {
    for (let i = size()[0] < 600 ? 2 : 0; i < 4 && fresh.length; i++) { const c = fresh.shift(); if (cards.get(c.key) !== c) { c.b.close(); continue; } c.t = space.texture(c.b); c.gen = space.gen; c.b.close(); c.b = null; } if (fresh.length) redraw();
    let sum = 0; for (const c of cards.values()) sum += c.room; for (const [k, c] of cards) { if (sum <= budget()) break; sum -= c.room; if (c.t) space.free(c.t); cards.delete(k); }
  }
  /** The ground of a picture that is seen as a print. */
  const printed = () => mix(rgb(skin.mid), rgb(skin.paper), .5);
  /** A thing or a piece of it, `z` above the ground and `deep` thick. */
  function thing(chart, s, by, E, w, h, fine, { z, deep, pale, tint, rim, lift = .06, drop, glow }) {
    const k = at.k, X = x => (x - at.x) * k, Y = y => (y - at.y) * k, rect = [X(by.x), Y(by.y), by.w * k, by.h * k], px = by.unit * k * fine, whole = by === s.shape, shift = whole ? WIDE - Math.min(WIDE, Math.max(.8, BRIM * (w < 600 ? .7 : 1) / by.unit / k)) : 0, soft = Math.min(.45, Math.max(.006, (whole ? .7 / (2 * FALL) : .16) / px)), print = s.shape.print, all_ = [0, 0, 1, 1], field = space.keep(by.rg, () => space.texture(by.rg, by.W, by.H)), alpha = mood.there, mask = space.keep(s.shape.mask, () => space.texture(s.shape.mask, s.shape.W, s.shape.H));
    const edge_ = .5 + shift / (2 * FALL);
    space.flat('tone', { rect, part: all_, over: all_, z: z - deep - drop, field, below: 1, soft, rim: .5, tint: mix(rgb(skin.ink), rgb(skin.mid), .25), pale: pale * .5, alpha: .62 * alpha });
    space.many('side', by.side, { at: [rect[0], rect[1], by.unit * k, deep], z, shift, tint: mix(rgb(skin.mid), [1, 1, 1], .36), pale, alpha });
    space.flat('tone', { rect, part: all_, over: all_, z, field, below: 0, soft, rim: edge_, tint: [1, 1, 1], pale: 0, alpha });
    if (!s.far && !all.charts[chart].over?.length) space.flat('tone', { rect, part: all_, over: all_, z, field, below: 0, soft, rim: .5 + (WIDE - .7) / (2 * FALL), tint: mix(mix(rgb(skin.paper), rgb(skin.mist.join(' ')), .5), mix(rgb(skin.ink), rgb(skin.mid), .3), glow ? mood.dusk * .9 : 0), pale, alpha });
    const pic = (t, x, y, a, b, key, more) => space.flat('pic', { rect: [X(x), Y(y), a * k, b * k], part: all_, over: [(x - by.x) / by.w, (y - by.y) / by.h, a / by.w, b / by.h], z, pic: t, field, mask, soft, rim: rim || edge_, print: print ? [...print, 1] : [0, 1, 0], land: printed(), ink: rgb(skin.ink), key: key && s.shape.shaped ? 1 : 0, none: key ? s.shape.none : [0, 0, 0, 0], dodge: s.dodge, lift, night: glow ? mood.dusk : 0, tint, pale, alpha, ...more });
    if (s.far) {
      const f = s.far; pic(space.keep(f.e, () => space.texture(f.e)), f.x, f.y, f.w, f.h, 1);
      const levels = picture_plan(chart)?.levels || [], most = budget() * .8, sharp = w < 600 ? Math.min(fine, 1.7) : fine, ends = [[0, 0], [w, 0], [0, h], [w, h]].map(q => ground_at(E, ...q)), [l0, l1, u0, u1] = [0, 1].flatMap(j => [Math.min(...ends.map(q => q[j])), Math.max(...ends.map(q => q[j]))]); let load = 0;
      const [low, high] = [0, h].map(y => E.see(...ground_at(E, w / 2, y))[2] * k * sharp);
      levels.forEach((l, i) => {
        if (high < f.k * 1.15 || i && levels[i - 1].per * high < 1.4 || i < levels.length - 1 && l.per * low > 2.9) return;
        for (const [name, x, y, a0, b0] of l.tiles) {
          let p = null, a = a0, b = b0; if (a === undefined) { p = picture(name); if (!p) continue; a = p.naturalWidth * l.per; b = p.naturalHeight * l.per; } if (x > l1 || y > u1 || x + a < l0 || y + b < u0) continue;
          // How near its middle is says how fine it has to be; a large one is asked in pieces.
          const q = E.back(Math.min(w, Math.max(0, E.see(x + a / 2, y + b / 2)[0])), h), m = E.see(Math.min(x + a, Math.max(x, q[0])), Math.min(y + b, Math.max(y, q[1])))[2], near = (m > 0 ? m : 4) * k * sharp;
          if (near < f.k * 1.15 || i && levels[i - 1].per * near < 1.4 || i < levels.length - 1 && l.per * near > 2.9 || load > most) continue;
          const seen = (x, y, a, b) => { const c = [[x, y], [x + a, y], [x, y + b], [x + a, y + b]].map(q => E.see(...q, z)); if (c.some(q => q[2] <= 0 || q[2] > 9)) return c.some(q => q[2] > 0); return !(c.every(q => q[0] < 0) || c.every(q => q[0] > w) || c.every(q => q[1] < 0) || c.every(q => q[1] > h)); };
          if (!seen(x, y, a, b)) continue; p = p || picture(name); if (!p) continue;
          const N = p.naturalWidth, M = p.naturalHeight; if (Math.max(N, M) < 1400) { load += N * M * 5.4; const t = card(name, p); if (t) pic(t, x, y, a, b, 1); continue; }
          for (let j = 0; j < M; j += 1024) for (let i = 0; i < N; i += 1024) { const u = Math.min(1024, N - i), v = Math.min(1024, M - j), r = [x + i * a / N, y + j * b / M, u * a / N, v * b / M]; if (!seen(...r)) continue; load += u * v * 5.4; const t = card(name, p, [i, j, u, v]); if (t) pic(t, ...r, 1); }
        }
      });
    }
    for (const [name, x, y, a, b] of all.charts[chart].over || []) { const p = picture(name), t = p && card(name, p); if (t) pic(t, x, y, a, b, 0); }
    const fog = glow && covered(); if (fog) pic(space.keep(fog.e, () => space.texture(fog.e)), fog.x, fog.y, fog.w, fog.h, 1, { none: [0, 0, 0, 0], print: [0, 1, 0], dodge: 0, lift: 0, night: 0 });
    if (glow && mood.dusk > .01) { const l = lights(chart, by), n = l.length / 3, much = Math.min(1, 700 / n), r = (12 + 11 * much) * (w < 600 ? .92 : 1) * Math.min(2.2, (k / stage(chart).home.k) ** .6); space.many('lamp', l, { at: [rect[0], rect[1], k, 0], size: [r * fine, .05 + .67 * much], pale: 0, alpha: alpha * mood.dusk }); }
  }
  /** The same without a graphics card, seen straight from above: its shadow, its side, its rim and its picture, each cut out by the same field. */
  function thing_flat(chart, s, by, E, w, h, fine, { deep, pale, tint, rim, drop, glow }) {
    const k = at.k, X = x => (x - at.x) * k + w / 2, Y = y => (y - at.y) * k + h / 2, whole = by === s.shape, shift = whole ? WIDE - Math.min(WIDE, Math.max(.8, BRIM * (w < 600 ? .7 : 1) / by.unit / k)) : 0, edge_ = .5 + shift / (2 * FALL), W = canvas.width, H = canvas.height, css_ = (c, a = 1) => `rgba(${c.map(v => Math.round(v * 255)).join(',')},${a})`;
    // One colour, as far as the field is above this; `n`: which one of the two.
    const cut = (key, color, from, n = 0) => { const id = `${key} ${color} ${from.toFixed(2)}`, had = (by.cuts = by.cuts || new Map()).get(id); if (had) return had; const e = Object.assign(document.createElement('canvas'), { width: by.W, height: by.H }), t = e.getContext('2d'); t.fillStyle = color; t.fillRect(0, 0, by.W, by.H); const px = t.getImageData(0, 0, by.W, by.H), gain = n ? 1 : whole ? 2 * FALL : 6; for (let i = 0; i < by.W * by.H; i++) px.data[i * 4 + 3] = 255 * Math.min(1, Math.max(0, n ? by.rg[i * 4 + n] / 255 * from : (by.rg[i * 4] / 255 - from) * gain + .5)); t.putImageData(px, 0, 0); if (by.cuts.size > 8) by.cuts.delete(by.cuts.keys().next().value); by.cuts.set(id, e); return e; };
    const lie = (t, e, down = 0) => t.drawImage(e, X(by.x), Y(by.y) + down, by.w * k, by.h * k); g.imageSmoothingQuality = 'medium';
    lie(g, cut('cast', css_(mix(rgb(skin.ink), rgb(skin.mid), .25)), .5, 1), deep + drop * .5); const side_ = cut('side', css_(mix(rgb(skin.mid), [1, 1, 1], .2)), edge_), down = deep * .55; for (let y = down; y > 0; y -= 3) lie(g, side_, y); lie(g, cut('rim', '#fff', edge_));
    if (sheet.width !== W || sheet.height !== H) { sheet.width = W; sheet.height = H; } const t = sheet.getContext('2d'); t.setTransform(fine, 0, 0, fine, 0, 0); t.globalCompositeOperation = 'source-over'; t.clearRect(0, 0, w, h); t.imageSmoothingQuality = k * fine > 1 ? 'medium' : 'high';
    const o = land(t, chart, X, Y, k, w, h, fine, WHOLE, true), all_ = (how, color) => { t.globalCompositeOperation = how; t.fillStyle = color; t.fillRect(0, 0, w, h); }; if (!o && !all.charts[chart].over?.length) all_('source-over', css(skin.paper)); laid(t, chart, X, Y, k);
    if (s.shape.print) { all_('difference', '#fff'); all_('multiply', css_(printed())); } else if (s.dodge) all_('color-dodge', css_([s.dodge, s.dodge, s.dodge]));
    if (tint.some(v => v < .99)) all_('multiply', css_(tint)); if (pale) all_('source-over', css(skin.paper, pale));
    t.globalCompositeOperation = 'destination-in'; lie(t, cut('land', '#000', rim || edge_)); if (s.shape.shaped) { const b = s.shape; if (!b.cover) { const px = new ImageData(new Uint8ClampedArray(b.mask), b.W, b.H); b.cover = Object.assign(document.createElement('canvas'), { width: b.W, height: b.H }); b.cover.getContext('2d').putImageData(px, 0, 0); } t.drawImage(b.cover, X(b.x), Y(b.y), b.w * k, b.h * k); } t.globalCompositeOperation = 'source-over'; g.drawImage(sheet, 0, 0, w, h);
    const fog = glow && covered(); if (fog) g.drawImage(fog.e, X(fog.x), Y(fog.y), fog.w * k, fog.h * k);
    if (glow && mood.dusk > .01) { const l = lights(chart, by); g.globalAlpha = mood.dusk * .85; g.fillStyle = '#ffd98a'; g.beginPath(); for (let i = 0; i < l.length; i += 3) { const x = X(l[i] + by.x), y = Y(l[i + 1] + by.y); g.moveTo(x + 1.5, y); g.arc(x, y, 1.5, 0, TAU); } g.fill(); g.globalAlpha = 1; }
  }
  /** What is left, those that lie on one spot as one. */
  function lights(chart, by) {
    const c = all.charts[chart], cell = 4 / stage(chart).home.k, key = `${serial} ${chart} ${cell}`; if (lamps?.key === key) return lamps.l;
    let m; for (let wide = cell; ; wide *= 1.25) { m = new Map(); for (const p of c.shows) { if (p.gone || p.maybe) continue; const id = `${Math.round(p.x / wide)} ${Math.round(p.y / wide)}`, o = m.get(id); if (o) o[2]++; else m.set(id, [p.x - by.x, p.y - by.y, 1]); } if (m.size < 2000) break; }
    lamps = { key, l: new Float32Array([].concat(...m.values())) }; return lamps.l;
  }
  /** The ground in space, on a canvas of its own below that of the marks. Says how high what lies on the present chart is. */
  function rise(E, w, h, W, H, fine) {
    const main = all.worlds[all.charts[at.chart].in].main.i, floor = at.chart !== main, a = raised(), t = performance.now(), dt = Math.min(64, t - mood.t || 16); mood.t = t; const gl = strong(), draw = gl ? thing : thing_flat; if (gl) { space.begin(W, H, w, h, E, rgb(skin.paper)); unpack(); }
    const has = c => all.charts[c].picture || all.charts[c].over?.length || !floor, s = has(main) ? slab(main) : null, f = floor && has(at.chart) ? slab(at.chart) : null, there = s || f || floor && !has(at.chart);
    // Once the land is known it is looked at as a whole, unless he has moved since.
    if (mood.new) { mood.new = false; if (settled()) { settle(); E = eye(); if (gl) space.begin(W, H, w, h, E, rgb(skin.paper)); } }
    if (a !== null && s) piece = { a, chart: main }; else if (f) piece = { chart: at.chart };
    // What changes does so within a moment, and then all stands still.
    const go = { dusk: dusk() ? 1 : 0, up: a !== null && s || f ? 1 : 0, there: there ? 1 : 0 }; let still = true;
    for (const n in go) { const by = go[n] - mood[n]; if (Math.abs(by) < .006 || calm.matches) mood[n] = go[n]; else { mood[n] += by * (1 - Math.exp(-dt / 95)); still = false; } } if (!still) redraw();
    if (!mood.up) piece = null; if (piece && piece.a === undefined && piece.chart !== at.chart) piece = null;
    const phone = w < 600, deep = (phone ? 13 : 19) * Math.min(1.6, Math.max(.8, (at.k / stage(main).home.k) ** .3)), top = (phone ? 15 : 25) * mood.up;
    if (s) {
      const light = s.shape.print ? printed()[1] * 255 : s.shape.light / (1 - s.dodge), m = rgb(skin.mid), l = m[0] * .3 + m[1] * .59 + m[2] * .11, night = mix([1, 1, 1], m.map(v => v / l), .3).map(v => v * Math.min(.82, Math.max(.44, 72 / light)));
      draw(main, s, s.shape, E, w, h, fine, { z: 0, deep, drop: deep * 1.6, pale: piece ? mood.up * (piece.a === undefined ? UNDER : .52) : 0, tint: mix([1, 1, 1], night, mood.dusk), glow: !floor });
    }
    if (piece) { const p = piece.a === undefined ? f : s; if (p) draw(piece.chart, p, piece.a === undefined ? p.shape : part(main, p, piece.a), E, w, h, fine, { z: top, deep: top, drop: 0, pale: 0, tint: [1, 1, 1], rim: piece.a === undefined ? 0 : .66, lift: .1, glow: false }); }
    canvas.style.opacity = mood.there; return [E, piece && gl ? top : 0];
  }

  // ---- drawing

  /** All that is not known, one pixel for a cell; `hid` says of each whether it is covered. It lies there as mist, thicker where it ends, so that
      the map is seen through it and what he knows stands clear in it. */
  const covered = () => all && now?.ground && now.veil && now.ground.chart === all.charts[at.chart].id ? cover(now.ground) : null;
  function cover(v) {
    if (veil?.of === v.bits) return veil;
    const known = bits(v.bits), knows = i => !!(known[i >> 3] & 128 >> (i & 7)), high = Math.floor(known.length * 8 / v.wide), e = Object.assign(document.createElement('canvas'), { width: v.wide, height: high }), t = e.getContext('2d', { willReadFrequently: true });
    t.fillStyle = t.strokeStyle = '#000'; t.lineWidth = STREET * 2 / v.cell; t.lineJoin = 'round';
    for (const a of all.areas) if (a.shape) { t.beginPath(); for (const [x, y] of a.shape) t.lineTo((x - v.x) / v.cell, (y - v.y) / v.cell); t.closePath(); t.fill(); t.stroke(); }
    const px = t.getImageData(0, 0, v.wide, high), [r, gr, b] = skin.mist, hid = new Uint8Array(v.wide * high);
    for (let i = 0; i < hid.length; i++) hid[i] = px.data[i * 4 + 3] > 127 && !knows(i) ? 1 : 0;
    const ends = i => [1, -1, v.wide, -v.wide].some(d => knows(i + d) && px.data[(i + d) * 4 + 3] > 127);
    for (let i = 0; i < hid.length; i++) px.data.set([r, gr, b, hid[i] * 255 * (hid[i] && ends(i) ? RIM : MIST)], i * 4);
    t.putImageData(px, 0, 0);
    return veil = { of: v.bits, e, x: v.x, y: v.y, w: v.wide * v.cell, h: high * v.cell, hid };
  }
  /** Of the places on the chart that has a cover the share that lies free of it, whichever floor is seen. */
  function known() {
    const v = now?.ground, c = v && all?.chart.get(v.chart); if (c === undefined || c === null) return 0;
    const { hid } = cover(v), high = hid.length / v.wide; let n = 0, free = 0;
    for (const p of all.places) if (!p.cut && p.on[0] === c) { const i = Math.floor((p.x - v.x) / v.cell), j = Math.floor((p.y - v.y) / v.cell); n++; if (i < 0 || j < 0 || i >= v.wide || j >= high || !hid[j * v.wide + i]) free++; }
    return n ? free / n : 0;
  }
  /** All of a chart, small, on one canvas: the coarsest pictures are hundreds, and each of them would be kept unpacked. */
  function overview(chart, level, most) {
    const key = `${chart} ${most}`; let o = whole.get(key);
    if (o?.of !== level) {
      const l = level.tiles, x0 = Math.min(...l.map(t => t[1])), y0 = Math.min(...l.map(t => t[2])), w = Math.max(...l.map(t => t[1] + t[3])) - x0, h = Math.max(...l.map(t => t[2] + t[4])) - y0, k = Math.min(1 / level.per, most / Math.max(w, h));
      o = { of: level, e: Object.assign(document.createElement('canvas'), { width: Math.ceil(w * k), height: Math.ceil(h * k) }), x: x0, y: y0, w, h, k, rest: [...l], ground: '', dodge: 0, shade: null, last: performance.now() };
    }
    whole.delete(key); whole.set(key, o);
    const same = [...whole.keys()].filter(n => n.endsWith(' ' + most)); if (same.length > (most === WHOLE ? 3 : 24)) whole.delete(same[0]);
    if (o.rest.length) {
      const t = o.e.getContext('2d'); t.imageSmoothingQuality = 'high'; const before = o.rest.length;
      o.rest = o.rest.filter(([name, x, y, w, h], i) => {
        const full = i < 300 && picture(name), p = full && (full.naturalWidth * full.naturalHeight > 9e6 ? shrunk(full) : full); if (!p) return true;
        const l = Math.floor((x - o.x) * o.k), u = Math.floor((y - o.y) * o.k);
        t.drawImage(p, l, u, Math.ceil((x + w - o.x) * o.k) - l, Math.ceil((y + h - o.y) * o.k) - u); images.delete(name); wants.delete(name); return false;
      });
      if (o.rest.length < before) { o.last = performance.now(); clearTimeout(overview.soon); overview.soon = setTimeout(redraw, 60); }
      // What the pictures have where nothing is drawn goes on around them, if it is one colour at all their outer corners.
      if (!o.rest.length) o.new = true;
    }
    // The flat map alone asks for the rest, and it takes a while.
    if (o.new && !(most === WHOLE && lean())) {
      o.new = false; const W = o.e.width, H = o.e.height, d = o.e.getContext('2d').getImageData(0, 0, W, H).data, L = level.tiles, corner = f => L.reduce((a, b) => f(b) < f(a) ? b : a), px1 = (T, right, down) => { const [a, b] = [T[1] + (right ? T[3] : 0) - o.x, T[2] + (down ? T[4] : 0) - o.y].map((v, i) => Math.round(v * o.k) + ((i ? down : right) ? -3 : 2)), i = (Math.min(H - 1, b) * W + Math.min(W - 1, a)) * 4; return [d[i], d[i + 1], d[i + 2], d[i + 3]]; };
      const c4 = [px1(corner(T => T[1] + T[2]), 0, 0), px1(corner(T => T[2] - T[1] - T[3]), 1, 0), px1(corner(T => T[1] - T[2] - T[4]), 0, 1), px1(corner(T => -T[1] - T[3] - T[2] - T[4]), 1, 1)], c = c4[0];
      if (c4.every(d => d[3] > 250 && [0, 1, 2].every(i => Math.abs(d[i] - c[i]) < 10))) o.ground = `rgb(${c[0]},${c[1]},${c[2]})`;
      const G = hollow(d), own = G && water(d);
      o.dodge = dark(d); o.box = drawn(o, d, picture_plan(chart).within); const wide = Math.min(o.w, o.h) * .07, one = Math.min(L[0][3], L[0][4]) * .6; if (!o.ground && ends(o, d, L)) o.shade = shade(L, o.box, one > wide * .4 ? Math.min(wide, one) : wide); o.sea = own?.all ? own : sea(o.e, o.x, o.y, o.w, o.h, G, picture_plan(chart).within, own?.c);
    }
    return o;
  }
  /** What lies around and between the drawn parts of a map: the colours of the coasts, spread out ever softer, so that the ground never ends
      in black. `e`: a picture of `w` metres, half as much again around the map; `tone`: what goes on after that; `over`: the same without what is
      drawn, for a map that has a dark colour where there is nothing; `own`: the colour of its water, if that is known. */
  function sea(e, x, y, w, h, G, within, own) {
    const m = Math.max(w, h), c = m / 48, nx = Math.ceil((w + m) / c), ny = Math.ceil((h + m) / c), N = nx * ny, out = Object.assign(document.createElement('canvas'), { width: nx, height: ny }), t = out.getContext('2d');
    t.imageSmoothingQuality = 'high'; if (within) { t.save(); t.beginPath(); t.rect((within[0] - x + m / 2) / c, (within[1] - y + m / 2) / c, within[2] / c, within[3] / c); t.clip(); }
    t.drawImage(e, m / 2 / c, m / 2 / c, w / c, h / c); if (within) t.restore();
    const px = t.getImageData(0, 0, nx, ny), d = px.data, f = [0, 1, 2, 3].map(() => new Float32Array(N)), sum = [0, 0, 0, 0], full = new Float32Array(N);
    for (let i = 0; i < N; i++) {
      const v = d[i * 4 + 3] / 255 * (G ? Math.min(1, Math.max(0, Math.hypot(d[i * 4] - G[0], d[i * 4 + 1] - G[1], d[i * 4 + 2] - G[2]) - 12) / 40) : 1), coast = v < .9 ? 1 : .05;
      for (let j = 0; j < 4; j++) { f[j][i] = (j < 3 ? Math.max(0, d[i * 4 + j] - (G ? G[j] * (1 - v) : 0)) * (G ? 1 : v) : v) * coast; sum[j] += f[j][i]; }
      full[i] = v;
    }
    if (!sum[3]) return null;
    const mean = sum.slice(0, 3).map(v => v / sum[3]), deep = Math.min(2.5, Math.max(1, (G ? LEAST : LEAST * .7) / Math.max(...mean, 1))), to = mean.map(v => new Float32Array(N).fill(v)), strip = new Float32Array(Math.max(nx, ny) + 1);
    const run = (a, n, lines, step, next, r) => { const b = new Float32Array(N); for (let l = 0; l < lines; l++) { const o = l * next; for (let i = 0; i < n; i++) strip[i + 1] = strip[i] + a[o + i * step]; for (let i = 0; i < n; i++) b[o + i * step] = (strip[Math.min(n, i + r + 1)] - strip[Math.max(0, i - r)]) / (2 * r + 1); } return b; };
    for (const r of [30, 18, 10]) {
      const b = f.map(a => { for (let i = 0; i < 2; i++) a = run(run(a, nx, ny, 1, nx, r), ny, nx, nx, 1, r); return a; });
      for (let i = 0; i < N; i++) { const near = Math.min(1, b[3][i] * 3); if (near > .002) for (let j = 0; j < 3; j++) to[j][i] += (b[j][i] / b[3][i] - to[j][i]) * near; }
    }
    for (let i = 0; i < N; i++) {
      const X = i % nx, Y = Math.floor(i / nx), edge = Math.min(1, Math.min(X, Y, nx - 1 - X, ny - 1 - Y) / 10);
      for (let j = 0; j < 3; j++) d[i * 4 + j] = (mean[j] + (to[j][i] - mean[j]) * edge) * deep;
      d[i * 4 + 3] = 255;
    }
    // A light map lies on paper, which takes a little of its colours.
    const tone = own || mean.map(v => v * deep), light = !G && Math.max(...mean) > 120, paper = skin.paper.split(' '), half = (v, j) => light ? v * .35 + paper[j] * .65 : v;
    for (let i = 0; i < N; i++) for (let j = 0; j < 3; j++) d[i * 4 + j] = own ? own[j] : half(d[i * 4 + j], j);
    t.putImageData(px, 0, 0); let over = null;
    if (G) {
      // Finer than its colours, or what is drawn would have a dark rim.
      over = Object.assign(document.createElement('canvas'), { width: nx * 6, height: ny * 6 }); const s = over.getContext('2d'); s.imageSmoothingQuality = 'high'; s.drawImage(e, m / 2 / c * 6, m / 2 / c * 6, w / c * 6, h / c * 6);
      const q = s.getImageData(0, 0, nx * 6, ny * 6), a = q.data; for (let i = 0; i < a.length; i += 4) a[i + 3] = 255 * Math.min(1, Math.max(0, .95 - a[i + 3] / 255 * Math.min(1, Math.max(0, Math.hypot(a[i] - G[0], a[i + 1] - G[1], a[i + 2] - G[2]) - 12) / 40)) / .45);
      s.putImageData(q, 0, 0); s.globalCompositeOperation = 'source-in'; s.drawImage(out, 0, 0, nx * 6, ny * 6);
    }
    return { e: out, over, x: x - m / 2, y: y - m / 2, w: nx * c, h: ny * c, tone: `rgb(${tone.map((v, j) => Math.round(half(v, j)))})` };
  }
  /** Fills what the ground has left open. */
  function flood(t, o, X, Y, k, w, h) {
    const s = o.sea; if (!s) return;
    if (s.all) { t.globalCompositeOperation = 'lighten'; t.fillStyle = s.tone; t.fillRect(0, 0, w, h); t.globalCompositeOperation = 'source-over'; return; }
    const at = [X(s.x), Y(s.y), s.w * k, s.h * k]; t.save(); t.fillStyle = s.tone;
    if (s.over) { t.globalCompositeOperation = 'lighten'; t.drawImage(s.over, ...at); if (o.ground) { t.beginPath(); t.rect(0, 0, w, h); t.rect(...at); t.fill('evenodd'); } }
    t.globalCompositeOperation = 'destination-over'; t.drawImage(s.e, ...at); t.fillRect(0, 0, w, h);
    t.restore();
  }
  /** The dark colour that a map has where there is nothing, if it has one: by far the commonest of all. */
  function hollow(px) {
    const n = new Uint32Array(4096); let all = 0;
    for (let i = 0; i < px.length; i += 148) if (px[i + 3] > 250) { all++; n[(px[i] >> 4) << 8 | (px[i + 1] >> 4) << 4 | px[i + 2] >> 4]++; }
    let top = 0; for (let i = 1; i < 4096; i++) if (n[i] > n[top]) top = i;
    if (n[top] < all * .15 || Math.max(top >> 8, top >> 4 & 15, top & 15) > 3) return null;
    const sum = [0, 0, 0]; let m = 0; for (let i = 0; i < px.length; i += 148) if (px[i + 3] > 250 && ((px[i] >> 4) << 8 | (px[i + 1] >> 4) << 4 | px[i + 2] >> 4) === top) { m++; for (let j = 0; j < 3; j++) sum[j] += px[i + j]; }
    return sum.map(v => v / m);
  }
  /** The colour of the water of a map: the commonest blue of what is drawn. Where most of it is water, that is all one, and the empty part as well (`all`). */
  function water(px) {
    const n = new Map(); let all = 0;
    for (let i = 0; i < px.length; i += 148) {
      if (px[i + 3] < 251 || Math.max(px[i], px[i + 1], px[i + 2]) < 40) continue; all++; if (px[i + 2] < px[i] + 20) continue;
      const id = (px[i] >> 4) << 8 | (px[i + 1] >> 4) << 4 | px[i + 2] >> 4; let c = n.get(id); if (!c) n.set(id, c = [0, 0, 0, 0]); c[0]++; for (let j = 0; j < 3; j++) c[j + 1] += px[i + j];
    }
    const top = [...n.values()].sort((a, b) => b[0] - a[0])[0]; if (!top || top[0] < all * .03) return null;
    const c = top.slice(1).map(v => v / top[0]), k = Math.max(1, LEAST / Math.max(...c)), own = c.map(v => Math.round(v * k)); return { c: own, all: top[0] > all * .25, tone: `rgb(${own})` };
  }
  /** Some games draw their map dark, and some almost black: how much lighter it has to be, as a colour to dodge with. What is light stays below white. */
  function dark(px) {
    const n = new Uint32Array(256); let count = 0, low = 0;
    for (let i = 0; i < px.length; i += 28) if (px[i + 3] > 250) { const v = Math.max(px[i], px[i + 1], px[i + 2]); n[v]++; count++; if (v < 40) low++; }
    const over = share => { let v = 255; for (let above = 0; v > 1 && (above += n[v]) < share; v--); return v; }, top = over(count * .02), drawn = count - low;
    return Math.round(255 * (1 - (top < 90 ? Math.max(1 / 3, top / 150) : Math.min(1, Math.max(1 / LIFT, over(drawn / 2) / CLEAR, over(drawn * .01) / 240)))));
  }
  /** The pictures of a chart. `fine`: real pixels for one of the page. */
  function land(t, chart, X, Y, k, w, h, fine, most, over) {
    const plan = picture_plan(chart); if (!plan?.levels[0]?.tiles.length) return null;
    const upto = plan.levels.findIndex(l => l.per * k * fine <= 1.5), last = upto < 0 ? plan.levels.length - 1 : upto;
    if (plan.levels[0].tiles[0].length < 4) {
      // One picture of all: the coarser one until the finer is there.
      const [p, l] = [last, 0].map(i => [picture(plan.levels[i].tiles[0][0]), plan.levels[i]]).find(e => e[0]) || [];
      if (p) { const [, x, y] = l.tiles[0]; t.drawImage(p, X(x), Y(y), p.naturalWidth * l.per * k, p.naturalHeight * l.per * k); }
      if (!p) return null;
      const [, x, y] = l.tiles[0], a = p.naturalWidth * l.per, b = p.naturalHeight * l.per; if (!seas.has(p.src)) { const e = Object.assign(document.createElement('canvas'), { width: 300, height: 300 }), s = e.getContext('2d'); s.drawImage(p, 0, 0, 300, 300); seas.set(p.src, { sea: sea(p, x, y, a, b, null, null), dodge: dark(s.getImageData(0, 0, 300, 300).data), shade: shade([['', x, y, a, b]], [x, y, a, b], Math.min(a, b) * .07) }); }
      return { ground: '', ...seas.get(p.src) };
    }
    const o = overview(chart, plan.levels[0], most);
    if (o.ground && !over) { t.fillStyle = o.ground; t.fillRect(0, 0, w, h); }
    // Tiles may go on after the map has ended.
    t.save();
    if (plan.within) { const [x, y, a, b] = plan.within; t.beginPath(); t.rect(X(x), Y(y), a * k, b * k); t.clip(); }
    t.drawImage(o.e, X(o.x), Y(o.y), o.w * k, o.h * k);
    for (let i = k * fine > o.k ? 0 : last + 1; i <= last; i++) {
      const l = plan.levels[i].tiles.filter(([, x, y, a, b]) => X(x) < w && X(x + a) > 0 && Y(y) < h && Y(y + b) > 0);
      if (l.length > 160) continue;
      for (const [name, x, y, a, b] of l) { const p = picture(name); if (p) { const l = Math.floor(X(x)), u = Math.floor(Y(y)); t.drawImage(p, l, u, Math.ceil(X(x + a)) - l, Math.ceil(Y(y + b)) - u); } }
    }
    t.restore();
    return o;
  }
  /** The player's own pictures on a chart, over what the game's map has there. */
  function laid(t, chart, X, Y, k) { for (const [name, x, y, w, h] of all.charts[chart].over || []) { const p = picture(name); if (p) t.drawImage(p, X(x), Y(y), w * k, h * k); } }
  /** What stands in the file of a place's `told`; '' as long as it is not here. */
  function word(name) {
    if (!name) return '';
    wants.add(name);
    const n = names[name], had = words.get(name);
    if (n && (!had || had.of !== n)) {
      words.set(name, { of: n, text: '' });
      fetch('shelf/' + n).then(r => r.json()).then(v => { const t = all.told.split('/').slice(1).reduce((v, k) => v && v[k], v); words.set(name, { of: n, text: typeof t === 'string' ? t.trim() : '' }); changed(); }, () => {});
    }
    return had ? had.text : '';
  }
  function picture_plan(chart) {
    const name = all.charts[chart].picture; if (!name) return null;
    wants.add(name);
    const n = names[name], had = plans.get(name); if (!n || had?.of === n) return had?.plan || null;
    // It has another name whenever the places are laid anew, and is mostly the same: then what was drawn by it stays too.
    plans.set(name, { ...had, of: n, plan: had?.plan || null }); fetch('shelf/' + n).then(r => r.text()).then(text => { plans.set(name, { of: n, text, plan: text === had?.text ? had.plan : JSON.parse(text) }); redraw(); }).catch(() => {});
    return had?.plan || null;
  }

  function paint() {
    dirty = false; wants.clear(); for (const n of asks) wants.add(n);
    if (!all || !now) return;
    if (canvas.parentNode?.isConnected) { sized = size(); try { draw(); } finally { sized = null; } }
    for (const p of plates) if (p.e.isConnected) p.draw(); else plates.delete(p);
    const list = [...wants].slice(0, 400).sort(), text = plugin + list.join('\n');
    if (text !== asked) { asked = text; tell({ do: 'pictures', plugin, files: list }); }
  }
  function draw() {
    const [w, h] = size(); if (!w) return;
    if (first) begin();
    fly_on(); if (!flight && !loose()) { const was = settled(); Object.assign(at, held(at)); if (was) settle.at = { ...at }; }
    const fine = scale(), W = Math.round(w * fine), H = Math.round(h * fine);
    if (canvas.width !== W || canvas.height !== H) { canvas.width = W; canvas.height = H; }
    g.setTransform(fine, 0, 0, fine, 0, 0); g.clearRect(0, 0, w, h);
    const X = x => (x - at.x) * at.k + w / 2, Y = y => (y - at.y) * at.k + h / 2, deep = lean(); let E = eye(); high = 0;
    if (solid.hidden === deep) solid.hidden = !deep;
    if (deep) [E, high] = rise(E, w, h, W, H, fine); else { canvas.style.opacity = ''; ground_flat(X, Y, w, h, W, H, fine); }
    const P = (x, y) => E.see(x, y, high);
    seen = [];
    // X and Y each alone say where something is only on the flat map; `put` says it on both.
    const calm_ = tool?.calm, by = { g, X: deep ? () => NaN : X, Y: deep ? () => NaN : Y, put: P, w, h, k: at.k, chart: at.chart, accent: skin.accent, font: FONT, afar: dusk(), icon: (kind, wide) => icon(kind, wide, fine) }; if ((!tool || calm_) && !find && signs) seen.push(...signs.draw(by));
    if (tool && !calm_) tool.draw(by); else if (line) way(P, w, h); else { marks(P, w, h, fine); if (!find) signs?.over(by); }
    if (calm_) tool.draw(by);
    const spot = !tool && pinned();
    if (spot) { const [x, y, s] = P(spot.x, spot.y); if (s > 0) { g.beginPath(); g.arc(x, y, 9, 0, Math.PI * 2); g.fillStyle = skin.accent; g.fill(); g.lineWidth = 4; g.strokeStyle = '#fff'; g.stroke(); } }
    const p = all.places[chosen];
    // On the map page what stands there is part of the page, with its photo.
    if (p?.on.includes(at.chart) && !deep) { const [x, y] = P(p.x, p.y); g.drawImage(icon(p.kind, 52, fine, true), x - 46, y - 46, 92, 92); }
    if (p?.photo) picture(p.photo); for (const o of p?.photos || []) if (o.file) picture(o.file);
    me(P);
  }
  /** The ground of the flat map. */
  function ground_flat(X, Y, w, h, W, H, fine) {
    g.imageSmoothingQuality = at.k * fine > 1 ? 'medium' : 'high';
    // A floor lies over the ground, so that one still sees where.
    const main = all.worlds[all.charts[at.chart].in].main.i, low = at.chart !== main; let o = low ? land(g, main, X, Y, at.k, w, h, fine, WHOLE) : null;
    // That lies there as under paper, on which the floor is drawn.
    if (low) { if (o) { soft(X, Y, o); flood(g, o, X, Y, at.k, w, h); } laid(g, main, X, Y, at.k); g.fillStyle = `rgb(${skin.paper} / ${UNDER})`; g.fillRect(0, 0, w, h); }
    // Its own edges fade before it lies on the ground.
    if (low) {
      if (sheet.width !== W || sheet.height !== H) { sheet.width = W; sheet.height = H; }
      const t = sheet.getContext('2d'); t.setTransform(fine, 0, 0, fine, 0, 0); t.clearRect(0, 0, w, h); t.imageSmoothingQuality = g.imageSmoothingQuality;
      const own = land(t, at.chart, X, Y, at.k, w, h, fine, WHOLE, true); if (own) { soft(X, Y, own, t); g.drawImage(sheet, 0, 0, w, h); o = own; }
    } else o = land(g, at.chart, X, Y, at.k, w, h, fine, WHOLE);
    if (o && !low) { soft(X, Y, o); flood(g, o, X, Y, at.k, w, h); }
    laid(g, at.chart, X, Y, at.k);
    if (o?.dodge && !low) { g.globalCompositeOperation = 'color-dodge'; g.fillStyle = `rgb(${o.dodge},${o.dodge},${o.dodge})`; g.fillRect(0, 0, w, h); g.globalCompositeOperation = 'source-over'; }
    const fog = covered(); if (fog) g.drawImage(fog.e, X(fog.x), Y(fog.y), fog.w * at.k, fog.h * at.k);
  }
  /** Where pictures end in a straight line they fade: no edge across the window. */
  function soft(X, Y, o, t = g) { const m = o.shade; if (!m) return; t.save(); t.globalCompositeOperation = 'destination-in'; t.drawImage(m.e, X(m.x), Y(m.y), m.w * at.k, m.h * at.k); t.restore(); }
  /** How much of the ground is seen near the edge of what these tiles cover of a box: nothing there, and all of it `far` metres further in. As one
      for all of them, or each would fade on its own and stand out against the next. */
  function shade(tiles, [bx, by, bw, bh], far) {
    const c = far / 10, nx = Math.ceil(bw / c), ny = Math.ceil(bh / c), e = Object.assign(document.createElement('canvas'), { width: nx, height: ny }), t = e.getContext('2d', { willReadFrequently: true });
    for (const [, x, y, w, h] of tiles) { const l = Math.round((x - bx) / c), u = Math.round((y - by) / c); t.fillRect(l, u, Math.round((x + w - bx) / c) - l, Math.round((y + h - by) / c) - u); }
    // The mean of what lies around each point, twice: half at an edge, all of it further in.
    const px = t.getImageData(0, 0, nx, ny), R = 5; let a = Float32Array.from({ length: nx * ny }, (_, i) => px.data[i * 4 + 3] / 255);
    const mean = (n, lines, step, next) => { const b = new Float32Array(nx * ny); for (let l = 0; l < lines; l++) { let sum = 0; const v = i => i < 0 || i >= n ? 0 : a[l * next + i * step]; for (let i = -R; i < R; i++) sum += v(i); for (let i = 0; i < n; i++) { sum += v(i + R); b[l * next + i * step] = sum / (2 * R + 1); sum -= v(i - R); } } a = b; };
    for (let i = 0; i < 2; i++) { mean(nx, ny, 1, nx); mean(ny, nx, nx, 1); }
    for (let i = 0; i < a.length; i++) { const v = Math.min(1, Math.max(0, a[i] * 2 - 1)); px.data[i * 4 + 3] = 255 * v * v * (3 - 2 * v); }
    t.putImageData(px, 0, 0); return { e, x: bx, y: by, w: nx * c, h: ny * c };
  }
  /** The part of a map that has a picture: its files may be larger. */
  function drawn(o, d, within) {
    const W = o.e.width, H = o.e.height, [x, y, w, h] = within || [o.x, o.y, o.w, o.h], l = Math.max(0, Math.round((x - o.x) * o.k)), u = Math.max(0, Math.round((y - o.y) * o.k)), r = Math.min(W, Math.round((x + w - o.x) * o.k)), b = Math.min(H, Math.round((y + h - o.y) * o.k));
    let x0 = r, x1 = l, y0 = b, y1 = u; for (let j = u; j < b; j++) for (let i = l; i < r; i++) if (d[(j * W + i) * 4 + 3] > 200) { if (i < x0) x0 = i; if (i >= x1) x1 = i + 1; if (j < y0) y0 = j; if (j >= y1) y1 = j + 1; }
    return x1 > x0 ? [o.x + x0 / o.k, o.y + y0 / o.k, (x1 - x0) / o.k, (y1 - y0) / o.k] : [x, y, w, h];
  }
  /** Whether pictures are full up to a side beyond which there is nothing. */
  function ends(o, d, tiles) {
    const W = o.e.width, H = o.e.height, full = (x, y) => { const i = Math.round((x - o.x) * o.k), j = Math.round((y - o.y) * o.k); return i >= 0 && j >= 0 && i < W && j < H && d[(j * W + i) * 4 + 3] > 200; }, e = 3 / o.k;
    return [...tiles, ['', ...o.box]].some(([name, x, y, w, h]) => [[x, y, h, -1, 0], [x + w, y, h, 1, 0], [x, y, w, 0, -1], [x, y + h, w, 0, 1]].some(([a, b, long, i, j]) => {
      let n = 0; for (const s of [.1, .3, .5, .7, .9]) { const p = a + (j ? long * s : 0), q = b + (i ? long * s : 0); if (full(p - i * e, q - j * e) && !(name && full(p + i * e, q + j * e))) n++; }
      return n > 2;
    }));
  }
  /** Whether a picture has a ground of its own up to its corners: then it is a round one, or its square would lie on the land. */
  function tiled(p) {
    if (p.tiled === undefined) { const t = Object.assign(document.createElement('canvas'), { width: 16, height: 16 }).getContext('2d', { willReadFrequently: true }); t.drawImage(p, 0, 0, 16, 16); const d = t.getImageData(0, 0, 16, 16).data; p.tiled = [0, 15, 240, 255].every(i => d[i * 4 + 3] > 250); }
    return p.tiled;
  }
  /** A picture in the middle of a square, or round where it is a solid one. */
  function fit(t, p, x, y, wide, round = wide) {
    if (tiled(p)) {
      const k = round / Math.min(p.naturalWidth, p.naturalHeight), e = Object.assign(document.createElement('canvas'), { width: 192, height: 192 }), c = e.getContext('2d'), a = p.naturalWidth * k * 192 / round, b = p.naturalHeight * k * 192 / round;
      c.arc(96, 96, 96, 0, TAU); c.clip(); c.imageSmoothingQuality = 'high'; c.drawImage(p, 96 - a / 2, 96 - b / 2, a, b); t.imageSmoothingQuality = 'high'; t.drawImage(e, x - round / 2, y - round / 2, round, round); return;
    }
    const k = Math.min(wide / p.naturalWidth, wide / p.naturalHeight), a = p.naturalWidth * k, b = p.naturalHeight * k; t.imageSmoothingQuality = 'high'; t.drawImage(p, x - a / 2, y - b / 2, a, b);
  }
  /** An icon as it is drawn on the ground, with a shadow; made once, because a shadow is slow. */
  function icon(kind, wide, fine, glow) {
    const p = picture(all.kinds[kind].image), key = `${kind} ${wide} ${fine} ${glow ? skin.accent : ''}`, had = icons.get(key);
    if (had && had.of === (p || all.kinds[kind].name)) return had.e;
    const room = glow ? 20 : 6, all_ = wide + room * 2, e = Object.assign(document.createElement('canvas'), { width: Math.ceil(all_ * fine), height: Math.ceil(all_ * fine) }), t = e.getContext('2d');
    t.scale(fine, fine); t.shadowColor = glow ? skin.accent : 'rgba(0,0,0,.85)'; t.shadowBlur = (glow ? 18 : 5) * fine; t.shadowOffsetY = glow ? 0 : fine;
    const put = () => { if (p) fit(t, p, all_ / 2, all_ / 2, wide); else { t.beginPath(); t.arc(all_ / 2, all_ / 2, wide * .4, 0, TAU); t.fillStyle = '#272c55'; t.fill(); t.shadowColor = 'transparent'; t.lineWidth = wide * .05; t.strokeStyle = 'rgba(255,255,255,.75)'; t.stroke(); t.fillStyle = '#fff'; t.font = `900 ${wide * .44}px ${FONT}`; t.textAlign = 'center'; t.textBaseline = 'middle'; t.fillText([...all.kinds[kind].name][0] || '', all_ / 2, all_ / 2 + wide * .02); } };
    put(); if (glow) put();
    icons.set(key, { of: p || all.kinds[kind].name, e }); return e;
  }
  /** Drawn once and kept: a small thing of w by h pixels that is seen often. */
  function kept(key, w, h, fine, draw) { const id = `${key} ${fine}`; let e = icons.get(id)?.e; if (!e) { e = Object.assign(document.createElement('canvas'), { width: Math.ceil(w * fine), height: Math.ceil(h * fine) }); const t = e.getContext('2d'); t.scale(fine, fine); draw(t); icons.set(id, { e }); } return e; }
  const css = (t, a = 1) => `rgba(${t.split(' ').join(',')},${a})`, case_ = () => `rgb(${rgb(skin.mid).map(v => Math.round((v + (1 - v) * .36) * 255)).join(',')})`;
  /** Its picture in a square, or the first letter of its name. */
  function face(t, kind, x, y, wide, round) {
    const p = picture(all.kinds[kind].image); if (p) return fit(t, p, x, y, wide, round);
    t.beginPath(); t.arc(x, y, wide / 2, 0, TAU); t.fillStyle = css(skin.ink); t.fill(); t.fillStyle = '#fff'; t.font = `900 ${wide * .56}px ${FONT}`; t.textAlign = 'center'; t.textBaseline = 'middle'; t.fillText([...all.kinds[kind].name][0] || '', x, y + wide * .03);
  }
  /** Whether its picture is a light one, which white would hide. */
  function light(kind) {
    const k = all.kinds[kind], p = picture(k.image); if (!p) return false; if (k.light?.of === p.src) return k.light.is;
    const t = Object.assign(document.createElement('canvas'), { width: 16, height: 16 }).getContext('2d', { willReadFrequently: true }); t.drawImage(p, 0, 0, 16, 16); const d = t.getImageData(0, 0, 16, 16).data; let s = 0, n = 0; for (let i = 0; i < d.length; i += 4) { s += (d[i] * .3 + d[i + 1] * .59 + d[i + 2] * .11) * d[i + 3]; n += d[i + 3]; }
    k.light = { of: p.src, is: s > n * 178 }; return k.light.is;
  }
  /** A kind as a round knob that stands on the land, its foot at the middle of the lower edge. */
  const knob = (kind, fine) => kept(`knob ${kind} ${skin.mid} ${!!picture(all.kinds[kind].image)}`, KNOB + 24, KNOB + 30, fine, t => {
    const c = KNOB / 2 + 12, y = KNOB / 2 + 8; t.save(); t.shadowColor = css(skin.ink, .6); t.shadowBlur = 9 * fine; t.shadowOffsetY = 5 * fine; t.beginPath(); t.arc(c, y + 4, KNOB / 2, 0, TAU); t.fillStyle = case_(); t.fill(); t.restore();
    const f = t.createLinearGradient(c - 8, y - KNOB / 2, c + 8, y + KNOB / 2); if (light(kind)) { f.addColorStop(0, `rgb(${mix(rgb(skin.mid), rgb(skin.ink), .5).map(v => Math.round(v * 255)).join(',')})`); f.addColorStop(.75, css(skin.ink)); } else { f.addColorStop(.3, '#fff'); f.addColorStop(1, css(skin.mist.join(' '))); } t.beginPath(); t.arc(c, y, KNOB / 2, 0, TAU); t.fillStyle = f; t.fill(); t.lineWidth = 2; t.strokeStyle = '#fff'; t.beginPath(); t.arc(c, y, KNOB / 2 - 1, 0, TAU); t.stroke(); face(t, kind, c, y, KNOB * .7, KNOB - 4);
  });
  /** How many lie there. */
  function badge(n, x, y, tall, s) { g.font = `900 ${(tall ? 13 : 12) * s}px ${FONT}`; const wide = Math.max(width('0', '900 13px') * (tall ? 1 : .925) * s * String(n).length + 10 * s, 17 * s), r = 8.5 * s; g.beginPath(); g.arc(x + r, y, r, TAU / 4, TAU * .75); g.arc(x + wide - r, y, r, -TAU / 4, TAU / 4); g.closePath(); g.fillStyle = css(skin.ink); g.fill(); g.fillStyle = '#fff'; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText(n, x + wide / 2, y + .5 * s); }
  /** An area from afar: how much is left in it, or a tick, and its name, white in a dark breath. */
  const plaque = (name, n, tall, fine, bare) => { const W = Math.max(width(name, '900 14.5px'), 60) + 60, H = 96; return [kept(`plaque ${name} ${n} ${tall} ${skin.ink} ${bare}`, W, H, fine, t => {
    if (!bare) { t.save(); t.translate(W / 2, H / 2); t.scale(1, H / W); const f = t.createRadialGradient(0, 0, 0, 0, 0, W / 2); f.addColorStop(0, css(skin.ink, .7)); f.addColorStop(.5, css(skin.ink, .42)); f.addColorStop(1, css(skin.ink, 0)); t.fillStyle = f; t.fillRect(-W / 2, -W / 2, W, W); t.restore(); }
    t.textAlign = 'center'; t.textBaseline = 'middle'; t.lineJoin = t.lineCap = 'round'; const [ink, edge] = bare === 'bare' ? [css(skin.ink), '#fff'] : ['#fff', css(skin.ink, bare ? .86 : .72)], glow = bare === 'bare' ? 'transparent' : css(skin.ink, .9); t.fillStyle = ink; t.strokeStyle = edge; t.shadowColor = glow; t.shadowBlur = 7 * fine;
    const say = (text, size, y, line) => { t.font = `900 ${size}px ${FONT}`; t.lineWidth = line; t.strokeText(text, W / 2, y); t.shadowColor = 'transparent'; t.fillText(text, W / 2, y); t.shadowColor = glow; };
    if (n) say(n, tall ? 24.5 : 27, H / 2 - 10, 4); else { t.beginPath(); t.moveTo(W / 2 - 8, H / 2 - 10); t.lineTo(W / 2 - 2, H / 2 - 4); t.lineTo(W / 2 + 9, H / 2 - 17); t.lineWidth = 8; t.stroke(); t.shadowColor = 'transparent'; t.lineWidth = 4; t.strokeStyle = ink; t.stroke(); t.strokeStyle = edge; } say(name, 14.5, H / 2 + 14, 3.5);
  }), W, H]; };
  /** In which area something lies that says nothing of it: that of the nearest place. */
  function by_near(o, c) { if (o.by === undefined) { let d = Infinity; o.by = null; for (const p of c.places) { const n = (p.x - o.x) ** 2 + (p.y - o.y) ** 2; if (n < d) { d = n; o.by = p.area; } } } return o.by; }
  /** What is seen from this far: the areas as a whole, and in those that are near what lies in them, many together as one. */
  function level() {
    const step = Math.round(Math.log2(at.k) * 2), c = all.charts[at.chart], deep = lean(), night = dusk(), up = raised(), of = `${serial} ${size()} ${deep} ${night} ${up}`, near = full(), key = `${step} ${near} ${of}`; if (c.level?.key === key) return c.level;
    // While he zooms, what lies together may be a little old: with ten thousands of places finding it takes longer than a frame.
    if (c.level?.of === of && performance.now() - c.level.at < 160) { redraw(); return c.level; }
    const k = 2 ** (step / 2), open = new Set(), signs = [], area = all.area[world()], extents = c.wide || (c.wide = wide(c));
    // An area that is all of a pile has no sign beside that.
    const own = new Set(all.worlds[c.in].piles.map(o => o.charts[0].of));
    const down = a => {
      const e = extents.get(a); if (!e) return;
      if (own.has(a)) { open.add(a); all.areas[a].kids.forEach(down); return; }
      if (find || only || e.wide * k > open_at() && !(far && all.areas[a].up === undefined)) { open.add(a); all.areas[a].kids.forEach(down); } else if (area[a][1]) signs.push({ a, x: e.x, y: e.y, ...amount(a), off: [...under_area(a)].every(i => all.off[i]) });
    };
    // On a floor of its own there is only one.
    const tops = all.areas.map((a, i) => i).filter(i => all.areas[i].up === undefined);
    const far = !deep && afar(c, k);
    if (c.pile) for (const a of extents.keys()) open.add(a);
    // In space it is one or the other: all areas as numbers, or all that lies in them, or in the one that stands out.
    else if (night) for (const a of stage(c.i).areas) { const e = extents.get(a); signs.push({ a, x: e.x, y: e.y, ...amount(a), off: [...under_area(a)].every(i => all.off[i]) }); }
    else if (deep) for (const a of up === null ? extents.keys() : under_area(up)) open.add(a);
    else tops.forEach(down);
    // Of what lies on floors a pile says how much it is, unless its area does so already.
    const shut = new Set(signs.flatMap(s => [...under_area(s.a)])), piles = c.pile ? [] : all.worlds[c.in].piles.map(o => { const l = o.charts.flatMap(c => c.shows.filter(p => p.on[0] === c.i && !p.maybe)); return { pile: o, ...lies(o), n: l.reduce((n, p) => n + (shut.has(p.area) ? 0 : p.count || 1), 0), hid: l.length ? l.every(p => shut.has(p.area)) : !o.charts.some(c => c.places.some(p => !shut.has(p.area))) && signs.length > 0 }; }).filter(o => !o.hid && (o.n || !find && !only && o.wide * k > 90) && (!deep || up === null || o.pile.charts.some(c => c.places.some(p => open.has(p.area)))));
    // Those of which others say that they are gone lie below the rest, and in no number.
    const shown = night ? [] : c.shows.filter(p => open.has(p.area)), heaps = [...heap(shown.filter(p => p.gone), k), ...heap(shown.filter(p => !p.gone), k)], clocks = heap(c.gone.filter(p => open.has(p.area)), k);
    signs.sort((a, b) => b.n - a.n); piles.sort((a, b) => b.n - a.n);
    return c.level = { key, of, at: performance.now(), signs, piles, heaps, clocks };
  }
  /** From how near to how near what lies on the land comes apart. */
  const near_by = k => { const s = stage(at.chart), from = Math.max(s.day, s.home.k); return sm(Math.log2(from * 1.3), Math.log2(from * 5), Math.log2(k)); };
  /** Pixels: how far apart two are. Where an area is seen as a whole they stand wide apart, for the land is what one looks at. */
  const apart = k => lean() ? size()[0] < 600 ? 76 - 14 * near_by(k) : 98 - 36 * near_by(k) : APART;
  /** As near as one comes. */
  const nearest = () => lean() ? closest(at.chart) : Math.min(12, closest(at.chart)), full = () => at.k >= nearest() * .95;
  /** So near that what lies here comes apart, or as near as one comes: there it is laid side by side. */
  const open_up = o => { const [x0, x1, y0, y1] = around(o.l), k = apart(at.k) * 1.3 / (Math.hypot(x1 - x0, y1 - y0) || 1e-6); return to({ x: o.x, y: o.y, k: Math.min(nearest(), Math.max(at.k * 1.6, k)) }); };
  /** Places that would lie on each other are one, with its commonest kind; `l` says which they are. As near as one comes each stands for
      itself, beside the others of its spot. */
  function heap(places, k) {
    if (full()) { const l = places.map(p => ({ x: p.x, y: p.y, n: 1, sum: p.maybe ? 0 : p.count || 1, p, sure: !p.maybe, kind: p.kind, l: [p] })); return spread(l, 46 / at.k); }
    const cells = new Map(), room = apart(k), cell = room / k;
    for (const p of places) {
      const id = Math.floor(p.x / cell) * 1e6 + Math.floor(p.y / cell); let o = cells.get(id);
      if (!o) cells.set(id, o = { x: 0, y: 0, n: 0, sum: 0, p, sure: false, kinds: new Map(), l: [] });
      o.l.push(p);
      o.x += p.x; o.y += p.y; o.n++; o.sum += p.maybe ? 0 : p.count || 1; o.sure = o.sure || !p.maybe; o.kinds.set(p.kind, (o.kinds.get(p.kind) || 0) + 1);
    }
    // Two whose middles lie close at the edge between them are one.
    for (const [id, o] of [...cells].sort((a, b) => b[1].n - a[1].n)) if (cells.has(id)) for (const by of [1e6, -1e6, 1, -1, 1e6 + 1, 1e6 - 1, -1e6 + 1, -1e6 - 1]) {
      const q = cells.get(id + by); if (!q || q === o || Math.hypot(q.x / q.n - o.x / o.n, q.y / q.n - o.y / o.n) * k > room * .72) continue;
      o.x += q.x; o.y += q.y; o.n += q.n; o.sum += q.sum; o.sure = o.sure || q.sure; o.l.push(...q.l); for (const [i, n] of q.kinds) o.kinds.set(i, (o.kinds.get(i) || 0) + n); cells.delete(id + by);
    }
    return [...cells.values()].map(o => { let kind = o.p.kind, most = 0; for (const [i, n] of o.kinds) if (n > most) [kind, most] = [i, n]; return { x: o.x / o.n, y: o.y / o.n, n: o.n, sum: o.sum, p: o.p, sure: o.sure, kind, l: o.l }; });
  }
  /** Seen as a whole, an area that lies scattered over all of it would stand open among the others. */
  function afar(c, k) { return new Set([...(c.wide || (c.wide = wide(c))).keys()].filter(a => all.areas[a].up === undefined)).size > 1 && k < held({ ...at, ...sight(around(c.shows.length ? c.shows : c.places)) }, c.i).k * 1.2; }
  /** The edge of an area, if it is one of this world: others have the same metres for something else. */
  const edge = (a, c) => { const o = all.areas[a]; return o.shape && (o.chart === undefined || all.charts[all.chart.get(o.chart)]?.in === c.in) ? o.shape : null; };
  const inside = (l, x, y) => { let is = false; for (let i = 0, j = l.length - 1; i < l.length; j = i++) { const [a, b] = l[i], [c, d] = l[j]; if (b > y !== d > y && x < (c - a) * (y - b) / (d - b) + a) is = !is; } return is; };
  /** Of each area with what is in it on this chart: its middle, and how wide it is. */
  function wide(c) {
    const by = new Map(); for (const p of c.places) if (p.on[0] === c.i) for (let a = p.area; a !== undefined; a = all.areas[a].up) { if (!by.has(a)) by.set(a, []); by.get(a).push(p); }
    const mid = (l, key) => l.map(p => p[key]).sort((a, b) => a - b)[l.length >> 1];
    return new Map([...by].map(([a, l]) => { const s = edge(a, c), [x0, x1, y0, y1] = around(s ? s.map(([x, y]) => ({ x, y })) : l); return [a, { x: s ? (x0 + x1) / 2 : mid(l, 'x'), y: s ? (y0 + y1) / 2 : mid(l, 'y'), wide: Math.max(x1 - x0, y1 - y0) }]; }));
  }
  function marks(P, w, h, fine) {
    const { signs, piles, heaps, clocks } = level(), taken = [], c = all.charts[at.chart], deep = lean();
    if (deep) for (const o of heaps) o.to = P(o.x, o.y);
    if (chosen !== null && deep) {
      // Those around it stand on the ground too, as far as they are not in each other's way; near the horizon there would be hundreds.
      const [a, b] = P(all.places[chosen].x, all.places[chosen].y), had = [[a, b]];
      for (const o of heaps.filter(o => o.to[2] > .42 && o.to[2] < 2.6 && o.to[0] > -20 && o.to[0] < w + 20 && o.to[1] < h + 20 && !(o.n === 1 && o.p.i === chosen)).sort((a, b) => b.to[1] - a.to[1])) { const [x, y, s] = o.to; if (had.length > 60 || had.some(t => Math.hypot(t[0] - x, t[1] - y) < 74)) continue; had.push([x, y, Math.min(1.15, Math.max(.7, .85 * s)), o]); }
      for (const [x, y, s, o] of had.slice(1).reverse()) { stud(o, x, y, s, w < 600, fine); seen.push([o, x, y]); } return;
    }
    if (chosen !== null) {
      g.fillStyle = '#fff'; g.lineWidth = 2.5; g.strokeStyle = `rgb(${skin.ink} / .75)`; g.beginPath();
      for (const o of heaps) { const [x, y] = P(o.x, o.y); if (x < 0 || y < 0 || x > w || y > h) continue; g.moveTo(x + 3, y); g.arc(x, y, 3, 0, TAU); seen.push([o, x, y]); }
      g.stroke(); g.fill(); return;
    }
    // Room for what has a name: whoever finds none where it belongs stands beside that, so that none is hidden.
    const free = (x, y, a, b) => Math.hypot(Math.max(0, x - a), Math.max(0, h - y - b)) >= corner && !taken.some(t => Math.abs(t[0] - x) < t[2] + a && Math.abs(t[1] - y) < t[3] + b);
    const place = (x, y, a, b) => { let is = null; for (let i = 0; !is && i < 5; i++) for (let j = 0; !is && j < (i ? 8 : 1); j++) { const u = x + Math.cos(j * TAU / 8) * i * a * .5, v = y + Math.sin(j * TAU / 8) * i * b; if (free(u, v, a, b)) is = [u, v]; } const [u, v] = is || [x, y]; if (is || !deep) taken.push([u, v, a, b]); return [u, v, !is]; };
    // What the badge or the drawer would cut stands at its edge, and what lies well under it is not there.
    const clear = (x, y, m) => { const d = Math.hypot(x, h - y), r = corner + m; return !corner || d >= r ? [x, y] : d < r - m * 2.2 ? null : [x * r / d, h - (h - y) * r / d]; };
    const tall = w < 600, R = tall ? 20 : 27, small = tall ? 13 : 14, near = at.k > held({ ...at, k: 0 }).k * (deep ? 2.4 : 1.6);
    const stand = signs.map(s => {
      // One that would be cut by the side of the window is held inside; leant back one that has no room is seen nearer by.
      const [at_, y] = P(s.x, s.y), m = Math.max(R, width(all.areas[s.a].name, '700 15px') / 2) + 8, x = Math.max(m, Math.min(w - m, at_)); if (Math.abs(x - at_) > m || y < (deep ? 58 : -40) || y > h + 40) return null;
      const at = clear(x, y + 11, R + 14); if (!at) return null; const [u, v, full] = place(...at, m - 4, R + (deep ? 6 : 13)); return full && deep ? null : [s, u, v - 11];
    }).filter(Boolean);
    // Leant back only the fuller ones of those that lie close together are named: the others are named nearer by.
    const named = [], roomy = ([x, y]) => !deep || !named.some(([a, b]) => Math.abs(a - x) < 190 && Math.abs(b - y) < 84) && named.push([x, y]);
    const lie = (deep ? [...piles].sort((a, b) => b.n - a.n) : piles).map(o => { const [x, y] = P(o.x, o.y); if (x < -200 || y < -20 || x > w + 200 || y > h + 20 || !roomy([x, y])) return null; const a = width(o.pile.name, `700 ${small}px`), b = o.n ? width(o.n, `900 ${small}px`) + 7 : 0, wide = a + b + 22, m = wide / 2 + 8; if (x < -20 || x > w + 20) return null; const at = clear(Math.max(m, Math.min(w - m, x)), y, wide / 2); return at && [{ ...o, half: wide / 2, a }, ...place(...at, wide / 2 + 3, 17)]; }).filter(Boolean);
    // Where an area is seen as a whole, nothing of what is in it is.
    const open = o => !signs.some(s => { const e = c.wide.get(s.a); return Math.max(Math.abs(o.x - e.x), Math.abs(o.y - e.y)) < e.wide / 2; });
    if (deep) for (const o of heaps) if (o.n > 1) for (const [q, x, y] of lie) if (Math.abs(o.to[0] - x) < q.half + 12 && Math.abs(o.to[1] - y) < 32) o.to[1] = o.to[1] < y ? y - 33 : y + 31;
    const up = raised(), own = up === null ? null : under_area(up), in_ = o => open(o) && (!own || own.has(by_near(o, c)));
    if (!signs.length || !deep) texts(P, w, h, near, free, in_, deep ? heaps : null);
    if (near && !(deep && signs.length)) gates(P, w, h, c, in_);
    for (const o of clocks) { const [x, y] = P(o.x, o.y); if (x > -CLOCK && y > -CLOCK && x < w + CLOCK && y < h + CLOCK) { clock(x, y, o.l); seen.push([o, x, y]); } }
    const half = ICON / 2 + 6; let n = 0;
    g.font = `900 15px ${FONT}`; g.textAlign = 'left'; g.textBaseline = 'middle'; g.lineJoin = 'round'; g.lineWidth = 4; g.strokeStyle = 'rgba(0,0,0,.8)';
    if (deep) {
      const size_ = .84 + .16 * near_by(at.k); g.globalAlpha = 1 - mood.dusk;
      for (const o of heaps.filter(o => o.to[0] > -half && o.to[1] > -half && o.to[0] < w + half && o.to[1] < h + half * 2).sort((a, b) => a.to[1] - b.to[1])) { const [x, y] = o.to; if (n++ > 700) break; stud(o, x, y, size_, w < 600, fine); seen.push([o, x, y - 5]); }
      g.globalAlpha = 1;
    } else for (const o of heaps) {
      const [x, y] = P(o.x, o.y); if (x < -half || y < -half || x > w + half || y > h + half || n++ > 900) continue;
      g.globalAlpha = o.p.gone ? .3 : o.sure ? 1 : .45; g.drawImage(icon(o.kind, ICON, fine), x - half, y - half, half * 2, half * 2); g.globalAlpha = 1; seen.push([o, x, y]);
      if (o.n === 1 && o.p.lies) height(x + 14, y - 13, o.p.lies === 'above' || o.p.lies > 0);
      if (o.sum > 1 && !o.p.gone) { g.strokeText(o.sum, x + 9, y + 15); g.fillStyle = skin.accent; g.fillText(o.sum, x + 9, y + 15); }
    }
    g.textAlign = 'center';
    for (const [o, x, y] of lie) {
      const left = x - o.half + 11, end = o.half - Math.min(14, o.half); g.globalAlpha = o.n ? 1 : .72; g.beginPath(); g.arc(x - end, y, 14, TAU / 4, TAU * .75); g.arc(x + end, y, 14, -TAU / 4, TAU / 4); g.closePath(); if (deep) { g.save(); g.shadowColor = case_(); g.shadowOffsetY = 4 * fine; g.fillStyle = '#fff'; g.fill(); g.restore(); } else { g.fillStyle = `rgb(${skin.paper})`; g.fill(); g.lineWidth = 2; g.strokeStyle = `rgb(${skin.ink} / .3)`; g.stroke(); }
      g.textAlign = 'left'; g.font = `700 ${small}px ${FONT}`; g.fillStyle = `rgb(${skin.ink})`; g.fillText(o.pile.name, left, y + 1); if (o.n) { g.font = `900 ${small}px ${FONT}`; g.fillText(o.n, left + o.a + 7, y + 1); } g.globalAlpha = 1; g.textAlign = 'center'; seen.push([o, x, y]);
    }
    for (const [s, x, y] of stand) {
      seen.push([s, x, y]);
      if (deep) { const [e, a, b] = plaque(all.areas[s.a].name, s.n, tall, fine, ground_under(x, y, width(all.areas[s.a].name, '900 14.5px') / 2)); g.globalAlpha = (s.off ? .55 : 1) * mood.dusk; g.drawImage(e, x - a / 2, y + 6 - b / 2, a, b); g.globalAlpha = 1; continue; }
      // Round its edge, as round the things on the wheel, how much of it is collected.
      const arc = (r, part, color, wide) => { g.beginPath(); g.arc(x, y, r, -TAU / 4, (part - .25) * TAU); g.lineWidth = wide; g.strokeStyle = color; g.stroke(); }, done = 1 - s.n / s.all;
      g.globalAlpha = s.off ? .5 : 1; g.beginPath(); g.arc(x, y, R, 0, TAU); g.fillStyle = `rgb(${skin.paper})`; g.fill(); arc(R + 1, 1, `rgb(${skin.ink} / .3)`, 2);
      arc(R - 3.5, 1, `rgb(${skin.ink} / .14)`, 3); if (done > 0) arc(R - 3.5, done, `rgb(${skin.ink})`, 3);
      g.fillStyle = `rgb(${skin.ink})`; g.font = `900 ${(s.n > 999 ? 15 : 18) - (tall ? 2 : 0)}px ${FONT}`; g.fillText(s.n, x, y + 1);
      g.lineWidth = 4; g.strokeStyle = `rgb(${skin.ink} / .85)`; g.fillStyle = '#fff'; g.font = `700 15px ${FONT}`; g.strokeText(all.areas[s.a].name, x, y + R + 15); g.fillText(all.areas[s.a].name, x, y + R + 15); g.globalAlpha = 1;
    }
  }
  /** What a name stands on: land, where it has a dark breath; its edge, where that would lie on the light beside it; or that light. */
  const ground_under = (x, y, m) => { const n = [[0, -4], [0, 20], [-m - 14, 10], [m + 14, 10], [-m * .5, 24], [m * .5, 24], [0, -24]].filter(([a, b]) => solid_at(x + a, y + b)).length; return n > 6 ? '' : n > 3 ? 'edge' : 'bare'; };
  /** Whether the thing itself is seen at this point of the window. */
  function solid_at(x, y) { const o = slabs.get(at.chart)?.shape, [u, v] = ground_at(eye(), x, y); return !!o?.body[Math.floor((v - o.y) / o.unit) * o.W + Math.floor((u - o.x) / o.unit)]; }
  /** One that lies there, or many as one, standing on the land. */
  function stud(o, x, y, s, tall, fine) {
    const was = g.globalAlpha; g.globalAlpha = was * (o.p.gone ? .4 : o.sure ? 1 : .55); g.drawImage(knob(o.kind, fine), x - (KNOB / 2 + 12) * s, y - (KNOB / 2 + 13) * s, (KNOB + 24) * s, (KNOB + 30) * s);
    if (o.n === 1 && o.p.lies) height(x + 15 * s, y - 20 * s, o.p.lies === 'above' || o.p.lies > 0); if (o.sum > 1 && !o.p.gone) badge(o.sum, x + 5 * s, y + 12 * s, tall, Math.max(.9, s)); g.globalAlpha = was;
  }
  /** The names of small pieces of ground, once there is room for them, and those that he looks for. */
  function texts(P, w, h, near, free, open, heaps) {
    const sought = new Set(all.named), l = all.names.filter(n => n.c === at.chart && inside_(P(n.x, n.y), w, h) && (sought.has(n) || near && !find && open(n))); if (l.length > 40 && !sought.size) return;
    g.textAlign = 'center'; g.lineWidth = 3.5; const had = [];
    for (const n of l) {
      const [x, y] = P(n.x, n.y), on = sought.has(n), font = `700 ${on ? 17 : 13}px`, a = width(n.text, font) / 2 + 4; if (!on && (!free(x, y, a, 9) || had.some(t => Math.abs(t[0] - x) < t[2] + a && Math.abs(t[1] - y) < 20) || heaps?.some(o => Math.abs(o.to[0] - x) < a + 20 && Math.abs(o.to[1] - y) < 30))) continue; had.push([x, y, a]); g.font = `${font} ${FONT}`;
      g.globalAlpha = on ? 1 : .78; g.strokeStyle = `rgb(${skin.ink} / .8)`; g.strokeText(n.text, x, y); g.fillStyle = on ? skin.accent : '#fff'; g.fillText(n.text, x, y); g.globalAlpha = 1;
    }
    g.textAlign = 'left'; g.font = `900 15px ${FONT}`; g.lineWidth = 4; g.strokeStyle = 'rgba(0,0,0,.8)';
  }
  const inside_ = ([x, y, s], w, h) => s > 0 && x > 0 && y > 0 && x < w && y < h;
  /** The ways onto other floors and maps, each a small door. */
  function gates(P, w, h, c, open) {
    const l = all.doors.filter(o => o.c === c.i && inside_(P(o.x, o.y), w, h) && open(o)); if (l.length > 40) return; g.save();
    for (const o of l) {
      const [x, y] = P(o.x, o.y); g.beginPath(); g.arc(x, y, 11, 0, TAU); g.fillStyle = `rgb(${skin.ink})`; g.fill(); g.lineWidth = 2; g.strokeStyle = `rgb(${skin.paper})`; g.stroke();
      g.beginPath(); g.moveTo(x - 4.5, y + 5.5); g.lineTo(x - 4.5, y - 1); g.arc(x, y - 1, 4.5, Math.PI, 0); g.lineTo(x + 4.5, y + 5.5); g.closePath(); g.fillStyle = `rgb(${skin.paper})`; g.fill(); seen.push([{ door: o }, x, y]);
    }
    g.restore();
  }
  /** That it lies above the ground, or below. */
  function height(x, y, up) { g.save(); g.beginPath(); g.moveTo(x - 6, y + (up ? 4 : -4)); g.lineTo(x, y + (up ? -5 : 5)); g.lineTo(x + 6, y + (up ? 4 : -4)); g.closePath(); g.lineJoin = 'round'; g.lineWidth = 4; g.strokeStyle = `rgb(${skin.ink} / .85)`; g.stroke(); g.fillStyle = '#fff'; g.fill(); g.restore(); }
  /** What grows again and is taken, of many the one that comes first: how much of its time is over. */
  function clock(x, y, l) {
    const part = Math.max(...l.map(p => 1 - (now.until[p.id] - Date.now()) / all.kinds[p.kind].grows)), a = (Math.min(1, Math.max(0, part)) - .25) * TAU;
    g.beginPath(); g.arc(x, y, CLOCK, 0, TAU); g.fillStyle = `rgb(${skin.paper} / .9)`; g.fill(); g.lineWidth = 2; g.strokeStyle = `rgb(${skin.ink} / .3)`; g.stroke();
    g.beginPath(); g.arc(x, y, CLOCK, -TAU / 4, a); g.strokeStyle = `rgb(${skin.ink})`; g.stroke();
    g.beginPath(); g.moveTo(x, y - CLOCK + 4); g.lineTo(x, y); g.lineTo(x + Math.cos(a) * (CLOCK - 4), y + Math.sin(a) * (CLOCK - 4)); g.lineCap = g.lineJoin = 'round'; g.stroke(); g.lineCap = 'butt';
  }
  /** The way: what comes next leads, what follows it fades, and the rest is only there. Near by the next ones have their numbers. */
  function way(P, w, h) {
    const l = line.places, here = p => p.on.includes(at.chart), half = ICON / 2 + 6;
    const s = line.at || 0, sums = l.map((n => p => p.i === undefined ? 0 : ++n)(0)), next = l.slice(s, s + AHEAD).filter(here), near = next.length > 1 && next.reduce((n, p, i) => i ? n + Math.hypot(p.x - next[i - 1].x, p.y - next[i - 1].y) : n, 0) / (next.length - 1) * at.k > 34;
    const run = (from, to, color, thick, alpha) => {
      g.beginPath(); let last = null;
      for (let i = from; i < Math.min(l.length, to); i++) { const p = l[i], [x, y, s] = P(p.x, p.y); if (!here(p) || s <= 0) { last = null; continue; } last && !p.jump ? g.lineTo(x, y) : g.moveTo(x, y); last = p; }
      g.globalAlpha = alpha; g.strokeStyle = color; g.lineWidth = thick; g.stroke(); g.globalAlpha = 1;
    };
    g.lineJoin = g.lineCap = 'round';
    if (line.done) {
      run(0, l.length, '#080a1c', 5, .7); run(0, l.length, skin.accent, 2.5, 1);
      for (const p of l.slice(0, 60).reverse()) if (here(p)) { const [x, y] = P(p.x, p.y); g.globalAlpha = p.gone ? .3 : p.maybe ? .45 : 1; g.drawImage(icon(p.kind, ICON, scale()), x - half, y - half, half * 2, half * 2); g.globalAlpha = 1; seen.push([{ p, n: 1 }, x, y]); }
      return;
    }
    // What he has passed already is as far behind as what comes last.
    run(0, l.length, '#080a1c', 6, .7); run(0, s + 1, '#fff', 2.5, .9); run(s + AHEAD - 1, l.length, '#fff', 2.5, .9);
    const step = Math.ceil(AHEAD / 2); for (let i = 6; i >= 1; i--) run(s + AHEAD - 1 + (i - 1) * step, s + AHEAD + i * step, skin.accent, 3, .8 - i * .11);
    run(s, s + AHEAD, '#080a1c', 9, .6); run(s, s + AHEAD, skin.accent, 5, 1);
    g.textAlign = 'center'; g.textBaseline = 'middle';
    // From afar only where it begins, and that leads nearer.
    const own = next.filter(p => p.i !== undefined); for (const p of (near ? own.slice() : own.slice(0, 1)).reverse()) {
      const [x, y] = P(p.x, p.y), i = p !== own[0], r = i ? 13 : 17; if (x < -20 || y < -20 || x > w + 20 || y > h + 20) continue;
      g.beginPath(); g.arc(x, y, r, 0, TAU); g.fillStyle = i ? '#fff' : skin.accent; g.fill(); if (!i) { g.lineWidth = 3; g.strokeStyle = '#fff'; g.stroke(); }
      g.font = `900 ${i ? 14 : 17}px ${FONT}`; g.fillStyle = '#14162c'; g.fillText(sums[l.indexOf(p)], x, y + 1); seen.push([near || next.length < 2 ? { p, n: 1 } : { next }, x, y]);
    }
  }
  /** Where the player is. */
  function me(P) {
    const on = stood(); if (!on || on.in !== all.charts[at.chart].in) return;
    // Which way he looks is a way on the ground.
    const [x, y, s] = P(here.x, here.y), a = (here.turn || 0) * TAU / 360, [u, v] = P(here.x + Math.sin(a) / at.k, here.y - Math.cos(a) / at.k); if (s <= 0) return; g.save(); if (on.i !== at.chart) g.globalAlpha = .55; g.translate(x, y); g.rotate(Math.atan2(u - x, y - v));
    g.beginPath(); g.moveTo(0, -15); g.lineTo(10, 11); g.lineTo(0, 5); g.lineTo(-10, 11); g.closePath(); g.lineJoin = 'round'; g.lineWidth = 5; g.strokeStyle = 'rgba(8,10,28,.85)'; g.stroke(); g.fillStyle = '#fff'; g.fill(); g.restore();
  }

  // ---- small pictures of a chart, for floors and worlds

  /** On a canvas of the page's: this part of a chart, and what is left there as small lights. `more` draws on it, and it is full of ground; true says
      only that it is. */
  function plate(e, chart, part, light, more) {
    const p = {
      e, draw() {
        const c = all?.charts[chart]; if (!c) return;
        const w = e.width, h = e.height, b = part || extent(c), k = Math.min(w / (b[1] - b[0]), h / (b[3] - b[2])) * (more ? 1 : part ? .96 : .88), x0 = (b[0] + b[1]) / 2, y0 = (b[2] + b[3]) / 2, X = x => (x - x0) * k + w / 2, Y = y => (y - y0) * k + h / 2, t = e.getContext('2d');
        t.clearRect(0, 0, w, h);
        // A whole one fills its card; a floor is cut out.
        const full = !part || !!more, bare = !full && !c.picture; if (bare) { land(t, all.worlds[c.in].main.i, X, Y, k, w, h, 1, SMALL, true); t.globalCompositeOperation = 'source-atop'; t.fillStyle = `rgb(${skin.paper} / ${UNDER})`; t.fillRect(0, 0, w, h); t.globalCompositeOperation = 'source-over'; }
        const o = land(t, chart, X, Y, k, w, h, 1, typeof more === 'function' ? WHOLE : SMALL, !full); if (o && full) flood(t, o, X, Y, k, w, h); laid(t, chart, X, Y, k);
        e.style.filter = full && o?.dodge ? `brightness(${(255 / (255 - o.dodge)).toFixed(2)})` : '';
        if (typeof more === 'function') more(t, X, Y, skin.accent);
        if (!light || !now) return;
        const l = (c.shows || []).filter(p => !p.gone), every = Math.ceil(l.length / 1500), r = Math.max(1.6, w / 420);
        for (const [color, s] of [[`rgb(${skin.ink} / .6)`, r + 2], [skin.accent, r]]) { t.fillStyle = color; for (let i = 0; i < l.length; i += every) t.fillRect(X(l[i].x) - s / 2, Y(l[i].y) - s / 2, s, s); }
      },
    };
    plates.add(p); redraw(); return p;
  }

  // ---- the player's hand

  const hands = new Map(); let moved = 0, past = 1, last = 0;
  const spot = e => handAt(e, canvas);
  function zoom(by, [x, y]) {
    // What he looks at stays where it is.
    if (lean() && chosen !== null) [x, y] = eye().o;
    const was = at.k, t = performance.now(), p = ground_at(eye(), x, y); flight = null; gone = null; at.k = Math.min(24, Math.max(.01, at.k * by)); if (lean()) at.k = Math.max(Math.min(at.k, closest(at.chart)), stage(at.chart).all.k * .94); const q = ground_at(eye(), x, y); at.x += p[0] - q[0]; at.y += p[1] - q[1]; if (!loose()) Object.assign(at, held(at)); redraw(); later();
    if (tool || chosen !== null || by >= 1 || at.k < was * .999) { past = 1; return; }
    past = (t - last < PAUSE ? past : 1) / by; last = t; if (past > BEYOND) { past = 1; hands.clear(); beyond(); }
  }
  /** Free ground that he has touched, and that he is led to. */
  let pin = null, goal = null;
  const pinned = () => { const c = all.charts[at.chart]; return pin?.chart === c.id ? pin : goal?.chart === (c.under || c.id) ? goal : null; };
  /** What the page says of the present part follows when the hand rests. */
  const later = () => { clearTimeout(later.t); later.t = setTimeout(changed, 160); };
  canvas.addEventListener('wheel', e => { e.preventDefault(); e.stopPropagation(); zoom(Math.exp(-Math.max(-120, Math.min(120, e.deltaY)) * .0022), spot(e)); }, { passive: false });
  canvas.addEventListener('pointerdown', e => {
    flight = null; canvas.setPointerCapture(e.pointerId);
    // A second finger means the map, whatever the first one had taken hold of.
    if (grabbed !== null) { const [id, p] = grabbed; grabbed = null; tool?.drop(); hands.set(id, p); moved = 99; }
    else if (tool && !hands.size && e.button !== 2 && tool.grab(spot(e), e.pointerType !== 'mouse')) { grabbed = [e.pointerId, spot(e)]; return; }
    if (!hands.size) moved = 0; hands.set(e.pointerId, spot(e));
  });
  canvas.addEventListener('pointermove', e => {
    if (grabbed?.[0] === e.pointerId) { grabbed[1] = spot(e); return tool?.pull(grabbed[1]); }
    const old = hands.get(e.pointerId); if (!old) { if (e.pointerType === 'mouse') canvas.style.cursor = tool ? tool.over(spot(e)) : under(spot(e)) ? 'pointer' : 'grab'; return; }
    const to = spot(e), other = [...hands].find(([id]) => id !== e.pointerId)?.[1];
    moved += Math.hypot(to[0] - old[0], to[1] - old[1]);
    hands.set(e.pointerId, to);
    const half = other ? 2 : 1, E = eye(), a = ground_at(E, ...old), b = ground_at(E, ...to); at.x += (a[0] - b[0]) / half; at.y += (a[1] - b[1]) / half; if (moved >= 6) gone = null;
    if (other) { const d = p => Math.hypot(p[0] - other[0], p[1] - other[1]) || 1; zoom(d(to) / d(old), [(to[0] + other[0]) / 2, (to[1] + other[1]) / 2]); }
    if (!loose()) Object.assign(at, held(at));
    redraw();
  });
  const up = e => {
    if (grabbed?.[0] === e.pointerId) { grabbed = null; return e.type === 'pointerup' ? tool?.let(spot(e)) : tool?.drop(); }
    const own = hands.delete(e.pointerId); if (!own || e.type !== 'pointerup' || hands.size) return;
    if (moved >= 6) later(); else if (!tool) tap(spot(e)); else if (e.button !== 2) tool.touch(spot(e), e.pointerType !== 'mouse');
  };
  function tap(p) {
    const o = under(p); if (tapped(o)) return;
    if (o || chosen !== null || pin) { pin = null; touch(o); redraw(); changed(); } else if (lean() ? !dusk() : at.k > .25) { const [x, y] = ground_at(eye(), ...p); pin = { chart: all.charts[at.chart].id, x, y }; redraw(); changed(); }
  }
  /** What a controller points at: the middle, or the mark that is nearest to it. */
  function aim() {
    const [w, h] = size(); let best = [w / 2, h / 2], d = (lean() ? !dusk() : at.k > .25) ? 70 : 180; if (tool || !all) return best;
    for (const [, x, y] of seen) { const n = Math.hypot(x - w / 2, y - h / 2); if (n < d) [best, d] = [[x, y], n]; } return best;
  }
  canvas.addEventListener('contextmenu', e => { e.preventDefault(); tool?.away(spot(e)); });
  canvas.addEventListener('pointerleave', () => tool?.over(null));
  canvas.addEventListener('pointerup', up); canvas.addEventListener('pointercancel', up);
  // A sign is small, and yields to a place beside it.
  const under = ([x, y]) => { let best = null, d = 30; for (const [o, a, b] of seen) { const n = Math.hypot(o.half ? Math.max(0, Math.abs(a - x) - o.half + 14) : a - x, b - y) + (o.sign || o.door ? 12 : 0); if (n < d) [best, d] = [o, n]; } return best; };
  function touch(o) {
    if (!o) return choose(null);
    if (o.sign) return signs.touch(o.sign);
    if (o.pile) return see(most(o.pile.charts).i);
    if (o.door) { const c = most(o.door.to.map(i => all.charts[i])); return c.in === world() ? to({ x: o.door.x, y: o.door.y, k: at.k }, c.i) : see(c.i); }
    if (o.kind === undefined && o.a !== undefined) return fly(o.a);
    if (o.next) return to(sight(around(o.next)));
    if (o.n > 1) return open_up(o);
    choose(o.p.i);
  }
  /** `aside`: where in the window it is to be, as the card needs the rest. */
  function choose(i, aside = lean() ? size()[0] < 600 ? [.5, .44] : [.38, .755] : [.7, .5]) {
    if (i === chosen) return; const was = chosen; chosen = i; const p = all.places[i];
    if (lean()) {
      if (was === null) before = { ...flight ? flight.to : at, gone };
      // He gets back to where he was, unless he has gone on over the land meanwhile.
      if (!p) { const o = all.places[was], b = before; before = null; if (!o || !b) return redraw(); const by = Math.hypot(o.x - at.x, o.y - at.y) * at.k > 40; return b.chart === at.chart && !by ? to({ x: b.x, y: b.y, k: b.k }, b.chart, b.gone) : to({ x: at.x, y: at.y, k: b.k }); }
      const chart = p.on.includes(at.chart) ? at.chart : p.on[0], per = picture_plan(chart)?.levels.slice(-1)[0]?.per, k = Math.max(Math.min(at.k, 9 * stage(chart).home.k), 5.4 * stage(chart).home.k); return to({ x: p.x, y: p.y, k: per ? Math.max(stage(chart).home.k * 1.4, Math.min(k, 1.5 / per)) : k, o: aside, low: 1 }, chart);
    }
    if (p) { const [w, h] = size(), k = Math.max(at.k, 1.2), a = w < 600 ? [.5, .3] : aside, chart = p.on.includes(at.chart) ? at.chart : p.on[0]; to({ k, x: p.x - (a[0] - .5) * w / k, y: p.y - (a[1] - .5) * h / k }, chart); } else { const h = held(at); if (was !== null && Math.abs(h.x - at.x) + Math.abs(h.y - at.y) > .5) return to(h); redraw(); if (was !== null) changed(); }
  }

  /** Where a picture of this name lies, once it is here. */
  function src(name) { if (!name) return ''; asks.delete(name); asks.add(name); if (asks.size > ASKS) asks.delete(asks.values().next().value); if (!names[name]) redraw(); return names[name] || ''; }
  /** A place with its own lines, its kind and area, whether it is collected, and its photos as far as they are here; `real`: the first is a photo, not a part of the map. */
  const as_seen = p => ({ ...p, kind: all.kinds[p.kind], area: all.areas[p.area], got: has(p.i), until: has(p.i) && now.until[p.id] || 0, photo: p.photo && names[p.photo], real: !!p.photo && !/\.json#/.test(p.photo), photos: (p.photos || []).map(o => ({ ...o, src: o.file && names[o.file] })), told: word(p.told), floor: all.charts[p.on[0]].floor, hall: all.charts[p.on[0]].pile?.name });
  return {
    /** What the host knows now. `p`: the plugin; `pictures`: the names of those asked for. */
    take(p, pictures, colors, he) {
      const c = p.choice, m = p.map, bytes = m.got, key = JSON.stringify([m.got, m.until, c.groups.map(g => g.kinds.map(k => k.on)), c.picks, p.way?.aim || p.way?.order?.[0], he?.on || he?.chart]);
      if (plugin !== p.id || file !== m.file || edition !== m.version) { if (plugin !== p.id) { all = null; first = true; left.clear(); shed(); lamps = null; images.clear(); plans.clear(); whole.clear(); icons.clear(); words.clear(); line = null; find = ''; mode = false; } plugin = p.id; file = m.file; edition = m.version; asked = ''; load(file).then(count).then(redraw).then(changed).catch(e => tell({ do: 'fault', text: 'map: ' + e })); }
      now = { ...m, key, bits: now?.key === key ? now.bits : bits(bytes), until: now?.key === key ? now.until : { ...m.until }, kinds: new Set(c.groups.flatMap(g => g.kinds.filter(k => k.on).map(k => k.id))), picks: c.picks || [] };
      if (skin.accent !== colors.accent) icons.clear();
      goal = p.way?.spot || null; names = pictures || {}; skin = colors; here = he; leads = p.way?.aim || p.way?.order?.[0] || ''; if (counted !== key) { counted = key; count(); } redraw();
    },
    /** Into this part of the page, after it was made anew. */
    into(e) { if (canvas.parentNode !== e) e.prepend(solid, canvas); redraw(); },
    /** How it is seen. null: flat, which every page needs that works on it. `{ only }`: as a thing in space, where from afar what is left are lights in
        the dusk and the areas numbers, and nearer by it is day; `only` is an area that stands out of the rest, or null. */
    look(v) {
      const was = lean(); if (v && space === undefined) space = relief(solid, redraw); const next = v ? { only: v.only === undefined ? null : v.only } : null; if (view === next || view && next && view.only === next.only) return; view = next;
      // What is raised is what he wants to see now.
      if (was === lean()) { if (was && raised() !== null) fly(view.only); return redraw(); }
      flight = null; before = null; at.o = MID; at.low = 0; mood = { dusk: 0, up: 0, there: 0, t: 0 }; if (all && !first && size()[0]) if (settled()) settle(); else Object.assign(at, held(at)); if (lean()) mood.dusk = all && dusk() ? 1 : 0; redraw();
    },
    /** Where in the window the chosen place is seen now, or null. */
    stand() { const p = all?.places[chosen]; if (!p) return null; const [x, y] = eye().see(p.x, p.y, high); return [x, y]; },
    /** Free ground that he has touched, until he touches something else; else that where he is led to, if it is on this chart. */
    gate, full, open: open_up, pin: pinned, unpin: () => { pin = null; redraw(); }, signs: s => { signs = s; }, src,
    /** How far what stands there reaches from the lower left corner of the window. */
    corner(n) { if (n !== corner) { corner = n; redraw(); } },
    /** Only these places, or all of them. */
    pick: s => { if (only !== s) { only = s; count(); redraw(); } },
    /** The floors that he looks at one of, and where he stands on one, that one. */
    pile: () => all?.charts[at.chart].pile || null, meet() { const c = all && !first && stood(); if (c?.pile && c.i !== at.chart) to({ ...at, x: here.x, y: here.y }, c.i); },
    see, reach, fly, choose, plate, redraw, floors, touch, zoom: by => { const [w, h] = size(); zoom(by, [w / 2, h / 2]); },
    /** For a controller: the map goes by so many pixels, what the middle points at, and a touch of that. */
    pan(x, y) { if (!all) return; flight = null; gone = null; const E = eye(), [u, v] = E.o || size().map(n => n / 2), a = ground_at(E, u, v), b = ground_at(E, u + x, v + y); at.x += b[0] - a[0]; at.y += b[1] - a[1]; if (!loose()) Object.assign(at, held(at)); redraw(); later(); },
    aim, press() { const p = aim(); if (!tool) tap(p); else if (tool.grab(p, true)) tool.let(p); else tool.touch(p, true); },
    /** Gives the ground to a tool, or with null back to the marks. It has draw(v), grab(spot, finger) that says whether it takes hold,
        pull(spot), let(spot), drop() when that comes to nothing, touch(spot, finger), over(spot) that names the pointer, away(spot); while it is `free` the map may lie beside the window, so that what it works on is in the middle; one that is `calm` lies on
        the map as it is. */
    hold(t) { tool = t; grabbed = null; pin = null; if (t) { chosen = null; line = null; } canvas.style.cursor = ''; redraw(); },
    heap, alter, on: kind => !!now?.kinds.has(all.kinds[kind].id), /** Whether he collects this place. */ wants: p => { const l = all.want.of(p.area); return !!l && l[p.kind]; }, nearer: (o, by = 2.4) => to({ x: o.x, y: o.y, k: Math.min(12, at.k * by) }),
    /** Where in the window a point of the ground is, and the other way round. */
    put: (x, y) => eye().see(x, y, high).slice(0, 2), spot: (x, y) => ground_at(eye(), x, y),
    /** All of this chart; false where that is what one sees already. */
    home() {
      const c = all.charts[at.chart], l = c.shows.length ? c.shows : c.places, was = aimed(); chosen = null; to(l.length ? whole_of(l, c.i) : sight(extent(c)));
      const is = aimed(); return Math.abs(Math.log(is.k / was.k)) > .02 || Math.hypot(is.x - was.x, is.y - was.y) * is.k > 12;
    },
    all: () => all, where: () => at, size, extent: i => extent(all.charts[i]), sight: b => to(sight(b)), around,
    find(t) { find = t; count(); redraw(); }, mode(m) { mode = m; count(); redraw(); changed(); },
    line(l) {
      const old = line; line = l; redraw(); if (!l || l.done || old && !old.done) return;
      // Where it begins is seen, also where the window shows only a part of the map.
      const p = l.places.slice(l.at || 0).find(p => p.on.includes(at.chart)), [w, h] = size(), c = flight ? flight.to : at; if (!p) return;
      const q = eye(c).see(p.x, p.y), x = q[0] / w - .5, y = q[1] / h - .5; if (Math.abs(x) > .32 || Math.abs(y) > .38) to({ k: c.k, x: Math.abs(x) > .32 ? p.x : c.x, y: Math.abs(y) > .38 ? p.y : c.y });
    },
    /** The area that is seen: the one he went to, else the one in the middle, if it is as large as the window. */
    area() {
      if (!all?.area) return null;
      const c = all.charts[at.chart]; if (c.pile) return c.of; const v = aimed(); if (gone !== null && chosen === null && all.area[world()][gone]?.[1]) return gone; if (raised() !== null) return view.only; if (lean() ? chosen === null && v.k < stage(c.i).day : afar(c, at.k)) return null;
      // The middle as it is without a card: beside one the map may lie beyond its edge, and the name would change as the card goes.
      const e = c.wide || (c.wide = wide(c)), [w, h] = size(), m = lean() ? all.places[chosen] || v : held(at), own = new Set(all.worlds[c.in].piles.map(o => o.charts[0].of)), near = [...e].filter(([a, v]) => !own.has(a) && v.wide * at.k > open_at() * .9 && (edge(a, c) ? inside(edge(a, c), m.x, m.y) : Math.abs(v.x - m.x) < v.wide / 2 && Math.abs(v.y - m.y) < v.wide / 2)).sort((a, b) => a[1].wide - b[1].wide)[0];
      return near && all.areas.length > 1 && near[1].wide * at.k < Math.max(w, h) * 6 && all.area[world()][near[0]][1] ? near[0] : null;
    },
    /** The place that is chosen: its own lines, its kind and area, whether it is collected, and its photo if that is here. */
    chosen() { const p = all?.places[chosen]; return p ? as_seen(p) : null; },
    /** Any place, by its name, in the same way; its pictures are asked for. */
    place(id) { const p = all?.place.get(id); if (!p || p.cut) return null; for (const n of [p.photo, ...(p.photos || []).map(o => o.file)]) src(n); return as_seen(p); },
    tally, under: a => [...under_area(a)], known, got: i => has(i),
    mark(i, got) { const p = all.places[i], k = all.kinds[p.kind]; if (got && k.grows) now.until[p.id] = Date.now() + k.grows; else delete now.until[p.id];
      now.bits[i >> 3] = got ? now.bits[i >> 3] | 128 >> (i & 7) : now.bits[i >> 3] & ~(128 >> (i & 7)); count(); redraw(); },
  };
}

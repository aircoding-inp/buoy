// The picture is darkened, or lightened below dark text, only where text stands and only as much as that text needs.
import { clamp } from './marks.js';

const CELL = 8, NEED = 4.9, LIGHT = [238, 243, 241];
const lin = v => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4;
const lum = (r, g, b) => .2126 * lin(r) + .7152 * lin(g) + .0722 * lin(b);
// Colours come from the page, also as `color(srgb …)` where they were mixed.
const rgb = c => { const n = c.match(/-?[\d.]+(?:e-?\d+)?/g).map(Number); return c.startsWith('color(') ? n.slice(0, 3).map(v => v * 255) : n; };

let now = null, frame = 0;

/** `paint(x)` draws what is behind all text into a context; `parts` are the left edges of pictures that must not shade each other. */
export function shade({ win, canvas, texts, W, H, paint, parts, dark, still }) {
  const w = Math.ceil(W / CELL) + 1, h = Math.ceil(H / CELL) + 1, under = document.createElement('canvas');
  const cw = under.width = Math.ceil(W / 2), ch = under.height = Math.ceil(H / 2), x = under.getContext('2d', { willReadFrequently: true });
  x.setTransform(.5, 0, 0, .5, 0, 0); paint(x);
  const p = x.getImageData(0, 0, cw, ch).data, o = win.getBoundingClientRect(), hi = new Float32Array(w * h).fill(-1), lo = new Float32Array(w * h);
  const cell = (i, j) => {
    const k = j * w + i, s = CELL / 2;
    if (hi[k] >= 0) return k;
    let a = 0, b = 1;
    for (let y = Math.max(0, j * s - 2); y < Math.min(ch, j * s + s + 2); y++) for (let z = Math.max(0, i * s - 2); z < Math.min(cw, i * s + s + 2); z++) { const q = (y * cw + z) * 4, l = lum(p[q], p[q + 1], p[q + 2]); if (l > a) a = l; if (l < b) b = l; }
    hi[k] = a; lo[k] = b;
    return k;
  };
  const to = [new Float32Array(w * h), new Float32Array(w * h)], gd = lum(...dark) ** (1 / 2.2), gl = lum(...LIGHT) ** (1 / 2.2);
  for (const e of texts) {
    const l = lum(...rgb(getComputedStyle(e).color)), bright = l > .32;
    for (const r of e.getClientRects()) {
      if (!r.width) continue;
      for (let j = Math.max(0, Math.floor((r.top - o.top - 7) / CELL)); j <= Math.min(h - 1, Math.floor((r.bottom - o.top + 7) / CELL)); j++)
        for (let i = Math.max(0, Math.floor((r.left - o.left - 7) / CELL)); i <= Math.min(w - 1, Math.floor((r.right - o.left + 7) / CELL)); i++) {
          const k = cell(i, j);
          if (bright) { const need = Math.max(.004, (l + .05) / NEED - .05) ** (1 / 2.2), g = hi[k] ** (1 / 2.2); if (g > need) to[0][k] = Math.max(to[0][k], Math.min(.9, (g - need) / Math.max(.05, g - gd) * 1.04)); }
          else { const need = Math.min(.92, NEED * (l + .05) - .05) ** (1 / 2.2), g = lo[k] ** (1 / 2.2); if (g < need) to[1][k] = Math.max(to[1][k], Math.min(.96, (need - g) / Math.max(.05, gl - g) * 1.04)); }
        }
    }
  }
  const part = new Uint8Array(w).map((_, i) => parts.findLastIndex(l => i * CELL + CELL / 2 >= l) + 1);
  for (const a of to) { widen(a, w, h, 5, part); soften(a, w, h, part); }
  cancelAnimationFrame(frame);
  const draw = a => { now = a; put(canvas, a, w, h, W, H, dark); };
  if (still || !now || now[0].length !== to[0].length) return draw(to);
  const from = now, t0 = performance.now();
  const step = t => { const k = clamp((t - t0) / 420, 0, 1); draw(from.map((f, i) => f.map((v, n) => v + (to[i][n] - v) * k))); if (k < 1) frame = requestAnimationFrame(step); };
  frame = requestAnimationFrame(step);
}
function widen(a, w, h, r, part) {
  const b = new Float32Array(a.length);
  for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) { let v = 0; for (let k = Math.max(0, i - r); k <= Math.min(w - 1, i + r); k++) if (part[k] === part[i]) v = Math.max(v, a[j * w + k]); b[j * w + i] = v; }
  for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) { let v = 0; for (let k = Math.max(0, j - r); k <= Math.min(h - 1, j + r); k++) v = Math.max(v, b[k * w + i]); a[j * w + i] = v; }
}
function soften(a, w, h, part) {
  const b = new Float32Array(a.length);
  for (const q of [3, 2]) {
    for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) { let v = 0; for (let k = -q; k <= q; k++) { const c = clamp(i + k, 0, w - 1); v += a[j * w + (part[c] === part[i] ? c : i)]; } b[j * w + i] = v / (2 * q + 1); }
    for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) { let v = 0; for (let k = -q; k <= q; k++) v += b[clamp(j + k, 0, h - 1) * w + i]; a[j * w + i] = v / (2 * q + 1); }
  }
}
function put(canvas, [d, l], w, h, W, H, dark) {
  const small = document.createElement('canvas'); small.width = w; small.height = h;
  const x = small.getContext('2d'), im = x.createImageData(w, h);
  for (let k = 0; k < d.length; k++) { const a = d[k], b = l[k], s = a + b * (1 - a); for (let c = 0; c < 3; c++) im.data[k * 4 + c] = s ? (dark[c] * a + LIGHT[c] * b * (1 - a)) / s : 0; im.data[k * 4 + 3] = s * 255; }
  x.putImageData(im, 0, 0);
  canvas.width = W / 2; canvas.height = H / 2;
  const y = canvas.getContext('2d'); y.imageSmoothingQuality = 'high'; y.scale(.5, .5);
  y.drawImage(small, 0, 0, w * CELL, h * CELL);
}

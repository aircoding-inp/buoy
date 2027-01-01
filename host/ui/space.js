// Things that stand in space: where a point of them is seen, and the matrix that lays a flat part of the page there. The page is flat, so everything
// is reckoned here once and handed to CSS as one matrix, or to a canvas as points. Lengths are pixels of the design, z towards the eye.

const RAD = Math.PI / 180, n9 = v => +v.toPrecision(9);
/** Someone who looks straight at the window from `P` before it, at `ox`, `oy`: whatever stands square to him stays level. */
export function eye({ P, ox, oy }) {
  const see = ([x, y, z = 0]) => { const s = P / (P - z); return [ox + (x - ox) * s, oy + (y - oy) * s, s]; };
  /** A flat thing whose corner is `o`, one pixel of it to the right `u` and down `v`. */
  const plane = (o, u = [1, 0, 0], v = [0, 1, 0]) => { const c = (q, w) => [q[0] - ox * q[2] / P, q[1] - oy * q[2] / P, 0, w - q[2] / P], n = 1 - o[2] / P; return `matrix3d(${[...c(u, 0), ...c(v, 0), 0, 0, 1, 0, ...c(o, 1)].map(k => n9(k / n)).join(',')})`; };
  return { see, plane };
}
/** Someone who looks down on a ground: `c` the point of it in the middle, `o` where that is seen, `s` pixels for one of it, `t` degrees leant back,
    `d` how far the eye is. With `t` 0 it is the flat map. */
export function above({ c, o, s, t = 0, d = 1800 }) {
  const si = Math.sin(t * RAD), co = Math.cos(t * RAD);
  const see = (x, y, z = 0) => { const X = (x - c[0]) * s, Y = (y - c[1]) * s, k = d / (d - Y * si - z * co); return [o[0] + X * k, o[1] + (Y * co - z * si) * k, k]; };
  /** The other way round, for the hand: which point of the ground is seen here. */
  const back = (x, y) => { const v = y - o[1], Y = v * d / (d * co + v * si), k = d / (d - Y * si); return [c[0] + (x - o[0]) / k / s, c[1] + Y / s]; };
  /** A picture whose corner lies at x0, y0, one pixel of it `u` of the ground, `z` above it. */
  const plane = (x0 = 0, y0 = 0, u = 1, z = 0) => {
    const m = s * u, X = (x0 - c[0]) * s, Y = (y0 - c[1]) * s, e = -m * si / d, w = 1 - (Y * si + z * co) / d;
    return `matrix3d(${[m, 0, 0, 0, o[0] * e, m * co + o[1] * e, 0, e, 0, 0, 1, 0, X + o[0] * w, Y * co - z * si + o[1] * w, 0, w].map(n9).join(',')})`;
  };
  return { see, back, plane };
}
/** The matrix that lays a box of w by h on four points: left top, right top, right bottom, left bottom. */
export function lay(w, h, [[x0, y0], [x1, y1], [x2, y2], [x3, y3]]) {
  const a = x1 - x2, b = x3 - x2, e = x0 - x1 + x2 - x3, p = y1 - y2, r = y3 - y2, f = y0 - y1 + y2 - y3, q = a * r - b * p, g = (e * r - b * f) / q, k = (a * f - e * p) / q;
  return `matrix3d(${[(x1 - x0 + g * x1) / w, (y1 - y0 + g * y1) / w, 0, g / w, (x3 - x0 + k * x3) / h, (y3 - y0 + k * y3) / h, 0, k / h, 0, 0, 1, 0, x0, y0, 0, 1].map(n9).join(',')})`;
}
/** The outline around all these points. */
export function hull(l) {
  const p = [...l].sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const half = q => { const h = []; for (const c of q) { while (h.length > 1 && (h[h.length - 1][0] - h[h.length - 2][0]) * (c[1] - h[h.length - 2][1]) - (h[h.length - 1][1] - h[h.length - 2][1]) * (c[0] - h[h.length - 2][0]) <= 0) h.pop(); h.push(c); } h.pop(); return h; };
  return [...half(p), ...half(p.reverse())];
}
export const path = l => l.map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`).join('') + 'z';

/** A flat picture made into a thick thing, once: a white rim, a side `deep` pixels high below it and its shadow, all in one canvas that then only moves.
    `top`: what is seen of it, whose clear parts are not of it. `rim`, `side`, `dusk`: colours as `r g b`. The thing lies `pad` pixels from the edges of the canvas. */
export function thick(top, { deep = 14, rim = 5, side = '190 205 226', edge = '255 255 255', dusk = '40 60 100', soft = 18 } = {}) {
  const pad = rim + soft * 2, w = top.width, h = top.height, make = () => { const e = document.createElement('canvas'); e.width = w + pad * 2; e.height = h + pad * 2 + deep; return [e, e.getContext('2d')]; };
  const [shape, s] = make(); for (let i = 0; i < 24; i++) { const a = i / 24 * Math.PI * 2; s.drawImage(top, pad + Math.cos(a) * rim, pad + Math.sin(a) * rim); } s.drawImage(top, pad, pad);
  const tint = color => { const [e, g] = make(); g.drawImage(shape, 0, 0); g.globalCompositeOperation = 'source-in'; g.fillStyle = `rgb(${color.split(' ').join(',')})`; g.fillRect(0, 0, e.width, e.height); return e; };
  const [e, g] = make(), low = tint(side), high = tint(edge);
  g.shadowColor = `rgba(${dusk.split(' ').join(',')},.38)`; g.shadowBlur = soft; g.shadowOffsetY = deep * .6; g.drawImage(low, 0, deep); g.shadowColor = 'transparent';
  for (let i = deep; i > 0; i--) g.drawImage(low, 0, i); g.drawImage(high, 0, 0); g.drawImage(top, pad, pad);
  return Object.assign(e, { pad });
}

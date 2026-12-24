// What every page is drawn with: the arrow that lies in the scene, masts and rings, and large words set by their ink.
export const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
export const px = v => `${Math.round(v)}px`;
export const css = o => Object.entries(o).map(([k, v]) => `${k}:${typeof v === 'number' ? px(v) : v}`).join(';');
export const esc = t => String(t).replace(/[&<>"']/g, c => `&#${c.charCodeAt()};`);

/** The arrow and its ring, seen from where the picture was taken. `hz`, `vx`: the horizon and the middle of the picture. */
export function arrow({ ax, ay, R, th = 0, fl = .62, hz, vx, live }) {
  vx = ax + (vx - ax) * .22;
  const d = Math.max(40, ay - hz), f = d / fl, Z0 = f / d, X0 = (ax - vx) * Z0 / f, r = R / d, c = Math.cos(th), s = Math.sin(th);
  const at = (x, z, h = 0) => { const X = X0 + r * (x * c + z * s), Z = Z0 + r * (-x * s + z * c); return [(vx + f * X / Z - ax).toFixed(1), (hz + f * (1 - h * r * 6) / Z - ay).toFixed(1)]; };
  const line = a => 'M' + a.map(p => p.join(' ')).join('L'), poly = (a, look) => `<path d="${line(a)}Z" ${look}/>`;
  const O = [[0, 1.12], [.7, -.82], [0, -.4], [-.7, -.82]], low = O.map(p => at(...p, .12)), top = O.map(p => at(...p, .155)), C = at(0, -.05, .155);
  const ring = poly(Array.from({ length: 72 }, (_, i) => at(1.34 * Math.cos(i / 72 * 6.2832), 1.34 * Math.sin(i / 72 * 6.2832))), 'fill="none" stroke="var(--ink)" stroke-opacity=".55"')
    + Array.from({ length: 72 }, (_, i) => { const a = i / 72 * 6.2832, l = i % 18 ? i % 6 ? 1.39 : 1.44 : 1.52; return `<path d="${line([at(1.34 * Math.sin(a), 1.34 * Math.cos(a)), at(l * Math.sin(a), l * Math.cos(a))])}" stroke="var(--${i ? 'ink' : 'hi'})" stroke-opacity="${i % 6 ? .45 : .9}" fill="none"/>`; }).join('');
  const mix = k => `color-mix(in srgb,var(--ink) ${k}%,var(--shade))`;
  const face = [[100, [top[3], top[0], C]], [60, [top[0], top[1], C]], [42, [top[1], top[2], C]], [84, [top[2], top[3], C]]].map(([k, p]) => poly(p, `style="fill:${mix(k)};stroke:${mix(k)}" stroke-width=".6"`)).join('');
  const side = [0, 1, 2, 3].map(i => poly([low[i], low[(i + 1) % 4], top[(i + 1) % 4], top[i]], `style="fill:${mix(12)}"`)).join('');
  const trail = live ? Array.from({ length: 9 }, (_, i) => { const z = 1.95 + i * .62; return poly([at(-.07, z), at(.07, z), at(.07, z + .34), at(-.07, z + .34)], `fill="var(--hi)" fill-opacity="${(1 - i / 9).toFixed(2)}"`); }).join('') : '';
  return ring + poly(O.map(p => at(...p)), 'fill="#05080b" fill-opacity=".55" style="filter:blur(3px)"') + trail + `<g class="slab">${side}${face}${poly(top, 'fill="none" stroke="var(--hi)" stroke-width="1.6" stroke-linejoin="round"')}</g>`;
}

/** A mast so high, negative below the line, and `k` of it filled. */
export function pole(h, k, on, u, full) {
  const up = h > 0 ? 1 : -1;
  return `<svg width="1" height="1"><path class="p" d="M.5 0V${-h}"/>${k ? `<path class="p2" d="M.5 0V${-h * k}" stroke-width="4"/>` : ''}<path class="k" d="M.5 ${-h}l3 ${-5 * up}-3 ${-5 * up}-3 ${5 * up}z"/>${on ? `<ellipse cx=".5" rx="${10 * u}" ry="${3 * u}" fill="var(--${full ? 'hi' : 'shade'})" stroke="var(--hi)" stroke-width="2"/>` : ''}</svg>`;
}
export const ring = (rx, ry, style) => `<svg class="ring" style="${style}" width="1" height="1"><ellipse class="r2" rx="${rx.toFixed(1)}" ry="${ry.toFixed(1)}"/><ellipse class="r1" rx="${rx.toFixed(1)}" ry="${ry.toFixed(1)}"/></svg>`;
export const cross = (r, turned) => turned ? `<path d="M${-r} ${-r}L${r} ${r}M${-r} ${r}L${r} ${-r}" fill="none" stroke="currentColor" stroke-width="1.6"/>` : `<path d="M${-r} 0h${2 * r}M0 ${-r}v${2 * r}" fill="none" stroke="currentColor" stroke-width="1.6"/>`;

const pen = document.createElement('canvas').getContext('2d'), WEIGHT = 900, SPACE = -.03;
/** Where the ink of these words is, seen from the box that a browser puts them in. */
export function ink(text, font, size) {
  pen.font = `${WEIGHT} ${size}px ${font}`; pen.letterSpacing = SPACE * size + 'px';
  const q = pen.measureText(text);
  return { l: -q.actualBoundingBoxLeft, r: q.actualBoundingBoxRight, a: q.actualBoundingBoxAscent, d: q.actualBoundingBoxDescent, b: (size - q.fontBoundingBoxAscent - q.fontBoundingBoxDescent) / 2 + q.fontBoundingBoxAscent };
}
export const large = (font, size) => `font:${WEIGHT} ${size.toFixed(1)}px/1 ${font.replaceAll('"', "'")};letter-spacing:${SPACE}em`;
/** Words as large as fits between `x` and `x + w`, their ink standing on `foot`. */
export function display(text, font, x, foot, w, high) {
  const k = ink(text, font, 100), size = Math.min(w / (k.r - k.l), high / (k.a + k.d)) * 100, q = ink(text, font, size);
  return `<div class="big t" style="${large(font, size)};left:${(x - q.l).toFixed(1)}px;top:${(foot - q.d - q.b).toFixed(1)}px">${esc(text)}</div>`;
}

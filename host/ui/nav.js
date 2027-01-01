// What every page has: its ground, the upright name at its left, and below that the one that it shares its subject with,
// if there is one: there is room for one only.
import { I, M, S, art, esc, oneof, phone, sign } from './base.js';

/** The ground of a light page: the art of the game let into it, see stage.css. `at`: where the art lies, [x, y, width] in pixels of the design; without it, it fills the right part. */
export const stage = (at, p = art(S.game)) => { const [x, y, w] = at || [S.tall ? S.W / 2 - 260 * p?.wide : S.W * .3, 0, S.tall ? 520 * p?.wide : Math.max(S.W * .72, S.H * .9 * p?.wide)]; return `<div class="scene">${p ? `<i style="background-image:${esc(p.url)};background-position:${x + S.cut[0]}px ${y}px;background-size:${w}px auto"></i>` : ''}</div>`; };
/* Her own page is sky and clouds. Clouds are flat: large and small balls along an edge, one tint behind the other, the last one the paper that is written on. */
const TINT = ['#b3d6fd', '#cfe5fe', '#e6f2ff', '#fffaf4'], BALLS = [1, .58, .84, .46, 1.14, .66];
const bend = P => { const p = [P[0], ...P, P[P.length - 1]], out = []; for (let i = 1; i < p.length - 2; i++) for (let t = 0; t < 1; t += .02) out.push([0, 1].map(j => { const [a, b, c, d] = [p[i - 1][j], p[i][j], p[i + 1][j], p[i + 2][j]]; return .5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3); })); return out; };
/** All that lies at the right hand of whoever goes along the edge, `deep` pixels further in. */
function cloud(edge, big, deep, tint, close, n) {
  const p = bend(edge); let run = 1e9, last = p[0], balls = '', body = '';
  for (let i = 1; i < p.length; i++) {
    const [x, y] = p[i], l = Math.hypot(x - p[i - 1][0], y - p[i - 1][1]) || 1, nx = -(y - p[i - 1][1]) / l, ny = (x - p[i - 1][0]) / l, r = big * BALLS[n % 6]; run += Math.hypot(x - last[0], y - last[1]); last = p[i];
    if (i % 10 === 1) body += `L${(x + nx * (deep + big * .26)).toFixed(1)} ${(y + ny * (deep + big * .26)).toFixed(1)}`;
    if (run > r * 1.12) { run = 0; n++; balls += `<circle cx="${(x + nx * (deep + r * .55)).toFixed(1)}" cy="${(y + ny * (deep + r * .55)).toFixed(1)}" r="${r.toFixed(1)}"/>`; }
  }
  return `<g fill="${tint}">${balls}<path d="M${body.slice(1)}${close}z"/></g>`;
}
/** The program itself: her sky, the clouds that bear what is said, and she, flying out of them. `low`: the clouds fill the window down to a strip of sky, for a page that needs the room. */
export function air(low) {
  const { W, H, cut: [l, r], tall } = S, z = tall ? .56 : 1, top = tall ? 336 : 0, end = `L${W + r + 90} ${H + 90}L${-l - 90} ${H + 90}${tall ? '' : `L${-l - 90} -90`}`;
  const bank = tall ? [[-l - 40, top - 6], [70, top + 4], [170, top - 4], [250, top + 8], [330, top - 22], [W + r + 40, top - 74]] : [[W * .51, -70], [W * .525, 60], [W * .505, 170], [W * .53, 290], [W * .51, 420], [W * .55, 540], [W * .65, 640], [W * .78, 694], [W * .9, 690], [W + r + 60, 640]];
  const far = tall ? [[-l - 40, top - 60], [90, top - 40], [210, top - 86], [300, top - 130], [W + r + 40, top - 190]] : [[W * .6, -70], [W * .57, 120], [W * .62, 330], [W * .6, 470], [W * .7, 590], [W * .84, 610], [W * .93, 540], [W + r + 60, 470]];
  if (low) {
    const along = (y, d) => [W + r + 60, W * .82, W * .6, W * .4, W * .18, -l - 60].map((x, i) => [x, H * y + (i % 2 ? d : 0)]), up = `L${-l - 90} -90L${W + r + 90} -90`, k = Math.min(1, H / 800), draw = (e, big, deep, i, n) => cloud(e, big * k, deep * k, TINT[i], up, n);
    return `<div class="air"><svg viewBox="${-l} 0 ${W + l + r} ${H}" preserveAspectRatio="none">${draw(along(.95, 16), 60, 0, 0, 1)}${draw(along(.9, 20), 52, -44, 1, 2)}${draw(along(.9, 20), 50, -22, 2, 3)}${draw(along(.9, 20), 50, 0, 3, 5)}</svg></div>`;
  }
  const w = tall ? 300 : Math.min(H * .77, W * .5), draw = (e, big, deep, i, n) => cloud(e, big * z, deep * z, TINT[i], end, n);
  return `<div class="air"><svg viewBox="${-l} 0 ${W + l + r} ${H}" preserveAspectRatio="none">${draw(far, 74, 0, 0, 1)}${draw(bank, 60, -44, 1, 2)}${draw(bank, 57, -22, 2, 3)}${draw(bank, 57, 0, 3, 5)}</svg><img class="hr" src="buoy.webp" alt="" draggable="false" style="width:${w}px;left:${l + (tall ? W / 2 - 128 : W * .755 - w / 2)}px;top:${tall ? 52 : (H - w) / 2 - 6}px"></div>`;
}
const BACK = `<button class="ic" data-act="leave" title="返回" aria-label="返回">${sign(I.back, 28, 3)}</button>`;
const NAMES = { maps: '地图', people: '账号', games: '游戏', deck: '插件' };
export const nav = on => `<div class="nav">${BACK}<h1>${NAMES[on]}</h1><div class="by"></div></div>`;
/** Pages that belong together have one plate with all their names instead of a heading. `S.of`: those of a plugin, or 设置. */
const SETS = { plugin: [['quick', '快速开始', () => S.kit], ['screen', '悬浮框'], ['ring', '快捷键', () => !phone]], set: [['backdrop', '背景', () => M.games.length > 0], ['sign', '账号', () => !!M.commons?.account && M.commons.on], ['store', '存储', () => M.games.length > 0], ['buoy', '关于']] };
export const beside = () => SETS[S.of].filter(p => !p[2] || p[2]()).map(p => p.slice(0, 2));
export const set = on => `<div class="nav">${BACK}${oneof('page', beside(), on, 'large')}</div>`;

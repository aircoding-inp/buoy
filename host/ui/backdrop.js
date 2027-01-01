// What stands behind the first page of each game. That page is seen here in a frame, as it will look, with what it can have in words below, and the
// games lie beside it, each with its own. The page itself is the program's own sky, like its neighbours: it must not look like what it changes.
import { $, I, M, S, calm, called, esc, game, letters, oneof, round, sign, tell } from './base.js';
import { air, set } from './nav.js';

let root, at = '';
/** The game that is seen: he comes with his own, and it stays that one when he looks at others here. */
export const of = () => game(at) ? at : S.game || M.games[0]?.id || '';
export function begin() { at = S.game; }
function all() {
  const g = game(of()), art = g.art || '', how = !art && g.ground === 'art' ? 'seen' : g.ground;
  return [{ key: 'art', name: '官方图', pic: art }, { key: 'seen', name: '游戏画面', pic: g.seen }, { key: 'own', name: g.own ? '我的图片' : '选择图片', pic: g.own }, { key: 'none', name: '纯色' }]
    .filter(c => c.pic || c.key === 'own' || c.key === 'none' || c.key === how).map(c => ({ ...c, on: c.key === how }));
}
const url = p => `url("shelf/${encodeURI(p)}")`, can = c => c.pic || c.key === 'none';

const ground = p => p ? `style="background-image:${esc(url(p))}"` : 'class="bare"';
/** Where the frame, the words and the games lie: as large as the window lets them, and beside each other unless it stands upright. */
function lay() {
  const { W, H, tall } = S, low = !tall && H < 560, x = tall ? 16 : low ? 62 : 170, top = tall ? 82 : low ? 66 : 104, free = W - x - (tall ? 16 : 44);
  const w = Math.min(tall ? free : free * .59, (H - top - 92) * 1.6), h = w / 1.6, y = tall || low ? top : Math.max(top, (H - h - 64) / 2), gx = tall ? x : x + w + 46, gy = tall ? y + h + 82 : y;
  const put = (q, x, y, w, h) => { const e = $(q, root); e.style.cssText = `left:${x}px;top:${y}px;width:${w}px;${h ? `height:${h}px` : ''}`; };
  put('.fra', x, y, w, h); put('.frw', x, y + h + 16, w); put('.frg', gx - 8, gy - 8, W - gx - (tall ? 16 : 44) + 16, H - gy - (tall ? 8 : 30)); root.style.setProperty('--fh', `${h}px`);
}
export function draw(r) {
  root = r; draw.is = {}; draw.of = '';
  root.innerHTML = `${air(true)}<div class="fra"></div><div class="frw"></div><div class="frg"></div>${set('backdrop')}`; update();
}
export function update() {
  lay();
  const now = of(), g = game(now), l = all(), is = g.ground === 'none' ? '' : g.picture, key = `${now} ${is}`, was = draw.of && draw.of !== key && !calm.matches && $('.fra>i', root)?.cloneNode(), big = called(g.name)[1];
  draw.of = key;
  put('.fra', `<i ${ground(is)}></i><h2 style="${esc(letters(now))};font-size:calc(var(--fh)*${(.56 / Math.max(4, [...big].length)).toFixed(3)})">${esc(big)}</h2>`);
  // The one before fades away over the new one.
  if (was) { $('.fra>i', root).after(was); was.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 380, easing: 'ease' }).onfinish = () => was.remove(); }
  const on = l.find(c => c.on);
  put('.frw', oneof('deal', l.map(c => [c.key, c.name, can(c) ? '' : sign(I.plus, 18, 3)]), on?.key, '', '背景') + (on?.key === 'own' ? round('pick', I.pen, '换一张') : ''));
  put('.frg', M.games.length > 1 ? M.games.map(g => `<button data-act="turn" data-to="${esc(g.id)}" class="${g.id === now ? 'on' : ''}" aria-pressed="${g.id === now}"><i ${ground(g.ground === 'none' ? '' : g.picture)}></i><b>${esc(called(g.name)[1])}</b></button>`).join('') : '');
}
function put(of, html) {
  if (draw.is[of] === html) return;
  const e = $(of, root), had = e.contains(document.activeElement) && document.activeElement.dataset.to, y = e.scrollTop;
  e.innerHTML = draw.is[of] = html; e.scrollTop = y; if (had) $(`[data-to="${had}"]`, e)?.focus({ preventScroll: true });
}
function take(c) { if (!c || c.on) return; if (!can(c)) return DO.pick(); const g = game(of()); g.ground = c.key; g.picture = c.key === 'none' ? '' : c.pic; tell({ do: 'ground', game: g.id, how: c.key === 'own' ? 'mine' : c.key }); update(); }
export const DO = { deal: d => take(all().find(c => c.key === d.to)), pick: () => tell({ do: 'ground', game: of(), how: 'own' }), turn: d => { if (d.to !== of()) { at = d.to; update(); } } };

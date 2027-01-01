// Which map he collects by. One long printed sheet stands folded in the light of the game's art: the chosen map is its open part, every other one
// a fold of the same paper, round and round. How the sheet stands is reckoned for each moment of its movement (`stand`), what is on it is printed once
// (`plate`, `sheet`, `front`), so while it moves only matrices change.
import { $, $$, I, M, S, art, calm, come, dress, esc, game, mb, open, percent, phone, plus, round, settled, sign, tell, tip } from './base.js';
import { hear, holder, land, there, wanted } from './land.js';
import { seed } from './card.js';
import { nav, stage } from './nav.js';
import { eye } from './space.js';
import * as net from './commons.js';

let root, at = 0, wants = null, names = null, find = '', of_ = '';

/* ---- the ground, on which all of them lie ---- */
/** A file of his that waits for it: the program can lay nothing on a ground that is not there. */
let his = null;
const holds = () => his?.game === S.game;
/** All files are there and no map comes of them: since when, how much had come before, and how long a plugin may take for it. */
let since = 0, had, of = '';
const LONG = 4000, SOON = 500;
/** What is lacking of it: files that are to be fetched or are coming, as the host tells it, or a map that the plugin does not make of them.
    `waits`: that is not known yet. `old`: the plugin is from before there were maps, and this is what the list says of it. */
function lacks() {
  const f = wanted(), o = open(), q = game()?.plugins.find(q => q.id === o?.id); if (of !== S.game) { of = S.game; since = 0; had = undefined; }
  if (f || !q || there()) { since = 0; had = f?.on ? f.got : undefined; return f || null; }
  if (had !== undefined) had = Math.max(had, ...o.fetch.map(f => f.got || 0));
  const waits = { on: true, got: had, waits: had === undefined }, old = !!holder()?.choice?.groups.length, long = old ? SOON : LONG;
  if (o.plugins.some(p => p.stage === 'starts')) { since = 0; return waits; }
  // One by others may well count something without a map.
  if (old && !q.ours) return null;
  if (!since) { since = Date.now(); setTimeout(() => { if (root?.isConnected) update(); }, long + 50); }
  return Date.now() - since < long && !o.plugins.some(p => p.stage === 'stopped') ? waits : old ? { old: q } : { on: true, why: 'no map' };
}
/** Fetches it, or goes on with it, for the map `c`. Where no file is missing the plugin begins anew and looks at them again. */
function start(c) {
  const all = M.open.fetch, some = all.filter(f => f.missing || !f.on);
  if (some.length && c) net.takes(c);
  if (!some.length) { since = had = 0; tell({ do: 'again', plugin: all.find(f => f.whole)?.plugin || M.open.plugins[0].id }); }
  for (const f of some) { const again = f.on; f.on = true; f.why = null; tell(again ? { do: 'again', plugin: f.plugin } : { do: 'fetch', plugin: f.plugin, on: true }); }
  update();
}
/** What he brings is used at once, or as soon as there is a ground for it, on whatever page he is by then. */
export function laid() {
  const p = holds() && there(); if (!p) return; const now = p.maps.now;
  if (!his.sent) { came.edit = false; wants = { from: now }; tell({ do: 'map', what: 'bring', value: his.value, name: his.name }); his.sent = { now, said: M.says[0] }; his.value = ''; }
  else if (now !== his.sent.now || p.maps.ask || M.says[0] !== his.sent.said) his = null;
}
/** As large as maps.rs reads one. */
const LARGEST = 64 << 20, file = Object.assign(document.createElement('input'), { type: 'file', accept: phone ? '' : '.json,.csv,.txt', hidden: true });
file.addEventListener('change', async () => {
  const f = file.files[0], game = file.of; file.value = ''; if (!f) return;
  if (f.size > LARGEST) return tell({ do: 'say', text: '文件太大' });
  let b, value; try { b = await f.arrayBuffer(); } catch { return tell({ do: 'say', text: '这个文件打不开' }); }
  // A spreadsheet in Chinese saves its tables in the old way.
  try { value = new TextDecoder('utf-8', { fatal: true }).decode(b); } catch { value = new TextDecoder('gb18030').decode(b); }
  his = { game, value, name: f.name.replace(/\.[^.]*$/, '') }; if (!holds()) return;
  if (there()) laid(); else if (coming(lacks()) === null) return start();
  if (root?.isConnected) { key_ = 'import'; update(); }
});
document.body.append(file);

/* ---- which there are ---- */
const mine = c => !!c.id && !c.ours && !c.o;
function all() {
  const l = whole().filter(c => !of_ || (of_ === 'mine' ? mine(c) : !!c.o)); if (!find) return l;
  const some = l.filter(c => !c.add && net.hits(find, c, `map/${c.id}`)); return some.length ? some : [net.none(find, 'map')];
}
function whole() {
  const f = lacks(), known = list(), own = known?.maps || [], ours = known?.ours, is = !!there(), waits = holds(), busy = coming(f) !== null;
  // `now`: the one he has chosen. `f`: what is lacking of the ground, which that one tells; null: it says nothing, as another one does or nobody knows yet.
  const card = (m, id = m.id) => { const now = !waits && id === (known?.now || ''); return { ...m, here: is, now, on: is && now, f: !f ? undefined : f.waits ? null : now || f.old ? f : is || busy ? null : { ...f, on: false, why: null } }; };
  // Ours first, then the game's: one of the two he takes first, and with it comes the ground.
  const base = { ...card({ id: '', ...own.find(m => !m.id) }), key: 'base' }, first = own.filter(m => m.id && m.id === ours).map(m => ({ ...card(m), key: m.id, ours: true })), rest = own.filter(m => is && m.id && m.id !== ours);
  if (!base.name) base.name = game()?.map?.name || '地图';
  // One that he has taken, and not changed, stands among those of the others for as long as it is there.
  const theirs = is ? net.others('maps') : [], as = new Map(rest.filter(m => !m.own && m.changed === m.at).map(m => [m.name + '\n' + m.by, m])), had = new Map(theirs.filter(o => o.been).map(o => [o.id, as.get(o.name + '\n' + o.by)])), out = new Set([...had.values()].filter(Boolean).map(m => m.id));
  return [...waits ? [{ key: 'import', add: true, name: his.name || '地图', now: true, f: f && !f.waits ? f : null }] : [], ...first, base, ...rest.filter(m => !out.has(m.id)).map(m => ({ ...card(m), key: m.id })), ...theirs.map(o => { const have = had.get(o.id)?.id; return card({ ...o, key: '@' + o.id, id: '', o, have, name: o.name || '地图' }, have); })];
}
/** Which maps there are, also before the plugin that shows them runs. */
const list = () => holder()?.maps || M.open?.maps;
/** What is by others comes and goes while he looks: he stays at the one he is at. */
let key_ = '';
const here = () => { const l = all(); if (key_ && l[at]?.key !== key_) { const i = l.findIndex(c => c.key === key_ || c.have === key_); if (i >= 0) at = i; } at = Math.max(0, Math.min(l.length - 1, at)); key_ = l[at].key; return [l, l[at]]; };
/** The one that a button says it is about, which then is the open one, or that one. */
const about = d => { if (d?.key && d.key !== key_) turn(d.key); return here()[1]; };
/** How much of it has come, from 0 to 1, or undefined; null while nothing is on its way. */
const coming = f => f?.on && !f.why ? come(f) : null;
/** It fills with what has come; where nobody knows how much there will be it says how much there is. */
const comes = (n, got) => `<span class="cmg num ${n === undefined ? 'any' : ''}" role="progressbar" ${n === undefined ? '' : `aria-valuenow="${percent(n)}" style="--p:${percent(n)}%"`}><i></i><b>下载中${n === undefined ? got ? ` ${mb(got)}` : '' : ` ${percent(n)}%`}</b></span>`;

/* ---- what stands on the open one ---- */
const go = (act, word) => `<button class="go" data-act="${act}">${word}</button>`, qt = (act, word) => `<button class="qt" data-act="${act}">${word}</button>`;
/** A plugin without maps: its update brings them. */
function renewal(q) {
  if (q.done != null) return comes(q.done);
  if (M.shop.looks) return '<b>正在检查</b>';
  return q.early ? go('buoy', '更新 Buoy') : go('renew', q.why ? '继续下载' : q.new ? '更新地图' : '检查更新');
}
const size = () => game()?.map?.size, weight = () => size() ? `<span class="num">${mb(size()).replace(/\.\d/, '')}</span>` : '';
/** What is here of the ground, kind by kind, as the host counts it: `p` with `all` files of which `here` are on the disk and `failed` that did not come, and `f`, the plugin's word on fetching. On the map of all players their pictures are one kind more: `o`, which the program fetches itself. */
export const stock = () => {
  const l = (open()?.fetch || []).flatMap(f => (f.parts || []).map(p => ({ p, f }))), k = list(), o = k?.ours && k.now === k.ours && net.online().pictures;
  if (o && (o.all || o.here)) l.push({ p: { name: '玩家的图片', whole: false, all: o.all, here: o.here, bytes: o.bytes, failed: o.failed, busy: o.on && o.here + o.failed < o.all }, o });
  return l;
};
/** How much room the ground of the map in use takes, and how many files did not come: the rest is said where he keeps house, in the settings. */
function held(c) {
  const l = c.on ? stock() : [], n = l.reduce((n, s) => n + s.p.bytes, 0), k = l.reduce((n, s) => n + s.p.failed, 0);
  return n || k ? `<button class="mp-dl num" data-act="store" title="存储">${n ? `<span>${room(n)}</span>` : ''}${k ? `<b>${k} 个没下到</b>` : ''}</button>` : '';
}
/** Of a hundred megabytes and more nobody reads the tenths. */
const room = n => n < 1e8 ? mb(n) : `${Math.round(n / 1e6)} MB`;
/** What went wrong, and what the player can do about it; the addresses are in the log. */
const short = t => t.startsWith('not written') ? '硬盘写不进去，看看还有没有空间' : '没下完，过一会儿再试';
const why = c => c.f?.old ? c.f.old.done != null || M.shop.looks ? '' : c.f.old.why ? short(c.f.old.why) : '插件旧了，更新后就有地图' : c.f?.on && c.f.why ? short(c.f.why) : '';
function verb(c) {
  if (c.none) return c.again ? go('deal', '重试') : c.to ? go('deal', '去看看') : '';
  if (c.f === null) return '';
  if (c.f?.old) return renewal(c.f.old);
  if (c.f) { const n = coming(c.f); return n !== null ? `${comes(n, c.f.got)}${wanted()?.on ? qt('stop', '取消') : ''}` : go('fetch', c.f.why || c.f.got ? '继续下载' : '下载') + weight(); }
  if (c.o) return net.online().takes === c.o.id ? comes() : (c.on ? go('alter', '修改') : go('fetch_', '使用')) + (net.lies(c.o.mine) ? qt('leave_', '收回') : '') + held(c);
  if (!c.here || !there()) return '';
  const live = !c.id && open()?.fetch.find(f => f.live)?.live, use = c.on ? go('alter', '修改') : go('use', '使用');
  if (names !== null && c.id) return go('named', '保存') + qt('forgo', '取消');
  if (c.ours || !c.id) return use + (live ? qt('fresh', live.busy ? '更新中' : live.why ? '没更新成，重试' : '更新地图') : '') + held(c);
  const gives = c.own && net.gives(`map/${c.id}`);
  return use + ({ back: qt('leave_', '收回') + net.code(`map/${c.id}`), give: qt('publish', '分享') }[gives] || '') + (phone || gives === 'back' ? '' : round('give', I.share, '导出')) + round('drop', I.bin, '删除') + held(c);
}
/** What others do on this one, and he for them. What he walks and where he was lost helps on whichever map he plays: that switch stands on the one in use. */
const both = c => c.on && net.shared() && (c.ours || net.online().game?.walks || net.online().game?.lost) ? `<div class="sws">${[...c.ours ? [['alone', '显示大家加的', !net.online().alone]] : [], ['walks', '一起完善地图', net.online().share]].map(([act, t, on]) => `<button class="swt ${on ? 'on' : ''}" data-act="${act}" role="switch" aria-checked="${!!on}"><i>${sign(I.tick, 14, 3.5)}</i>${t}</button>`).join('')}</div>` : '';
const signs = c => c.none || c.add || names !== null ? '' : c.ours ? net.badge(net.meets(true)) : c.id && there() ? round('name', I.pen, '改名') : c.o && !c.o.mine ? net.flag(c.o) : '';
/** A large number is told in 万, never more than there are. */
const many_ = n => n < 1e4 ? String(n) : `${n < 1e6 ? Math.floor(n / 1e3) / 10 : Math.floor(n / 1e4)} 万`, HEART = I.heart.replace('/>', ' fill="currentColor"/>');
/** How many have fetched it and how many like it, each a sign and its number; `free`: the heart has a button of its own. */
function tally(c, free) {
  const n = net.counts(c); if (!n) return []; const one = (d, v, t, cls = '') => v ? [{ html: `<span class="mp-ct ${cls}" role="img" aria-label="${t} ${many_(v)}">${sign(d, 17, 2.4)}${many_(v)}</span>`, long: many_(v).length * .62 + 1.5 }] : [];
  return [...one(I.take, n.taken, '下载'), ...free ? [] : one(n.like ? HEART : I.heart, n.liked, '喜欢', n.like ? 'mp-lk' : '')];
}
/** The heart that he presses, and how many have. */
const love = c => { if (names !== null || c.none || c.add || !net.likable(c)) return ''; const n = net.counts(c); return { html: `<button class="mp-lo mp-ct num ${n.like ? 'mp-lk' : ''}" data-act="like" aria-pressed="${!!n.like}" title="${n.like ? '取消喜欢' : '喜欢'}" aria-label="${n.like ? '取消喜欢' : '喜欢'}">${sign(n.like ? HEART : I.heart, 22, 2.4)}${n.liked ? many_(n.liked) : ''}</button>`, long: many_(n.liked || 0).length * .62 + 2 }; };
const by = c => c.ours ? '所有玩家' : c.by, line = l => l.filter(Boolean).map(t => t.html || `<span>${esc(t)}</span>`).join('');
/** How wide a name is, in letters of ours. */
const wide = t => [...t].reduce((n, c) => n + (c.charCodeAt() > 0x2e7f ? 1 : .6), 0);
function words(c) {
  const room_ = Y.len - (S.tall ? 62 : 110), k = S.tall ? Y.many ? 35 : 39 : 55, tl = signs(c), fits = (room_ - (tl && (!S.tall || mine(c)) ? (c.ours ? 110 : tl.split('<button').length * 44) : 0)) / wide(c.name), least = S.tall ? 24 : 30, size = Math.max(least, Math.min(k, fits));
  const heart = love(c), facts = why(c) || line([by(c), ...tally(c, !!heart), heart, net.bare(c.id, c.o), c.id && net.stands(`map/${c.id}`), c.ours && c.on && net.online().unseen && { html: '<button class="mp-un" data-act="see">已屏蔽的玩家</button>' }]), name = names !== null && c.id ? `<input class="url" value="${esc(names)}" maxlength="40" spellcheck="false" aria-label="名字">` : `<h2 ${fits < least ? `class="mp-two" title="${esc(c.name)}"` : ''} style="font-size:${size.toFixed(1)}px">${esc(c.name)}</h2>`, act = verb(c);
  const own = tl ? `<span class="tl">${tl}</span>` : '', p = facts ? `<p class="num">${facts}</p>` : '';
  return `<div class="mp-tx"><div class="mp-hl">${name}${S.tall && !mine(c) ? '' : own}</div>${S.tall && own && !mine(c) ? `<div class="mp-hl">${p}${own}</div>` : p}${act ? `<div class="mp-ac">${act}</div>` : ''}${S.tall ? both(c) : ''}</div>${S.tall ? '' : both(c)}`;
}

/* ---- the colours, and a picture of the ground as it is printed on paper ---- */
let dyes = null;
function ink() { const s = dress(S.game); if (dyes?.of !== s) { dyes = { of: s, no: (dyes?.no || 0) + 1 }; for (const [, n, v] of s.matchAll(/--(\w+):(?:rgb\()?([\d ]+)\)?(?:;|$)/g)) dyes[n] = v; } return dyes; }
const rgb = (n, a = 1) => `rgb(${ink()[n]} / ${a})`, board = (w, h) => Object.assign(document.createElement('canvas'), { width: Math.max(1, Math.round(w)), height: Math.max(1, Math.round(h)) });
/** How far each cell lies from the nearest one that is `is`. */
function far(is, w, h) {
  const d = new Float32Array(w * h), D = 1.4142; for (let i = 0; i < d.length; i++) d[i] = is[i] ? 0 : 1e4;
  for (let y = 0; y < h; y++) for (let x = 0, i = y * w; x < w; x++, i++) if (d[i]) d[i] = Math.min(d[i], x ? d[i - 1] + 1 : 1e4, y ? d[i - w] + 1 : 1e4, x && y ? d[i - w - 1] + D : 1e4, y && x < w - 1 ? d[i - w + 1] + D : 1e4);
  for (let y = h - 1; y >= 0; y--) for (let x = w - 1, i = y * w + x; x >= 0; x--, i--) if (d[i]) d[i] = Math.min(d[i], x < w - 1 ? d[i + 1] + 1 : 1e4, y < h - 1 ? d[i + w] + 1 : 1e4, x < w - 1 && y < h - 1 ? d[i + w + 1] + D : 1e4, y < h - 1 && x ? d[i + w - 1] + D : 1e4);
  return d;
}
const not = m => m.map(v => v ? 0 : 1), shrink = (m, w, h, r) => far(not(m), w, h).map(v => v > r ? 1 : 0), grow = (m, w, h, r) => far(m, w, h).map(v => v <= r ? 1 : 0);
/** Turns over every patch of `m` for which `small(cells, touches the edge)` holds. */
function patches(m, v, w, h, small) {
  const seen = new Uint8Array(w * h), stack = new Int32Array(w * h);
  for (let s = 0; s < m.length; s++) if (m[s] === v && !seen[s]) {
    let top = 0, n = 0, edge = false; const own = []; stack[top++] = s; seen[s] = 1;
    while (top) { const i = stack[--top], x = i % w; n++; if (n < 4000) own.push(i); if (!x || x === w - 1 || i < w || i >= w * (h - 1)) edge = true; for (const j of [x ? i - 1 : -1, x < w - 1 ? i + 1 : -1, i - w, i + w]) if (j >= 0 && j < m.length && m[j] === v && !seen[j]) { seen[j] = 1; stack[top++] = j; } }
    if (n < 4000 && small(n, edge, own)) for (const i of own) m[i] = 1 - v;
  }
}
/** A field blurred by `r` cells. */
function soft(a, w, h, r) {
  for (let k = 0; k < 2; k++) for (const [n, lines, step, next] of [[w, h, 1, w], [h, w, w, 1]]) { const b = new Float32Array(a.length); for (let l = 0; l < lines; l++) { let sum = 0; const v = i => a[l * next + Math.max(0, Math.min(n - 1, i)) * step]; for (let i = -r; i < r; i++) sum += v(i); for (let i = 0; i < n; i++) { sum += v(i + r); b[l * next + i * step] = sum / (2 * r + 1); sum -= v(i - r); } } a = b; }
  return a;
}
/** The line along which a field has this height, `k` pixels for one of its cells. `side`: only where it falls towards the light (-1), away from it (1) or across (0). */
function level(g, f, w, h, at, k, side) {
  g.beginPath();
  for (let y = 0; y < h - 1; y++) for (let x = 0, i = y * w; x < w - 1; x++, i++) {
    const a = f[i] - at, b = f[i + 1] - at, c = f[i + w + 1] - at, d = f[i + w] - at, n = (a > 0) + (b > 0) + (c > 0) + (d > 0); if (!n || n === 4) continue; if (side !== undefined) { const x = b + c - a - d, y = c + d - a - b, l = -(x + y) / (Math.hypot(x, y) || 1); if ((l > .5 ? 1 : l < -.5 ? -1 : 0) !== side) continue; }
    const p = []; if (a > 0 !== b > 0) p.push(x + a / (a - b), y); if (b > 0 !== c > 0) p.push(x + 1, y + b / (b - c)); if (c > 0 !== d > 0) p.push(x + d / (d - c), y + 1); if (d > 0 !== a > 0) p.push(x, y + a / (a - d));
    for (let j = 0; j < p.length; j += 4) { g.moveTo((p[j] + .5) * k, (p[j + 1] + .5) * k); g.lineTo((p[j + 2] + .5) * k, (p[j + 3] + .5) * k); }
  }
  g.stroke();
}
/** How deep the lines in the water lie, in pixels of the sheet, and how strong each is. */
const DEEP = [[9, .46], [22, .34], [41, .27], [66, .22], [97, .18], [134, .15], [177, .12], [226, .1], [282, .08]], CELLS = 420;
/** The water around some land: its shade along the coast and the lines of its depth. `f`: cells for a pixel of the sheet, `k`: pixels of the picture for a cell. */
function water(is, w, h, W, H, f, k) {
  const inner = shrink(is, w, h, 2), big = shrink(grow(is, w, h, 3), w, h, 3), d = soft(far(big, w, h), w, h, 2), low = board(w, h), t = low.getContext('2d'), px = t.createImageData(w, h), [r, g, b] = ink().mid.split(' ').map(Number);
  for (let i = 0; i < d.length; i++) px.data.set([r, g, b, inner[i] ? 0 : 255 * Math.max(.3 * Math.exp(-d[i] / f / 17), big[i] && !is[i] ? .4 : 0)], i * 4); t.putImageData(px, 0, 0);
  const e = board(W, H), s = e.getContext('2d'); s.imageSmoothingQuality = 'high'; s.drawImage(low, 0, 0, w * k, h * k); s.lineCap = 'round'; s.lineWidth = 1.15 * f * k;
  for (const [n, a] of DEEP) { s.strokeStyle = rgb('mid', a); level(s, d, w, h, n * f, k); }
  // The paper is larger than the picture: the lines end softly.
  s.globalCompositeOperation = 'destination-out'; const m = Math.min(W, H) * .1; for (const [x, y, a, b, l] of [[0, 0, 1, 0, W], [0, 0, 0, 1, H], [W, 0, -1, 0, W], [0, H, 0, -1, H]]) { const v = s.createLinearGradient(x, y, x + a * m, y + b * m); v.addColorStop(0, '#000'); v.addColorStop(1, '#0000'); s.fillStyle = v; s.fillRect(0, 0, W, H); } s.globalCompositeOperation = 'source-over'; return e;
}
/** What of a picture is land, so that a place on it can be looked for: sums over all cells above and left of each. */
function cover(is, w, h, k) { const sum = new Float32Array((w + 1) * (h + 1)); let x0 = w, x1 = 0, y0 = h, y1 = 0; for (let y = 0; y < h; y++) { let row = 0; for (let x = 0; x < w; x++) { if (is[y * w + x]) { row++; if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; } sum[(y + 1) * (w + 1) + x + 1] = sum[y * (w + 1) + x + 1] + row; } }
  const at = (x, y) => sum[Math.max(0, Math.min(h, Math.round(y / k))) * (w + 1) + Math.max(0, Math.min(w, Math.round(x / k)))];
  return { box: [x0 * k, y0 * k, (x1 + 1) * k, (y1 + 1) * k], share: (x, y, a, b) => (at(x + a, y + b) - at(x, y + b) - at(x + a, y) + at(x, y)) * k * k / (a * b) }; }

/** The ground of the game: `G` is printed from the picture that lies in `raw`, of which more may come. Those printed last stay, as he comes back to them;
    `K` stands for one until it is printed. */
let G = null, K = null, raw = null;
const prints = new Map(), before = () => [...prints.values()].find(o => o.key.startsWith(S.game + ' ')) || null;
/** The part of it that a sheet is for: where most lies close together. Some worlds are islands far from each other, and all at once they are specks in
    a sea. `box`: all of it, left, right, top and bottom; `full`: how much of that part is land. */
function heart(c, box) {
  const [x0, x1, y0, y1] = box, u = Math.max((x1 - x0) / 80, (y1 - y0) / 80, Math.sqrt((x1 - x0) * (y1 - y0) / (c.places.length || 1)) * .6), w = Math.ceil((x1 - x0) / u) + 1, h = Math.ceil((y1 - y0) / u) + 1, n = new Uint16Array(w * h), seen = new Uint8Array(w * h), all = [];
  for (const p of c.places) if (p.x > x0 && p.x < x1 && p.y > y0 && p.y < y1 && !p.cut) n[Math.floor((p.y - y0) / u) * w + Math.floor((p.x - x0) / u)]++;
  for (let s = 0; s < n.length; s++) if (n[s] && !seen[s]) {
    const o = { n: 0, l: w, r: 0, t: h, b: 0 }, open = [s]; seen[s] = 1; all.push(o);
    while (open.length) { const i = open.pop(), x = i % w, y = Math.floor(i / w); o.n++; o.l = Math.min(o.l, x); o.r = Math.max(o.r, x); o.t = Math.min(o.t, y); o.b = Math.max(o.b, y); for (let v = Math.max(0, y - 2); v <= Math.min(h - 1, y + 2); v++) for (let j = Math.max(0, x - 2); j <= Math.min(w - 1, x + 2); j++) { const k = v * w + j; if (n[k] && !seen[k]) { seen[k] = 1; open.push(k); } } }
  }
  if (!all.length) return Object.assign(box, { full: 1 }); const full = o => o.n / (o.r - o.l + 3) / (o.b - o.t + 3); let o = all.sort((a, b) => b.n - a.n)[0];
  // What lies beside it comes along as long as that does not make a sea of it.
  for (const p of all.slice(1)) { const q = { n: o.n + p.n, l: Math.min(o.l, p.l), r: Math.max(o.r, p.r), t: Math.min(o.t, p.t), b: Math.max(o.b, p.b) }; if (full(q) > Math.min(.34, full(o) * .86)) o = q; }
  const m = Math.max(o.r - o.l, o.b - o.t) * .14 + 2; return Object.assign([Math.max(x0, x0 + (o.l - m) * u), Math.min(x1, x0 + (o.r + 1 + m) * u), Math.max(y0, y0 + (o.t - m) * u), Math.min(y1, y0 + (o.b + 1 + m) * u)], { full: full(o) });
}
function plate() {
  const a = land.all(), c = a.worlds.slice().sort((a, b) => b.main.places.length - a.main.places.length)[0].main, key = `${S.game} ${c.id} ${c.picture}`, whole = land.extent(c.i), b = heart(c, whole), of = `${key} ${b.map(Math.round)}`;
  if (G && G.key !== key) G = prints.get(key) || null; if (G && G.set !== a) { G.set = a; G.places = placed(G, c); } if (!c.picture || G?.sure || raw?.of === of && raw.e.isConnected) return;
  raw?.e.remove(); const w = b[1] - b[0], h = b[3] - b[2], k = Math.sqrt(Math.min(2.4e6, 1.35e6 * fine() ** 2 * Math.max(1, .5 / b.full)) / w / h), e = board(w * k, h * k), p = raw = { of, key, b, c, k: k * .96, e, last: '', cuts: b.map((v, i) => v !== whole[i]) }; if (!G) K = outline(p); e.hidden = true; root.append(e);
  const o = land.plate(e, c.i, b, false), draw = o.draw; o.draw = () => { draw(); if (icon.game !== S.game) { icon.game = S.game; icon.of = new Map(); } for (const i of new Set(land.all().charts[c.i].places.map(p => p.kind))) { const q = land.all().kinds[i], f = land.src(q.image); if (f) icon.of.set(q.id, f); } if (String(land.extent(c.i).map(Math.round)) !== String(whole.map(Math.round))) return setTimeout(() => { if (raw === p && root.isConnected) plate(); }); clearTimeout(p.soon); p.soon = setTimeout(() => print(p), 130); };
}
function print(p) {
  if (raw !== p || !p.e.isConnected) return; if (frame) { p.soon = setTimeout(() => print(p), 160); return; } const s = board(48, 36), t = s.getContext('2d', { willReadFrequently: true }); t.drawImage(p.e, 0, 0, 48, 36); const d = t.getImageData(0, 0, 48, 36).data; let n = 0; const now = d.reduce((h, v, i) => { if (i % 4 === 3) n += v; return Math.imul(h ^ v >> 2, 16777619); }, 7);
  clearTimeout(p.end); p.end = setTimeout(() => { if (raw === p) { if (G?.key === p.key) G.sure = true; p.e.remove(); raw = null; } }, 4000);
  if (!n || now === p.last || G?.key === p.key && G.is === now && G.at === String(p.b)) return; p.last = now; G = press(p); K = null; prints.delete(p.key); prints.set(p.key, G); if (prints.size > (phone ? 1 : 3)) prints.delete(prints.keys().next().value); G.is = now; G.no = ++print.n; G.at = String(p.b); update();
}
print.n = 0;
/** Its land cut out along the coast and brought to the light of paper, and the water left white with lines of depth. What of the picture is water nobody says: it is
    the dark colours at its edge and the commonest blue. */
function press({ e, b, c, k, key, cuts }) {
  const m = Math.round(Math.max(e.width, e.height) * .16), W = e.width + m * 2, H = e.height + m * 2, z = Math.max(W, H) / CELLS, w = Math.ceil(W / z), h = Math.ceil(H / z), N = w * h;
  const low = board(w, h), t = low.getContext('2d', { willReadFrequently: true }); t.imageSmoothingQuality = 'high'; t.drawImage(e, m / z, m / z, e.width / z, e.height / z); const d = t.getImageData(0, 0, w, h).data;
  const clear = new Uint8Array(N), full = i => i >= 0 && i < N && !clear[i]; for (let i = 0; i < N; i++) clear[i] = d[i * 4 + 3] < 128 ? 1 : 0;
  const bins = new Map(), blue = new Map(); let edge = 0, seen = 0, straight = 0, light = 0;
  const put = (q, i) => { const id = (d[i * 4] >> 4) << 8 | (d[i * 4 + 1] >> 4) << 4 | d[i * 4 + 2] >> 4; let v = q.get(id); if (!v) q.set(id, v = [0, 0, 0, 0]); v[0]++; for (let j = 0; j < 3; j++) v[j + 1] += d[i * 4 + j]; };
  for (let i = 0; i < N; i++) if (!clear[i]) { seen++; if (d[i * 4 + 2] > d[i * 4] + 20) put(blue, i); for (const [o, s] of [[-1, w], [1, w], [-w, 1], [w, 1]]) if (!full(i + o)) { edge++; put(bins, i); if ([1, 2, 3, 4, 5].every(n => full(i + s * n) && !full(i + s * n + o)) || [1, 2, 3, 4, 5].every(n => full(i - s * n) && !full(i - s * n + o))) straight++; break; } }
  const mean = q => q.slice(1).map(v => v / q[0]), refs = [...[...bins.values()].filter(q => q[0] > edge * .06).map(mean).filter(c => Math.max(...c) < 100), ...[...blue.values()].filter(q => q[0] > seen * .015).map(mean).filter(c => Math.max(...c) < 140)];
  const off = (d, i) => { let n = 255; for (const r of refs) n = Math.min(n, Math.max(Math.abs(d[i] - r[0]), Math.abs(d[i + 1] - r[1]), Math.abs(d[i + 2] - r[2]))); return n; };
  let is = new Uint8Array(N), n = 0; for (let i = 0; i < N; i++) if (!clear[i] && off(d, i * 4) >= 26) { is[i] = 1; n++; }
  // What is only hinted at has the same colour as the dark around it, a little lighter; but there are maps all of which is so.
  const [r_, g_, b_] = [0, 1, 2].map(j => soft(Float32Array.from({ length: N }, (_, i) => d[i * 4 + j]), w, h, 2)), dull = is.map((v, i) => { if (!v) return 0; const [x, y, z] = [r_[i], g_[i], b_[i]]; return refs.some(r => Math.max(x, y, z) - Math.max(...r) < 48 && Math.abs(x - y - r[0] + r[1]) < 6 && Math.abs(y - z - r[1] + r[2]) < 6) ? 1 : 0; }), faint = dull.reduce((s, v) => s + v, 0); if (faint < n * .3) { is = is.map((v, i) => v && !dull[i] ? 1 : 0); n -= faint; }
  // Some games draw their streets on black and nothing else, lines without a body: then those are the print, on land that is as large as they reach.
  const own = is, thin = shrink(is, w, h, 1.6).reduce((s, v) => s + v, 0) / n, bare = n < seen * .12 && thin < .3; if (bare) is = shrink(grow(is, w, h, 7), w, h, 5); else { const kept = grow(shrink(is, w, h, 1.5), w, h, 2.5); is = is.map((v, i) => v && kept[i] ? 1 : 0); }
  const deep = far(not(is), w, h); patches(is, 1, w, h, (n, edge, own) => { const r = own.reduce((r, i) => Math.max(r, deep[i]), 0); return n < 9 || r < 4.5 && n > 16 * r * r; }); patches(is, 0, w, h, (n, edge) => !edge && n < N * .006);
  // Where the pictures end in straight lines and not the land, those lines are rounded, and what lies on them fades.
  let rim = 0, open = 0; for (let i = w; i < N - w; i++) if (is[i] && (!is[i - 1] || !is[i + 1] || !is[i - w] || !is[i + w])) { rim++; if (clear[i - 1] || clear[i + 1] || clear[i - w] || clear[i + w]) open++; }
  const steps = straight > edge * .5 && open > rim * .4; if (steps) { const v = soft(Float32Array.from(is), w, h, 6); is = is.map((_, i) => v[i] > .55 ? 1 : 0); }
  n = 0; let color = 0; for (let i = 0; i < N; i++) if (is[i] && !clear[i]) { n++; color += Math.max(d[i * 4], d[i * 4 + 1], d[i * 4 + 2]) - Math.min(d[i * 4], d[i * 4 + 1], d[i * 4 + 2]); light += (d[i * 4] * .3 + d[i * 4 + 1] * .59 + d[i * 4 + 2] * .11) / 255; }
  const pale = color < n * 20, O = { key, c, k, m, b, W, H, w: e.width, h: e.height, sure: false, set: land.all(), crops: new Map(), ...cover(is, w, h, z) }, f = (O.box[2] - O.box[0]) * .62 / 700 / z;
  O.full = O.share(O.box[0], O.box[1], O.box[2] - O.box[0], O.box[3] - O.box[1]) > .93; O.sea = water(is, w, h, W, H, f, z);
  const g = (O.land = board(W, H)).getContext('2d', { willReadFrequently: true }); g.imageSmoothingQuality = 'high';
  if (bare) { const s = board(w, h), t = s.getContext('2d'), px = t.createImageData(w, h), [r, q, b] = ink().land.split(' ').map(Number); for (let i = 0; i < N; i++) px.data.set([r, q, b, is[i] ? 130 : 0], i * 4); t.putImageData(px, 0, 0); g.drawImage(s, 0, 0, w * z, h * z); }
  const inner = shrink(is, w, h, 1.5), outer = grow(is, w, h, 2.5), dim = soft(Float32Array.from(is), w, h, 1), px = e.getContext('2d').getImageData(0, 0, e.width, e.height), p = px.data, up = Math.max(.55, Math.min(1, Math.log(.56) / Math.log(light / n || .5))), lut = Uint8ClampedArray.from({ length: 256 }, (_, i) => 255 * ((i / 255) ** up * 1.09 - .025)), sat = 1.12 + (1 - up) * .8, tone = pale ? tones() : null, [r0, g0, b0] = ink().in.split(' ').map(Number), zero = refs[0] ? Math.max(...refs[0]) : 0;
  for (let y = 0, i = 0; y < e.height; y++) for (let x = 0, r = Math.floor((y + m) / z) * w; x < e.width; x++, i += 4) {
    const j = r + Math.floor((x + m) / z);
    if (bare) { const v = Math.max(p[i], p[i + 1], p[i + 2]) - zero; p[i + 3] = outer[j] ? Math.min(255, Math.max(0, v - 5) * 7) * p[i + 3] / 255 : 0; p[i] = r0; p[i + 1] = g0; p[i + 2] = b0; continue; }
    if (!outer[j]) { p[i + 3] = 0; continue; } if (!inner[j]) {
      const u = Math.max(0, Math.min(w - 2, (x + m) / z - .5)), v = Math.max(0, Math.min(h - 2, (y + m) / z - .5)), s = Math.floor(u), t = Math.floor(v), q = t * w + s, a = (dim[q] * (1 - u + s) + dim[q + 1] * (u - s)) * (1 - v + t) + (dim[q + w] * (1 - u + s) + dim[q + w + 1] * (u - s)) * (v - t);
      p[i + 3] = p[i + 3] * Math.min(1, Math.max(0, (a - .3) * 6)) * Math.max(Math.min(1, (a - .5) * 4), Math.min(1, Math.max(0, (off(p, i) - 13) / 12)));
    }
    // On white paper colours are stronger than on the game's dark water.
    const a = lut[p[i]], b = lut[p[i + 1]], c = lut[p[i + 2]], l = a * .3 + b * .59 + c * .11; if (tone) { const t = Math.round(Math.min(255, Math.max(0, l))) * 3; p[i] = tone[t]; p[i + 1] = tone[t + 1]; p[i + 2] = tone[t + 2]; continue; } p[i] = l + (a - l) * sat; p[i + 1] = l + (b - l) * sat; p[i + 2] = l + (c - l) * sat;
  }
  const own_ = board(e.width, e.height); own_.getContext('2d').putImageData(px, 0, 0); g.drawImage(own_, m, m);
  if (steps) { const v = far(not(is), w, h), s = board(w, h), t = s.getContext('2d'), px = t.createImageData(w, h); for (let i = 0; i < N; i++) { const a = Math.min(1, v[i] / 9); px.data[i * 4 + 3] = 255 * a * a * (3 - 2 * a); } t.putImageData(px, 0, 0); g.globalCompositeOperation = 'destination-in'; g.drawImage(s, 0, 0, w * z, h * z); g.globalCompositeOperation = 'source-over'; }
  // Where only the sheet ends and not the land there is no coast: what lies there fades, and the water with it.
  const wide = Math.min(e.width, e.height) * .09; cuts.forEach((is, i) => { if (!is) return; const at = [m, m + e.width, m, m + e.height][i], to = at + (i % 2 ? -wide : wide); for (const t of [g, O.sea.getContext('2d')]) { const v = i < 2 ? t.createLinearGradient(at, 0, to, 0) : t.createLinearGradient(0, at, 0, to); v.addColorStop(0, '#000'); v.addColorStop(.12, '#000'); v.addColorStop(1, '#0000'); t.globalCompositeOperation = 'destination-out'; t.fillStyle = v; t.fillRect(...[[0, 0, to, H], [to, 0, W - to, H], [0, 0, W, to], [0, to, W, H - to]][i]); } });
  O.places = placed(O, c); return O;
}
/** What is known of the land before its picture has come: it is where things lie. */
function outline({ e, b, c, k, key }) {
  const m = Math.round(Math.max(e.width, e.height) * .16), W = e.width + m * 2, H = e.height + m * 2, z = Math.max(W, H) / 300, w = Math.ceil(W / z), h = Math.ceil(H / z), O = { key, c, k, m, b, W, H, w: e.width, h: e.height, no: 0, crops: new Map() }, on = new Uint8Array(w * h); O.places = placed(O, c);
  for (const [x, y] of O.places) { const i = Math.floor(y / z) * w + Math.floor(x / z); if (i >= 0 && i < on.length) on[i] = 1; }
  const r = Math.min(9, 2.5 + Math.sqrt(w * h / (O.places.length || 1)) * .3), d = soft(far(shrink(grow(on, w, h, r * 1.8), w, h, r * .8), w, h), w, h, 2), is = Uint8Array.from(d, v => v < .6 ? 1 : 0); Object.assign(O, cover(is, w, h, z)); O.sea = water(is, w, h, w * 2, h * 2, (O.box[2] - O.box[0]) * .62 / 700 / z, 2);
  const s = board(w, h), t = s.getContext('2d'), px = t.createImageData(w, h), [x, y, u] = ink().land.split(' ').map(Number); d.forEach((v, i) => px.data.set([x, y, u, 120 * Math.min(1, Math.max(0, 1.6 - v))], i * 4)); t.putImageData(px, 0, 0); O.land = s; return O;
}
/** A map without a colour of its own is printed in those of the game: from its ink over its land to the paper, for each light from 0 to 255. */
function tones() { const [a, b, c] = ['in', 'mid', 'land'].map(n => ink()[n].split(' ').map(Number)), o = new Uint8ClampedArray(768); for (let i = 0; i < 256; i++) { const t = i / 255, [p, q, k] = t < .4 ? [a, b, t / .4] : t < .68 ? [b, c, (t - .4) / .28] : [c, [255, 255, 255], (t - .68) / .32 * .86]; for (let j = 0; j < 3; j++) o[i * 3 + j] = p[j] + (q[j] - p[j]) * k; } return o; }
/** All that lies on it, in pixels of the picture; `n`: the how many it is of its kind. */
const placed = (o, c) => land.all().charts[c.i]?.places.filter(p => p.x != null && p.on[0] === c.i && !p.cut && !p.maybe).map(p => [(p.x - (o.b[0] + o.b[1]) / 2) * o.k + o.w / 2 + o.m, (p.y - (o.b[2] + o.b[3]) / 2) * o.k + o.h / 2 + o.m, p.kind]) || [];

/** Before anything has come there is no picture of this game: land that nobody has seen, engraved in its colour, `col` the same as it is painted. */
let E = null;
function engraving() {
  if (E?.of === ink().of) return E; const w = CELLS, h = 300, z = 4, W = w * z, H = h * z, N = w * h, T = new Float32Array(4096); let s = seed(S.game) || 1; for (let i = 0; i < 4096; i++) { s = Math.imul(s ^ s >>> 15, 2246822519) + 3266489917 | 0; T[i] = (s >>> 8) / 16777216; }
  // Slopes at the points of a lattice, turned a little from one size to the next, or the lattice would be seen.
  const slope = (i, j, x, y) => { const a = T[(i & 63) + (j & 63) * 64] * 6.2832; return Math.cos(a) * x + Math.sin(a) * y; }, smooth = t => t * t * t * (t * (t * 6 - 15) + 10), noise = (x, y) => { const i = Math.floor(x), j = Math.floor(y), p = x - i, q = y - j, a = smooth(p), b = smooth(q); return (slope(i, j, p, q) * (1 - a) + slope(i + 1, j, p - 1, q) * a) * (1 - b) + (slope(i, j + 1, p, q - 1) * (1 - a) + slope(i + 1, j + 1, p - 1, q - 1) * a) * b; };
  const many = (x, y, n, f) => { let v = 0, a = .5; for (let i = 0; i < n; i++, a *= .52) { v += a * f(noise(x, y)); [x, y] = [x * 1.62 - y * 1.18 + 17, x * 1.18 + y * 1.62 + 9]; } return v; }, plain = v => v, ridge = v => 1 - Math.min(1, Math.abs(v) * 2.4), is = new Uint8Array(N), high = new Float32Array(N), coast = new Float32Array(N);
  for (let y = 0, i = 0; y < h; y++) for (let x = 0; x < w; x++, i++) { const a = x / 66, b = y / 66, u = (x / w - .54) * 2, v = (y / h - .46) * 2, f = coast[i] = many(a, b, 6, plain) * 1.9 + .36 - u * u * .4 - v * v * .42 - (u * u * u * u + v * v * v * v) * .5; is[i] = f > 0 ? 1 : 0; high[i] = f > 0 ? (Math.min(.5, f) * .5 + many(x / 52 + many(x / 40, y / 40, 2, plain), y / 52, 5, ridge) ** 2 * .9) * Math.min(1, f * 4 + .1) : 0; }
  patches(is, 1, w, h, n => n < 14); const O = E = { of: ink().of, no: 0, W, H, crops: new Map(), ...cover(is, w, h, z) }; O.sea = water(is, w, h, W, H, (O.box[2] - O.box[0]) * .62 / 700 / z, z);
  const paint = color => { const e = board(W, H), g = e.getContext('2d'), low = board(w, h), t = low.getContext('2d'), px = t.createImageData(w, h); for (let i = 0; i < N; i++) if (is[i]) { const l = (high[i] - high[i + 1 < N ? i + 1 : i]) + (high[i] - high[i + w < N ? i + w : i]); px.data.set([...color(high[i], l), 255 * Math.min(1, coast[i] * 30 + .3)], i * 4); } t.putImageData(px, 0, 0); g.imageSmoothingQuality = 'high'; g.drawImage(low, 0, 0, W, H); g.lineCap = 'round'; return [e, g]; };
  const mix = (a, b, k) => [0, 1, 2].map(i => a[i] + (b[i] - a[i]) * k), of = n => ink()[n].split(' ').map(Number), pa = of('pa'), mid = of('mid'), land = of('land'), dark = mix(mid, of('in'), .45), go = of('go'), white = [255, 255, 255];
  const [one, g] = paint((h, l) => mix(mix(white, pa, .5), dark, Math.max(0, Math.min(.6, .05 - l * 4.5)))), [two, t] = paint((h, l) => { const c = mix(mix(land, go, Math.min(.75, h * 1.5)), white, Math.max(0, h - .45) * .9); return l > 0 ? mix(c, white, Math.min(.4, l * 5)) : mix(c, dark, Math.min(.7, -l * 7)); });
  // The side that lies away from the light has the stronger lines, as on old maps.
  for (const [q, k] of [[g, 1], [t, .75]]) { q.lineCap = 'butt'; for (let n = 1; n < 26; n++) for (const [side, a, s] of [[-1, .16, .9], [0, .42, 1.3], [1, .82, 2]]) { q.strokeStyle = `rgb(${dark.map(Math.round).join(' ')} / ${a * k})`; q.lineWidth = s; level(q, high, w, h, n * .036, z, side); } q.strokeStyle = rgb('in', .5); q.lineWidth = 2; level(q, coast, w, h, 0, z); }
  O.land = one; O.col = two; return O;
}
const printed = kind => kind === 'real' ? G : kind === 'line' ? K : kind ? engraving() : null;

/* ---- how the sheet stands ---- */
const RAD = Math.PI / 180, MS = 340, FACE = [-7, 4], SIDE = [62, 60], LEAN = [[17, 5.5], [18, 6]], fine = () => Math.min(2.4, (+$('#win').style.zoom || 1) * Math.min(2, devicePixelRatio || 1));
/** All lengths of the present page, in pixels of the design; `u`: those of one pixel of the window for which the draft was made. */
let Y = {}, view = null, slots = [], from = 0, lasts = MS, frame = 0, aim = false;
function lay_(D) {
  const ph = S.tall, u = ph ? 400 / 390 : .95, x = ph ? S.W / 400 : Math.max(.96, Math.min(1.45, S.W / 1216)), m = D.length - 1, fresh = !there(), many = !!of_ || !!find || D.length > 5, B = S.H - (ph ? 26 : 36) * u, T = Math.max((ph ? many ? 146 : 100 : many ? 112 : 96) * u, B - S.W * (ph ? 2.1 : .64)), h = B - T, U = u * x, crowd = m > 9, pair = m === 1 && !fresh;
  const [n, wide, a, r] = ph ? m ? m < 2 ? fresh ? [3, 82, 182, 40] : [3, 104, 62, 30] : m < 3 ? [3, 92, 60, 30] : m < 4 ? [3, 78, 53, 24] : [3, 76, 48, 22] : [4, 118, 0, 0] : m ? [4, m < 2 ? fresh ? 171 : 190 : m < 3 ? 200 : m < 4 ? 180 : 160, 0, 0] : [5, 276, 0, 0];
  view = eye({ P: (ph ? 900 : 1400) * U, ox: (ph ? 120 : 520) * U, oy: T + h * .455 }); const X = (ph ? -14 : 118) * (ph ? U : u), p = ph ? 1 : 0, lean = LEAN[p];
  // Few of them share what is left of the window, more go on beyond its edge; beside a single one the art is seen.
  const go = ([x, z], w, d) => [x + w * Math.cos(d * RAD), z + w * Math.sin(d * RAD)], seen = q => view.see([q[0], B, -q[1]])[0], side = A => ph ? r : m < 2 ? 60 : Math.min(84, 40 + (A - 51) * .46);
  const run = A => { let q = [X, 0]; for (let i = 0; i < n; i++) q = go(q, wide * U, lean[i % 2]); q = go(q, side(A) * .8 * U, SIDE[p]); for (let i = 0; i < m; i++) q = go(go(q, A * U, FACE[p]), side(A) * U, SIDE[p]); return seen(q); };
  let A = a; if (m && !ph) { let lo = 51, hi = 352; for (let i = 0; i < 14; i++) { const c = (lo + hi) / 2; run(c) < S.W * .912 ? lo = c : hi = c; } A = pair ? Math.min(lo, 104) : lo; }
  const list = D.slice(0, 40).map((c, i) => { const thin = crowd && i > (ph ? 3 : 7), w = thin ? Math.max(7, 15 - (i - (ph ? 4 : 8)) * .4) : A, v = i ? [w * U, FACE[p]] : []; if (!i) for (let j = 0; j < n; j++) v.push(wide * U, lean[j % 2]); else for (let j = 1; j < n; j++) v.push(0, j % 2 ? 90 : -90); v.push((i ? thin ? w * .8 : side(A) : m ? side(A) * .8 : 0) * U, SIDE[p], i ? 0 : 1); return { c, v, w: w * U, thin, broad: !thin && A > (ph ? 110 : 230) }; });
  // Only those in the window exist. Those further back are seen smaller: `least` is the size at which small print can still be read there.
  const zoom = +$('#win').style.zoom || 1; let q = [X, 0], stop = list.length; for (let i = 0; i < list.length; i++) { const at = view.see([q[0], B, -q[1]]); if (at[0] > S.W + 12 + S.cut[1]) { stop = i; break; } list[i].least = Math.ceil((ph ? 13.2 : 12.2) / zoom / at[2] * 5) / 5; for (let j = 0; j < list[i].v.length - 1; j += 2) q = go(q, list[i].v[j], list[i].v[j + 1]); }
  Y = { u, U, n, T, B, h, X, ph, end: pair ? run(A) : S.W, many, fold: A * U, wide: wide * U, len: n * wide * U, side: Math.max(...list.map(o => o.v[n * 2])), low: h - (ph ? both(D[0]) ? 330 : verb(D[0]).split('class="qt').length > 2 ? 302 : 250 : 226) * u, list: list.slice(0, stop) };
}
const shut_ = n => [...Array.from({ length: n * 2 }, (_, i) => i % 2 ? i % 4 === 1 ? 90 : -90 : 0), 0, 62, 0];
const make = (c, v) => { const e = document.createElement('div'); e.className = 'mp'; e.dataset.act = 'deal'; root.querySelector('.mp-all').append(e); return { key: c.key, c, e, v, was: {} }; };
/** Brings the sheet to what it should be. `way`: he goes on by so many, 0: only what is on it is other. */
function fold(D, way) {
  const n = Y.n; lay_(D); const want = Y.list, live = slots.filter(s => !s.dead), keys = want.map(o => o.c.key), q = way > 0 ? live.findIndex(s => s.key === keys[0]) : -1, p = way < 0 && live[0] ? keys.indexOf(live[0].key) : -1, moves = !calm.matches && n === Y.n && (q > 0 || p > 0);
  if (!moves && way === 0 && frame && live.length === keys.length && live.every((s, i) => s.key === keys[i])) { live.forEach((s, i) => set(s, want[i])); return; }
  if (moves) {
    const left = live.slice(0, Math.max(0, q)), rest = live.slice(left.length), skip = Math.max(0, p); let k = 0; while (k < rest.length && rest[k].key === keys[skip + k]) k++;
    for (const s of [...left, ...rest.slice(k)]) s.dead = true;
    const news = o => make(o.c, shut_(Y.n)), lost = slots.filter(s => s.dead && !left.includes(s) && !rest.includes(s)), i = lost.filter(s => s.side < 0), j = lost.filter(s => s.side > 0); left.forEach(s => { s.side = -1; }); rest.slice(k).forEach(s => { s.side = 1; });
    const now = [...want.slice(0, skip).map(news), ...rest.slice(0, k), ...want.slice(skip + k).map(news)]; now.forEach((s, i) => set(s, want[i])); slots = [...i, ...left, ...now, ...rest.slice(k), ...j];
    move(MS);
  } else {
    const had = new Map(live.map(s => [s.key, s])); for (const s of slots) if (s.dead || !keys.includes(s.key) || Y.n !== n) s.e.remove();
    slots = want.map(o => { const s = had.get(o.c.key), old = s && s.e.isConnected; const e = old ? s : make(o.c, o.v); set(e, o); e.v = o.v; return e; }); clearFrame(); if (calm.matches || !fold.first) rest_(); else { fold.first = false; slots[0].v = [...(want[1]?.v || shut_(Y.n))]; ready(slots[0]); move(460); }
  }
  slots.forEach((s, i) => { s.e.style.zIndex = 99 - i; });
}
const clearFrame = () => { cancelAnimationFrame(frame); frame = 0; };
function set(s, o) { Object.assign(s, { c: o.c, to: s.dead ? shut_(Y.n) : o.v, w: o.w, thin: o.thin, broad: o.broad, least: o.least, open: !!o.v[o.v.length - 1] }); s.e.dataset.key = o.c.key; s.e.style.setProperty('--least', `${o.least}px`); const t = o.c.home || !o.c.id && o.c.f?.from || (o.thin ? o.c.name : ''); if (s.e.title !== t) s.e.title = t; ready(s); }
function move(ms) {
  for (const s of slots) { s.from = [...s.v]; if (s.dead) s.to = shut_(Y.n); ready(s); } lasts = ms; from = 0; $('.mp-all', root).classList.add('run'); stand(); clearFrame();
  const step = now => { if (!root.isConnected) return; if (!from) from = now; const t = Math.min(1, (now - from) / lasts), k = 1 - (1 - t) ** 3; for (const s of slots) s.v = s.from.map((a, i) => a + (s.to[i] - a) * k); stand(); if (t < 1) frame = requestAnimationFrame(step); else { frame = 0; rest_(); } };
  frame = requestAnimationFrame(step);
}
function rest_() { for (const s of slots) if (s.dead) s.e.remove(); slots = slots.filter(s => !s.dead); for (const s of slots) { s.v = s.to; ready(s); } stand(); const all = $('.mp-all', root); all.classList.remove('run');
  // Whoever goes by the keys goes from one to the next as they stand, and from a fold into what it has become.
  slots.forEach((s, i) => { if (all.children[i] !== s.e) all.insertBefore(s.e, all.children[i] || null); }); if (aim) { aim = false; ($('.mp-say .go', root) || $('.mp-say button', root))?.focus({ preventScroll: true }); }
}
/** Every piece to where it stands now: from one edge to the next, so that no two of them ever come apart. */
function stand() {
  const { X, T, B, h, n } = Y, foot = [[X, 0]], put = (e, [x, z], a, k = 1) => { e.style.transform = view.plane([x, T, -z], [Math.cos(a) * k, 0, -Math.sin(a) * k]); }; let p = [X, 0], end = null, tag = null;
  for (const s of slots) {
    const first = p, open = s.v[n * 2 + 2];
    for (let i = 0; i <= n; i++) {
      const w = s.v[i * 2], a = s.v[i * 2 + 1] * RAD, e = i < n ? s.leaves?.[i] : s.turn;
      if (e) { const on = w > .4; if (e.on !== on) { e.on = on; e.style.visibility = on ? '' : 'hidden'; } if (on) put(e, p, a, w / e.wide); }
      if (!i && s.face) { put(s.face, p, a, Math.max(w, .01) / s.face.wide); const o = Math.max(0, 1 - open * 2.4).toFixed(3); if (s.face.o !== o) s.face.o = s.face.style.opacity = o; }
      p = [p[0] + w * Math.cos(a), p[1] + w * Math.sin(a)]; foot.push(p); if (i === n - 1 && s.open && !s.dead) end = [first, p];
    }
    if (s.tag) { const flat = s.tag.flat, a = flat && s.leaves ? Math.atan2(p[1] - first[1], p[0] - first[0]) : s.v[1] * RAD, d = s.tag.at; put(s.tag, [first[0] + d * Math.cos(a), first[1] + d * Math.sin(a)], a); s.tag.style.opacity = (flat ? open : 1 - open).toFixed(3); }
  }
  if (end) { const e = $('.mp-say', root), a = Math.atan2(end[1][1] - end[0][1], end[1][0] - end[0][0]); put(e, end[0], a); const w = `${Y.len.toFixed(0)}px`, t = `${h.toFixed(0)}px`; if (e.style.width !== w) e.style.width = w; if (e.style.height !== t) e.style.height = t; }
  // Its shadow falls towards him, away from the light. It is drawn small, so it is soft.
  const c = $('.mp-sha', root), g = c.getContext('2d'), k = 1 / 6, near = Y.ph ? [26, 90] : [60, 150], pts = foot.map(([x, z]) => view.see([x, B, -z])), away = foot.map(([x, z]) => view.see([x - near[0] * Y.u, B, -(z - near[1] * Y.u)])).reverse();
  g.setTransform(k, 0, 0, k, 0, 0); g.clearRect(0, 0, S.W * 1.3, S.H); const l = g.createLinearGradient(0, B - 60 * Y.u, 0, S.H); l.addColorStop(0, rgb('deep', .42)); l.addColorStop(1, rgb('deep', .08)); g.fillStyle = l;
  g.beginPath(); for (const [x, y] of [...pts, ...away]) g.lineTo(x, y); g.fill(); g.strokeStyle = rgb('deep', .4); g.lineWidth = 7; g.beginPath(); for (const [x, y] of pts) g.lineTo(x, y); g.stroke();
}

/* ---- what is printed on it ---- */
/** Where on the ground a piece of w by h lies, `[x, y, pixels of the sheet for one of the picture]`: full of land, but with a coast, and none of it where he reads. */
function crop(o, w, h, low, i) {
  const key = `${Math.round(w)} ${Math.round(h)} ${Math.round(low)} ${i}`, own = `${Math.round(w)} ${Math.round(h)}`; if (o.crops.has(key)) return o.crops.get(key); const [x0, y0, x1, y1] = o.box, lw = x1 - x0, lh = y1 - y0; let best = null;
  if (i === 'all') { const k = Math.min(w * .86 / lw, (low - 34) / lh); best = [w / 2 - (x0 + x1) / 2 * k, 30 + (low - 30) / 2 - (y0 + y1) / 2 * k, k]; }
  else if (i < 0) {
    const all = o.places || [], some = all.filter((p, i) => i % Math.ceil(all.length / 500) === 0); let most = -9; for (const part of [.25, .35, .45, .55, .65, .8, 1, 1.35, 1.9, 2.8]) { const k = w / lw / part, a = w / k, b = low / k; if (k > 2.2 / fine() + .4) continue; const nx = 26, ny = 26;
      if (o.full && (a > lw || b * 1.2 > lh)) continue;
      for (let j = 0; j <= ny; j++) for (let l = 0; l <= nx; l++) { const x = o.full ? x0 + (lw - a) * l / nx : x0 - a * .25 + (lw - a * .5) * l / nx, y = o.full ? y0 + (lh - b * 1.2) * j / ny : y0 - b * .2 + (lh - b * .5) * j / ny, c = o.share(x, y, a, b), s = -Math.abs(c - .72) * 1.4 - o.share(x + a * .05, y + b * 1.03, a * .55, (h - low) / k * .8) * .55 + (1 - o.share(x, y, a * .1, b)) * .12 + o.share(x + a * .3, y + b * .2, a * .4, b * .6) * .3 - Math.abs(Math.log(part / .62)) * (part > .62 ? .4 : .22) + (some.length ? some.reduce((n, p) => n + (p[0] > x && p[0] < x + a && p[1] > y && p[1] < y + b ? 1 : 0), 0) / some.length * .5 : 0); if (s > most) [most, best] = [s, [-x * k, -y * k, k]]; } }
  } else {
    // Those of the folds lie apart from each other, the fullest first.
    let l = o.crops.get(own); if (!l) {
      const [ox, oy, ok] = crop(o, Y.len, Y.h, Y.low, -1), over = (x, y, a, b) => Math.max(0, Math.min(x + a, (Y.len - ox) / ok) - Math.max(x, -ox / ok)) * Math.max(0, Math.min(y + b, (Y.low - oy) / ok) - Math.max(y, -oy / ok)) / a / b, k = Math.min(1.5, ok * 1.12), a = w / k, b = low / k, all = []; for (let y = o.full ? y0 : y0 - b * .1; y < Math.max(y0 + 1, y1 - b * (o.full ? 1.2 : .6)); y += Math.max(6, b / 6)) for (let x = x0; x < x1 - a * (o.full ? 1 : .5); x += Math.max(6, Math.min(a / 2, lw / 24))) { const c = o.share(x, y, a, b); all.push([-Math.abs(c - .8) - Math.max(0, .8 - o.share(x + a * .2, y + b * .2, a * .6, b * .45)) * .9 - Math.abs(o.share(x, y + b * .35, a, b * .5) - .9) * .3 - over(x, y, a, b) * .5, x, y]); }
      all.sort((p, q) => q[0] - p[0]); l = []; for (const p of all) { if (l.length > 11) break; if (l.every(q => Math.hypot((p[1] - q[1]) / a, (p[2] - q[2]) / b * 1.6) > 1.1)) l.push(p); } if (!l.length) l.push([0, x0, y0]); l = l.map(([, x, y]) => [-x * k, -y * k, k]); o.crops.set(own, l); }
    best = l[i % l.length];
  }
  best = best || [w / 2 - (x0 + x1) / 2 * (w / lw), 0, w / lw]; o.crops.set(key, best); return best;
}
/** The things of the game, as its plugin draws them. */
const images = new Map(); let late = 0;
function icon(id) { const f = icon.of.get(id); if (!f) return null; let i = images.get(f); if (!i) { i = Object.assign(new Image(), { src: 'shelf/' + f }); images.set(f, i); i.onload = () => { clearTimeout(late); late = setTimeout(() => { if (root?.isConnected) { icon.n++; update(); } }, 60); }; } return i.complete && i.naturalWidth ? i : null; }
icon.n = 0; icon.of = new Map();
/** Whether what lies on the ground of the present map lies on this one too: the page knows the places of that one only. */
const alike = c => { const l = there()?.maps.maps, now = l?.find(m => m.id === there().maps.now); return !!l && !c.none && !c.add && (c.on || (!c.id || c.ours || c.same > 0 || !!c.o) && (!now || !now.id || now.same > 0)); };
/** Its marks on a piece of w by low, so far apart that none hides another, and of as many kinds as there are: `[things, dots]`. */
function marks(c, [x, y, k], w, low, big, small, side, from = 34 * Y.u) {
  if (!G || !alike(c)) return [[], []]; const all = land.all(), on = new Set(there().choice.groups.flatMap(g => g.kinds.filter(k => k.on).map(k => k.id))), turns = new Map(), apart = (l, p, r) => l.every(q => Math.hypot(q[0] - p[0], q[1] - p[1]) > r), things = [], dots = [];
  const near = []; for (const p of G.places) { const a = p[0] * k + x, b = p[1] * k + y; if (a > side && a < w - side && b > from && b < low) { const t = turns.get(p[2]) || 0; turns.set(p[2], t + 1); near.push([a, b, p[2], t + (on.has(all.kinds[p[2]].id) ? 0 : 3)]); } }
  for (const p of near.slice().sort((a, b) => a[3] - b[3] || turns.get(a[2]) - turns.get(b[2])).slice(0, 4000)) { if (things.length > 23) break; if (apart(things, p, big)) { const i = icon(all.kinds[p[2]].id); if (i) things.push([p[0], p[1], i]); } }
  if (small) for (const p of near) { if (dots.length > 90) break; if (apart(things, p, small * .9) && apart(dots, p, small)) dots.push(p); } return [things, dots];
}
function stamp(g, [things, dots], s) {
  g.fillStyle = '#fff'; g.strokeStyle = rgb('in', .7); g.lineWidth = 1.5 * Y.u; for (const [x, y] of dots) { g.beginPath(); g.arc(x, y, (Y.ph ? 2.7 : 3.2) * Y.u, 0, 7); g.fill(); g.stroke(); }
  g.shadowColor = rgb('deep', .75); g.shadowBlur = 4 * fine(); g.shadowOffsetY = 2 * fine(); for (const [x, y, i] of things) { const k = Math.min(s / i.naturalWidth, s / i.naturalHeight), w = i.naturalWidth * k, h = i.naturalHeight * k; g.drawImage(i, x - w / 2, y - h / 2, w, h); } g.shadowColor = 'transparent';
}
const shade = (g, w, h, l) => { const s = g.createLinearGradient(0, 0, w, 0); for (const [at, c] of l) s.addColorStop(at, c); g.fillStyle = s; g.fillRect(0, 0, w, h); }, fade = (g, w, h, a, b) => { const s = g.createLinearGradient(0, a, 0, b); s.addColorStop(0, rgb('pa', 0)); s.addColorStop(1, rgb('pa')); g.fillStyle = s; g.fillRect(0, a, w, h - a); };
/** The ground on a piece of paper; below, where one reads, it goes over into the paper. `got`: how much of it is in colour. */
function ground(g, o, w, h, at, cut, got = 0, all) {
  g.fillStyle = rgb('pa'); g.fillRect(0, 0, w, h); if (!o) return; const [x, y, k] = at; g.drawImage(o.land, x, y, o.W * k, o.H * k); if (o.col && got) g.drawImage(coloured(o, w, h, x, y, k, got), 0, 0, w, h);
  g.drawImage(o.sea, x, y, o.W * k, o.H * k); if (cut && (all || o.share(-x / k, (cut[1] - y) / k, w * .8 / k, (h - cut[1]) / k) > .004)) fade(g, w, h, ...cut);
}
/** Its colours come in from the left as the files do. */
function coloured(o, w, h, x, y, k, got) {
  const key = [w, h, x, y, k, got].join(' '); if (o.tint?.key === key) return o.tint.e; const f = fine(), e = board(w * f, h * f), g = e.getContext('2d'); g.scale(f, f); g.imageSmoothingQuality = 'high'; g.drawImage(o.col, x, y, o.W * k, o.H * k);
  g.globalCompositeOperation = 'destination-in'; const s = g.createLinearGradient(w * (got - .05), 0, w * (got + .05), w * .01); s.addColorStop(0, '#000'); s.addColorStop(1, '#0000'); g.fillStyle = s; g.fillRect(0, 0, w, h); o.tint = { key, e }; return e;
}

/** One canvas on a flat piece, cleared for what is drawn anew, in pixels of the design. Above and below it has a clear line more: a slanting edge is only smooth inside of a picture. */
function sheet_(e, w, h) { const f = fine(), W = Math.ceil(w * f), H = Math.ceil((h + 2) * f); let c = e.firstChild; if (c && c.tagName === 'CANVAS' && swaps) { const old = c; old.classList.add('mp-old'); setTimeout(() => old.remove(), 340); c = null; } if (!c || c.tagName !== 'CANVAS') e.prepend(c = document.createElement('canvas')); c.width = W; c.height = H; c.style.width = `${w}px`; c.style.height = `${h + 2}px`; const g = c.getContext('2d'); g.scale(f, f); g.translate(0, 1); g.beginPath(); g.rect(0, 0, w, h); g.clip(); g.imageSmoothingQuality = 'high'; return g; }
/** What is printed now: `real` its own ground, `line` its outline, `etch` ours before its files are there, '' nothing yet. `swaps`: one goes over into the other. */
let kind = '', tint = 0, swaps = false;
const leaf = (s, tag, cls) => { const e = document.createElement(tag); e.className = cls; e.style.height = `${Y.h}px`; s.e.append(e); return e; };
/** Makes and prints whatever of this piece is seen, now or while it moves; what is on it already stays. */
function ready(s) {
  const { n, h, wide, side, low, ph } = Y, last = n * 2 + 2, opens = s.v[last] > 0 || s.to?.[last] > 0, folds = s.v[last] < 1 || s.to && s.to[last] < 1, c = s.c, seen = c.none ? '' : kind;
  const base = `${seen} ${G?.no} ${ink().no} ${fine().toFixed(3)} ${h.toFixed(1)} ${icon.n} ${alike(c)}`, w = s.w, i = Math.max(0, order.indexOf(c.key));
  if (!opens && s.leaves) { s.leaves.forEach(e => e.remove()); s.leaves = null; s.was.leaves = ''; }
  if (opens) {
    const fresh = !s.leaves; if (fresh) s.leaves = Array.from({ length: n }, () => leaf(s, 'div', 'mp-lf'));
    const of = `${base} ${wide.toFixed(1)} ${tint} ${low.toFixed(0)}`; if (s.was.leaves !== of) {
      s.was.leaves = of; const o = printed(seen), at = o && crop(o, Y.len, h, low, -1), m = o ? marks(c, at, Y.len, low - 8 * Y.u, (ph ? 84 : 128) * Y.u, (ph ? 30 : 42) * Y.u, 20 * Y.u) : null;
      s.leaves.forEach((e, j) => { e.wide = wide; e.style.width = `${wide + 1}px`; const g = sheet_(e, wide + 1, h); g.translate(-j * wide, 0); ground(g, o, Y.len, h, at, [low - 50 * Y.u, low + 26 * Y.u], tint); if (m) stamp(g, m, (ph ? 32 : 42) * Y.u); g.translate(j * wide, 0);
        shade(g, wide + 1, h, j % 2 ? [[0, rgb('mid', .3)], [.4, rgb('mid', .13)], [1, rgb('mid', .02)]] : [[0, '#fff3'], [.3, '#fff0'], [.7, rgb('mid', .05)], [1, rgb('mid', .2)]]); g.fillStyle = '#fff'; g.fillRect(0, 0, wide + 1, 2); });
    }
  }
  if (!folds && s.face) { s.face.remove(); s.face = null; s.was.face = s.was.front = ''; }
  const cut = [h * (ph ? .515 : .51), h * (ph ? .627 : .645)], whole = s.broad && seen === 'etch', o = printed(seen), piece = () => o && crop(o, s.thin ? Y.fold : w, h, whole ? h * .72 : cut[1], whole ? 'all' : i), at = folds ? piece() : null;
  if (folds) {
    if (!s.face) { s.face = leaf(s, 'div', 'mp-fd'); s.face.tabIndex = 0; s.face.dataset.act = 'deal'; s.face.setAttribute('role', 'button'); s.face.innerHTML = '<div class="mp-lb"></div>'; }
    const e = s.face, of = `${base} ${w.toFixed(1)}`; e.dataset.key = c.key; e.setAttribute('aria-label', c.name); e.wide = w;
    if (s.was.face !== of) { s.was.face = of; e.style.width = `${w}px`; const g = sheet_(e, w, h); ground(g, o, w, h, at, whole ? null : cut, 0, true); if (o && !s.thin) stamp(g, marks(c, at, w, cut[0], (ph ? 62 : 74) * Y.u, 0, Math.min(w * .3, 24 * Y.u)), Math.min(w * .7, (ph ? 32 : 42) * Y.u)); shade(g, w, h, [[0, rgb('mid', .24)], [.42, '#fff0'], [1, '#fff4']]); g.fillStyle = '#fff'; g.fillRect(0, 0, w, 2); }
    const html = s.thin ? '' : label(s); if (s.was.front !== html) $('.mp-lb', e).innerHTML = s.was.front = html;
  }
  if (Y.side > 0) {
    if (!s.turn) s.turn = leaf(s, 'div', 'mp-tn'); const e = s.turn, x = s.open ? Y.len : w, p = s.open ? o && crop(o, Y.len, h, low, -1) : at || piece(), of = `${base} ${side.toFixed(1)} ${x.toFixed(1)}`; e.wide = side;
    if (s.was.turn !== of) { s.was.turn = of; e.style.width = `${side}px`; const g = sheet_(e, side, h); g.translate(-x, 0); ground(g, o, x + side, h, p, s.open ? [low - 50 * Y.u, low + 26 * Y.u] : whole ? null : cut, s.open ? tint : 0, !s.open); g.translate(x, 0); shade(g, side, h, [[0, rgb('mid', .62)], [1, rgb('mid', .86)]]); g.fillStyle = '#fff'; g.fillRect(0, 0, side, 2); }
  } else if (s.turn) { s.turn.remove(); s.turn = null; s.was.turn = ''; }
  // Which one he uses stands on a tab behind it.
  const tab = c.on ? s.open ? 'mp-fl' : 'mp-up' : ''; if (s.was.tab !== tab || s.tag && s.tag.w !== w) { s.was.tab = tab; s.tag?.remove(); s.tag = null; if (tab && !s.thin) { const e = s.tag = leaf(s, 'div', `mp-tg ${tab}`); e.w = w; e.flat = s.open; e.at = s.open ? (ph ? 34 : 52) * Y.u : w * .12; e.style.width = `${s.open ? (ph ? 76 : 96) * Y.u : w * .76}px`; e.style.height = '0'; e.innerHTML = '<b>使用中</b>'; } }
}
/** What stands on a fold: upright along it, or level where it is as wide as a page. */
function label(s) {
  const { h, u, ph, many } = Y, c = s.c, n = tally(c), tiny = Math.max(many && !ph ? 13 : 14, s.least);
  if (s.broad) {
    const act = c.f && !c.f.old && coming(c.f) === null ? 'fetch' : c.o ? 'fetch_' : c.here && there() ? 'use' : '', long = ph && wide(c.name) > 5, size = Math.min((ph ? 30 : 36) * u, (s.w - (ph ? 30 : 60) * u) / (long ? Math.max(wide(c.name) / 2 + .6, ...c.name.split(' ').map(wide)) : wide(c.name)));
    return `<div class="mp-lv">${c.ours ? net.badge(net.meets(true)) : ''}<h3 style="font-size:${Math.max(18, size).toFixed(1)}px">${esc(c.name)}</h3>${n.length || by(c) ? `<p class="num">${line(ph && n.length ? n : [by(c), ...n])}</p>` : ''}${act && !c.on ? `<button class="qt" data-act="${act}" data-key="${esc(c.key)}">${act === 'fetch' ? '下载' : '使用'}</button>` : ''}</div>`;
  }
  // Its name and what else there is to say stand beside one another, or one below the other where the fold is too narrow for both.
  const one = ph || s.w < tiny * 1.2 + 34 * u, who = c.ours && many ? '' : by(c), top = h * (ph ? .613 : many ? .63 : .64), room = h - top - 16 * u, long = () => n.reduce((l, t) => l + t.long + .9, 0);
  // Its name comes first: where there is no room for both numbers only the heart stays.
  if (one && n.length > 1 && tiny * long() > room * .45) n.shift();
  const small = line(one && n.length ? n : [who, ...n]), size = Math.max(16, s.least, Math.min((ph ? s.w > 58 ? 28 : 22 : many ? 24 : 32) * u, s.w * (one ? .56 : .5), (room - (one && small ? tiny * (n.length ? long() : 5.3) : 0)) / wide(c.name)));
  return `${c.ours && s.w > 40 * u ? net.badge(net.meets(true), true) : ''}<div class="mp-nm ${one ? 'mp-one' : ''}" style="top:${top.toFixed(0)}px"><b style="font-size:${size.toFixed(1)}px">${esc(c.name)}</b>${small ? `<small class="num" style="font-size:${tiny}px">${small}</small>` : ''}</div>`;
}

/* ---- the page ---- */
/** In which order they all lie, so that each keeps its own piece of the ground. */
let order = [], way = 0, open_ = '';
/** The art: what counts in it is seen above the sheet, or beside it where there is room. */
function light() {
  const p = art(S.game), k = p?.wide || 1.78, free = S.W - Y.end, side = !S.tall && free > 220, h = S.H * .9, w = S.tall ? Math.max(S.W * 1.1, 440 * k) : side ? Math.max(S.W * .62, h * k) : Math.max(S.W * .62, S.H * .47 / (1 - p?.y) * k);
  const [x, y] = S.tall ? [Math.min(0, Math.max(S.W - w, S.W * .5 - p?.x * w)), Math.min(0, 74 - p?.y * w / k)] : side ? [Math.max(S.W - w, Math.min(S.W * .5, Y.end + free * .52 - p?.x * w)), Math.max(Math.min(0, S.H * .7 - w / k), Math.min(0, S.H * .3 - p?.y * w / k))] : [Math.max(S.W - w, Math.min(S.W * .42, S.W * .76 - p?.x * w)), Math.min(0, S.H * .088 - p?.y * w / k)], html = stage([x, y, w]), e = $('.mp-art', root);
  // Beside the sheet it pales before the picture ends.
  e.style.setProperty('--low', `${Math.min(88, (y + w / k) / S.H * 100).toFixed(1)}%`);
  if (light.was !== html || !$('.scene', root)) { light.was = html; e.innerHTML = html; } root.classList.toggle('mp-by', side);
}
export function draw(r) {
  root = r; r.classList.add('print'); slots = []; clearFrame(); open_ = words.was = shown = '';
  r.innerHTML = `<div class="mp-art"></div><canvas class="mp-sha"></canvas><div class="mp-all"></div><div class="mp-say"></div><div class="tabs"></div>${net.field(find)}<div class="asks"></div>${nav('maps')}`;
  const c = $('.mp-sha', r); c.width = Math.ceil((S.W + S.cut[1]) / 6); c.height = Math.ceil(S.H / 6); c.style.width = `${c.width * 6}px`; c.style.height = `${c.height * 6}px`;
  net.looks('maps'); seek(); update();
}
export function gone() { net.looks(''); clearFrame(); raw?.e.remove(); raw = null; slots = []; }
let shown = '', brings = false, looks = false, making = false;
/** A map of his own can come in while nothing else is on its way: from a file, or as a copy of the one he sees. */
export function tools() {
  const c = here()[1], can = brings && there() && c.here && names === null && (c.ours || !c.id); if (!can) making = false;
  return (brings ? plus(can ? 'make' : 'bring', '新地图', can ? making : null) : '') + (looks ? `<button class="ic" data-act="look" title="搜索" aria-label="搜索">${sign(I.find, 25)}</button>` : '') + (making ? `<div class="veil0" data-act="make" tabindex="-1" aria-hidden="true"></div><div class="rmk"><button data-act="copy">${sign(COPY, 22, 2.4)}复制这一张</button><button data-act="bring">${sign(I.take, 22, 2.4)}导入文件</button></div>` : '');
}
const COPY = '<rect x="9" y="9" width="11.500" height="11.500" rx="2.500"/><path d="M15 5.500A2.500 2.500 0 0 0 12.500 3.500H6A2.500 2.500 0 0 0 3.500 6v6.500A2.500 2.500 0 0 0 5.500 15"/>';
/** Others can be looked for where there are many. */
function above(l) {
  const n = l.length, many = n > 5, has = [['', '全部', true], ['mine', '我的', l.some(mine)], ['theirs', '大家的', l.some(c => c.o)]].filter(t => t[2]), html = many && !find && has.length > 1 ? has.map(([id, t]) => `<button class="${id === of_ ? 'on' : ''}" data-act="only" data-of="${id}" aria-pressed="${id === of_}">${t}</button>`).join('') : '';
  if (shown !== html) $('.tabs', root).innerHTML = shown = html; net.few(root, !find && !many && !l.some(c => c.o)); const f = $('.find', root); f.classList.toggle('has', !!find); looks = !f.classList.contains('idle') && !find;
  brings = !holds() && !l[0].f?.old && !l.some(c => c.f && coming(c.f) !== null);
}
/** A table of which nobody can tell where its places lie: he says which column it is. Or what is here of the ground, when he asks for that. */
function asks() {
  const l = there()?.maps?.ask;
  const e = $('.asks', root), html = l ? `<div class="box"><h2>坐标在哪两列</h2>${[['x', '横坐标 X'], ['y', '纵坐标 Y'], ['kind', '种类']].map(([f, n], i) => `<label>${n}<select data-of="${f}">${i > 1 ? '<option value="">不分种类</option>' : ''}${l.map((c, j) => `<option ${i < 2 && j === i ? 'selected' : ''}>${esc(c)}</option>`).join('')}</select></label>`).join('')}<div><button class="go" data-act="said">导入</button><button class="qt" data-act="forget">取消</button></div></div>` : '';
  // The sheet asks before it takes something away, and that question lies above it.
  if (e.was !== html) e.innerHTML = e.was = html;
}
/** `of`: the page that he asked for. Where he is to see the map or a route he is brought on to it as soon as it is there; he who came to choose stays. */
export function begin(of = 'map') {
  came.to = of === 'routes' ? of : 'map'; names = wants = null; find = there() ? net.wished('maps') : ''; key_ = of_ = ''; way = 0; fold.first = true; came.edit = false; const l = all(), f = lacks();
  at = Math.max(0, l.findIndex(c => c.now && (c.f ? c.f.on : c.here || f))); if (l[at].now && f?.on && !there() && !holds() && !(of === 'maps' && f.waits)) wants = { ground: l[at].id };
}
export function update() {
  if (G ? !G.key.startsWith(S.game + ' ') : prints.size) G = before(); if (K && !K.key.startsWith(S.game + ' ')) K = null;
  if (hear() && land.all()?.area) plate();
  const every = whole(); if (of_ && !every.some(c => of_ === 'mine' ? mine(c) : c.o)) of_ = ''; order = every.map(c => c.key);
  const [l, c] = here(), f = lacks(), got = f && coming(f), was = `${kind} ${G?.no}`; kind = G && (there() || !f || f.waits) ? 'real' : there() ? K ? 'line' : land.all()?.area && !raw ? 'etch' : '' : f && !f.waits ? 'etch' : ''; tint = kind === 'etch' && f ? Math.round((got === null ? f.got && come(f) || 0 : got || 0) * 100) / 100 : 0;
  above(every); root.classList.toggle('mp-many', !S.tall && l.length > 5); swaps = !frame && !way && !calm.matches && was !== `${kind} ${G?.no}`; fold([...l.slice(at), ...l.slice(0, at)], way); swaps = false; way = 0; light();
  settled(() => { if (!root.isConnected) return; const el = $('.mp-say', root), html = words(here()[1]); if (html !== words.was) { const had = el.contains(document.activeElement) && document.activeElement.dataset.act; el.innerHTML = words.was = html; const i = $('input', el); if (i) { i.focus(); i.select(); } else if (had) $(`[data-act="${had}"]`, el)?.focus({ preventScroll: true }); } if (open_ !== key_) { open_ = key_; el.classList.remove('mp-new'); void el.offsetWidth; el.classList.add('mp-new'); } });
  asks();
}
/** Another one opens, the one that was open folds up; `by`: which way the sheet is drawn along. */
function turn(key, by = 1) { const i = all().findIndex(c => c.key === key); if (i < 0 || i === at) return; names = null; at = i; key_ = ''; way = by; aim = $('.mp-all', root).contains(document.activeElement); update(); }
/** The map he has taken is there, and its ground under it, while he looks at it: he wants to see it. */
export function came() {
  const p = there(), now = p?.maps?.now || '', f = lacks(); if (wants === null || !root || !p) return false;
  if (wants.ground !== undefined ? f || now !== wants.ground : wants.from !== undefined ? now === wants.from : now !== wants) return false;
  if (coming(f) !== null) { wants = { ground: now }; key_ = now || 'base'; return false; }
  wants = null; return true;
}
export const wheel = by => { const l = all(); if (names === null && l.length > 1) turn(l[(at + by + l.length) % l.length].key, by); };
const seek = () => { if (find && all()[0].none) net.seek(find); };
export function input(e) { if (e.target.matches('.find')) { find = e.target.value.trim(); names = null; of_ = ''; seek(); at = 0; key_ = ''; update(); } }
export function shut() { if (making) { DO.make(); return true; } if (names === null) { if (!find) return false; const f = $('.find', root); find = f.value = ''; f.blur(); update(); return true; } names = null; update(); return true; }
/** Beside the sheet it shuts. */
export function key(e) { if (names !== null) { if (e.key === 'Enter' && !e.isComposing) DO.named(); return; } if (net.types(e, find, root)) return; if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') wheel(e.key === 'ArrowLeft' ? -1 : 1); else if (e.key === 'Enter' && !e.target.closest('button')) slots.find(s => s.open && !s.dead)?.e.click(); }
export const DO = {
  /** A fold opens; the open one is what he wants to see on the map. */
  deal: (d, e, go) => {
    const c = all().find(c => c.key === d.key); if (!c) return; if (c.key !== key_) return turn(c.key); if (c.none) return net.went(c, go); if (names !== null) return;
    // What is on its way has to come first, and nothing is told of what no word is said of.
    if (coming(c.f) !== null || c.f === null && !c.here) return;
    if (c.on) go('map'); else if (c.o) DO.fetch_({}); else if (c.here && there()) DO.use({}); else if (c.f) $('.mp-say .go', root)?.click();
  },
  only: d => { of_ = d.of; at = 0; key_ = ''; update(); }, look: () => $('.find', root).focus(),
  ...net.DO, bad: (d, e, go) => net.DO.bad(d, '这张地图', go),
  /** Off: only what is in our edition, and his own. */
  alone: () => { const c = net.online(); c.alone = !c.alone; tell({ do: 'commons', what: 'alone', on: c.alone }); update(); tip('[data-act=alone]', c.alone ? '' : '显示其他玩家的标记、路线和实景提示'); },
  walks: () => {
    const c = net.online(), turn = on => { c.share = on; tell({ do: 'commons', what: 'share', on }); update(); };
    if (!c.share) { turn(true); return tip('[data-act=walks]', '匿名上传路线与识别数据，用于改进路线和定位'); } if (!c.ways) return turn(false);
    const tick = { word: '同时删除已上传的', as: 'back' }; S.sure = { text: '关闭「一起完善地图」？', word: '关闭', tell: { do: 'commons', what: 'share', on: false }, tick, done: () => { c.share = false; if (tick.on) tell({ do: 'commons', what: 'unwalk' }); } };
  },
  see: () => { const c = net.online(); S.sure = { text: `恢复显示 ${c.unseen} 个已屏蔽的玩家？`, small: '重新看到他们的标记、路线和实景提示', word: '恢复', tell: { do: 'commons', what: 'see' }, done: () => { c.unseen = 0; } }; },
  fetch_: d => { const c = about(d); came.edit = false; wants = { from: there().maps?.now || '' }; net.take('map', c.o.id); update(); },
  like: () => { net.like(here()[1]); update(); },
  /** To all, or in a file to a friend. */
  publish: (d, e, go) => { const [, c] = here(); S.sure = { text: `分享「${c.name}」？`, ...net.signs_(), word: '分享', tell: { do: 'commons', what: 'publish', id: `map/${c.id}` }, or: phone ? null : { word: '导出', tell: { do: 'export', to: 'map', map: c.id, name: c.name } } }; go(); },
  leave_: () => { net.leave(here()[1].o?.mine || `map/${here()[1].id}`); update(); },
  /** This one, and what is lacking of its ground. */
  fetch: d => { const c = about(d), l = list(); if (!c.add) { his = null; wants = { ground: there() ? l.now : c.id }; if (!there() && l.now !== c.id) { l.now = c.id; tell({ do: 'map', what: 'take', id: c.id }); } } start(c.add ? null : c); },
  /** What has come stays. */
  stop: () => { wants = null; for (const f of M.open.fetch) if (f.on && f.missing) { f.on = false; tell({ do: 'fetch', plugin: f.plugin, on: false }); } update(); },
  /** The plugin itself, or first what there is of it now. */
  renew: () => { const q = here()[1].f.old; wants = { ground: list().now }; if (q.new) { q.done = 0; q.why = null; tell({ do: 'get', id: q.id }); } else { M.shop.looks = true; tell({ do: 'look' }); } update(); },
  fresh: () => { for (const f of M.open.fetch) if (f.live && !f.live.busy) { Object.assign(f.live, { busy: true, why: null }); tell({ do: 'data', plugin: f.plugin }); } update(); },
  said: () => { const as = {}; for (const s of $$('.asks select', root)) if (s.value) as[s.dataset.of] = s.value; came.edit = false; wants = { from: there().maps.now || '' }; tell({ do: 'map', what: 'bring', as }); },
  forget: () => tell({ do: 'map', what: 'forget' }),
  /** All of it in one file, for a friend. */
  give: () => { const [, c] = here(); tell({ do: 'export', to: 'map', map: c.id, name: c.name }); },
  /** One of his own that is as this one, and then to work on it. */
  copy: () => { making = false; const have = new Set(whole().map(c => c.name)); let n = 1; while (have.has(n > 1 ? `我的地图 ${n}` : '我的地图')) n++; came.edit = true; wants = { from: there().maps?.now || '' }; tell({ do: 'map', what: 'new', id: here()[1].id, name: n > 1 ? `我的地图 ${n}` : '我的地图' }); },
  /** The game's own stays as it is: what he changes is a copy. */
  alter: (d, e, go) => { const [, c] = here(); if (c.id || c.o) go('edit'); else DO.copy(); },
  name: () => { names = here()[1].name; update(); }, forgo: () => { names = null; update(); },
  named: () => { const [, c] = here(), t = $('.url', root)?.value.trim(); names = null; if (c.id && t) { const m = there()?.maps?.maps.find(m => m.id === c.id); if (m) m.name = t; tell({ do: 'map', what: 'name', id: c.id, name: t }); } update(); },
  use: d => { const c = about(d); came.edit = false; wants = c.id; tell({ do: 'map', what: 'take', id: c.id }); },
  make: () => { making = !making; update(); if (making) $('.rmk button', root)?.focus({ preventScroll: true }); }, bring: () => { making = false; file.of = S.game; file.click(); },
  drop: (d, e, go) => { const [, c] = here(); S.sure = { text: `删除「${c.name}」？`, small: '收集记录会留着', word: '删除', no: '留着', red: true, tell: { do: 'map', what: 'drop', id: c.id } }; go(); },
};

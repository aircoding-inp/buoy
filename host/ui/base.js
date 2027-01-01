// What all pages of the window share: what the host knows, what is seen, colours, pictures and signs.
// Phones keep the browser part they came with for years: nothing here may need a later one than fault.js asks for.
export const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
/** What concerns a plugin goes to the one that is looked at, if it does not say to which. */
const OF = new Set(['page', 'set', 'put', 'again', 'fetch', 'data', 'pictures', 'export', 'import', 'map', 'account']);
export const tell = m => chrome.webview.postMessage(OF.has(m.do) && !m.in ? { in: M.open?.id, ...m } : m);
export const esc = t => String(t ?? '').replace(/[&<>"']/g, c => `&#${c.charCodeAt()};`);
export const mb = n => n < 1e6 ? `${Math.max(1, Math.round(n / 1e3))} KB` : `${(n / 1e6).toFixed(1)} MB`;
export const phone = !!window.buoy;
/** Where the hand is in this element, in the page's own pixels. The web views of older phones, before Chromium 128, measure elements in
    these, later ones in those of the window, like the hand. */
export function handAt(ev, e) { const r = e.getBoundingClientRect(), z = +$('#win').style.zoom || 1, k = r.width / (e.clientWidth || 1), of = Math.abs(k - z) < Math.abs(k - 1) ? z : 1; return [(ev.clientX * of / z - r.left) / of, (ev.clientY * of / z - r.top) / of]; }

/** Everything the host knows, see program.rs. */
export let M = { games: [], open: null, says: [0, ''], shop: { bad: [], program: {} }, guests: { all: [], now: null }, feedback: { pictures: [] }, notes: { all: [], quiet: true } };
/** `open.seats`: what runs of the open game, one for each of its plugins. In `open` itself stands what the one says that is looked at: the pages
    of a plugin know nothing of the others. */
export const know = m => { M = m; if (m.open) { m.open.seats = m.open.plugins.filter(Boolean); for (const s of m.open.seats) for (const p of s.panels) p.in = s.id; look(); } };
export function look(id = S.plugin) {
  const o = M.open; if (!o) return; S.plugin = id;
  const s = o.seats.find(s => s.id === id) || o.seats.find(s => s.parts.some(p => p.choice || p.map)) || o.seats[0];
  Object.assign(o, { id: s?.id, plugins: s?.parts || [], pictures: s?.pictures || {}, maps: s?.maps, fetch: s?.fetch || [], here: s?.here, people: s?.people });
}
/** What only the window knows: the page, the game it is about, and how large it is in the units of the design. `of`: whose pages lie beside this one,
    those of 设置 or those of a plugin; `kit`: whether that one can be begun at once. */
export const S = { view: '', game: '', plugin: '', W: 1180, H: 760, tall: false, cut: [0, 0], of: 'set', from: '', kit: false, sure: null, note: '' };

export const game = (id = S.game) => M.games.find(g => g.id === id);
/** How much of the map is there, from 0 to 1, by what the list says it takes. Where that says nothing nobody knows: the files are not all known before most have come. */
export const come = f => { const all = game()?.map?.size; return all ? Math.min(.99, (f.got || 0) / all) : undefined; };
export const open = () => M.open?.game === S.game ? M.open : null;
export const seats = () => open()?.seats || [];

/** A long name in two: the part that players say, and the rest. */
export function called(name) {
  const [first, ...more] = name.split(/[：:]/), last = more.pop()?.trim();
  if (!last) return ['', name];
  return last.length > 2 ? [first, last] : [last, first];
}

/* ---- colours ---- */
const COLOR = /^#[0-9a-f]{6,8}$/i;
/** A colour as Oklch has it, and back as `red green blue`. Browsers on older phones cannot reckon with colours. */
function lch(hex) {
  const [r, g, b] = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255).map(v => v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4);
  const [l, m, s] = [.4122214708 * r + .5363325363 * g + .0514459929 * b, .2119034982 * r + .6806995451 * g + .1073969566 * b, .0883024619 * r + .2817188376 * g + .6299787005 * b].map(Math.cbrt);
  const A = 1.9779984951 * l - 2.428592205 * m + .4505937099 * s, B = .0259040371 * l + .7827717662 * m - .808675766 * s;
  return [.2104542553 * l + .793617785 * m - .0040720468 * s, Math.hypot(A, B), Math.atan2(B, A)];
}
export function rgb(L, C, H) {
  const a = C * Math.cos(H), b = C * Math.sin(H), [l, m, s] = [L + .3963377774 * a + .2158037573 * b, L - .1055613458 * a - .0638541728 * b, L - .0894841775 * a - 1.291485548 * b].map(v => v ** 3);
  return [4.0767416621 * l - 3.3077115913 * m + .2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - .3413193965 * s, -.0041960863 * l - .7034186147 * m + 1.707614701 * s].map(v => Math.round(255 * Math.min(1, Math.max(0, v <= .0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - .055)))).join(' ');
}
const hue = id => [...id].reduce((a, c) => a * 31 + c.charCodeAt() >>> 0, 7) % 360 / 57.3;
/** Those of a light page: the ground and its shade, the ink, the colour of the game, the side of a thick white thing, the ground of what is drawn, and that of the main action. `c`, `h`: how
    much colour the game has and which, `k`, `t`: the same of its accent. Yellow and orange have to be lighter than others to look like themselves. */
function light(c, h, k, t) {
  const warm = x => (x + 6.283) % 6.283 > .7 && (x + 6.283) % 6.283 < 2.1, of = Math.max(.05, Math.min(.1, c)), go = !warm(t) ? [.79, .125] : t > 1.35 ? [.885, .16] : [.84, Math.max(.13, Math.min(.16, k * 1.2))];
  return `--pa:${rgb(.972, .008, h)};--pb:${rgb(.915, .024, h)};--in:${rgb(.26, .055, h)};--mid:${rgb(warm(h) ? .72 : .62, of, h)};--side:${rgb(warm(h) ? .85 : .79, of * .62, h)};--land:${rgb(warm(h) ? .8 : .7, of, h)};--go:rgb(${rgb(...go, t)})`;
}
/** The colours of a game. Those of the sheet come from the one colour that the list has of it, so that they stay when its plugin comes; the accent
    and the dark grounds are the plugin's, if it has them. What each is for stands at the top of style.css. */
export function dress(id) {
  if (!id) return `--a:#ffb066;--deep:23 26 61;--lift:53 58 116;--sink:14 16 41;${light(.09, 4.8, .15, 1.05)}`;
  const g = game(id), f = g?.face, of = g?.color, [, c, h] = COLOR.test(of) ? lch(of) : [0, .1, hue(id)];
  const [l, k, t] = COLOR.test(f?.shade) ? lch(f.shade) : [.2, Math.min(c, .05), h], a = COLOR.test(f?.accent) ? f.accent : `rgb(${rgb(.87, Math.max(.09, Math.min(c, .13)), h)})`;
  const deep = d => rgb(Math.min(.3, Math.max(.17, l)) + d, k, t);
  return `--a:${a};--deep:${deep(0)};--lift:${deep(.13)};--sink:${deep(-.05)};${light(c, h, ...COLOR.test(f?.accent) ? lch(f.accent).slice(1) : [c, h])}`;
}
/** The letters of its great title: its own, or ours. */
export function letters(id) {
  const all = (game(id)?.face?.title || []).map(t => t.replace(/["'\\;{}<>]/g, '')), serif = all.some(t => /serif|song|sun/i.test(t));
  return `font-family:${[...all.map(t => `'${t}'`), "'Noto Sans SC'", "'Microsoft YaHei UI'", serif ? 'serif' : 'sans-serif'].join(',')}`;
}

/* ---- pictures of games ---- */
const shapes = new Map();
let shaped = () => {};
export const onshape = f => { shaped = f; };
/** Its file, how wide it is for its height, and what of it stays in sight, in shares. */
export function art(id) {
  const g = game(id), file = g?.picture;
  if (!file) return null;
  if (!shapes.has(file)) {
    shapes.set(file, 0);
    const i = new Image(); i.onload = () => { shapes.set(file, i.naturalWidth / i.naturalHeight); shaped(); }; i.src = `shelf/${encodeURI(file)}`;
  }
  const eye = file === g.art && /^(\d+)% (\d+)%$/.exec(g.eye), [x, y] = eye ? [eye[1] / 100, eye[2] / 100] : [.5, .3];
  return { file, url: `url("shelf/${encodeURI(file)}")`, wide: shapes.get(file) || 16 / 9, x, y };
}

/* ---- signs ---- */
export const sign = (d, size = 22, w = 2) => `<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round">${d}</svg>`;
export const I = {
  // Where it goes on, back or open: the arrow that stands for him on the map.
  back: '<path fill="currentColor" stroke-width="2" d="M3.500 12L19.500 4L15 12L19.500 20z"/>', x: '<path d="M5 5l14 14M19 5L5 19"/>', min: '<path d="M5 12h14"/>', plus: '<path d="M12 4v16M4 12h16"/>', down: '<path d="M12 4v14M6 12l6 6 6-6"/>',
  heart: '<path d="M12 20.200C6 15.800 3.500 12.600 3.500 9.200A4.400 4.400 0 0 1 12 7.300A4.400 4.400 0 0 1 20.500 9.200C20.500 12.600 18 15.800 12 20.200z"/>',
  open: '<path fill="currentColor" stroke-width="2" d="M12 20L4 5L12 9.400L20 5z"/>', bin: '<path d="M4.500 7h15M9.500 7V4h5v3M6.500 7l1 13.500h9l1-13.500M10.500 11v5.500M13.500 11v5.500"/>',
  pen: '<path d="M4 20l1.200-4.800L16.500 4l3.500 3.500L8.800 18.800zM13.500 7l3.500 3.500"/>',
  again: '<path d="M20 12a8 8 0 1 1-2.500-5.800M20 3v5h-5"/>', fetch: '<path d="M12 4v11M7 10.500l5 5 5-5M5.500 20h13"/>', stop: '<rect x="6.500" y="6.500" width="11" height="11" rx="2" fill="currentColor"/>',
  tick: '<path d="M4 12.500l5.500 5.500L20 6.500"/>', find: '<circle cx="10.500" cy="10.500" r="6.500"/><path d="M15.500 15.500L21 21"/>',
  land: '<path d="M3 6l6-2.500 6 2.500 6-2.500v14.500l-6 2.500-6-2.500-6 2.500zM9 3.500v14.500M15 6v14.500"/>',
  fog: '<path d="M7 14.500a4 4 0 0 1-.4-7.980 5.700 5.700 0 0 1 10.900 1.100A3.500 3.500 0 0 1 17.300 14.500zM5 18h9M17.500 18h1.500M8.500 21.300h7.500"/>',
  ask: '<circle cx="12" cy="12" r="9"/><path d="M9.400 9.600a2.700 2.700 0 1 1 3.900 2.400c-.9.500-1.300 1-1.300 2M12 17.100v.1"/>', share: '<path d="M12 15.500V4M7.500 8L12 3.500 16.500 8M5 13v6.500h14V13"/>',
  take: '<path d="M12 4v11.500M7.500 11L12 15.500 16.500 11M5 13v6.500h14V13"/>', undo: '<path d="M8 5L3 10l5 5M3 10h11a5.500 5.500 0 0 1 0 11h-3"/>',
  talk: '<path d="M6.500 4.500h11a3 3 0 0 1 3 3V13a3 3 0 0 1-3 3H12l-5 4v-4h-.5a3 3 0 0 1-3-3V7.500a3 3 0 0 1 3-3zM8 10.300v.1M12 10.300v.1M16 10.300v.1"/>',
  log: '<path d="M4 12a8 8 0 1 0 2.500-5.800M4 3v5h5M12 8v4.500l3.200 2"/>', all: '<path d="M2.500 12.500L7 17l9-10M12 16.500l.5.5 9-10"/>',
  next: '<path fill="currentColor" stroke-width="2" d="M20.500 12L4.500 4L9 12L4.500 20z"/>', play: '<path d="M7.500 4.500v15L19.500 12z" fill="currentColor"/>', pause: '<path d="M8 5.500v13M16 5.500v13"/>',
  lock: '<rect x="5" y="10.500" width="14" height="10" rx="2.500"/><path d="M8 10.500V7.500a4 4 0 0 1 8 0v3"/>', unlock: '<rect x="5" y="10.500" width="14" height="10" rx="2.500"/><path d="M8 10.500V6.500a4 4 0 0 1 7.800-1.200"/>',
  talk: '<path d="M4.500 4.500h15A1.500 1.500 0 0 1 21 6v9.500a1.500 1.500 0 0 1-1.500 1.500h-7L8 20.500V17H4.500A1.500 1.500 0 0 1 3 15.500V6a1.500 1.500 0 0 1 1.500-1.500z"/><path d="M8 9.500h8M8 13h4.500"/>',
  gear: '<path d="M12 2.500l2.300 2.600 3.500-.3.600 3.400 3 1.800-1.500 3.200 1 3.300-3.300 1.200-1.200 3.200-3.400-.6L12 21.500l-1-1.200-3.400.6-1.200-3.200-3.300-1.200 1-3.300L2.600 10l3-1.800.6-3.400 3.500.3z"/><circle cx="12" cy="12" r="3.200"/>',
};
/** A round button with a picture only; its name is seen under the hand. */
export const round = (act, d, name, more = '', cls = '') => `<button class="ib ${cls}" data-act="${act}" title="${esc(name)}" aria-label="${esc(name)}" ${more}>${sign(d, 22, 2.3)}</button>`;
/** One of few sides of a page, all in sight as words: [value, word, picture, number]. What is only this or that is a coin or a switch, many are laid
    out to choose from, and a button that does something stands alone. */
/** Something new of what the page holds: it stands below the page's title. */
export const plus = (act, name, open = null) => `<button class="pls" data-act="${act}" ${open === null ? '' : `aria-expanded="${open}"`}><b>${sign(I.plus, 20, 3.4)}</b>${name}</button>`;
export const oneof = (act, l, now, cls = '', name = '') => `<span class="sgm ${cls}" role="group" ${name && `aria-label="${name}"`}>${l.map(([v, word, icon = '', n = 0]) => { const on = v === now; return `<button data-act="${act}" data-to="${v}" class="${on ? 'on' : ''}" aria-pressed="${on}"><i></i><span>${icon}${word}${n ? `<small class="num">${n}</small>` : ''}</span></button>`; }).join('')}</span>`;
/** What a plugin is for, in the words of `TAGS` in words.rs. */
export const TAGS = { collect: '收集', fight: '战斗', puzzle: '解谜', build: '养成', timer: '计时', count: '统计', tool: '工具' };
let down = false, late = null;
/** Does this once no button of the mouse is down: what is drawn anew between pressing and releasing is not pressed. */
export const settled = f => { if (down) late = f; else f(); };
addEventListener('mousedown', () => { down = true; }, true);
addEventListener('mouseup', () => { down = false; const f = late; late = null; if (f) setTimeout(f); }, true);
export const percent = d => Math.floor(d * 100);

/** Whether anything may move by itself: never behind a game. */
/** One line beside what he has just pressed, for a moment: what it does now. Without words the last one goes. */
export function tip(q, text) {
  clearTimeout(tip.timer); tip.e?.remove(); tip.e = null; const win = $('#win'), at = text && $(q, win); if (!at) return;
  const e = tip.e = document.createElement('p'), o = win.getBoundingClientRect(), r = at.getBoundingClientRect(), k = o.width / win.offsetWidth || 1; e.className = 'tip'; e.setAttribute('role', 'status'); e.textContent = text; win.append(e);
  const w = e.offsetWidth, h = e.offsetHeight, x = ((r.left + r.right) / 2 - o.left) / k - w / 2, y = (r.top - o.top) / k - h - 10;
  e.style.left = `${Math.max(12, Math.min(win.offsetWidth - w - 12, x))}px`; e.style.top = `${y < 64 ? (r.bottom - o.top) / k + 10 : y}px`; tip.timer = setTimeout(tip, 3600);
}
export const calm = matchMedia('(prefers-reduced-motion:reduce)');
export const awake = () => !calm.matches && !document.hidden && document.hasFocus();

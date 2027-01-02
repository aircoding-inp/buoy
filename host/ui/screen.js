// What the plugins of a game show over it. The window is the game's screen, and each panel lies on it where it lies in the game, to be taken and put
// where the player wants it. The pressed one keeps its light while all else steps back, and what can be chosen about it grows out of its frame.
import { $, $$, S, art, esc, game, open, phone, seats, tell } from './base.js';
import { set } from './nav.js';

let root, on = '', drag = null, look = 0, lift = 0;
/** Where the hand has left a panel, until the host has it there too. */
let fix = null;
/** Those with something to be seen: one whose picture has not come yet is nothing that could be taken. */
const panels = () => seats().flatMap(s => s.panels).filter(p => p.at.w > 8 && p.at.h > 8);
const key = p => `${p.in}/${p.plugin}/${p.id}`, part = p => seats().find(s => s.id === p.in)?.parts.find(q => q.id === p.plugin);
/** The plugins with something to choose of which no panel has been seen yet, as before the first game with them. */
const unseen = () => seats().flatMap(s => s.parts.filter(q => q.settings?.length && !panels().some(p => p.in === s.id && p.plugin === q.id)).map(q => ({ in: s.id, plugin: q.id, id: '', name: q.name, bare: true })));
const chosen = (of = on) => [...panels(), ...unseen()].find(p => key(p) === of) || null;
const zoom = () => +$('#win').style.zoom || 1, clamp = (v, a, b) => Math.max(a, Math.min(b, v));
/** A phone that is held as it is while playing: the page is far smaller on it than on a PC. */
const lying = () => phone && !S.tall;
/** How much larger than on a PC all has to be that is read and touched there. */
export const near = () => lying() ? Math.max(1, .97 / zoom()) : 1;
/** Tells a page's style of it, see `.low` in screen.css. */
export const low = e => { e.classList.toggle('low', lying()); e.style.setProperty('--u', near().toFixed(3)); };

/* ---- where what lies ---- */
/** How far below the edge of the window the game's screen begins: above it is the heading. */
const TOP = 76, EDGE = 9;
/** The game's screen in the window: as wide as it on a PC, on a phone held upright as high and looked at piece by piece. `u`: how much larger all that is touched has to be. */
function stage() {
  const l = panels(), p = l[0]?.at, wide = p ? p.wide / p.high : 16 / 9, u = near(), y = lying() ? 50 * u : TOP, room = S.H - y;
  // Upright no panel is wider than the window.
  if (S.tall) { const h = Math.min(room, (S.W - 32) / Math.max(.01, ...l.map(p => p.at.w / p.at.high))), w = h * wide; return { x: Math.max(0, (S.W - w) / 2), y, w, h, u }; }
  const w = Math.min(S.W, room * wide), h = w / wide;
  return { x: (S.W - w) / 2, y: y + (room - h) / 2, w, h, u };
}
/** One that is not with the game may lie far beside the game's screen: here it is at the edge nearest to it. */
const within = p => p.screen ? { ...p.at, x: clamp(p.at.x, 0, Math.max(0, p.at.wide - p.at.w)), y: clamp(p.at.y, 0, Math.max(0, p.at.high - p.at.h)) } : p.at;
/** Where a panel lies on it, and the length that its own numbers are told in, see picture::unit. */
const spot = (p, s) => { const a = within(p), k = s.w / a.wide; return { x: a.x * k, y: a.y * k, w: a.w * k, h: a.h * k }; }, unit = p => Math.min(p.at.high, p.at.wide * 9 / 16);
/** What of the game's screen is in the window, as [left, top, right, bottom]. */
const sight = s => [look - s.x + EDGE, -12, look - s.x + S.W - EDGE, S.H - s.y - EDGE];

/** The outline of a right-angled figure with round corners, also those that point inwards: `[x, y, radius]` for each. */
const outline = l => l.map(([x, y, r], i) => {
  const a = l[(i + l.length - 1) % l.length], b = l[(i + 1) % l.length], la = Math.hypot(a[0] - x, a[1] - y), lb = Math.hypot(b[0] - x, b[1] - y), q = Math.min(r, la / 2, lb / 2);
  const s = [x + (a[0] - x) / la * q, y + (a[1] - y) / la * q], e = [x + (b[0] - x) / lb * q, y + (b[1] - y) / lb * q], turn = (x - a[0]) * (b[1] - y) - (y - a[1]) * (b[0] - x) > 0;
  return `${i ? 'L' : 'M'}${s}A${q} ${q} 0 0 ${turn ? 1 : 0} ${e}`;
}).join('') + 'z';
/** The figure of `a` and of `b`, which stands at its side `at`: reckoned as if it stood below, then laid where it is. */
function joined(a, b, at, [ra, rb, rc]) {
  const flat = 'lr'.includes(at), back = 'al'.includes(at), to = r => { const [x0, y0, x1, y1] = flat ? [r[1], r[0], r[3], r[2]] : r; return back ? [x0, -y1, x1, -y0] : [x0, y0, x1, y1]; };
  const A = to(a), B = to(b), l = [[A[0], A[1], ra], [A[2], A[1], ra]];
  if (B[2] - A[2] > 1) l.push([A[2], A[3], rc], [B[2], A[3], rb]); else if (A[2] - B[2] > 1) l.push([A[2], A[3], ra], [B[2], A[3], rc]);
  l.push([B[2], B[3], rb], [B[0], B[3], rb]);
  if (A[0] - B[0] > 1) l.push([B[0], A[3], rb], [A[0], A[3], rc]); else if (B[0] - A[0] > 1) l.push([B[0], A[3], rc], [A[0], A[3], ra]);
  return l.map(([x, y, r]) => { if (back) y = -y; return flat ? [y, x, r] : [x, y, r]; });
}
const rgba = (name, a) => `rgba(${$('#win').style.getPropertyValue(name).trim().split(' ').join(',')},${a})`;
/** Such a figure as white paper with its shadow, painted once: it only moves then. `hole`: where the game is seen through it. */
function paper(c, a, b, at, round, hole) {
  const l = joined(a, b, at, round), PAD = 60, x0 = Math.min(a[0], b[0]) - PAD, y0 = Math.min(a[1], b[1]) - PAD, w = Math.max(a[2], b[2]) + PAD - x0, h = Math.max(a[3], b[3]) + PAD - y0, k = zoom() * devicePixelRatio;
  const was = `${l} ${hole} ${k} ${rgba('--deep', 1)}`; c.style.left = `${x0}px`; c.style.top = `${y0}px`; if (c.was === was) return [x0, y0]; c.was = was;
  c.width = Math.ceil(w * k); c.height = Math.ceil(h * k); c.style.width = `${c.width / k}px`; c.style.height = `${c.height / k}px`;
  const g = c.getContext('2d'), [x, y, r, d, q] = hole || [], figure = new Path2D(outline(l) + (hole ? outline([[x, y, q], [r, y, q], [r, d, q], [x, d, q]]) : ''));
  g.setTransform(k, 0, 0, k, -x0 * k, -y0 * k); g.fillStyle = '#fff';
  for (const [blur, down, dark] of [[38, 12, .42], [4, 1, .35]]) { g.shadowColor = rgba('--deep', dark); g.shadowBlur = blur * k; g.shadowOffsetY = down * k; g.fill(figure, 'evenodd'); }
  return [x0, y0];
}

/* ---- the game's screen ---- */
let shown = null;
/** What was last seen of the game, or its art. `lies`: where it lies on the game's screen, all of which it covers. */
function picture(s) {
  const g = game(), file = g?.seen || g?.picture || g?.art, a = art(S.game), [fx, fy] = file === g?.seen ? [.5, .5] : file === a?.file ? [a.x, a.y] : [.5, .3];
  if (!shown || shown.file !== file) {
    const i = file ? new Image() : null; shown = { file, i }; if (i) { i.onload = () => { if (shown.i === i && root.isConnected) update(); }; i.src = `shelf/${encodeURI(file)}`; }
  }
  const i = shown.i, w = i?.naturalWidth, h = i?.naturalHeight; if (!w) return null;
  const k = Math.max(s.w / w, s.h / h); return { i, url: `url("shelf/${encodeURI(file)}")`, k, w: w * k, h: h * k, x: (s.w - w * k) * fx, y: (s.h - h * k) * fy };
}
const bright = c => [.2126, .7152, .0722].reduce((a, k, i) => a + k * ((c[i] / 255) <= .04045 ? c[i] / 255 / 12.92 : ((c[i] / 255 + .055) / 1.055) ** 2.4), 0);
/** What lies around and behind it, painted once: the same picture without its light, which stays when the sharp one goes, and above it its own sky under the heading. */
function ground(s) {
  const p = picture(s), k = Math.min(1, zoom() * devicePixelRatio * .5), l = Math.min(0, -s.x - S.cut[0]), r = Math.max(s.w, S.W - s.x + S.cut[1]), [far, sharp, sky] = ['.blr', '.shp', '.hdn'].map(q => $(q, root));
  const was = [p?.url, l, r, s.w, s.h, s.x, s.y, S.H, k, rgba('--pa', 1)].join(); if (ground.was === was && ground.of === far) return p; [ground.was, ground.of] = [was, far];
  sharp.style.cssText = `width:${s.w}px;height:${s.h}px;background:${p ? `${p.url} ${p.x}px ${p.y}px/${p.w}px ${p.h}px no-repeat` : 'linear-gradient(170deg,rgb(var(--land)),rgb(var(--mid)))'}`;
  const sized = (e, h) => { e.width = Math.ceil((r - l) * k); e.height = Math.ceil(h * k); const g = e.getContext('2d'); g.setTransform(k, 0, 0, k, -l * k, s.y * k); return g; };
  const place = (e, h) => { const g = sized(e, h); e.style.cssText = `left:${l}px;top:${-s.y}px;width:${r - l}px;height:${h}px`; return g; };
  // As it is seen here, small; beyond its edges it goes on as in a mirror.
  const m = document.createElement('canvas'); m.width = Math.ceil(s.w * k); m.height = Math.ceil(s.h * k); const n = m.getContext('2d'); n.imageSmoothingQuality = 'high'; n.scale(k, k);
  if (p) n.drawImage(p.i, p.x, p.y, p.w, p.h); else { const g = n.createLinearGradient(0, 0, s.w * .2, s.h); g.addColorStop(0, rgba('--land', 1)); g.addColorStop(1, rgba('--mid', 1)); n.fillStyle = g; n.fillRect(0, 0, s.w, s.h); }
  const wall = document.createElement('canvas'), M = 60, v = (wall.width = Math.ceil((r - l + 2 * M) * k), wall.height = Math.ceil((S.H + 2 * M) * k), wall.getContext('2d')); v.setTransform(k, 0, 0, k, (M - l) * k, (M + s.y) * k);
  for (const i of [-1, 1, 0]) for (const j of [-1, 1, 0]) { v.save(); v.translate(i ? i > 0 ? 2 * s.w - 1 : 1 : 0, j ? j > 0 ? 2 * s.h - 1 : 1 : 0); v.scale(i ? -1 : 1, j ? -1 : 1); v.drawImage(m, 0, 0, s.w, s.h); v.restore(); }
  // Blurred with something around it, or its edges would be half empty.
  const all = (g, blur) => { const e = document.createElement('canvas'); e.width = wall.width; e.height = wall.height; const f = e.getContext('2d'); f.filter = `blur(${blur * k}px)`; f.drawImage(wall, 0, 0); g.drawImage(e, l - M, -s.y - M, e.width / k, e.height / k); };
  const down = (g, y0, y1, l) => { const f = g.createLinearGradient(0, y0, 0, y1); for (const [y, c] of l) f.addColorStop(clamp((y - y0) / (y1 - y0), 0, 1), c); return f; }, over = (g, f) => { g.fillStyle = f; g.fillRect(l, -s.y, r - l, S.H); };
  const soft = (g, x0, y0, x1, y1, w, foot) => { const f = g.createLinearGradient(x0, y0, x1, y1); f.addColorStop(0, foot ? '#000' : 'transparent'); if (!foot) f.addColorStop(w, '#000'); f.addColorStop(1 - w, '#000'); f.addColorStop(1, 'transparent'); return f; };
  let g = place(far, S.H + 2);
  // Beside the game's screen, where the window is wider or higher than it, the mirror is only colour.
  const [bx, by] = [r - l > s.w + 2 ? 46 : 0, S.H - s.y - s.h > 2 ? 46 : 0]; if (bx || by) { all(g, 34); const e = document.createElement('canvas'), q = sized(e, S.H + 2); all(q, 2.3); q.globalCompositeOperation = 'destination-in'; if (bx) over(q, soft(q, 0, 0, s.w, 0, bx / s.w)); if (by) over(q, soft(q, 0, -s.y, 0, s.h, by / (s.h + s.y), true)); g.save(); g.setTransform(1, 0, 0, 1, 0, 0); g.drawImage(e, 0, 0); g.restore(); } else all(g, 2.3);
  sharp.style.webkitMaskImage = sharp.style.maskImage = bx ? `linear-gradient(90deg,transparent,#000 ${bx}px,#000 calc(100% - ${bx}px),transparent)` : by ? `linear-gradient(0deg,transparent,#000 ${by}px)` : '';
  // Paler, but what is dark stays dark: a veil alone would make night grey.
  g.globalCompositeOperation = 'soft-light'; over(g, rgba('--pa', .8)); g.globalCompositeOperation = 'source-over'; over(g, down(g, -s.y, S.H - s.y, [[-s.y, rgba('--pa', .2)], [S.H - s.y, rgba('--pa', .1)]]));
  // The sky: five colours of its upper edge, each as light as it can be, then as pale as the ink on it needs.
  const t = document.createElement('canvas'); t.width = 5; t.height = 1; const five = t.getContext('2d'); five.imageSmoothingQuality = 'high'; five.drawImage(m, 0, 0, m.width, Math.max(1, m.height / 14), 0, 0, 5, 1);
  const row = five.getImageData(0, 0, 5, 1), px = row.data; for (let i = 0; i < 20; i += 4) { const by = Math.min(3, 240 / Math.max(1, px[i], px[i + 1], px[i + 2])); for (let j = i; j < i + 3; j++) px[j] *= by; } five.putImageData(row, 0, 0);
  const pale = rgba('--pa', 1).match(/\d+/g).slice(0, 3).map(Number); let a = .5; while (a < .95 && [0, 1, 2, 3, 4].some(i => bright(pale.map((v, j) => v * a + px[i * 4 + j] * (1 - a))) < .5)) a += .04;
  const h = s.y + 74, fade = (g, l) => { g.globalCompositeOperation = 'destination-in'; over(g, down(g, -s.y, h - s.y, l.map(([y, a]) => [y, `rgba(0,0,0,${a})`]))); g.globalCompositeOperation = 'source-over'; };
  g = place(sky, h); all(g, 18); fade(g, [[-2, 1], [15, .67], [32, .27], [50, 0]]);
  const e = document.createElement('canvas'), q = sized(e, h); q.drawImage(t, l, -s.y, r - l, h); over(q, down(q, -s.y, h - s.y, [[-s.y, rgba('--pa', Math.min(1, a + .06))], [h - s.y, rgba('--pa', a - .24)]])); fade(q, [[-42, 1], [-17, .93], [4, .67], [32, .27], [53, .07], [72, 0]]);
  g.setTransform(1, 0, 0, 1, 0, 0); g.drawImage(e, 0, 0);
  return p;
}

/* ---- what can be chosen ---- */
/** What a switch does stands on its knob: a lock, a pin, or a tick. */
const KNOB = {
  tick: '<path d="M5 12.500l4.800 4.800L19 7.500" fill="none" stroke-width="4"/>',
  lock: '<path d="M8 11V8a4 4 0 0 1 8 0" fill="none" stroke-width="2.600"/><path class="shut" d="M16 8v3" stroke-width="2.600"/><rect x="5" y="10.500" width="14" height="10" rx="2.200" stroke="none"/>',
  pin: '<path d="M8 3.500h8l-1 6.500 3 3.500v1.500H6v-1.500l3-3.500z" stroke-width="1.500"/><path d="M12 15v6" stroke-width="2.600"/>',
}, knob = k => `<svg viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round">${KNOB[k]}</svg>`;
/** How wide the name of a switch is, in letters: a long one stands in two lines alike. */
const ems = name => { const n = [...name].length; return n > 7 ? Math.ceil(n / 2) : n; };
/** What one is chosen from, on paper that holds ROW letters beside each other, also where that is narrowest (`.brs .wrp`): in one row, alike if that holds them, else in columns that are all full. Only many that nothing divides leave a gap, or they would be a long list. */
const ROW = 22.5, em = t => [...t].reduce((n, c) => n + (c < '\u2000' ? .58 : 1), 1.24), columns = l => { const all = l.map(c => em(c[1])), most = Math.max(1, Math.floor(ROW / Math.max(...all))); if (l.length <= most) return l.length; if (all.reduce((a, b) => a + b) < ROW) return 0; for (let n = most; n > 1; n--) if (l.length % n === 0) return n; return l.length < 5 ? 1 : most; };
const toggle = (at, name, k, line) => `<button class="swt" role="switch" ${at} ${line ? `title="${esc(line)}"` : ''}><i>${knob(k)}</i><span style="max-width:${ems(name)}em">${esc(name)}</span></button>`;
/** Which settings belong to it: what is called as it is, and what of its plugin belongs to none. */
function settings(p) {
  const q = part(p); if (!q?.settings) return [];
  // What belongs to a panel that has not been seen yet stands with the first one.
  const its = panels().filter(o => o.in === p.in && o.plugin === q.id), first = !its.length || its[0] === p, seen = id => its.some(o => o.id === id);
  return q.settings.filter(s => s.panel ? s.panel === p.id || first && !seen(s.panel) : first);
}
const at = (p, s) => `data-act="set" data-in="${esc(p.in)}" data-plugin="${esc(p.plugin)}" data-id="${esc(s.id)}"`, yes = (p, s) => toggle(at(p, s), s.name, KNOB[s.id] ? s.id : 'tick', s.line);
/** With the game, or not: a coin that a press turns, with a window on one side and a screen on the other. `say` tells which side is up. */
const SIDES = ['<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M3 9.500h18"/>', '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20.500h8M12 16v4.500"/>'].map(d => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.600" stroke-linecap="round" stroke-linejoin="round">${d}</svg>`);
/** The two sides of a coin that stands for a choice of a plugin's: full, and half. */
const FACES = ['<circle cx="12" cy="12" r="7.500" fill="currentColor"/>', '<circle cx="12" cy="12" r="7.500"/><path d="M12 4.500a7.500 7.500 0 0 1 0 15z" fill="currentColor"/>'].map(d => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.600">${d}</svg>`);
/** Its name and what belongs to every panel. On a phone the game is the screen. */
const head = p => `<div class="hdr"><h2 title="${esc(p.name)}">${esc(p.name)}</h2>${p.bare ? '' : `${phone ? '' : '<button class="coin" data-act="follow" role="switch"><i></i><span></span></button>'}<button class="re" data-act="reset" hidden>恢复默认</button>${toggle('data-act="lock"', '固定位置', 'pin')}`}</div>`;
const named = (p, s, inner, beside) => s.name === p.name ? inner : beside ? `<div class="sot"><b>${esc(s.name)}</b>${inner}</div>` : `<h3>${esc(s.name)}</h3>${inner}`;
function rest(p, l) {
  const two = l.filter(s => s.yes), told = S.tall || lying() ? two.filter(s => s.line) : [];
  return (two.length ? `<div class="duo">${two.map(s => yes(p, s)).join('')}</div>${told.map(s => `<p>${esc(s.line)}</p>`).join('')}` : '') + l.filter(s => !s.yes).map(s => s.choices.length === 2
    // One of two is a coin that a press turns; only more than that is a list. What is not called as the panel is has its name before it, if
    // all of it stands in one row then, else above it.
    ? named(p, s, `<button class="coin two" ${at(p, s)} role="switch"><i></i><span></span></button>`, true) : s.choices.length
    ? named(p, s, `<div class="cho ${columns(s.choices) ? 'many' : ''}" style="--n:${columns(s.choices)}" role="radiogroup" aria-label="${esc(s.name)}">${s.choices.map(c => `<button role="radio" ${at(p, s)} data-to="${esc(c[0])}">${esc(c[1])}</button>`).join('')}</div>`, columns(s.choices) === s.choices.length && em(s.name) + s.choices.length * Math.max(...s.choices.map(c => em(c[1]))) <= ROW)
    : `<label class="inp">${esc(s.name)}<input class="txt" data-in="${esc(p.in)}" data-plugin="${esc(p.plugin)}" data-id="${esc(s.id)}" ${s.number ? 'type="number" step="any"' : ''}></label>`).join('')
    + (p.bare || p.free ? '' : '<label class="shd">底色<input type="range" aria-label="底色" min="0" max="100"></label>');
}
/** What each of them says now: they stay the same ones, so that a knob slides and a hand on it keeps it. */
function say(box, p) {
  const l = settings(p), of = e => l.find(s => s.id === e.dataset.id), mark = (e, how, v) => { e.classList.toggle('on', v); e.setAttribute(how, v); };
  for (const e of $$('.swt', box)) mark(e, 'aria-checked', e.dataset.act === 'lock' ? !!p.locked : of(e)?.value === 'true');
  for (const e of $$('.coin.two', box)) {
    const s = of(e); if (!s) continue; const n = +(s.value === s.choices[1][0]), other = s.choices[1 - n];
    if (e.was !== n) { e.classList.remove('turn'); if (e.was !== undefined) { void e.offsetWidth; e.classList.add('turn'); } e.was = n; e.setAttribute('aria-checked', !!n); e.dataset.to = other[0]; e.title = `改成${other[1]}`; $('i', e).innerHTML = FACES[n]; $('span', e).textContent = s.choices[n][1]; }
  }
  const c = $('.coin[data-act=follow]', box), apart = !!p.screen;
  if (c && c.was !== apart) {
    // Only a press turns it, not the first sight of it.
    c.classList.remove('turn'); if (c.was !== undefined) { void c.offsetWidth; c.classList.add('turn'); } c.was = apart;
    mark(c, 'aria-checked', apart); c.title = apart ? '改成跟随游戏' : '改成不跟随游戏'; $('i', c).innerHTML = SIDES[+apart]; $('span', c).textContent = apart ? '不跟随游戏' : '跟随游戏';
  }
  for (const e of $$('.cho button', box)) { const s = of(e); mark(e, 'aria-checked', e.dataset.to === (s?.choices.find(c => c[0] === s.value) || s?.choices[0])?.[0]); }
  for (const e of $$('.txt', box)) if (e !== document.activeElement) e.value = of(e)?.value ?? '';
  const r = $('.re', box), g = $('.shd input', box); if (r) r.hidden = !p.own; if (g && !later.has(`shade ${key(p)}`)) g.value = Math.round(p.shade * 100);
}

/** The settings of the chosen one, on paper that grows out of its frame: at both sides of a low one that has only switches, or else below it, above it or beside it, wherever there is room. */
function unfold(s, pic) {
  const p = chosen(), old = $('.tray', root); lift = 0;
  if (!p || p.bare || drag) { old?.remove(); return; }
  const u = s.u, touch = S.tall || u > 1, a = spot(p, s), [vl, vt, vr, vb] = sight(s), l = settings(p), wide = q => ems(q.name) * 14.5 + 106;
  const m = EDGE * u, F = [a.x - m, a.y - m, a.x + a.w + m, a.y + a.h + m], wings = !touch && p.free && a.h < 110 && l.length > 0 && l.length < 3 && l.every(q => q.yes) && F[0] - wide(l[0]) > vl && F[2] + (l[1] ? wide(l[1]) : 0) < vr;
  const html = wings ? `<div class="wrp sill">${head(p)}</div><div class="wing left">${yes(p, l[0])}</div>${l[1] ? `<div class="wing right">${yes(p, l[1])}</div>` : ''}` : `<div class="wrp">${head(p)}${rest(p, l)}</div>`, sig = `${on} ${html}`;
  let t = old; if (t?.sig !== sig) { old?.remove(); t = document.createElement('div'); t.className = 'tray'; t.sig = sig; t.innerHTML = `<canvas></canvas>${html}`; t.setAttribute('role', 'group'); t.setAttribute('aria-label', p.name); $('.pan.on', root).after(t); }
  say(t, p); const box = $('.wrp', t), fresh = t !== old;
  let A = F, B, side;
  if (wings) {
    // The page's own pixels are not what every browser measures in; how much of the page it is, is the same in all.
    A = [F[0] - wide(l[0]), F[1], F[2] + (l[1] ? wide(l[1]) : 0), F[3]]; const w = box.getBoundingClientRect().width / root.getBoundingClientRect().width * S.W + 42, x = Math.max(A[0] + 34, Math.min(a.x + 14, a.x + a.w - 14 - w)); side = F[3] + 40 < vb ? 'b' : 'a';
    B = side === 'b' ? [x, F[3], x + w, F[3] + 34] : [x, F[1] - 34, x + w, F[1]]; box.style.cssText = `left:${x + 21}px;top:${side === 'b' ? F[3] - 8 : F[1] - 32}px`;
    for (const [e, x] of [[$('.left', t), A[0]], [$('.right', t), F[2]]]) if (e) e.style.cssText = `left:${x}px;top:${a.y}px;width:${F[0] - A[0]}px;height:${a.h}px`; if (l[1]) $('.right', t).style.width = `${A[2] - F[2]}px`;
  } else {
    const fw = F[2] - F[0], IN = 21 * u, name = $('h2', box); let w = Math.max(fw > 300 * u ? fw : 0, Math.min((touch ? 364 : 374) * u, vr - vl)); box.style.cssText = `width:${(w - 2 * IN) / u}px;transform:scale(${u})`;
    // Its name is not cut while the window has room for all that stands beside it: so much is missing for the name, and for the rest of its row.
    const row = name.parentNode, cut = name.scrollWidth - name.clientWidth + row.scrollWidth - row.clientWidth; if (cut > 0 && w < vr - vl) { w = Math.min(vr - vl, w + (cut + 1) * u); box.style.width = `${(w - 2 * IN) / u}px`; }
    const r = box.getBoundingClientRect(), h = r.height / r.width * (w - 2 * IN) + 26 * u;
    side = F[3] + h <= vb ? 'b' : F[1] - h >= vt ? 'a' : F[2] + w <= vr ? 'r' : F[0] - w >= vl ? 'l' : 'b';
    // Along the edge that is nearer to that of the window, so that it reaches towards the middle.
    const mid = (F[0] + F[2]) / 2 - (vl + vr) / 2, near = Math.abs(mid) < 60 ? (F[0] + F[2] - w) / 2 : mid > 0 ? F[2] - w : F[0], x = clamp(near, vl, Math.max(vl, vr - w)), y = clamp(F[1], vt, Math.max(vt, vb - h));
    B = side === 'b' ? [x, F[3], x + w, F[3] + h] : side === 'a' ? [x, F[1] - h, x + w, F[1]] : side === 'r' ? [F[2], y, F[2] + w, y + h] : [F[0] - w, y, F[0], y + h];
    // As good as in line is in line.
    for (const i of 'ab'.includes(side) ? [0, 2] : [1, 3]) if (Math.abs(B[i] - F[i]) < 20 * u) B[i] = F[i];
    box.style.left = `${(B[0] + B[2] - w) / 2 + IN}px`; box.style.top = `${side === 'b' ? F[3] + 3 * u : side === 'a' ? B[1] + 17 * u : (B[1] + B[3] - h) / 2 + 15 * u}px`;
    lift = Math.max(0, B[3] - vb);
  }
  const hole = p.free ? 13 : 5, [x0, y0] = paper($('canvas', t), A, B, side, [wings ? 32 : hole + m, wings ? 21 : 27 * u, 15 * u]);
  // On which sides of the panel the paper has something under the corner across from it.
  t.dataset.at = side; t.wide = [F[0] - B[0] > 1, B[2] - F[2] > 1];
  if (fresh) {
    // It begins as the thin frame, wherever that lies in it.
    const f = 4 * u, w = Math.max(A[2], B[2]) - Math.min(A[0], B[0]), h = Math.max(A[3], B[3]) - Math.min(A[1], B[1]), kx = (a.w + 2 * f) / w, ky = (a.h + 2 * f) / h;
    $('canvas', t).style.setProperty('--from', `translate(${a.x - f - x0 - kx * (Math.min(A[0], B[0]) - x0)}px,${a.y - f - y0 - ky * (Math.min(A[1], B[1]) - y0)}px) scale(${kx},${ky})`);
    box.style.setProperty('--by', side === 'b' ? '-10px' : side === 'a' ? '10px' : '0px');
  }
  const shade = $('.shd input', t); if (shade) shade.style.setProperty('--by', `linear-gradient(90deg,rgba(0,0,0,0),${game()?.face?.ground?.slice(0, 7) || 'rgb(var(--sink))'})${pic ? `,${pic.url} ${pic.x - a.x}px ${pic.y - a.y - a.h / 2}px/${pic.w}px ${pic.h}px` : ',rgb(var(--land))'}`);
}
/** The grip lies between the panel and its settings, or on the other corner where a word of them would be below it, as it always would be below one for a finger; at the edge of the window it is on the side of the middle, and never on the heading. */
function grip(s, p = chosen()) {
  const e = $('.siz', root); e.hidden = !p || p.bare || !!p.locked; if (e.hidden) return;
  const a = spot(p, s), [vl, , vr, vb] = sight(s), x = a.x + a.w > vr && a.x > vl ? 0 : 1, t = $('.tray', root), above = t?.dataset.at === 'a', touch = S.tall || s.u > 1, off = (touch || !!t?.wide[x]) && (!above || a.y + a.h + 14 * s.u < vb), [cx, cy] = e.corner = drag?.corner || [x, above === off ? 1 : 0];
  // One for a finger is as large as many a panel, so it stands further out.
  const out = (touch ? 14 : 4) * s.u; e.style.left = `${clamp(a.x + (cx ? a.w + out : -out), vl - EDGE + 20 * s.u, vr + EDGE - 20 * s.u)}px`; e.style.top = `${cy ? a.y + a.h + out : Math.max(a.y - out, 8 * s.u)}px`; e.style.transform = `scale(${s.u})`; e.toggleAttribute('data-turn', cx !== cy); if (e !== document.activeElement) e.value = Math.round(p.size * 100);
}

/* ---- the page ---- */
export function begin() { on = ''; }
export function draw(r) {
  root = r; low(r); draw.of = S.game; drag = fix = null; look = NaN; tell({ do: 'panels', on: true });
  root.innerHTML = `<div class="gme"><canvas class="blr"></canvas><div class="shp"></div><canvas class="hdn"></canvas><input class="siz" type="range" min="60" max="200" title="大小" aria-label="大小" hidden></div><div class="brs"></div>${set('screen')}`;
  root.onpointerdown = down; root.onpointermove = move; root.onpointerup = root.onpointercancel = up;
  // Beside all of them: nothing is chosen any more.
  root.onclick = e => { if (on && !e.target.closest('.pan,.tray,.siz,.nav,.brs')) shut(); };
  update();
}
export function gone() { tell({ do: 'panels', on: false }); }
export function update() {
  if (draw.of !== S.game) { begin(); return draw(root); }
  if (drag?.far) return;
  const s = stage(), l = panels(), b = unseen(), world = $('.gme', root), hand = document.activeElement?.closest('.tray') && $('.pan.on', root); if (on && !chosen() || !on && !l.length && b.length) on = l.length || !b.length ? '' : key(b[0]);
  settle(); const pic = ground(s);
  world.style.left = `${s.x}px`; world.style.top = `${s.y}px`; root.classList.toggle('some', l.some(p => key(p) === on)); root.classList.toggle('thumb', S.tall || s.u > 1);
  // Upright what is chosen comes into sight.
  const most = Math.max(0, s.w - S.W), p = chosen(), about = p && !p.bare ? p : null, seen = about && `${on} ${about.x} ${about.y} ${about.size}`, to = (about || l[0]) && spot(about || l[0], s);
  if (isNaN(look)) look = to ? to.x + to.w / 2 - S.W / 2 : most / 2; else if (seen && seen !== update.seen && (to.x < look + EDGE || to.x + to.w > look + S.W - EDGE)) look = to.x + to.w / 2 - S.W / 2; update.seen = seen; look = clamp(look, 0, most);
  for (const e of $$('.pan', world)) if (!l.some(p => key(p) === e.dataset.key)) e.remove();
  for (const p of l) panel(p, s, pic, world);
  unfold(s, pic); grip(s); world.style.transform = `translate(${-look}px,${-lift}px)`; loose(b, s);
  // What had the focus may be gone: then the panel itself has it.
  if (hand && !document.activeElement?.offsetParent) hand.focus();
}
/** One panel as it is over the game, in a thin frame with its name on a flap. */
function panel(p, s, pic, world) {
  const id = key(p), a = spot(p, s), u = s.u; let e = $$('.pan', world).find(e => e.dataset.key === id);
  if (!e) { e = document.createElement('div'); Object.assign(e.dataset, { key: id, act: 'pick' }); e.tabIndex = 0; e.setAttribute('role', 'button'); e.innerHTML = `<canvas></canvas><div class="nr"><i></i></div><img decoding="sync" alt=""><b class="flp"></b>`; $('.siz', world).before(e); }
  e.className = `pan ${id === on ? 'on' : ''} ${p.locked ? 'fast' : ''} ${p.free ? 'free' : ''}`; e.setAttribute('aria-label', p.name); e.setAttribute('aria-pressed', id === on);
  e.style.cssText = `left:${a.x}px;top:${a.y}px;width:${a.w}px;height:${a.h}px`;
  const img = $('img', e), src = `shelf/${p.image}`; if (img.getAttribute('src') !== src) img.setAttribute('src', src);
  $('.nr i', e).style.cssText = !pic ? '' : `background:${pic.url} 0 0/100% 100%;left:${pic.x - a.x}px;top:${pic.y - a.y}px;width:${pic.w}px;height:${pic.h}px`;
  const b = $('.flp', e), name = `${p.locked ? knob('pin') : ''}<span>${esc(p.name)}</span>`; if (b.was !== name) b.innerHTML = b.was = name;
  const f = 4 * u, h = 26 * u, [vl, , vr, vb] = sight(s); b.style.transform = `scale(${u})`; const w = b.getBoundingClientRect().width / root.getBoundingClientRect().width * S.W, F = [-f, -f, a.w + f, a.h + f], up = a.y + F[3] + h > vb;
  // It hangs where it can be seen, also of a panel that the edge of a phone cuts.
  const x = Math.min(a.w < w + 40 * u ? (a.w - w) / 2 : a.x + 20 * u < vl ? a.w - w - 20 * u : 20 * u, a.x < vr ? Math.max(vr - a.x - w, -w / 2) : Infinity);
  b.style.left = `${x}px`; b.style.top = `${up ? F[1] - h + 2 * u : F[3] - 2 * u}px`; const q = p.free ? 13 : 5;
  paper($('canvas', e), F, up ? [x, F[1] - h, x + w, F[1]] : [x, F[3], x + w, F[3] + h], up ? 'a' : 'b', [q + f, 11 * u, 8 * u], [0, 0, a.w, a.h, q]);
}
/** What has no panel yet: its name at the foot of the window, and what can be chosen, if it is the chosen one. */
function loose(b, s) {
  const box = $('.brs', root), html = seats().length || !open() || game()?.plugins?.some(p => p.on) ? b.map(p => key(p) === on ? `<div class="wrp" role="group" aria-label="${esc(p.name)}">${head(p)}${rest(p, settings(p))}</div>` : `<button class="br" data-act="pick" data-key="${esc(key(p))}">${esc(p.name)}</button>`).join('') : '<button class="go" data-act="deck">添加插件</button>';
  if (html !== box.was) box.innerHTML = box.was = html; box.style.transform = `scale(${s.u})`; const c = b.find(p => key(p) === on); if (c && seats().length) say($('.wrp', box), c);
}
function choose(k) { on = k; update(); }

/* ---- the hand ---- */
/** `of`: the key of another panel than the chosen one. */
const put = (o, of) => { const p = chosen(of); if (!p || p.bare) return; Object.assign(p, { own: true }, o); tell({ do: 'put', in: p.in, plugin: p.plugin, id: p.id, x: p.x, y: p.y, size: p.size, shade: p.shade, locked: !!p.locked, ...o.screen && { screen: o.screen } }); };
/** Puts it there in the game's own pixels, as far as its screen goes. One that is not with the game goes as far on the screen, also beyond the game's. */
function lay(p, x, y, o) {
  const a = p.at, [dx, dy] = p.screen ? [Math.round(x - a.x), Math.round(y - a.y)] : [clamp(x, 0, Math.max(0, a.wide - a.w)) - a.x, clamp(y, 0, Math.max(0, a.high - a.h)) - a.y]; if (!dx && !dy && !o) return;
  a.x += dx; a.y += dy; put(p.screen ? { screen: [p.screen[0] + dx, p.screen[1] + dy], ...o } : { x: p.x + dx / unit(p), y: p.y + dy / unit(p), ...o }, key(p)); fix = { key: key(p), at: a, x: p.x, y: p.y, size: p.size, screen: p.screen, tries: fix?.tries || 0 };
}
/** The host lets a panel grow from the point where it hangs, and pushes one back that would leave the screen. So what it answers may lie elsewhere than the hand has left it, and is told again. */
function settle() {
  const p = fix && chosen(fix.key), f = fix; if (!p) { fix = null; return; }
  if (p.at === f.at || ['x', 'y', 'size'].some(k => Math.abs(p[k] - f[k]) > .001) || String(p.screen) !== String(f.screen)) return;
  if (f.tries > 5 || Math.abs(p.at.w - f.at.w) > f.at.w * .03 || Math.hypot(p.at.x - f.at.x, p.at.y - f.at.y) < 1.5) { fix = null; return; }
  f.tries++; lay(p, f.at.x, f.at.y);
}
/** As large as that; the corner across from the one that is drawn, `corner`, stays. */
const grown = (p, size, [cx, cy]) => { const a = p.at, by = size / p.size; return { ...a, w: a.w * by, h: a.h * by, x: cx ? a.x : a.x + a.w * (1 - by), y: cy ? a.y : a.y + a.h * (1 - by) }; };
function resize(p, size, corner) { const a = grown(p, size, corner); p.at = a; fix = null; lay(p, a.x, a.y, { size }); }

function down(e) {
  if (e.button || !e.isPrimary || drag) return;
  const el = e.target.closest('.pan'), by = e.target.matches('.siz') ? 'size' : el && !chosen(el.dataset.key)?.locked ? 'move' : S.tall && !e.target.closest('.tray,.brs,.nav') ? 'look' : ''; if (!by) return;
  // The grip is a slider for the keys only.
  if (by === 'size') e.preventDefault();
  drag = { by, el, key: el ? el.dataset.key : on, x: e.clientX, y: e.clientY, id: e.pointerId, from: look, most: e.pointerType === 'mouse' ? 5 : by === 'size' ? 5 : 12 };
}
/** From here on it goes along with the hand. */
function begun(d) {
  d.far = true; d.s = stage(); d.z = zoom(); root.classList.add('mv'); if (d.by === 'look') return;
  on = d.key; d.p = chosen(); d.el = $$('.pan', root).find(x => x.dataset.key === on); d.a = spot(d.p, d.s); $('.tray', root)?.remove(); root.classList.remove('some'); for (const x of $$('.pan', root)) x.classList.toggle('on', x === d.el);
  const g = $('.siz', root); d.corner = g.corner; g.hidden = d.by !== 'size';
}
function move(e) {
  const d = drag; if (!d || e.pointerId !== d.id) return;
  if (!d.far) {
    if (Math.hypot(e.clientX - d.x, e.clientY - d.y) < d.most) return;
    root.setPointerCapture(d.id); d.x = e.clientX; d.y = e.clientY; begun(d);
  }
  [d.now, d.h] = [[e.clientX, e.clientY], e.timeStamp - (d.t || 0)]; d.v = d.t ? (e.clientX - d.last) / d.z / Math.max(1, d.h) : 0; d.t = e.timeStamp; d.last = e.clientX; follow();
}
function follow() {
  const d = drag, { s, a } = d, x = (d.now[0] - d.x) / d.z, y = (d.now[1] - d.y) / d.z, most = Math.max(0, s.w - S.W), world = $('.gme', root);
  if (d.by === 'look') { look = clamp(d.from - x, 0, most); world.style.transform = `translate(${-look}px,${-lift}px)`; return; }
  if (d.by === 'size') {
    // The frame stays as thin as it is, so it is painted anew at each size.
    const [cx, cy] = d.corner; d.size = clamp(d.p.size * (1 + Math.max((cx ? x : -x) / a.w, (cy ? y : -y) / a.h)), .6, 2); const q = { ...d.p, at: grown(d.p, d.size, d.corner) }; panel(q, s, null, world); grip(s, q); return;
  }
  d.dx = clamp(x + look - d.from, -a.x, s.w - a.w - a.x); d.dy = clamp(y, -a.y, s.h - a.h - a.y); d.el.style.transform = `translate(${d.dx}px,${d.dy}px)`;
  // Upright the game's screen goes on under a panel that is held to the edge of the window.
  const w = d.now[0] / d.z - S.cut[0], by = w < 40 ? (w - 40) / 5 : w > S.W - 40 ? (w - S.W + 40) / 5 : 0;
  if (by && most && !d.runs) { d.runs = true; requestAnimationFrame(() => { d.runs = false; if (drag !== d) return; look = clamp(look + by, 0, most); world.style.transform = `translate(${-look}px,${-lift}px)`; follow(); }); }
}
function up(e) {
  const d = drag; if (!d || e.pointerId !== d.id) return; drag = null; if (!d.far) return;
  root.classList.remove('mv'); const p = d.by !== 'look' && (chosen(d.key) || d.p), k = p && p.at.wide / d.s.w;
  // It runs on a little, as the hand has left it.
  if (d.by === 'look') { if (e.timeStamp - d.t < 60) look -= d.v * 160; }
  else if (d.by === 'size') { if (d.size && d.size !== p.size) resize(p, d.size, d.corner); }
  else if (d.dx || d.dy) { fix = null; const a = within(p); lay(p, a.x + d.dx * k, a.y + d.dy * k); }
  update();
}
/** The chosen one taken by a controller, which has no pointer: `by` carries it that many pixels of the window further, `drop` lets it go here, or where it was. */
export const carry = {
  take: () => { const p = chosen(); if (drag || !p || p.bare || p.locked) return false; drag = { by: 'move', key: on, x: 0, y: 0, now: [0, 0], from: look }; begun(drag); return true; },
  by: (x, y) => { const d = drag; if (!d?.now || d.id != null) return; d.now = [clamp(d.now[0] + x, -d.a.x * d.z, (d.s.w - d.a.w - d.a.x) * d.z), clamp(d.now[1] + y, -d.a.y * d.z, (d.s.h - d.a.h - d.a.y) * d.z)]; d.el.style.transform = `translate(${d.dx = d.now[0] / d.z}px,${d.dy = d.now[1] / d.z}px)`; },
  drop: stays => { const d = drag; if (!d?.far || d.id != null) return; if (!stays) d.dx = d.dy = 0; up({ pointerId: d.id }); },
};
export function key_(e) {
  const p = chosen(), by = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key]; if (!p || p.bare || !by || p.locked || e.target.matches('input')) return;
  const n = e.shiftKey ? 20 : 4; e.preventDefault(); fix = null; lay(p, p.at.x + by[0] * n, p.at.y + by[1] * n); update();
}
export { key_ as key };
/** What is chosen is put back first. Where nothing else is on the page it stays. */
export const shut = () => !!on && panels().length > 0 && (choose(''), true);
/** What he types or draws is told once he pauses, each thing by itself. */
const later = new Map(), soon = (what, ms, f) => { clearTimeout(later.get(what)); later.set(what, setTimeout(() => { later.delete(what); f(); }, ms)); };
export function input(e) {
  const t = e.target, of = on;
  if (t.matches('.shd input')) { const v = t.value / 100; soon(`shade ${of}`, 120, () => { put({ shade: v }, of); update(); }); }
  else if (t.matches('.siz')) { const p = chosen(); if (p) { resize(p, t.value / 100, t.corner); update(); } }
  else if (t.matches('.txt')) { const { in: from, plugin, id } = t.dataset, value = t.value; soon(`${from}/${plugin}/${id}`, 500, () => tell({ do: 'set', in: from, plugin, id, value })); }
}
export const DO = {
  // The arrow leads home at once; only Esc and a phone's own button first put back what is chosen.
  leave: (d, e, go) => go('home'),
  pick: d => choose(d.key),
  set: d => { const s = part(d)?.settings.find(s => s.id === d.id); if (!s) return; s.value = s.yes ? String(s.value !== 'true') : d.to; tell({ do: 'set', in: d.in, plugin: d.plugin, id: d.id, value: s.value }); update(); },
  lock: () => { const p = chosen(); if (!p) return; put({ locked: !p.locked, own: p.own }); update(); },
  // The host knows where the game is on the screen: it says where the panel is then.
  follow: () => { const p = chosen(); if (!p || p.bare) return; fix = null; tell({ do: 'follow', in: p.in, plugin: p.plugin, id: p.id, on: !!p.screen }); },
  reset: () => { const p = chosen(); if (!p) return; p.own = p.locked = false; fix = null; tell({ do: 'put', in: p.in, plugin: p.plugin, id: p.id }); update(); },
};

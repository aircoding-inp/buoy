// What is new after an update: a poster. The number of the version stands in the sky, its last figure as tall as the page, and Buoy comes flying
// out of it; what is new lies in the cloud below, and dots lead to the other versions. It is about the program, so its colours are its own and
// never those of a game. Opened by letter.js. The picture is reckoned in pixels of its draft, `f` of the design each, and painted once for a
// size and a version; after that only whole layers move.
import { $, I, M, S, awake, calm, esc, sign } from './base.js';

/** What is new in the program he has. The host tells of later ones too. */
export const notes = () => M.notes.all.filter(n => !n.later);
/** The version that is looked at, and what the picture on the page was made for. */
let now = '', drawn = '', painted = '', box = null, stick = 0;

/** One poster for each version, the newest first. What came without a version, for the plugins, belongs to the one that was out at that time,
    which is the next below it in the list. In each what is new to him comes first, then what the version itself brought. */
function posters() {
  const all = []; let wait = [];
  for (const n of M.notes.all) {
    if (!n.program) { wait.push(n); continue; }
    let p = all.find(p => p.v === n.program); if (!p) all.push(p = { v: n.program, date: n.date, later: !!n.later, notes: [] });
    p.notes.push(n, ...wait); wait = [];
  }
  if (wait.length) { if (!all.length) all.push({ v: M.shop.program.version || '', date: wait[0].date, later: false, notes: [] }); all[all.length - 1].notes.push(...wait); }
  for (const p of all) p.notes = [...p.notes.filter(n => !n.read), ...p.notes.filter(n => n.read)];
  return all.filter(p => /\d/.test(p.v));
}
/** `own`: what this version has brought, as it opens by itself; else what the next one brings, if there is one. False: there is nothing to tell. */
export function open(own) { const all = posters(), p = own && all.find(p => !p.later) || all[0]; now = p ? p.v : ''; return !!p; }
export function shut() { if (!box) return; cancelAnimationFrame(stick); stick = 0; $('#win').classList.remove('poster'); box = null; drawn = painted = ''; }

/* ---- the words ---- */
const GROUPS = [['new', '新增'], ['better', '改进'], ['fixed', '修复']];
const day = d => { const [y, m, n] = d.split('-').map(Number); return `${Date.now() - Date.parse(d) > 3e10 ? `${y}年${S.tall ? '' : '<br>'}` : ''}${m}月${n}日`; };
/** Notes from before there were groups say what a line is about in front of a colon. */
const cut = t => { const [, of, text] = /^([^：，、「 ]{1,5})：(.+)$/.exec(t) || []; return of ? { of, text } : { text: t }; };
/** What a line is about stands once for all that follow. `data-act`: a controller walks from line to line, see near(). */
const lines = l => l.map((c, i) => c.of ? `<b>${c.of === l[i - 1]?.of ? '' : esc(c.of)}</b><p data-act="line">${phrases(c.text)}</p>` : `<p class="p-all" data-act="line">${phrases(c.text)}</p>`).join('');
/** A line ends where a phrase does. One that is longer than a line may end anywhere. */
const phrases = t => (t.match(/[^，、；。]+[，、；。]*|[，、；。]+/g) || []).map(p => p.length > (S.tall ? 16 : 22) ? `<span>${esc(p)}</span>` : esc(p)).join('');
function told(n, p) {
  const l = GROUPS.filter(([k]) => n[k]?.length); if (l.length) return l.map(([k, name]) => `<section><h2>${name}</h2><div>${lines(n[k])}</div></section>`).join('');
  const name = n.program && n.title.includes(n.program) ? '' : n.title;
  return `<section class="p-word">${name ? `<h2>${esc(name)}${n.date === p.date ? '' : `<small>${day(n.date)}</small>`}</h2>` : ''}<div>${lines(n.text.map(cut))}</div></section>`;
}

/* ---- the figures: strokes in a box of w by h, so that whoever flies can pass through them ---- */
const oval = (x, y, a, b) => `M${x - a},${y}a${a},${b} 0 1,1 ${2 * a},0a${a},${b} 0 1,1 ${-2 * a},0Z`;
const FIGURE = {
  0: (w, h) => w > h * .5 ? oval(w / 2, h / 2, w / 2, h / 2) : `M0,${w / 2}a${w / 2},${w / 2} 0 0,1 ${w},0V${h - w / 2}a${w / 2},${w / 2} 0 0,1 ${-w},0Z`,
  1: (w, h) => `M0,${.2 * h}Q${.72 * w},${.13 * h} ${w},0V${h}`,
  2: (w, h) => `M${.04 * w},${.24 * h}C${.1 * w},${-.09 * h} ${.96 * w},${-.09 * h} ${.96 * w},${.28 * h}C${.96 * w},${.52 * h} ${.4 * w},${.7 * h} 0,${h}H${w}`,
  3: (w, h) => `M${.06 * w},${.13 * h}C${.24 * w},${-.05 * h} ${.95 * w},${-.07 * h} ${.95 * w},${.235 * h}C${.95 * w},${.43 * h} ${.7 * w},${.46 * h} ${.44 * w},${.46 * h}C${.72 * w},${.46 * h} ${w},${.52 * h} ${w},${.73 * h}C${w},${1.08 * h} ${.2 * w},${1.08 * h} 0,${.86 * h}`,
  4: (w, h) => `M${.46 * w},0C${.4 * w},${.26 * h} ${.2 * w},${.5 * h} 0,${.69 * h}H${w}M${.72 * w},${.36 * h}V${h}`,
  5: (w, h) => `M${.9 * w},0H${.16 * w}L${.08 * w},${.45 * h}C${.4 * w},${.3 * h} ${w},${.34 * h} ${w},${.69 * h}C${w},${1.08 * h} ${.24 * w},${1.1 * h} 0,${.88 * h}`,
  6: (w, h) => `${oval(w / 2, .66 * h, w / 2, .34 * h)}M${.78 * w},0C${.38 * w},${.1 * h} ${.02 * w},${.34 * h} 0,${.66 * h}`,
  7: (w, h) => `M0,0H${w}C${.7 * w},${.3 * h} ${.46 * w},${.62 * h} ${.4 * w},${h}`,
  8: (w, h) => `${oval(w / 2, .24 * h, .42 * w, .24 * h)}${oval(w / 2, .74 * h, w / 2, .26 * h)}`,
  9: (w, h) => `${oval(w / 2, .34 * h, w / 2, .34 * h)}M${.22 * w},${h}C${.62 * w},${.9 * h} ${.98 * w},${.66 * h} ${w},${.34 * h}`,
};
/** The last figure, in shares of the room it has: where it begins from the left and how wide it is, and there the right edge of the stroke that she comes
    around, and how high she flies. Where a figure has a ring that is its left side; the others are passed by a stroke, with her hair still behind it. */
const LAST = { 0: [0, 1, .174, .108], 1: [-.15, .43, .28, .16], 2: [0, .9, .16, .2], 3: [0, .92, .16, .2], 4: [-.02, .88, .27, .16], 5: [0, .84, .25, .03], 6: [0, 1, .174, .202], 7: [-.175, .84, .28, .24], 8: [0, 1, .174, .235], 9: [0, 1, .174, 0] };
const glyph = (c, x, y, w, h, t, deep) => c === '.' ? { x, y, w, h: w, t: 0, deep, p: new Path2D(oval(w / 2, w / 2, w / 2 - .1, w / 2 - .1)), dot: true } : { x, y, w, h, t, deep, p: new Path2D(FIGURE[c](w - t, h - t)) };
function stroke(g, o, color, dx = 0, dy = 0) {
  g.save(); g.translate(o.x + o.t / 2 + dx, o.y + o.t / 2 + dy); g.lineCap = g.lineJoin = 'round'; g.lineWidth = o.t; g.fillStyle = g.strokeStyle = color; if (o.dot) g.fill(o.p); else g.stroke(o.p); g.restore();
}
/** Another canvas like this one, to make a part of the picture on. */
function beside(g) { const c = document.createElement('canvas'); c.width = g.canvas.width; c.height = g.canvas.height; const b = c.getContext('2d'); b.setTransform(g.getTransform()); return b; }
/** Lays `b` on `g` pixel by pixel, blurred by `blur` of the picture. */
function over(g, b, blur = 0) { const k = g.getTransform().a; g.save(); g.setTransform(1, 0, 0, 1, 0, 0); if (blur) g.filter = `blur(${blur * k}px)`; g.drawImage(b.canvas, 0, 0); g.restore(); }
/** A figure as a body: its side behind it to the lower left, its front, and on that a soft shade along the lower edge. */
function body(g, o, z) {
  for (let i = o.deep; i > 0; i -= 1.5) stroke(g, o, i > o.deep - 2 ? '#5f9ff0' : '#86b8f8', -i * .8, i * .62);
  stroke(g, o, '#fff');
  const a = beside(g), b = beside(g); stroke(a, o, 'rgba(194,222,255,.95)'); a.globalCompositeOperation = 'destination-out'; stroke(a, o, '#000', 5 * z, -9 * z);
  over(b, a, 2.4 * z); b.globalCompositeOperation = 'destination-in'; stroke(b, o, '#000'); over(g, b);
}

/* ---- clouds: large and small balls in flat tints, one row behind the other ---- */
const PAPER = '#fffaf4', TINT = ['#b3d6fd', '#cfe5fe', '#e6f2ff', PAPER];
let seed = 7; const rnd = (a, b) => { seed = seed * 16807 % 2147483647; return a + (b - a) * seed / 2147483647; };
/** The points of a soft line through these. */
function curve(l) {
  const p = [l[0], ...l, l[l.length - 1]], all = [];
  for (let i = 1; i < p.length - 2; i++) for (let t = 0; t < 1; t += .004) all.push([0, 1].map(j => { const [a, b, c, d] = [p[i - 1][j], p[i][j], p[i + 1][j], p[i + 2][j]]; return .5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3); }));
  return all;
}
/** All below a line, with balls along it; `push`: how far further in this row lies. */
function row(g, line, big, tint, push, w, h) {
  const p = curve(line); let run = 1e9, i = Math.floor(rnd(0, 6)), last = p[0]; g.fillStyle = tint;
  for (const c of p) {
    run += Math.hypot(c[0] - last[0], c[1] - last[1]); last = c; const r = big * [1, .58, .84, .46, 1.14, .66][i % 6]; if (run < r * 1.12) continue;
    run = 0; i++; const k = r * rnd(.92, 1.08); g.beginPath(); g.arc(c[0] - push * .55, c[1] + push + k * .55 + (big - r) * .4, k, 0, 7); g.fill();
  }
  g.beginPath(); g.moveTo(line[0][0], h); p.forEach(([x, y], i) => { if (i % 12 === 0) g.lineTo(x - push * .55 - big * .2, y + push + big * (tint === TINT[0] ? .2 : .5)); }); g.lineTo(w, h); g.closePath(); g.fill();
}

/* ---- Buoy ---- */
const her = new Image(); her.onload = () => { painted = ''; if (box) draw(box); }; her.src = 'buoy.webp';
/** Her picture is FW by FH. All of it but the hair that streams behind her, cut along its drawn lines. */
const FW = 965, FH = 934, FRONT = new Path2D('M255,0V205L279,243L302,245C312,250 322,257 336,268C322,284 300,303 262,325C225,346 190,385 181,415C172,460 200,505 262,512L385,517V640L296,740V940H970V0Z'), SEAM = new Path2D('M302,245C312,250 322,257 336,268');

/* ---- the picture ---- */
const mix = (a, b, t) => a + (b - a) * t;
/** Where all of it lies, in pixels of the draft: 1280 by 800, on a phone 390 by 844. What the window has more in width comes between the small figures and the
    last one, what it has more in height below. `high`: how high the news are; the fewer, the lower the cloud. */
function plan(v, high) {
  const tall = S.tall, f = tall ? Math.min(S.W / 390, S.H / 844) : Math.min(S.W / 1280, S.H / 800), W = S.W / f, H = S.H / f, x = W - (tall ? 390 : 1280), y = H - (tall ? 844 : 800);
  const T = tall ? 396 : Math.max(346, Math.min(520 + y * .5, (S.H - 86 - high) / f - 34)), low = tall ? 0 : Math.min(1, (T - 346) / 174), foot = tall ? 306 : T - 6, axis = tall ? 22 : 161.5 / f, c = [...v.replace(/[^\d.]/g, '')], end = c.pop() || '0';
  // The figures grow towards the last one.
  const m = Math.max(1, c.length - 2), all = c.map((c, i) => {
    const t = Math.min(1, i / m), d = Math.max(0, (i - 1) / m), one = c === '1' ? .52 : 1, dot = c === '.';
    if (tall) return dot ? { c, w: mix(13, 16, d), h: 0, gap: 3, up: mix(1, 0, d) } : { c, w: mix(38, 54, t) * one, h: mix(60, 92, t), t: mix(11, 14, t), gap: mix(3, 2, t) };
    return dot ? { c, w: mix(34, 50, d), h: 0, gap: 14, up: mix(12, 16, d) } : { c, w: mix(108, 176, t) * one, h: mix(150, 208, t) * mix(1, 1.42, low), t: mix(28, 40, t), gap: mix(10, 14, t) };
  });
  const room = tall ? 132 : 490, wide = all.reduce((a, o) => a + o.w + o.gap, 0), u = Math.min(1, room / wide); let at = axis + x * .5 * (tall ? .4 : 1);
  const small = all.map((o, i) => { const w = o.w * u, h = (o.c === '.' ? o.w : o.h) * u, g = glyph(o.c, at, foot - h - (o.up || 0) * u, w, h, (o.t || 0) * u, (tall ? 4 + i : [10, 12, 15, 18][Math.min(i, 3)]) * u); at += w + o.gap * u; return g; });
  // On a phone the heading stands above at the left.
  const [X, Y, BW, BH, t, s] = tall ? [164 + x, 46, 216, 350, 40, .245] : [752 + x, 26, 516, 742, 90, .55], [l0, w, hold, up] = LAST[end], l = tall ? Math.max(l0, -.1) : l0;
  const last = glyph(end, X + l * BW, Y, w * BW, BH, t, tall ? 14 : 32), b = { w: s * FW, h: s * FH, x: X + (hold + l - l0) * BW - 285 * s, y: Math.min(Y + (up + (tall ? .03 : 0)) * BH, tall ? T - 30 - FH * s : 176 + 34 * (end === '8')) };
  return { f, W, H, T, x, low, tall, small, last, b, axis };
}
/** The way she has flown: where the stops are for the versions before, and the one after this. */
function way(p, before, after) {
  const { x, f, tall, b, axis } = p, e = (before.word ? 98 : 24) / f, n = before.length, k = tall ? .85 : 1, old = [], next = [];
  if (n) {
    // Without the word in front of it the way begins at the edge of the figures.
    const word = before.word, l = tall ? [[e, 352], ...before.map((v, i) => [e + (word ? 34 : 60) + i * 78, i % 2 ? 354 : 346, v]), [Math.max(170 + x * .8, e + n * 74), 352], [215 + x, 340]]
      : [[word ? axis + 88 / f : axis + 4, 60], ...before.map((v, i) => [axis + (n < 2 ? 260 : 170 + i * 130 + (n < 3 ? 40 : 0)), [48, 66, 54][i], v]), [694 + x, 96], [752 + x, 230], [800 + x, 330]];
    old.push(...l);
  }
  if (after) next.push(...tall ? [[385 + x, 262], [386 + x, 170], [366 + x, 80, after]] : [[b.x + b.w * .97, b.y + b.w * .56], [1262 + x, 300], [1240 + x, 114, after]]);
  return { old, next, k };
}
function dots(g, l, k) {
  if (!l.length) return; const stops = l.filter(p => p[2]); let run = 1e9, last = l[0]; g.fillStyle = '#fff';
  for (const p of curve(l)) { run += Math.hypot(p[0] - last[0], p[1] - last[1]); last = p; if (run < 15 * k || stops.some(s => Math.hypot(s[0] - p[0], s[1] - p[1]) < 15 * k)) continue; run = 0; g.beginPath(); g.arc(p[0], p[1], 2.7 * k, 0, 7); g.fill(); }
}
/** Paints the layers, from the back to the front: the sky with the far clouds and the way, the small figures, her hair, the last figure with her shadow, herself, the
    clouds. Only what is behind and before her moves by itself, both alike. */
function paint(p, w) {
  const { f, W, H, T, x, tall, small, last, b } = p, [cl, cr] = S.cut, r = Math.min((+$('#win').style.zoom || 1) * (devicePixelRatio || 1), Math.sqrt(9e6 / (S.W * S.H))), pic = document.createElement('div'); pic.className = 'p-pic';
  const sheet = (cls, x, y, w, h) => { const c = document.createElement('canvas'); c.className = cls; c.width = Math.ceil(w * f * r); c.height = Math.ceil(h * f * r); c.style.cssText = `left:${x * f + cl}px;top:${y * f}px;width:${c.width / r}px;height:${c.height / r}px`; pic.append(c); const g = c.getContext('2d'); g.setTransform(f * r, 0, 0, f * r, -x * f * r, -y * f * r); g.imageSmoothingQuality = 'high'; return g; };
  const L = -cl / f, R = W + cr / f, z = tall ? .6 : 1.3, move = (l, from) => { const m = l.map(([a, b]) => [a < from ? a : a + x, b]); if (L < 0) m.unshift([L - 60, m[0][1]]); if (R > W) m.push([R + 60, m[m.length - 1][1]]); return m; };
  // the sky
  seed = 7; let g = sheet('p-far', L, 0, R - L, tall ? T + 50 : H + 2); const blue = g.createLinearGradient(0, 0, 0, tall ? T + 50 : H); [[0, '#62abf9'], [.55, '#93c8fd'], [1, '#d9edff']].forEach(([a, c]) => blue.addColorStop(a, c)); g.fillStyle = blue; g.fillRect(L, 0, R - L, H);
  row(g, move(tall ? [[-30, T + 20], [130, T + 6], [230, T - 30], [320, T - 110], [380, T - 150], [430, T - 160]] : [[-60, T + 40], [500, T + 40], [640, T - 20], [760, 420], [860, 560], [1000, 660], [1120, 600], [1220, 500], [1340, 440]], tall ? 200 : 600), tall ? 44 : 80, TINT[0], 0, R + 60, H);
  dots(g, w.old, w.k); dots(g, w.next, tall ? .85 : 1.15);
  if (small.length) { const a = small[0].x - 24, e = small[small.length - 1], top = Math.min(...small.map(o => o.y)); g = sheet('p-few', a, top - 8, e.x + e.w - a + 12, Math.max(...small.map(o => o.y + o.h)) - top + 28); for (const o of small) body(g, o, z * .45); }
  // she and the last figure
  if (her.naturalWidth) g = sheet('p-her', b.x, b.y, b.w, b.h), g.drawImage(her, b.x, b.y, b.w, b.h);
  const m = last.deep + 4; g = sheet('p-big', last.x - m, last.y - 6, last.w + m + 6, last.h + m + 6); body(g, last, z);
  if (her.naturalWidth) {
    const a = beside(g), c = beside(g), q = tall ? .7 : 1.5; a.drawImage(her, b.x - 12 * q, b.y + 20 * q, b.w, b.h); a.globalCompositeOperation = 'source-in'; a.fillStyle = 'rgba(148,184,234,.5)'; a.fillRect(0, 0, W * 2, H * 2);
    over(c, a, 9 * z); c.globalCompositeOperation = 'destination-in'; stroke(c, last, '#000'); over(g, c);
    g = sheet('p-her', b.x, b.y, b.w, b.h); g.translate(b.x, b.y); g.scale(b.w / FW, b.w / FW); g.save(); g.clip(FRONT); g.drawImage(her, 0, 0, FW, FH); g.restore(); g.strokeStyle = '#f9c3a8'; g.lineWidth = 5; g.lineCap = 'round'; g.stroke(SEAM);
  }
  // the hill that the words stand on
  const side = [[726, 446], [742, 540], [790, 624], [860, 690]].map(([a, b], i) => { const o = [[716, 608], [762, 650], [812, 684], [880, 712]][i]; return [mix(a, o[0], p.low), mix(b, o[1], p.low) + Math.max(0, T - 520)]; }), over_ = Math.max(0, T - 520), top = T - (tall ? 90 : 110);
  const E = move(tall ? [[-30, T], [50, T + 4], [130, T + 8], [210, T - 4], [290, T - 14], [350, T - 32], [430, T - 46]] : [[-60, T + 6], [60, T + 2], [190, T - 8], [330, T + 4], [470, T - 6], [620, T + 4], [696, T + 44], ...side, [960, 734 + over_], [1070, 744 + over_], [1180, 716 + over_], [1330, 680 + over_]], tall ? 200 : 560), big = tall ? 34 : 60;
  g = sheet('p-near', L, top, R - L, H - top + 2); [[1, 0], [.95, 20], [.95, 42]].forEach(([a, push], i) => row(g, E, big * a, TINT[i + 1], push * (tall ? .6 : 1), R + 60, H + 9));
  return pic;
}

/* ---- the page ---- */
const stop = ([x, y, v], f, cls) => `<button class="p-stop ${cls}" data-act="poster" data-v="${esc(v)}" style="left:${(x * f).toFixed(1)}px;top:${(y * f).toFixed(1)}px"><i></i><span class="num">${esc(v)}</span></button>`;
/** Only what has changed is made anew: the host tells everything again whenever anything changes. */
export function draw(b) {
  const all = posters(), i = Math.max(0, all.findIndex(p => p.v === now)), p = all[i], next = M.shop.program; box = b; if (!p) return;
  const up = p.later && next?.new && next.done == null, most = S.tall ? Math.min(3, 1 + Math.floor(Math.max(0, S.W / Math.min(S.W / 390, S.H / 844) - 390) / 80)) : 3, before = all.slice(i + 1, i + 1 + most).map(p => p.v).reverse(), rest = all[i + 1 + most]; before.word = !!rest;
  const html = p.notes.map(n => told(n, p)).join(''), size = `${S.W} ${S.H} ${S.cut} ${$('#win').style.zoom} ${devicePixelRatio}`, is = JSON.stringify([html, p.v, p.date, up, before, rest?.v, i, all.length, size]);
  if (is === drawn && painted) return;
  const from = drawn && JSON.parse(drawn), other = !from || from[1] !== p.v, back = from ? from[6] < i : false, had = b.contains(document.activeElement), at = other ? 0 : $('.p-list', b)?.scrollTop || 0; drawn = is; painted = p.v;
  $('#win').classList.add('poster');
  let root = $('.pst', b); if (!root) { b.innerHTML = '<div class="pst" role="dialog" aria-modal="true" aria-label="更新内容"><div class="p-txt"></div></div>'; root = $('.pst', b); root.addEventListener('wheel', wheel, { passive: true }); root.addEventListener('mouseover', near); wake(); }
  const txt = $('.p-txt', root); txt.className = `p-txt${up ? ' p-up' : ''}${other && from ? ' p-new' : ''}`;
  txt.innerHTML = `<div class="nav">${up ? `<button class="ic" data-act="shut" title="返回" aria-label="返回">${sign(I.back, 28, 3)}</button>` : ''}<h1>更新内容</h1></div><span class="p-day">${day(p.date)}</span><div class="p-list" tabindex="-1">${html}</div>`;
  const l = $('.p-list', txt); let g = plan(p.v, 0); const width = `width:${g.tall ? S.W : (690 + g.x * .8) * g.f}px`; l.style.cssText = width; g = plan(p.v, l.scrollHeight); const w = way(g, before, all[i - 1]?.v), top = (g.T + (g.tall ? 40 : 34)) * g.f;
  l.style.cssText = `top:${top}px;height:${S.H - top - (g.tall ? 92 : 86)}px;${width}`;
  txt.insertAdjacentHTML('beforeend', `${rest ? `<button class="p-old" data-act="poster" data-v="${esc(rest.v)}" style="top:${(g.tall ? 352 : 60) * g.f}px">更早版本</button>` : ''}${w.old.filter(s => s[2]).map(s => stop(s, g.f, '')).join('')}${w.next.filter(s => s[2]).map(s => stop(s, g.f, 'p-over')).join('')}<button class="go" data-act="${up ? 'renew_' : 'shut'}">${up ? '更新' : '知道了'}</button>`);
  l.scrollTop = at; if (had || !from) $('.go', txt).focus({ preventScroll: true });
  // The new picture comes over the old one.
  const olds = [...root.querySelectorAll('.p-pic')], pic = paint(g, w); pic.style.setProperty('--d', back ? -1 : 1); if (from && !other) pic.classList.add('p-still'); root.insertBefore(pic, txt); setTimeout(() => { for (const o of olds) o.remove(); }, other && !calm.matches ? 420 : 0);
}
/** Nothing moves by itself while nobody looks. */
function wake() { if (!box) return; $('.pst', box)?.classList.toggle('p-fly', awake()); if (!stick) roll(); }
for (const what of ['focus', 'blur', 'gamepadconnected']) addEventListener(what, wake); document.addEventListener('visibilitychange', wake);

/* ---- by the hand ---- */
const list = () => box && $('.p-list', box), to = (l, by) => l.scrollBy({ top: by, behavior: calm.matches ? 'auto' : 'smooth' });
/** The wheel turns the news wherever the mouse is. */
const wheel = e => { const l = list(); if (l && !l.contains(e.target)) l.scrollTop += e.deltaMode ? e.deltaY * 40 : e.deltaY; };
/** A controller has come to a line, see stand() in pad.js: those after it have to lie open before it can go on. */
function near(e) { const l = list(); if (e.isTrusted || !e.target.matches('[data-act=line]')) return; const y = e.target.offsetTop - l.scrollTop; l.scrollTop += y < l.clientHeight * .3 ? y - l.clientHeight * .4 : y > l.clientHeight * .6 ? y - l.clientHeight * .5 : 0; }
/** Its right stick turns them too. Asked only while there is one and the window is in front. */
function roll() { const l = list(), all = [...navigator.getGamepads?.() || []].filter(g => g?.connected); stick = l && all.length && document.hasFocus() ? requestAnimationFrame(roll) : 0; if (stick) for (const g of all) if (Math.abs(g.axes[3]) > .2) l.scrollTop += g.axes[3] * 14; }
export function key(e) {
  const l = list(); if (!l) return; const page = l.clientHeight * .85, by = { ArrowUp: -60, ArrowDown: 60, PageUp: -page, PageDown: page, Home: -1e6, End: 1e6 }[e.key], turn = { ArrowLeft: 1, ArrowRight: -1 }[e.key];
  if (by) { e.preventDefault(); to(l, by); } else if (turn) { const all = posters(), p = all[all.findIndex(p => p.v === now) + turn]; if (p) { e.preventDefault(); now = p.v; } }
}
export const DO = { poster: d => { now = d.v; } };

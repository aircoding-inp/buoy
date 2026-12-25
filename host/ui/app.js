// The program's window. The host sends everything it knows as one value whenever something in it changes, see program.rs;
// what the player does goes back as `{do: …}`.
import { arrow, clamp, cross, css, display, esc, ink, large, pole, px, ring } from './marks.js';
import { shade } from './shade.js';

const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const win = $('#win'), ui = $('#ui'), topb = $('#top'), scenes = $('#scenes'), over = $('#over');
const calm = matchMedia('(prefers-reduced-motion:reduce)').matches;
const tell = m => chrome.webview.postMessage(m);
const COLORS = { ink: 'color', hi: 'accent', shade: 'shade', sky: 'sky', ground: 'ground' };
const ADD = { id: '', name: '插件广场', face: { title: [], number: [], text: [], color: '#ffffffff', accent: '#ffffffff', shade: '#0c1015ff', sky: '#414d57ff', ground: '#20282fff' } };

/** On every page: whoever paid for the program has to see that somebody cheated them. */
const FREE = '<div id="free"><b>免费软件，花钱买的就是被骗了</b>QQ 群 1134761752</div>';

/** What the host knows, and what only the window does. */
let M = { games: [], open: null, says: [0, ''], shop: { games: [], bad: [], program: {} } };
const S = { view: 'pick', game: '', focus: 0, fn: '', group: 0, recent: false, ask: null, sure: null, back: '', key: null, from: 'home', said: 0, drag: false };

const games = () => [...M.games, ADD], game = () => M.games.find(g => g.id === S.game) || ADD;
const open = () => M.open?.game === S.game ? M.open : null;
const plugins = () => open()?.plugins || [], fn = () => plugins().find(p => p.id === S.fn);
const running = () => !!open() && open().state !== 'off';
const fonts = (list, last) => [...list.map(f => `"${f.replace(/["\\;{}<>]/g, '')}"`), `"${last}"`, 'sans-serif'].join(',');
const face = g => g.look ??= { title: fonts(g.face.title, 'Microsoft YaHei UI'), number: fonts(g.face.number, 'Segoe UI'), text: fonts(g.face.text, 'Microsoft YaHei UI') };
const skin = g => Object.entries(COLORS).map(([k, v]) => `--${k}:${g.face[v]}`).concat(Object.entries(face(g)).map(([k, v]) => `--${k}:${v.replaceAll('"', "'")}`)).join(';');
const rgb = c => [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16));

/* ---- geometry: every picture is put on the same horizon ---- */
// Where the horizon and the player usually are in the pictures that the host takes, in shares.
const HORIZON = .44, PLAYER = .4, DEPTH = 1.3, TITLE = 430;
let W, H, u, m, Y, P = {};
function metrics() {
  W = win.clientWidth; H = win.clientHeight; u = clamp(Math.min(W / 1180, H / 760), .78, 1.5); m = Math.max(34, 48 * u); Y = Math.round(H * .44);
  win.style.setProperty('--u', u); win.style.setProperty('--m', m + 'px');
}
const heroX = () => W * (W < 1000 ? .36 : .385), slit = () => Math.round(104 * u);
const panels = new Map();
/** One panel for each game, kept as long as the game is there so that it can move. */
function scene() {
  const all = games();
  for (const [id, e] of panels) if (!all.some(g => g.id === id)) { e.remove(); panels.delete(id); }
  all.forEach(g => {
    let e = panels.get(g.id);
    if (!e) { e = document.createElement('div'); e.className = 'panel'; e.innerHTML = '<svg><path fill="none" stroke="#fff" stroke-opacity=".1"/></svg>'; panels.set(g.id, e); }
    e.style.cssText += ';' + skin(g);
    if (scenes.children[all.indexOf(g)] !== e) scenes.insertBefore(e, scenes.children[all.indexOf(g)] || null);
    if (e.picture === g.picture) return;
    e.picture = g.picture;
    if (!g.picture) { e.img?.remove(); e.img = null; return; }
    const i = new Image(); i.alt = ''; i.src = 'shelf/' + g.picture;
    i.decode().then(() => { if (e.picture !== g.picture) return; e.img?.remove(); e.img = i; e.append(i); still(() => render(false, true)); }, () => {});
  });
}
function layout() {
  const all = games(), sw = slit(); let x = 0;
  all.forEach((g, i) => {
    const e = panels.get(g.id); let l, w;
    if (S.view === 'pick') { w = i === S.focus ? W - sw * (all.length - 1) : sw; l = x; x += w; } else { w = g.id === S.game ? W : 0; l = i <= all.findIndex(g => g.id === S.game) ? 0 : W; }
    Object.assign(e.style, { left: l + 'px', width: w + 'px' }); e.l = l; e.w = w;
    const full = Math.max(w, sw), hero = S.view === 'pick' ? i === S.focus ? w * .66 : sw * .5 : heroX();
    const ar = e.img ? e.img.naturalWidth / e.img.naturalHeight : 16 / 9, h = Math.max(Y / HORIZON, (H - Y) / (1 - HORIZON), full / ar), iw = h * ar;
    const left = clamp(hero - iw * PLAYER, full - iw, 0);
    P[g.id] = { l: left, t: Y - h * HORIZON, w: iw, h, vx: left + iw / 2, f: DEPTH * h };
    if (e.img) Object.assign(e.img.style, { left: left + 'px', top: P[g.id].t + 'px', width: iw + 'px', height: h + 'px' });
    else if (w) {
      let a = '';
      for (let k = 1; k < 16; k++) a += `M0 ${(Y + (H - Y) * 1.1 / k).toFixed(1)}H${w}`;
      for (let k = -26; k <= 26; k++) a += `M${w / 2} ${Y}L${w / 2 + k * 150 * u} ${H}`;
      $('path', e).setAttribute('d', a);
    }
  });
}
function behind(x) {
  for (const g of games()) {
    const e = panels.get(g.id), p = P[g.id]; if (e.w < 2) continue;
    x.save(); x.beginPath(); x.rect(e.l, 0, e.w, H); x.clip();
    if (e.img) x.drawImage(e.img, e.l + p.l, p.t, p.w, p.h);
    else { x.fillStyle = g.face.sky; x.fillRect(e.l, 0, e.w, Y); x.fillStyle = g.face.ground; x.fillRect(e.l, Y, e.w, H - Y); }
    x.restore();
  }
}

/* ---- parts ---- */
const num = (t, size, more = '') => `<span class="num" style="font-size:${px(size)};${more}">${t}</span>`;
const of = ([g, t], a, b) => num(g, a) + num(`<i style="margin:0 .07em 0 .05em">/</i>${t}`, b);
const sum = (l, f) => l.reduce((a, x) => a + f(x), 0);
function when(at) {
  if (!at) return '';
  const d = new Date(at), day = t => new Date(t).setHours(0, 0, 0, 0), time = `${d.getHours()}:${String(d.getMinutes()).padStart(2, '0')}`, days = Math.round((day(Date.now()) - day(at)) / 864e5);
  return days === 0 ? time : days === 1 ? `昨天 ${time}` : `${d.getMonth() + 1} 月 ${d.getDate()} 日`;
}
let theta = 0, lies = null;
/** The large button: the arrow, a word and a line below it. */
function goButton({ word, g = game(), sub = '', live, vx, th, x = 0, off, why = '' }) {
  const R = 68 * u, ax = m + x + R * 1.5, ay = H - m - R * 1.02, f = face(g).title, size = 58 * u, q = ink(word, f, size), lx = R * 3.02 + 18 * u, mid = R * 1.15;
  lies = { ax, ay, R, hz: Y, vx, live }; theta = th;
  return `<button id="go" class="go f ${live ? 'live' : ''}" ${off ? 'disabled' : ''} title="${esc(why)}" style="${css({ left: m + x - 10, top: ay - mid, width: R * 2.9 + 170 * u, height: R * 2.15 })}"><svg width="1" height="1" style="left:${px(ax - m - x + 10)};top:${px(mid)}">${arrow({ ...lies, th })}</svg>
   <span class="lb t" style="${large(f, size)};${css({ left: lx - q.l, top: mid + (sub ? 8 : 20) * u - q.b - q.d })}">${esc(word)}</span>${sub ? `<span class="sub t" style="${css({ left: lx, top: mid + 28 * u, 'font-size': Math.max(14, 16 * u) })}">${esc(sub)}</span>` : ''}</button>`;
}
function turn(to) {
  if (!lies || calm) return;
  cancelAnimationFrame(turn.frame);
  const from = theta, t0 = performance.now();
  const step = t => { const k = clamp((t - t0) / 380, 0, 1), e = $('.go svg', ui); theta = from + (to - from) * (1 - (1 - k) ** 3); if (e) e.innerHTML = arrow({ ...lies, th: theta }); if (k < 1) turn.frame = requestAnimationFrame(step); };
  turn.frame = requestAnimationFrame(step);
}
const toward = x => { const p = P[S.game]; return clamp(Math.atan((x - p.vx) / (p.f * .55)), -.9, .9); };

/* ---- choosing a game ---- */
function pick() {
  const all = games(), g = all[S.focus], e = panels.get(g.id), x = e.l + m;
  const strips = all.map((k, i) => {
    if (i === S.focus) return '';
    const e = panels.get(k.id), last = k === ADD, size = (last ? 22 : 31) * u, high = clamp(k.name.length * size * 1.22, 120 * u, Y - 70 * u);
    return `<div class="skin still" style="${skin(k)}"><div class="hz" style="${css({ top: Y, left: e.l, width: e.w, right: 'auto' })}"></div><button class="mast" data-f="${i}" style="left:${px(e.l + 32 * u)};top:${Y}px;--i:${i * 3}" aria-label="${esc(k.name)}">${pole(high, 0, k.there, u)}<span class="v t" style="${css({ left: 9 * u, top: -high, 'font-size': size })}">${esc(k.name)}</span>${last && M.shop.news ? `<span class="n t" style="${css({ left: 10 * u, top: 16 * u, 'font-size': 20 * u })}">${M.shop.news}</span>` : ''}<span class="hit" style="${css({ left: -32 * u, top: -Y + 44, width: e.w, height: H - 44 })}"></span></button></div>`;
  }).join('');
  if (g === ADD) return strips;
  const run = M.open?.game === g.id && M.open.state !== 'off', live = run || g.there;
  const stat = run ? '引导中' : g.there ? '游戏已打开' : when(g.last), dot = `<svg width="${26 * u}" height="${14 * u}" viewBox="0 0 26 14" style="margin-right:${px(9 * u)};vertical-align:-1px"><ellipse cx="13" cy="7" rx="11" ry="5" fill="var(--hi)" fill-opacity="${run ? 1 : .2}" stroke="var(--hi)" stroke-width="2"/></svg>`;
  return strips + `<div class="skin still" style="${skin(g)}"><div class="hz" style="${css({ top: Y, left: e.l, width: e.w, right: 'auto' })}"></div>
   <button class="f" id="enter" tabindex="-1" aria-hidden="true" style="${css({ left: e.l, top: 44, width: e.w, height: H - 44 })}"></button>${display(g.name, face(g).title, x, Y - 13 * u, e.w - m * 2, 200 * u)}
   <div class="stat f" style="${css({ left: x, top: Y + 16 * u })}">${stat ? `<span class="t" style="margin-right:${px(26 * u)}">${live ? dot : ''}${stat}</span>` : ''}${g.home ? `<span class="t"><b>${g.home[1]}</b>${esc(g.home[2])}</span>` : ''}</div>${goButton({ word: '进入', g, live: run, vx: e.l + P[g.id].vx, th: .12, x: e.l })}</div>`;
}

/* ---- a game and what it can do ---- */
/** What a plugin cannot do without and is not there yet. */
const lacking = () => open()?.fetch.find(f => f.missing);
function start() {
  const p = plugins()[0], o = open(), run = running(), f = lacking();
  if (f && !run) return { word: f.on ? '开始' : `下载${f.whole}`, sub: !f.on ? f.from : f.why ? '下载失败，稍后重试' : `正在下载${f.whole} ${f.all - f.missing}/${f.all}`, vx: P[S.game].vx, th: .12, off: !!f.on, why: f.on ? f.why || '' : `${f.name}，来自 ${f.from}` };
  const why = p?.stage === 'stopped' ? p.why : '';
  const sub = why ? '出错了' : !run ? '' : p?.stage === 'starts' ? '正在启动' : { gone: '等待游戏', covered: '游戏在后台', front: '引导中' }[o.state];
  return { word: run ? '结束' : '开始', sub, live: run, vx: P[S.game].vx, th: run ? .62 : .12, off: !o, why };
}
const left = () => m + (TITLE + 36) * u;
function home() {
  const g = game(), list = plugins().filter(p => p.function && p.added), n = list.length;
  const sl = Math.min(128 * u, (W - m - left()) / (n + .5)), high = 176 * u, big = t => Math.min(36 * u, sl * .5, high * .92 / (t.length * 1.18));
  const mast = (i, name, attrs, below) => `<button class="mast fn" ${attrs} aria-label="${esc(name)}" style="left:${px(left() + i * sl)};top:${Y}px;--i:${i * 2}">${pole(high, 0, false, u)}<span class="hit" style="${css({ left: -10 * u, top: -high, width: sl, height: high + 66 * u })}"></span><span class="v t" style="${css({ left: 12 * Math.min(u, sl / 100), top: -high, 'font-size': big(name) })}">${esc(name)}</span>${below ? `<span class="n t" style="${css({ left: 0, top: 20 * u, 'font-size': 34 * u })}">${below}</span>` : ''}</button>`;
  return `<div class="hz f" style="top:${Y}px"></div>` + display(g.name, face(g).title, m, Y - 13 * u, TITLE * u, 160 * u)
    + list.map((p, i) => {
      const below = p.stage === 'stopped' ? '<i>出错了</i>' : p.home ? `<b>${p.home.number}</b><i>${esc(p.home.note)}</i>` : '';
      return mast(i, p.name, `data-p="${esc(p.id)}" title="${esc(p.why)}"`, below);
    }).join('')
    + (open() ? `<button class="mast plus" data-plus style="left:${px(left() + n * sl)};top:${Y}px;--i:${n * 2}" aria-label="插件广场" title="插件广场"><svg width="1" height="1"><path class="p" d="M.5 0V${-54 * u}"/></svg><span class="hit" style="${css({ left: -24 * u, top: -96 * u, width: 48 * u, height: 100 * u })}"></span><svg width="1" height="1" class="t" style="top:${px(-70 * u)}">${cross(9 * u)}</svg></button>` : '')
    + goButton(start());
}

/* ---- the plaza: what there is for which game, and the program itself ---- */
const mb = n => n < 1e6 ? `${Math.max(1, Math.round(n / 1e3))} KB` : `${(n / 1e6).toFixed(1)} MB`, percent = d => `${Math.floor(d * 100)}%`;
const coming = (d, word) => `<span class="coming" role="progressbar" aria-valuenow="${Math.floor(d * 100)}"><i style="width:${percent(d)}"></i><b>${word} ${percent(d)}</b></span>`;
function plaza() {
  const s = M.shop, p = s.program, f = face(ADD).title, x = left() - 26 * u, all = s.games, some = all.filter(g => g.plugins.length), none = all.filter(g => !g.plugins.length);
  const act = (g, q) => {
    const at = `data-game="${esc(g.id)}" data-id="${esc(q.id)}"`, get = word => q.early ? '<span class="dim">先更新浮标</span>' : `<button class="yes" data-get ${at} title="${esc(q.why || mb(q.size))}">${q.why ? '失败，重试' : word}</button>`;
    if (q.done !== null) return coming(q.done, q.there ? '更新' : '下载');
    return (!q.there || q.new ? get(q.there ? '更新' : '下载') : '') + (q.there ? `<button data-enter="${esc(g.id)}">进入</button>` : '') + (q.there && q.listed ? `<button data-remove ${at}>删除</button>` : '');
  };
  const rows = some.map(g => `<div class="game">${g.there ? `<button class="gname" data-enter="${esc(g.id)}">${esc(g.name)}</button>` : `<span class="gname">${esc(g.name)}</span>`}<div class="plugs">${g.plugins.map(q => `<div class="plug"><span title="${esc(q.versions)}">${esc(q.name)}${q.trial ? '<i class="tag" title="还没有在真实的游戏里试过">测试版</i>' : ''}</span>${act(g, q)}</div>`).join('')}</div></div>`).join('');
  const soon = none.length ? `<div class="soon"><span class="dim">还没有插件</span><p>${none.map(g => `<span>${esc(g.name)}</span>`).join('')}</p></div>` : '';
  const bad = s.bad.map(b => `<div class="plug" title="${esc(b.why)}"><span>${esc(b.name)}</span><span class="dim">读不出来</span></div>`).join('');
  const how = p.done !== null && p.done !== undefined ? coming(p.done, '更新') : p.new ? `<button class="yes" data-renew="program" title="${esc(p.why || mb(p.size))}">${p.why ? '更新失败，重试' : `更新到 ${esc(p.new)}`}</button>` : s.looks ? '<span class="dim">正在检查</span>' : `<button data-do="look" title="${esc(s.why || '')}">${s.why ? '连不上，重试' : '检查更新'}</button>`;
  const busy = p.done >= 0 && p.done !== null || all.some(g => g.plugins.some(q => q.done !== null)), size = sum(some, g => sum(g.plugins, q => q.new ? q.size : 0)) + (p.new ? p.size : 0);
  return display('插件广场', f, m, Y - 13 * u, TITLE * u * .94, 160 * u) + `<div class="hz f" style="${css({ top: Y, right: W - x })}"></div>
   <div class="f col about" style="${css({ left: m, top: Y + 12 * u, width: TITLE * u * .94 })}"><div class="row"><span>浮标 ${esc(p.version || '')}</span>${how}</div>${lever('data-quiet', '自动检查更新', !s.quiet)}<div class="row"><button data-do="feedback" title="把运行日志打成一个压缩包">反馈问题</button></div></div>
   ${s.news > 1 && !busy ? goButton({ word: '全部更新', g: ADD, sub: mb(size), vx: P[S.game].vx, th: .12 }) : ''}
   <div class="shelf f scroll" style="${css({ left: x, right: 0, top: 44, bottom: 0, padding: `${14 * u}px ${m}px ${m * .7}px ${26 * u}px` })}">${rows}${soon}${bad}<button class="link" data-do="folder">插件文件夹</button></div>`;
}

/* ---- the page of a function: what to choose from ---- */
/** The areas side by side, each with the one in it. One that holds several stands for them all, and once it alone is chosen
 *  they stand beside it instead of the others. None of them chosen means all. */
const within = (all, id) => all.filter(b => b.in === id);
function areas(c) {
  const all = c.areas.every(a => a.on), chosen = all ? [] : c.areas.filter(a => a.on);
  const top = c.areas.filter(a => !c.areas.some(b => b.id === a.in)).map(a => {
    const under = within(c.areas, a.id), own = [a, ...under];
    return under.length < 2 ? { ...a, under } : { ...a, under: [], own, got: sum(own, b => b.got), all: sum(own, b => b.all), on: own.some(b => b.on) };
  });
  const alone = chosen.length ? top.find(a => a.own && chosen.every(b => b.id === a.id || b.in === a.id)) : null;
  return { all, chosen, top: alone ? [{ ...alone, on: alone.own.every(b => b.on) }, ...alone.own.slice(1).map(b => ({ ...b, name: short(b.name, alone.name), under: [], on: b.on && chosen.length < alone.own.length }))] : top };
}
const COUNT = ['', '', '两', '三', '四', '五', '六', '七', '八', '九', '十'];
function title(name, chosen, all) {
  if (!chosen.length) return [name];
  const whole = chosen.find(a => !a.in && chosen.length === all.filter(b => b.in === a.id).length + 1 && chosen.every(b => b === a || b.in === a.id));
  return whole ? [whole.name] : chosen.length < 3 ? chosen.map(a => a.name.replace('·', '')) : [`${chosen[0].name.replace('·', '')}等${COUNT[chosen.length] || chosen.length}处`];
}
const short = (name, parent) => name.startsWith(parent) ? name.slice(parent.length).replace(/^[·\s-]+/, '') || name : name;
function choice() {
  const p = fn(), c = p?.choice, f = face(game()).title;
  if (!c) return display(p?.name || '', f, m, Y - 13 * u, TITLE * u, 160 * u) + `<div class="hz f" style="top:${Y}px"></div>` + goButton(start());
  const { all, chosen, top } = areas(c), names = title(p.name, chosen, c.areas), x0 = left(), sl = (W - m - x0) / (top.length + 1);
  const total = chosen.length ? [sum(chosen, a => a.got), sum(chosen, a => a.all)] : c.number, rest = p.home?.number, narrowed = rest !== total[1] - total[0];
  const s = start();
  if (!s.sub && narrowed && rest !== undefined) s.sub = `剩 ${rest}`;
  let h = `<div class="hz f" style="top:${Y}px"></div>` + names.map((t, i) => display(t, f, m, Y - (13 + (names.length - 1 - i) * 92) * u, TITLE * u, (names.length > 1 ? 74 : 160) * u)).join('');
  h += `<button class="f t" id="count" aria-expanded="${S.recent}" aria-label="最近收集" title="最近收集" style="${css({ left: m, top: Y + 14 * u, 'line-height': '1' })}">${of(total, 74 * u, 40 * u)}</button>`;
  const high = 142 * u, size = Math.min(Math.max(14.5, 18 * u), Math.max(11.5, (high - 8 * u) / Math.max(1, ...top.map(a => a.name.length)))), small = Math.max(12, 14 * u);
  const mast = (a, name, i, h, on) => `<button class="mast ${on ? 'on' : ''}" data-w="${esc(a?.id || '')}" aria-pressed="${on}" style="left:${px(x0 + i * sl)};top:${Y}px;--i:${i}" aria-label="${esc(name)}">${pole(h, a ? a.all && a.got / a.all : total[1] && c.number[0] / c.number[1], on, u)}
   <span class="hit" style="${css(h > 0 ? { left: -8 * u, top: -h - 26 * u, width: sl, height: h + 30 * u } : { left: -8 * u, top: 4, width: sl, height: -h + 22 * u })}"></span><span class="v t" style="${css({ left: 7 * u, top: h > 0 ? 4 * u - h : 9 * u, 'font-size': h > 0 ? size : Math.max(13, 14.5 * u) })}">${esc(name)}</span>${a ? `<span class="n ${on ? 't' : 'q'}" style="${css({ left: -3 * u, top: h > 0 ? -h - 12 * u - small : 10 * u - h, 'font-size': small })}">${a.all - a.got}</span>` : ''}</button>`;
  if (top.length) h += mast(null, '全部', 0, high, all) + top.map((a, i) => mast(a, a.name, i + 1, high, !all && a.on) + a.under.slice(0, 1).map(b => mast(b, short(b.name, a.name), i + 1, -62 * u, !all && b.on)).join('')).join('');
  h += goButton(s);
  // What to choose stands on the ground, from below one of the masts to the right edge.
  const want = Math.min(heroX() + P[S.game].w * .06, W - m - 500 * u), step = top.length ? clamp(Math.ceil((want - x0) / sl), 0, 3) : 0, gx = Math.min(x0 + step * sl, W - m - 440 * u), gw = W - m - gx, gy = Y + 100 * u;
  if (S.recent) return h + `<div class="f tabs" style="${css({ left: gx, top: gy, width: gw })}"><span class="t gname">最近收集</span><button class="t all" data-do="import">导入进度</button><button class="t all" id="rback" style="margin-left:0">关闭</button></div><div class="f scroll" style="${css({ left: gx, top: gy + 58 * u, width: gw + 12, height: H - gy - 58 * u - m * .6 })}">${c.recent?.map(r => `<div class="rec" style="${css({ height: 42 * u, 'font-size': Math.max(13.5, 16 * u) })}">${r.image ? `<img src="shelf/${r.image}" width="${30 * u}" height="${30 * u}" alt="">` : ''}<span class="t">${esc(r.name)}</span><span class="t q2">${esc(r.area.replace('·', ''))}</span><span class="t">${when(r.at)}</span><button class="t" data-back="${esc(r.id)}">撤回</button></div>`).join('') || ''}</div>`;
  const now = c.groups[S.group] || c.groups[0];
  if (!now) return h;
  const full = now.kinds.every(k => k.on), n = now.kinds.length, many = n > 6, cy = gy + 62 * u;
  h += `<div class="f tabs" style="${css({ left: gx, top: gy, width: gw })}">${c.groups.length < 2 ? '' : c.groups.map((q, i) => `<button data-g="${i}" class="tab ${q === now ? 'on' : ''} ${q.kinds.some(k => k.on) ? '' : 'none'}" aria-pressed="${q === now}"><span class="t gname">${esc(q.name)}</span><i class="part"></i></button>`).join('')}<button class="t all" data-all>${full ? '全不选' : '全选'}</button></div>`;
  const image = (k, s) => k.image ? `<img class="ic" decoding="sync" src="shelf/${k.image}" width="${s}" height="${s}" alt="">` : `<span class="ic" style="${css({ width: s, height: s })}"></span>`, says = k => `class="kind ${many ? 'line' : ''} f ${k.on ? 'on' : ''} ${k.left ? '' : 'none'}" data-k="${esc(k.id)}" aria-pressed="${k.on}"`;
  if (many) {
    // Down the columns as long as all fit; else along the rows, and the list scrolls.
    const room = H - cy - m * .5, cw = gw / 3, rows = Math.ceil(n / 3), long = room / rows < 30 * u, rh = long ? 36 * u : Math.min(42 * u, room / rows), s = rh * .76;
    const at = i => long ? {} : { left: gx + Math.floor(i / rows) * cw, top: cy + i % rows * rh };
    return h + (long ? `<div class="f scroll" data-of="${esc(now.name)}" style="${css({ left: gx, top: cy, width: gw, height: room, display: 'grid', 'grid-template-columns': 'repeat(3, 1fr)', 'align-content': 'start' })}">` : '') + now.kinds.map((k, i) => `<button ${says(k)} style="${css({ ...at(i), width: cw - 8 * u, height: rh })}"><i class="pic" style="${css({ width: s * 1.2, height: s })}">${ring(s * .6, s * .2, `left:50%;top:${px(s - 4 * u)}`)}${image(k, s)}</i><span class="t" style="${css({ 'font-size': Math.max(13, 15 * u), 'max-width': cw - s * 1.2 - 20 * u, overflow: 'hidden', 'text-overflow': 'ellipsis' })}">${esc(k.name)}<span class="left">${k.left}</span></span></button>`).join('') + (long ? '</div>' : '');
  }
  const rows = n > 4 ? 2 : 1, cols = Math.ceil(n / rows), cw = gw / cols;
  return h + now.kinds.map((k, i) => {
    const r = Math.floor(i / cols), y = cy + (rows > 1 ? [62, 196][r] : 112) * u, s = (rows > 1 ? [66, 76][r] : 92) * u, rx = s * .6;
    return `<button ${says(k)} style="${css({ left: gx + i % cols * cw, top: y - s + 5 * u, width: cw })}">${ring(rx, rx * clamp((y - Y) / P[S.game].f, .17, .5), `left:50%;top:${px(s - 5 * u)}`)}${image(k, s)}<span class="lb t" style="${css({ 'margin-top': 12 * u, 'font-size': Math.max(14, 17 * u) })}">${esc(k.name)}<span class="left">${k.left}</span></span></button>`;
  }).join('');
}

/* ---- how it looks in the game: the panels above the horizon, solid ground below it ---- */
const slider = (p, id, name, v, a, b) => { const k = (v - a) / (b - a) * 100; return `<div class="row"><span>${name}</span><label class="sl"><input type="range" aria-label="${name}" min="${a}" max="${b}" value="${v}" data-r="${id}" data-plugin="${esc(p.plugin)}" data-panel="${esc(p.id)}"><b></b><s style="width:${k}%"></s><u style="left:${k}%"></u></label><i class="val">${v}%</i></div>`; };
const seg = (attrs, all, now) => `<span class="seg">${all.map(([v, t]) => `<button class="${v === now ? 'on' : ''}" aria-pressed="${v === now}" ${attrs} data-value="${esc(v)}">${esc(t)}</button>`).join('')}</span>`;
const lever = (attrs, name, on, why = '') => `<button class="tgr row" ${attrs} role="switch" aria-checked="${on}" title="${esc(why)}"><span>${esc(name)}</span><svg class="sw ${on ? 'on' : ''}" width="40" height="20" viewBox="0 0 46 20"><path d="M3 10H43"/><ellipse cx="${on ? 34 : 12}" cy="10" rx="10" ry="6"/></svg></button>`;
function columns() {
  const list = open()?.panels || [], gap = 44 * u, free = W - 2 * m, last = Math.min(380 * u, free), each = list.length ? Math.min(360 * u, (free - last - gap * list.length) / list.length) : 0;
  return { list, each, last, at: i => m + i * (each + gap) };
}
function previews() {
  const { list, each, at } = columns(), top = 58 * u, room = Y - top - 26 * u;
  return list.map((p, i) => {
    // As it is at its usual size it leaves room to grow.
    const k = Math.min(each / (p.at.w / p.size) * .8, room / (p.at.h / p.size) * .8, 1 / devicePixelRatio), s = Math.min(k, each / p.at.w, room / p.at.h), w = p.at.w * s, h = p.at.h * s;
    return `<img src="shelf/${p.image}" alt="" style="${css({ left: at(i), top, width: w, height: h })}"><i class="pole" style="${css({ position: 'absolute', left: at(i) + 18 * u, top: top + h, height: Y - top - h })};width:1px"></i>`;
  }).join('');
}
/** The keys of the program itself. */
const OWN = { moves: { name: '移动面板' }, note: { name: '记下这一刻', tip: '定位出错时按一下，当时的画面会留进日志' } };
function settings() {
  const o = open(), { list, last, at } = columns(), ks = plugins().filter(p => p.added).flatMap(p => p.keys.map(k => ({ ...k, plugin: p.id }))).concat((o?.keys || []).map(k => ({ ...k, plugin: '', ...OWN[k.id] })));
  const several = plugins().filter(p => p.settings.length).length > 1;
  const rows = plugins().filter(p => p.added).flatMap(p => p.settings.map(s => {
    const at = `data-set="${esc(s.id)}" data-plugin="${esc(p.id)}"`, name = several ? `${p.name} · ${s.name}` : s.name;
    return s.yes ? lever(at, name, s.value === 'true') : `<div class="row"><span>${esc(name)}</span>${s.choices.length ? seg(at, s.choices, s.value) : `<input class="txt" ${at} ${s.number ? 'type="number" step="any"' : ''} value="${esc(s.value ?? '')}">`}</div>`;
  }));
  const fetches = (o?.fetch || []).map(f => lever(`data-fetch="${esc(f.plugin)}"`, `下载${f.name}`, !!f.on, f.from)
    + (f.on && f.live ? `<div class="row"><span>${esc(f.name.split('、')[0])}数据</span><span class="dim" title="${esc(f.live.why || '')}">${f.live.busy ? '更新中' : f.live.why ? '更新失败' : when(f.live.at)}</span><button class="link" data-renew="${esc(f.plugin)}" ${f.live.busy ? 'disabled' : ''}>更新</button></div>` : ''));
  const g = game(), ground = `<div class="row"><span>窗口背景</span>${seg('data-ground', [['last', '游戏画面'], ['own', '图片'], ['none', '无']], g.ground)}</div>`;
  return `<div class="desk" style="top:${Y}px"></div><div class="pv">${previews()}</div><div class="low" style="${css({ top: Y + 20 * u, left: 0, right: 0, bottom: m * .5 })}"><div class="cols">`
    + list.map((p, i) => `<div class="f col" style="${css({ left: at(i), width: columns().each })}">${slider(p, 'size', '大小', Math.round(p.size * 100), 60, 200)}${slider(p, 'shade', '底色', Math.round(p.shade * 100), 0, 100)}<div class="row"><button class="link" data-reset="${esc(p.id)}" data-plugin="${esc(p.plugin)}" ${p.own ? '' : 'disabled'}>还原</button></div></div>`).join('')
    + `<div class="f col scroll" style="${css({ left: list.length ? W - m - last : m, width: last })}">${rows.join('')}${fetches.join('')}${ground}</div></div>`
    + `<div class="keys f" style="margin:0 ${px(m)}">${ks.map(k => { const asks = S.key?.plugin === k.plugin && S.key.id === k.id; return `<button class="hot ${asks ? 'asks' : ''} ${k.taken ? 'taken' : ''}" data-h="${esc(k.id)}" data-plugin="${esc(k.plugin)}" title="${k.taken ? '被其他程序占用' : k.tip || ''}"><span>${esc(k.name)}</span>${asks ? '<kbd>…</kbd>' : k.press.split('+').map(t => `<kbd>${esc(t)}</kbd>`).join('')}</button>`; }).join('')}</div></div>`;
}

/* ---- the frame ---- */
function chromeOf() {
  const g = game(), v = S.view, back = { home: '全部游戏', plaza: M.games.find(g => g.id === S.back)?.name || '全部游戏', choice: g.name, settings: S.from === 'choice' ? fn()?.name || g.name : g.name }[v];
  const tail = v === 'choice' && fn()?.choice && !areas(fn().choice).all ? `<i>${esc(fn().name)}</i>` : '';
  return (v === 'pick' ? `<div id="mark" class="t"${S.focus ? ` style="left:${px((slit() - 66) / 2)}"` : ''}><svg width="17" height="24" viewBox="0 0 17 24" stroke-width="1.6"><path d="M8.5 20V2"/><path d="M8.5 2h7v5h-7" fill="currentColor"/><ellipse cx="8.5" cy="20" rx="7.5" ry="3"/></svg>浮标</div>`
    : v === 'plaza' && !M.games.length ? '' : `<button id="back" class="look t" style="${skin(g)}"><svg width="9" height="16" viewBox="0 0 9 16" stroke-width="2"><path d="M8 1 1 8l7 7"/></svg>${esc(back)}${tail}</button>`)
    + FREE
    + (open() && (v === 'home' || v === 'choice') ? `<button id="cfg" class="look t" style="${skin(g)}">游戏内显示</button>` : '')
    + [['mi', '最小化', 'M0 5.5h11'], ['x', '关闭', 'M.5.5l10 10m0-10-10 10']].map(([id, t, d]) => `<button id="${id}" class="wb" aria-label="${t}"><span class="t"><svg width="11" height="11" stroke-width="1.4"><path d="${d}"/></svg></span></button>`).join('');
}
function question() {
  if (S.sure) return ['', `<div class="look ask" role="dialog" aria-modal="true" style="${skin(ADD)}"><p>${esc(S.sure.text)}</p><p><small>${esc(S.sure.small)}</small></p><div><button data-sure="0">取消</button><button class="yes" data-sure="1">${esc(S.sure.word)}</button></div></div>`];
  if (S.ask) return ['', `<div class="look ask" role="dialog" aria-modal="true" style="${skin(game())}"><p>要下载${S.ask.map(f => `「${esc(f.name)}」`).join('、')}吗？</p><p><small>来自 ${[...new Set(S.ask.map(f => esc(f.from)))].join('、')}</small></p><div><button data-let="0">不用</button><button class="yes" data-let="1">允许</button></div></div>`];
  if (M.crashed && !S.note && (S.view === 'pick' || S.view === 'home')) return ['note', `<div class="look ask" role="status" style="${skin(game())}"><span>上次意外退出</span><button data-do="calm">忽略</button><button class="yes" data-do="feedback">反馈问题</button></div>`];
  return S.note ? ['note', `<div class="look ask" role="status" style="${skin(game())}">${esc(S.note)}</div>`] : ['', ''];
}
/** The focused control stays focused when it is drawn anew. */
const tag = e => !e || e === document.body ? null : e.id ? '#' + e.id : Object.entries(e.dataset).map(([k, v]) => `[data-${k.replace(/[A-Z]/g, c => '-' + c.toLowerCase())}="${CSS.escape(v)}"]`).join('') || null;
let drawn = '';
const VIEWS = { pick, home, choice, settings, plaza };
function render(moves, anew) {
  metrics(); scene(); layout();
  const body = S.view === 'pick' ? pick() : `<div class="skin" style="${skin(game())}">${VIEWS[S.view]()}</div>`, head = chromeOf(), [kind, ask] = question(), all = [body, head, ask, W, H, S.focus].join('\n');
  if (all === drawn && !anew) return;
  drawn = all;
  const focus = tag(document.activeElement), list = $('.scroll', ui), scroll = list?.scrollTop, of = list?.dataset.of;
  ui.className = `${S.view} ${moves && !calm ? 'in' : 'instant'}`;
  ui.innerHTML = body; topb.innerHTML = head; over.className = kind; over.innerHTML = ask;
  if (scroll && !moves) { const now = $('.scroll', ui); if (now?.dataset.of === of) now.scrollTop = scroll; }
  if (S.ask || S.sure) ($(focus || ':not(*)', over) || $('.yes', over)).focus(); else if (focus) $(focus, win)?.focus({ preventScroll: true });
  const parts = S.view === 'pick' ? games().map(g => panels.get(g.id).l) : [0], desk = S.view === 'settings' || S.view === 'plaza';
  shade({ win, canvas: $('#burn'), texts: $$('.t', win), W, H, paint: behind, parts, dark: rgb(S.view === 'pick' ? '#0c1015' : game().face.shade), still: !moves || desk || calm });
}
/** Without moving anything there. */
function still(f) { scenes.classList.add('instant'); f(); requestAnimationFrame(() => requestAnimationFrame(() => scenes.classList.remove('instant'))); }
function go(view, o = {}) {
  if (S.view === 'settings' && view !== 'settings') tell({ do: 'panels', on: false });
  if (view === 'settings') { S.from = S.view; tell({ do: 'panels', on: true }); }
  if (view === 'plaza') { tell({ do: 'plaza' }); o = { ...o, back: S.view === 'home' ? S.game : '', game: '' }; }
  Object.assign(S, { recent: false, key: null }, o, { view });
  render(true);
}
const again = () => { const from = theta; render(false); if (lies && S.view !== 'settings') { const to = theta; if (to !== from) { theta = from; turn(to); } } };

/* ---- from the host ---- */
let wait = 0, next = null, began = false;
/** What was just changed here is already drawn; what the host sends until it has taken it in would flicker. */
function mine(change) { change?.(); wait = performance.now() + 400; again(); setTimeout(() => next && take(next), 420); }
function take(m) {
  if (began && (performance.now() < wait || S.drag)) { next = m; if (S.drag) { M = m; const e = $('.pv', ui); if (e) e.innerHTML = previews(); } return; }
  next = null; M = m;
  if (m.says[0] > S.said) { S.said = m.says[0]; S.note = m.says[1]; clearTimeout(take.note); take.note = setTimeout(() => { S.note = ''; again(); }, 6000); if (!open() && S.view !== 'pick' && S.view !== 'plaza') S.view = 'pick'; }
  if (!began) {
    began = true;
    S.focus = Math.max(0, m.games.findIndex(g => g.id === m.last));
    // A game that is open is guided: the window was closed meanwhile.
    if (m.open) Object.assign(S, { view: 'home', game: m.open.game });
    else if (!m.games.length) { S.view = 'plaza'; tell({ do: 'plaza' }); }
    return still(() => render(true));
  }
  if (S.view !== 'pick' && S.view !== 'plaza' && !m.games.some(g => g.id === S.game)) S.view = 'pick';
  if (S.view === 'pick' && !m.games.length) Object.assign(S, { view: 'plaza', game: '', back: '' });
  S.focus = clamp(S.focus, 0, Math.max(0, m.games.length - 1));
  again();
}
chrome.webview.addEventListener('message', e => take(e.data));

/* ---- from the player ---- */
const back = () => S.view === 'plaza' ? M.games.length && (M.games.some(g => g.id === S.back) ? go('home', { game: S.back }) : go('pick', { focus: clamp(S.focus, 0, M.games.length - 1) })) : S.view === 'settings' ? go(S.from) : S.view === 'choice' ? go('home') : S.view === 'home' && (tell({ do: 'leave' }), go('pick', { focus: Math.max(0, M.games.findIndex(g => g.id === S.game)) }));
const enter = (g = games()[S.focus]) => { if (g === ADD) return go('plaza'); tell({ do: 'enter', game: g.id }); go('home', { game: g.id, group: 0 }); };
function run() {
  if (running()) return tell({ do: 'start', on: false });
  const f = lacking();
  if (f) return f.on || mine(() => { f.on = true; tell({ do: 'fetch', plugin: f.plugin, on: true }); });
  const ask = open().fetch.filter(f => f.on === null);
  if (ask.length) { S.ask = ask; return render(false); }
  tell({ do: 'start', on: true });
}
const change = (id, list, on) => { const p = fn().id; for (const x of list) if (x.on !== on(x)) { x.on = on(x); tell({ do: 'page', plugin: p, id, value: { id: x.id, on: x.on } }); } };
function area(id) {
  const all = fn().choice.areas, under = within(all, id), own = under.length > 1 ? [id, ...under.map(a => a.id)] : [id];
  // One of those in an area that is chosen whole: from now on that one alone.
  const up = all.find(a => a.id === id)?.in, whole = all.every(a => a.on) || up && within(all, up).length > 1 && all.every(a => a.on === (a.id === up || a.in === up));
  const to = whole || !all.every(a => a.on || !own.includes(a.id));
  let on = a => own.includes(a.id) ? to : !whole && a.on;
  if (!id || !all.some(on)) on = () => true;
  const want = new Map(all.map(a => [a.id, on(a)]));
  mine(() => change('area', all, a => want.get(a.id)));
}
document.addEventListener('click', e => {
  const b = e.target.closest('button'), d = b?.dataset;
  if (!b) return;
  if (S.key && d.h === undefined) S.key = null;
  if (b.id === 'x') return tell({ do: 'close' });
  if (b.id === 'mi') return tell({ do: 'minimize' });
  if (d.let) { for (const f of S.ask) { f.on = d.let === '1'; tell({ do: 'fetch', plugin: f.plugin, on: f.on }); } S.ask = null; render(false); return tell({ do: 'start', on: true }); }
  if (S.ask) return;
  if (d.sure) { const s = S.sure; S.sure = null; if (d.sure === '1') tell(s.tell); return render(false); }
  if (S.sure) return;
  if (d.f) { if (games()[d.f] === ADD) return go('plaza'); S.focus = +d.f; render(true); return $('#go', ui)?.focus({ preventScroll: true }); }
  if (b.id === 'enter' || b.id === 'go' && S.view === 'pick') return enter();
  // The second click of a double click would take back the first.
  if (b.id === 'go' && S.view === 'plaza') return e.detail < 2 && tell({ do: 'renew' });
  if (b.id === 'go') return e.detail < 2 && run();
  if (d.get !== undefined) return tell({ do: 'get', game: d.game, id: d.id });
  if (d.remove !== undefined) { const g = M.shop.games.find(g => g.id === d.game), q = g.plugins.find(q => q.id === d.id); S.sure = { text: `删除${g.name}的${q.name}？`, small: '记录会留着，重新下载后还在', word: '删除', tell: { do: 'remove', game: g.id, id: q.id } }; return render(false); }
  if (d.renew) return tell({ do: 'renew', what: d.renew });
  if (d.enter) return enter(M.games.find(g => g.id === d.enter));
  if (d.quiet !== undefined) return mine(() => { M.shop.quiet = !M.shop.quiet; tell({ do: 'quiet', on: M.shop.quiet }); });
  if (b.id === 'back') return back();
  if (b.id === 'cfg') return go('settings');
  if (b.id === 'count' || b.id === 'rback') { S.recent = !S.recent; return again(); }
  if (d.do === 'feedback' && e.detail > 1) return;
  if (d.do) return tell({ do: d.do, plugin: S.fn });
  if (d.plus !== undefined) return go('plaza');
  if (d.p) {
    const p = plugins().find(p => p.id === d.p);
    if (p.stage === 'stopped') return tell({ do: 'again', plugin: p.id });
    return p.choice || p.stage === 'starts' ? go('choice', { fn: p.id, group: 0 }) : go('settings');
  }
  if (d.w !== undefined) return area(d.w);
  if (d.g) { S.group = +d.g; return again(); }
  const c = fn()?.choice, g = c?.groups[S.group] || c?.groups[0];
  if (d.all !== undefined) { const on = !g.kinds.every(k => k.on); return mine(() => change('kind', g.kinds, () => on)); }
  if (d.k) return mine(() => change('kind', g.kinds, k => k.id === d.k ? !k.on : k.on));
  if (d.back) return mine(() => { c.recent = c.recent.filter(r => r.id !== d.back); tell({ do: 'page', plugin: S.fn, id: 'back', value: { id: d.back } }); });
  if (d.set) return mine(() => { const s = plugins().find(p => p.id === d.plugin).settings.find(s => s.id === d.set); s.value = d.value ?? String(s.value !== 'true'); tell({ do: 'set', plugin: d.plugin, id: d.set, value: s.value }); });
  if (d.renew) return mine(() => { open().fetch.find(f => f.plugin === d.renew).live.busy = true; tell({ do: 'data', plugin: d.renew }); });
  if (d.fetch) return mine(() => { const f = open().fetch.find(f => f.plugin === d.fetch); f.on = !f.on; tell({ do: 'fetch', plugin: d.fetch, on: f.on }); });
  if (d.ground !== undefined) return tell({ do: 'ground', game: S.game, how: d.value });
  if (d.reset) return tell({ do: 'put', plugin: d.plugin, id: d.reset });
  if (d.h) { S.key = S.key?.id === d.h && S.key.plugin === d.plugin ? null : { id: d.h, plugin: d.plugin }; return again(); }
});
document.addEventListener('change', e => { const d = e.target.dataset; if (e.target.type === 'range') { S.drag = false; send.now?.(); if (next) take(next); } else if (d.set) tell({ do: 'set', plugin: d.plugin, id: d.set, value: e.target.value }); });
/** Every change of a slider is painted anew by the host, so not more than it can keep up with. */
function send(m) { send.now = () => { clearTimeout(send.timer); send.timer = 0; send.now = null; tell(m); }; send.timer ||= setTimeout(() => send.now?.(), 60); }
document.addEventListener('input', e => {
  const i = e.target, d = i.dataset; if (!d.r) return;
  S.drag = true;
  const row = i.parentNode, k = (i.value - i.min) / (i.max - i.min) * 100, all = $$(`input[data-plugin="${CSS.escape(d.plugin)}"][data-panel="${CSS.escape(d.panel)}"]`, ui), v = n => all.find(i => i.dataset.r === n).value / 100;
  $('s', row).style.width = k + '%'; $('u', row).style.left = k + '%'; $('.val', row.parentNode).textContent = i.value + '%';
  send({ do: 'put', plugin: d.plugin, id: d.panel, size: v('size'), shade: v('shade') });
});
document.addEventListener('pointerover', e => {
  const b = e.target.closest?.('.mast');
  for (const [i, g] of games().entries()) panels.get(g.id)?.classList.toggle('hov', S.view === 'pick' && !!b && +b.dataset.f === i);
  if (b && (S.view === 'home' || S.view === 'choice') && !running() && b.dataset.plus === undefined) turn(toward(parseFloat(b.style.left)));
});
document.addEventListener('pointerout', e => { const b = e.target.closest?.('.mast'); if (b && !b.contains(e.relatedTarget) && (S.view === 'home' || S.view === 'choice') && !running()) turn(.12); });
const KEY = { PageUp: 'PageUp', PageDown: 'PageDown', End: 'End', Home: 'Home', ArrowLeft: 'Left', ArrowUp: 'Up', ArrowRight: 'Right', ArrowDown: 'Down', Insert: 'Insert', Delete: 'Delete' };
function pressed(e) {
  const c = e.code, last = /^Key([A-Z])$/.exec(c)?.[1] || /^Digit(\d)$/.exec(c)?.[1] || (/^Numpad(\d)$/.test(c) ? 'Num' + c.at(-1) : /^F\d+$/.test(c) ? c : KEY[c]);
  if (!last) return null;
  // Without these the game itself may need it.
  if (!e.ctrlKey && !e.altKey && !/^(F|Num)\d/.test(last)) return null;
  return [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', last].filter(Boolean).join('+');
}
addEventListener('keydown', e => {
  if (S.key) {
    e.preventDefault();
    if (e.key === 'Escape') { S.key = null; return again(); }
    const press = pressed(e); if (!press) return;
    tell({ do: 'key', plugin: S.key.plugin, id: S.key.id, press }); S.key = null; return again();
  }
  if (e.key === 'Escape') { if (S.ask) { S.ask = null; return render(false); } if (S.sure) { S.sure = null; return render(false); } if (S.recent) { S.recent = false; return again(); } return back(); }
  const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
  if (!d || e.target.matches?.('input')) return;
  if (S.view === 'pick') { const n = clamp(S.focus + d, 0, Math.max(0, M.games.length - 1)); if (n !== S.focus) { S.focus = n; render(true); } return; }
  const l = $$('.mast', ui), i = l.indexOf(document.activeElement); if (i >= 0) l[clamp(i + d, 0, l.length - 1)].focus();
});
const idle = () => win.classList.toggle('idle', !document.hasFocus());
addEventListener('blur', idle);
// He may have put a plugin into the folder.
addEventListener('focus', () => { idle(); if (S.view === 'pick' || S.view === 'plaza') tell({ do: 'scan' }); });
let size; addEventListener('resize', () => { cancelAnimationFrame(size); size = requestAnimationFrame(() => began && still(() => render(false))); });
document.fonts.ready.then(() => tell({ do: 'hello' }));

// The program's window. The host sends everything it knows as one value whenever something in it changes, see program.rs;
// what the player does goes back as `{do: …}`.
// Phones keep the browser part they came with for years: nothing here may need a later one than fault.js asks for.
import { atlas } from './map.js';
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const win = $('#win'), view = $('#view'), bar = $('#bar'), over = $('#over');
const tell = m => chrome.webview.postMessage(m);
const esc = t => String(t ?? '').replace(/[&<>"']/g, c => `&#${c.charCodeAt()};`);
const sum = (l, f) => l.reduce((a, x) => a + f(x), 0), percent = d => `${Math.floor(d * 100)}%`;
const mb = n => n < 1e6 ? `${Math.max(1, Math.round(n / 1e3))} KB` : `${(n / 1e6).toFixed(1)} MB`;
const clear = name => name.replace(/·/g, '');

/** Where the player finds others. */
const GROUP = '1134761752';
/** The page of a game on how it looks there; all its other pages are called after their plugin. */
const SHOW = ':show';
/** What the page of a function's map has after the function's name. */
const MAP = ':map';

/** What the host knows, and what only the window does. */
let M = { games: [], open: null, says: [0, ''], shop: { games: [], bad: [], program: {} }, feedback: { pictures: [], runs: [], sends: null, why: null, code: null, log: null }, notes: { all: [], quiet: true }, guests: { all: [], now: null } };
const S = { view: 'pick', game: '', first: '', from: '', stuck: '', tab: '', panel: '', more: new Set(), menu: '', recent: false, out: new Set(), where: '', last: '', back: false, ask: null, sure: null, key: null, set: false, said: 0, note: '', drag: false,
  /** What the player writes to us: whether he does now, his words, and the run whose log he looks at. */
  fb: false, words: '', contact: '', log: null, text: '',
  /** A plugin by somebody else is to come in, and the address that the player writes for it. */
  add: false, repo: '',
  /** Of what is in the plaza, only what is for this game and for this. */
  ofgame: '', oftag: '',
  /** What is new, seen when the program opens and from the settings. */
  notes: false };

const game = () => M.games.find(g => g.id === S.game), open = () => M.open?.game === S.game ? M.open : null;
const plugins = () => (open()?.plugins || []).filter(p => p.added), functions = () => plugins().filter(p => p.function);
/** The function whose page is seen, or the first that has something to choose: the foot stays the same on every page of a game. */
const fn = () => functions().find(p => p.id === S.tab.split(':')[0]) || functions().find(p => p.choice) || functions()[0];
const tab = () => S.tab === SHOW || !functions().length ? SHOW : fn().id + (S.tab.endsWith(MAP) && fn().map ? MAP : '');
const map = atlas({ tell, changed: () => render() }), mapped = () => S.view === 'game' && tab().endsWith(MAP);
const running = () => !!open() && open().state !== 'off';
/** What a plugin cannot do without and is not there yet. */
const lacking = () => open()?.fetch.find(f => f.missing);

const COLOR = /^#[0-9a-f]{6,8}$/i;
/** A colour as Oklch has it, and back as `red green blue`. Browsers on older phones cannot reckon with colours. */
function lch(hex) {
  const [r, g, b] = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255).map(v => v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4);
  const [l, m, s] = [.4122214708 * r + .5363325363 * g + .0514459929 * b, .2119034982 * r + .6806995451 * g + .1073969566 * b, .0883024619 * r + .2817188376 * g + .6299787005 * b].map(Math.cbrt);
  const A = 1.9779984951 * l - 2.428592205 * m + .4505937099 * s, B = .0259040371 * l + .7827717662 * m - .808675766 * s;
  return [.2104542553 * l + .793617785 * m - .0040720468 * s, Math.hypot(A, B), Math.atan2(B, A)];
}
function rgb(L, C, H) {
  const a = C * Math.cos(H), b = C * Math.sin(H), [l, m, s] = [L + .3963377774 * a + .2158037573 * b, L - .1055613458 * a - .0638541728 * b, L - .0894841775 * a - 1.291485548 * b].map(v => v ** 3);
  return [4.0767416621 * l - 3.3077115913 * m + .2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - .3413193965 * s, -.0041960863 * l - .7034186147 * m + 1.707614701 * s]
    .map(v => Math.round(255 * Math.min(1, Math.max(0, v <= .0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - .055)))).join(' ');
}
/** Shades of one colour: how light, and at most how strong. */
const shades = (hex, more, all) => { const [, c, h] = lch(hex); return Object.entries(all).map(([n, [l, most]]) => `--${n}:${rgb(l, Math.min(c * more, most), h)}`); };
/** How a game looks, as variables for style.css, or how the program itself does. */
function look(g) {
  const f = g?.face, of = (n, own) => COLOR.test(f?.[n]) ? f[n] : own, color = lch(of('color', '#ffffff')), accent = of('accent', '#f0cd84'), shade = of('shade', '#0c1317'), light = lch(accent);
  const all = [`--accent:${accent}`, `--ink:rgb(${rgb(Math.max(color[0], .94), Math.min(color[1], .02), color[2])})`, `--on:rgb(${rgb(light[0] < .62 ? .98 : .2, .03, light[2])})`,
    ...shades(shade, 1.15, { bg: [.235, .022], s1: [.285, .022], s2: [.345, .022], line: [.41, .022] }).concat(shades(shade, 1, { dim: [.78, .016], faint: [.66, .016] })).map(t => t.replace(':', ':rgb(') + ')'),
    ...shades(shade, 1.15, { card: [.18, .022], hero: [.2, .022] })];
  if (f) all.push(`--title:${[...f.title.map(t => `'${t.replace(/["'\\;{}<>]/g, '')}'`), "'Microsoft YaHei UI'", 'sans-serif'].join(',')}`);
  return all.join(';');
}
/** A picture of a game, or a colour in its place. Of one by its makers the list says what has to stay in sight. */
function pic(g, word = '', file = g.picture) {
  const of = M.shop.games.find(s => s.id === g.id), at = file === of?.picture && /^\d+% \d+%$/.test(of?.eye) ? of.eye : '50% 22%', own = COLOR.test(of?.color) ? of.color : g.face?.sky;
  const [, strong, hue] = own ? lch(own) : [0, .07, [...g.id].reduce((a, c) => a * 31 + c.charCodeAt() >>> 0, 7) % 360 / 57.3];
  return `<div class="pic" style="--high:rgb(${rgb(.52, Math.min(strong, .08), hue)});--low:rgb(${rgb(.33, Math.min(strong, .05), hue)});--at:${at}">${file ? `<img src="shelf/${esc(file)}" decoding="sync" alt="">` : esc(word)}</div>`;
}
function when(at) {
  if (!at) return '';
  const d = new Date(at), day = t => new Date(t).setHours(0, 0, 0, 0), time = `${d.getHours()}:${String(d.getMinutes()).padStart(2, '0')}`, days = Math.round((day(Date.now()) - day(at)) / 864e5);
  return days === 0 ? `今天 ${time}` : days === 1 ? `昨天 ${time}` : `${d.getMonth() + 1} 月 ${d.getDate()} 日`;
}

/* ---- parts ---- */
const svg = (w, h, d, more = '') => `<svg width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" fill="none" stroke="currentColor" ${more}><path d="${d}"/></svg>`;
const TICK = svg(12, 10, 'M1 5l3.4 3.5L11 1', 'stroke-width="2.2"'), ARROW = '<svg width="17" height="19" viewBox="0 0 17 19"><path d="M16.6.4 9.6 18.6 7 11 .3 6.800z"/></svg>';
const CROSS = svg(13, 13, 'M1 1l11 11m0-11L1 12', 'stroke-width="1.6"'), DOTS = '<svg width="18" height="4" fill="currentColor"><circle cx="2" cy="2" r="2"/><circle cx="9" cy="2" r="2"/><circle cx="16" cy="2" r="2"/></svg>';
const PLUS = svg(13, 13, 'M6.5 0v13M0 6.5h13', 'stroke-width="1.7"'), SMALL = '<svg width="9" height="9" viewBox="0 0 13 13" fill="none" stroke="currentColor" stroke-width="2"><path d="M1 1l11 11m0-11L1 12"/></svg>';
const LEFT = '<svg width="9" height="15" viewBox="0 0 9 16" stroke-width="2" fill="none" stroke="currentColor"><path d="M8 1 1 8l7 7"/></svg>';
const LIST = svg(18, 14, 'M1 2l1.500 1.500L5 1M1 10l1.500 1.500L5 9M8.500 2.500H17M8.500 10.500H17', 'stroke-width="1.7"');
const lever = (attrs, name, on) => `<button class="sw ${on ? 'on' : ''}" ${attrs} role="switch" aria-checked="${!!on}" aria-label="${esc(name)}"></button>`;
const seg = (attrs, all, now) => `<span class="seg">${all.map(([v, t]) => `<button class="${v === now ? 'on' : ''}" aria-pressed="${v === now}" ${attrs} data-value="${esc(v)}">${esc(t)}</button>`).join('')}</span>`;
const row = (name, what, tip = '') => `<div class="row"><span title="${esc(tip)}">${esc(name)}</span>${what}</div>`;
const progress = (d, text = percent(d)) => `<div class="bar" role="progressbar" aria-valuenow="${Math.floor(d * 100)}"><i style="width:${percent(d)}"></i><span class="num">${text}</span></div>`;
const image = i => i ? `<img src="shelf/${esc(i)}" decoding="sync" alt="">` : '<i></i>';

/* ---- choosing a game ---- */
/** With one game there is nothing to choose: its page is the first. */
const only = () => M.games.length === 1 ? M.games[0].id : '';
/** The one that is played comes first, and keeps its place as long as the page is seen. */
const foremost = () => (M.games.find(g => g.id === M.open?.game && M.open.state !== 'off') || M.games.find(g => g.there) || M.games.find(g => g.id === M.last) || M.games[0])?.id || '';
function pick() {
  const all = [...M.games].sort((a, b) => (b.id === S.first) - (a.id === S.first) || (b.last || 0) - (a.last || 0));
  return `<div class="pick fill scroll" data-of="pick">${all.map(g => {
    // What is written down of an open game is from the last time.
    const now = M.open?.game === g.id && M.open.plugins.find(p => p.added && p.home)?.home, home = now ? [now.note, now.number] : g.home && [g.home[2], g.home[1]];
    const run = M.open?.game === g.id && M.open.state !== 'off', stat = run ? '引导中' : g.there ? '游戏已打开' : when(g.last);
    return `<button class="card look" data-enter="${esc(g.id)}" style="${look(g)}">${pic(g)}<h2>${esc(g.name)}</h2><p>${stat ? `<span class="${run || g.there ? 'live' : ''}">${stat}</span>` : ''}${home ? `<span>${esc(home[0])} ${home[1]}</span>` : ''}</p></button>`;
  }).join('')}</div>`;
}
/** The program itself: what is seldom needed, in one place. */
function settings() {
  const s = M.shop, p = s.program;
  const how = p.done !== null && p.done !== undefined ? progress(p.done) : p.new ? `<button class="btn main" data-renew="program" title="${esc(p.why || mb(p.size))}">${p.why ? '更新失败，重试' : `更新到 ${esc(p.new)}`}</button>`
    : s.looks ? '<span class="dim">正在检查</span>' : `<button class="btn" data-do="look" title="${esc(s.why)}">${s.why ? '连不上，重试' : '检查更新'}</button>`;
  return `<div class="sheet look" role="dialog" aria-modal="true" aria-label="设置" style="${look(S.view === 'game' ? game() : null)}"><header><h2>设置</h2><button class="icon" data-settings aria-label="关闭">${CROSS}</button></header><div class="scroll fill own" data-of="own">
   <h3>更新</h3>${row(`浮标 ${p.version}`, how)}${row('自动检查', lever('data-quiet', '自动检查更新', !s.quiet))}${M.notes.all.length ? row('更新与公告', '<button class="btn" data-notes>查看</button>') : ''}
   <h3>帮助</h3>${row('QQ 群', `<span class="dim num">${GROUP}</span><button class="btn" data-copy="${GROUP}">${S.copied ? '已复制' : '复制'}</button>`)}</div>${noted()}</div>`;
}

/** What is new, and what we have to say to all. */
function notes() {
  const n = M.notes;
  return `<div class="dlg box2 look" role="dialog" aria-modal="true" aria-label="更新与公告" style="${look(S.view === 'game' ? game() : null)}"><header><h2>更新与公告</h2><button class="icon" data-notes aria-label="关闭">${CROSS}</button></header>
   <div class="fill scroll news" data-of="notes">${n.all.map(a => `<h3>${esc(a.title)}<span class="dim num">${esc(a.date.replace(/-/g, '.'))}</span></h3><ul>${a.text.map(t => `<li>${esc(t)}</li>`).join('')}</ul>`).join('')}</div>
   <footer><button class="tick ${n.quiet ? 'on' : ''}" data-read role="checkbox" aria-checked="${n.quiet}"><span class="box">${TICK}</span>下次更新前不再显示</button><button class="btn main big" data-notes>确定</button></footer></div>`;
}

/* ---- what the player tells us ---- */
const PICTURES = 3;
/** Words are put in by `fill`: what is drawn anew takes the caret away, and half a word from whoever writes Chinese. It is called when this
    text is another: so the log says whose it is, though that is not seen. */
function feedback() {
  const f = M.feedback, busy = f.sends !== null, shut = `<button class="icon" data-feedback aria-label="关闭">${CROSS}</button>`;
  const box = (head, body, foot = '') => `<div class="dlg box2 look" role="dialog" aria-modal="true" aria-label="反馈" style="${look(S.view === 'game' ? game() : null)}"><header>${head}${shut}</header>${body}${foot && `<footer>${foot}</footer>`}</div>`;
  if (f.code) return box('<h2>反馈</h2>', `<div class="fill got">${svg(12, 10, 'M1 5l3.4 3.5L11 1', 'stroke-width="1.5"')}<h2>已收到</h2><p class="dim">编号 <span class="num">${esc(f.code)}</span></p></div>`, '<button class="btn big" data-feedback>完成</button>');
  if (S.log !== null) {
    const r = shownRun(), name = r => `${when(began_at(r.id))} · ${mb(r.size)}`;
    return box(`<button class="icon" data-logs="" aria-label="返回">${LEFT}</button><h2>运行日志</h2>${f.runs.length > 1 ? `<select id="run" aria-label="运行日志">${f.runs.map(o => `<option value="${esc(o.id)}" ${o === r ? 'selected' : ''}>${name(o)}</option>`).join('')}</select>` : ''}`,
      `<div class="fill scroll log" data-of="log">${r?.images.length ? `<div>${r.images.map(i => `<img src="shelf/${esc(i)}" alt="">`).join('')}</div>` : ''}<pre id="text" data-run="${esc(r?.id)}"></pre></div>`);
  }
  const pics = f.pictures.map(p => `<span><img src="shelf/${esc(p.image)}" decoding="sync" alt="">${busy ? '' : `<button data-unshot="${esc(p.id)}" aria-label="移除">${SMALL}</button>`}</span>`).join('');
  return box('<h2>反馈</h2>', `<div class="fill scroll fb" data-of="fb"><textarea id="words" aria-label="反馈" maxlength="4000" placeholder="哪里不对，或者想要什么功能" ${busy ? 'readonly' : ''}></textarea>
   <div class="pics">${pics}${f.pictures.length < PICTURES && !busy ? `<button class="add" data-shot>${PLUS}添加截图</button>` : ''}</div>
   <div class="row"><label for="contact">联系方式</label><input id="contact" maxlength="100" placeholder="QQ 号，选填" ${busy ? 'readonly' : ''}></div>
   ${f.log === null ? '' : `<div class="row"><span>附上运行日志<button class="lnk" data-logs="1">查看</button></span>${lever(`data-log ${busy ? 'disabled' : ''}`, '附上运行日志', f.log)}</div>`}</div>`,
    (noted() || (f.why && !busy ? `<p class="say bad" role="alert">${esc(f.why)}</p>` : '')) + (busy ? progress(f.sends, `发送中 ${percent(f.sends)}`) : f.why ? '<button class="btn big" data-do="pack">存成文件</button><button class="btn main big" id="post" data-post>重试</button>' : '<button class="btn main big" id="post" data-post>发送</button>'));
}
const shownRun = () => M.feedback.runs.find(r => r.id === S.log) || M.feedback.runs[0];
/** A run is called after its beginning, as in 20261229-103000. */
const began_at = id => { const n = id.match(/\d\d/g).map(Number); return new Date(n[0] * 100 + n[1], n[2] - 1, n[3], n[4], n[5], n[6]).getTime(); };
function fill() {
  const w = $('#words'), t = $('#text'), r = S.log !== null && shownRun();
  if ($('#repo')) $('#repo').value = S.repo;
  if (w) { w.value = S.words; $('#contact').value = S.contact; }
  sendable();
  if (t && r) { if (fill.of === r.id) t.textContent = S.text; else if (fill.asks !== r.id) { fill.asks = r.id; Promise.all(r.texts.map(u => fetch('shelf/' + u).then(a => a.text()))).then(all => { fill.asks = ''; S.text = all.join('\n'); fill.of = r.id; const t = $('#text'); if (t) t.textContent = S.text; }, () => { fill.asks = ''; }); } }
}
const sendable = () => { const b = $('#post'), f = $('#fetch'); if (b) b.disabled = !S.words.trim(); if (f) f.disabled = !S.repo.trim(); };
/** Kept by the host, so that nothing is lost; not at every letter. */
function keep(now) {
  clearTimeout(keep.timer); keep.timer = 0;
  if (now) tell({ do: 'draft', text: S.words, contact: S.contact, on: M.feedback.log !== false }); else keep.timer = setTimeout(() => keep(true), 400);
}
const kept = () => { if (keep.timer) keep(true); };
/** Drawn anew: smaller, and without what a camera writes into its files, such as the place. */
async function shots(files) {
  for (const f of files.slice(0, PICTURES - M.feedback.pictures.length)) {
    let b; try { b = await createImageBitmap(f); } catch { tell({ do: 'say', text: '这张图打不开' }); continue; }
    const k = Math.min(1, 3840 / Math.max(b.width, b.height)), c = document.createElement('canvas');
    c.width = Math.max(1, Math.round(b.width * k)); c.height = Math.max(1, Math.round(b.height * k));
    c.getContext('2d').drawImage(b, 0, 0, c.width, c.height); b.close();
    let data = ''; for (const q of [.92, .8, .6, .4]) { data = c.toDataURL('image/jpeg', q); if (data.length < 5e6) break; }
    tell({ do: 'shot', data: data.split(',')[1] });
  }
}
const file = Object.assign(document.createElement('input'), { type: 'file', accept: 'image/*', multiple: true, hidden: true });
file.addEventListener('change', () => { shots([...file.files]); file.value = ''; });
document.body.append(file);
document.addEventListener('paste', e => { const all = [...e.clipboardData?.files || []].filter(f => f.type.startsWith('image/')); if (!S.fb || S.log !== null || M.feedback.sends !== null || M.feedback.code || !all.length) return; e.preventDefault(); shots(all); });

/* ---- one game ---- */
function page() {
  const g = game(), now = tab(), tabs = [...functions().flatMap(p => [[p.id, p.name], ...p.map ? [[p.id + MAP, '地图']] : []]), [SHOW, '游戏内显示']];
  return `<div class="game fill"><div class="hero">${pic(g)}<h1>${esc(g.name)}</h1><div class="tabs" role="tablist">${open() ? tabs.map(([id, name]) => `<button role="tab" data-tab="${esc(id)}" class="${id === now ? 'on' : ''}" aria-selected="${id === now}">${esc(name)}</button>`).join('') : ''}${now !== SHOW && open() && !lacking() && fn()?.choice ? sums(fn().choice) : ''}</div></div>
   <div class="body">${!open() ? S.stuck && `<div class="wait"><h2 title="${esc(S.stuck)}">打不开</h2><button class="btn" data-enter="${esc(g.id)}">重试</button></div>` : now === SHOW ? show() : now.endsWith(MAP) && !lacking() ? chart(fn()) : body(fn())}</div>${foot()}</div>`;
}
function body(p) {
  const f = lacking(), wait = inside => `<div class="wait">${inside}</div>`;
  const s = p.stage === 'stopped' ? p : !p.choice && plugins().find(p => p.stage === 'stopped');
  if (s) return wait(`<h2 title="${esc(s.why)}">${esc(s.name)}出错了</h2><button class="btn" data-again="${esc(s.id)}">重试</button>`);
  if (f) return wait(!f.on ? `<h2>${esc(f.name)}</h2><p class="dim">来自 ${esc(f.from)}</p>` : f.why ? `<h2 title="${esc(f.why)}">下载失败，过一会儿会自动重试</h2>` : `<h2>正在下载${esc(f.whole)}</h2>${progress(f.all ? 1 - f.missing / f.all : 0, `${f.all - f.missing} / ${f.all}`)}`);
  return p.choice ? choice(p.choice) : p.stage === 'starts' ? wait('<p class="dim">正在启动</p>') : '';
}
function foot() {
  const o = open(), c = fn()?.choice, f = lacking(), run = running(), stopped = plugins().find(p => p.stage === 'stopped');
  const starts = plugins().some(p => p.stage === 'starts');
  const state = !run ? '' : stopped ? `<span class="to bad" title="${esc(stopped.why)}">${esc(stopped.name)}出错了</span>` : `<span class="to live ${o.state === 'front' && !starts ? '' : 'waits'}">${starts ? '正在启动' : { gone: '等待游戏', covered: '游戏在后台', front: '引导中' }[o.state]}</span>`;
  const button = run ? '<button class="go stop" id="go">结束</button>' : f && !f.on ? `<button class="go" id="go">下载</button>` : `<button class="go" id="go" ${!o || f || (c ? !left(c) : stopped) ? 'disabled' : ''}>${ARROW}开始</button>`;
  return `<div class="foot">${c && !f ? `<button class="btn big" data-recent>${LIST}收集记录</button>` : ''}${state || '<span class="to"></span>'}${button}</div>`;
}
/** What is left of all that is chosen, and where. */
function sums(c) {
  const n = left(c), { chosen } = areas(c), where = chosen.length < 3 ? chosen.map(a => clear(a.name)).join('、') : `${chosen.length} 个区域`, none = !c.groups.some(g => g.kinds.some(k => k.on));
  return `<div class="sum">${none ? '没有选种类' : `${where && `<span>${esc(where)}</span>`}${n ? `<span><b class="num">${n}</b> 处待收集</span>` : '<span>收完了</span>'}`}</div>`;
}

/* ---- what to collect ---- */
const rest = a => a.left ?? a.all - a.got, within = (all, id) => all.filter(b => b.in === id);
/** What is left where and of what the player has chosen. */
const left = c => sum(c.groups, g => sum(g.kinds, k => k.on ? k.left : 0));
/** The areas, each with those in it. One that holds several stands for them all, and shows them when it is asked to. None of them
 *  chosen means all. */
function areas(c) {
  const all = c.areas.every(a => a.on), chosen = all ? [] : c.areas.filter(a => a.on);
  const rows = c.areas.filter(a => !c.areas.some(b => b.id === a.in)).flatMap(a => {
    const under = within(c.areas, a.id), kids = under.map(b => ({ a: b, own: [b], name: b.name.startsWith(a.name) ? b.name.slice(a.name.length).replace(/^[·\s-]+/, '') || b.name : b.name, sub: true }));
    if (under.length < 2) return [{ a, own: [a], name: a.name }, ...kids];
    const more = S.more.has(a.id);
    return [{ a, own: [a, ...under], name: a.name, more }, ...more ? kids : []];
  });
  return { all, chosen, rows };
}
function choice(c) {
  // Some games have no icons at all: then no empty places for them either.
  const icons = c.groups.some(g => g.kinds.some(k => k.image));
  const kinds = c.groups.map((g, i) => `<div class="gh"><h3>${esc(g.name)}</h3><button class="lnk" data-group="${i}">${g.kinds.every(k => k.on) ? '全不选' : '全选'}</button></div><div class="grid">${g.kinds.map(k => `<button class="k ${k.on ? 'on' : ''} ${k.left ? '' : 'zero'}" data-kind="${esc(k.id)}" aria-pressed="${k.on}">${icons ? image(k.image) : ''}<span>${esc(k.name)}</span><b class="num">${k.left}</b></button>`).join('')}</div>`).join('');
  // Of the areas he has chosen: where the game itself counts more or fewer.
  const { all, chosen } = areas(c), odd = (all ? [] : chosen).flatMap(a => (a.differs || []).map(d => `<p><b>${esc(a.name)} · ${esc(d.name)}</b><span>游戏里已收 <b class="num">${d.game}</b></span><span>这里 <b class="num">${d.here}</b></span></p>`)).join('');
  return `<div class="choice ${c.areas.length > 1 ? '' : 'whole'} ${icons ? '' : 'bare'}">${where(c)}<div class="kinds scroll" data-of="kinds">${odd && `<div class="odds">${odd}</div>`}${kinds}</div></div>`;
}
/** The list of areas at the left. */
function where(c) {
  if (c.areas.length < 2) return '';
  const { all, rows } = areas(c), many = rows.some(r => r.more !== undefined);
  const line = (id, name, n, how, more) => `<div class="ar ${how}"><button class="tick" data-area="${esc(id)}" role="checkbox" aria-checked="${how.includes('some') ? 'mixed' : how.split(' ').includes('on')}" aria-label="${esc(name)}"><span class="box">${TICK}</span></button><button class="nm" data-only="${esc(id)}"><span>${esc(name)}</span><span class="num">${n}</span></button>${more === undefined ? '' : `<button class="more" data-more="${esc(id)}" aria-expanded="${more}" aria-label="${esc(name)}">${svg(7, 12, 'M1 1l5 5-5 5', 'stroke-width="1.8"')}</button>`}</div>`;
  const list = rows.map(({ a, own, name, sub, more }) => {
    const n = sum(own, rest), done = !n && sum(own, b => b.all) > 0 && own.every(b => b.got === b.all), on = !all && own.every(b => b.on), some = !all && !on && own.some(b => b.on);
    return line(a.id, name, done ? '已收完' : n, `${on ? 'on' : some ? 'some' : ''} ${sub ? 'sub' : ''} ${done ? 'done' : ''} ${own.some(b => b.differs?.length) ? 'odd' : ''}`, more);
  }).join('');
  return `<div class="areas scroll ${many ? 'many' : ''}" data-of="areas">${line('', '全部区域', sum(c.areas, rest), `all ${all ? 'on' : 'some'}`)}${list}</div>`;
}
/** All places on the map of the game. The map itself is put in by `render`. */
function chart(p) {
  const c = p.choice, all = map.charts(), q = map.chosen(), known = map.known();
  const about = q && [q.area.name.replace(/·/g, ' '), q.floor, q.at].filter(Boolean).join(' · '), tips = q && [q.way, q.tip, q.told].filter(Boolean);
  const card = q ? `<div class="spot">${q.photo ? `<img src="shelf/${esc(q.photo)}" alt="">` : ''}<div><button class="icon" data-spot="" aria-label="关闭">${CROSS}</button><h3>${esc(q.name || q.kind.name)}</h3><p class="dim">${esc(about)}</p>${q.code ? `<p class="num">${esc(q.code.join(' / '))}</p>` : ''}${tips.map(t => `<p>${esc(t)}</p>`).join('')}<button class="btn ${q.got ? '' : 'main'}" data-mark="${q.i}">${q.got ? '改为未收集' : '标为已收集'}</button></div></div>` : '';
  const which = all.length > 1 ? `<select id="chart" aria-label="地图">${all.map(([i, name]) => `<option value="${i}" ${i === map.chart() ? 'selected' : ''}>${esc(name)}</option>`).join('')}</select>` : '';
  const fog = p.map.ground ? `<span class="fog">${known === undefined ? '' : `已探明 <b class="num">${percent(known)}</b>`}<span>迷雾</span>${lever('data-veil', '迷雾', p.map.veil)}</span>` : '';
  return `<div class="choice ${c.areas.length > 1 ? '' : 'whole'}">${where(c)}<div class="map" id="map"><div class="top">${which}${fog}</div>${card}<div class="zoom"><button class="icon" data-zoom="1.6" aria-label="放大">${PLUS}</button><button class="icon" data-zoom="0.625" aria-label="缩小">${svg(13, 13, 'M0 6.5h13', 'stroke-width="1.7"')}</button></div></div></div>`;
}
/** Those collected in the area that the player looks at. */
const listed = c => (c.recent || []).filter(r => !S.where || r.area === S.where);
/** What is collected: how much, the last ones, which can be taken out, and all of it as a file. */
function sheet(c) {
  const all = c.recent || [], shown = listed(c), out = shown.filter(r => S.out.has(r.id)).length, zones = [...new Set(all.map(r => r.area))].sort((a, b) => a.localeCompare(b, 'zh'));
  const rows = shown.map(r => `<button class="rc tick ${S.out.has(r.id) ? 'on' : ''}" data-out="${esc(r.id)}" role="checkbox" aria-checked="${S.out.has(r.id)}"><span class="box">${TICK}</span>${image(r.image)}<span>${esc(r.name)}<small>${esc([!S.where && clear(r.area), when(r.at)].filter(Boolean).join(' · '))}</small></span></button>`).join('');
  return `<div class="sheet look" role="dialog" aria-modal="true" aria-label="收集记录" style="${look(game())}"><header><h2>收集记录 <span class="dim num">${c.number.join(' / ')}</span></h2><button class="icon" data-recent aria-label="关闭">${CROSS}</button></header>
   ${all.length ? `<div class="picks"><button class="tick ${out && (out === shown.length ? 'on' : 'some')}" data-every role="checkbox" aria-checked="${out ? out === shown.length || 'mixed' : false}"><span class="box">${TICK}</span>全选</button>${zones.length > 1 ? `<select id="where" aria-label="区域"><option value="">全部区域</option>${zones.map(z => `<option value="${esc(z)}" ${z === S.where ? 'selected' : ''}>${esc(clear(z))}</option>`).join('')}</select>` : ''}</div><div class="scroll fill" data-of="recent">${rows}</div>` : '<div class="fill wait"><p class="dim">还没有收集</p></div>'}
   ${noted()}<footer>${out ? `<button class="btn main" data-takeout>移除 ${out} 处</button><button class="btn" data-none>取消</button>` : `<button class="btn" data-do="import">导入</button><button class="btn" data-export ${c.export ? '' : 'disabled'}>导出</button>`}</footer></div>`;
}
/** An answer, in the sheet that it belongs to. */
const noted = () => S.note ? `<p class="say" role="status">${esc(S.note)}${S.back ? '<button class="lnk" data-restore>恢复</button>' : ''}</p>` : '';

/* ---- how it looks in the game ---- */
/** The keys of the program itself. */
const OWN = { moves: { name: '移动面板' }, note: { name: '记下这一刻', tip: '定位出错时按一下，当时的画面会留进日志' } };
const chosenPanel = () => { const l = open()?.panels || []; return l.find(p => p.plugin + '/' + p.id === S.panel) || l[0]; };
/** The panels where they lie on the screen. */
const panels = () => { const now = chosenPanel(); return open().panels.map(p => { const at = p.at; return `<button class="pn ${p === now ? 'on' : ''}" data-panel="${esc(p.plugin + '/' + p.id)}" aria-pressed="${p === now}" aria-label="${esc(p.name)}" style="left:${at.x / at.wide * 100}%;top:${at.y / at.high * 100}%;width:${at.w / at.wide * 100}%">${image(p.image)}</button>`; }).join(''); };
function setting(p, s, name) {
  const at = `data-set="${esc(s.id)}" data-plugin="${esc(p.id)}"`;
  return row(name, s.yes ? lever(at, name, s.value === 'true') : s.choices.length ? seg(at, s.choices, s.value) : `<input class="txt" aria-label="${esc(name)}" ${at} ${s.number ? 'type="number" step="any"' : ''} value="${esc(s.value)}">`);
}
function show() {
  const o = open(), now = chosenPanel(), wide = now ? now.at.wide / now.at.high : 16 / 9, several = plugins().filter(p => p.settings.length).length > 1, art = M.shop.games.find(g => g.id === S.game)?.picture;
  const slider = (id, name, v, a, b) => row(name, `<input type="range" aria-label="${name}" min="${a}" max="${b}" value="${v}" data-slide="${id}"><span class="val num">${v}%</span>`);
  // A setting that is called as a panel belongs to it.
  const of = (p, s) => o.panels.find(q => q.plugin === p.id && q.id === s.id), all = plugins().flatMap(p => p.settings.map(s => [p, s]));
  const panel = now ? `<h3>${esc(now.name)}${now.own ? '<button class="lnk" data-reset>还原</button>' : ''}</h3>${slider('size', '大小', Math.round(now.size * 100), 60, 200)}${slider('shade', '底色', Math.round(now.shade * 100), 0, 100)}${all.filter(([p, s]) => of(p, s) === now).map(([p, s]) => setting(p, s, s.name)).join('')}` : '';
  const keys = plugins().flatMap(p => p.keys.map(k => ({ ...k, plugin: p.id }))).concat(o.keys.map(k => ({ ...k, plugin: '', ...OWN[k.id] }))).map(k => {
    const asks = S.key?.plugin === k.plugin && S.key.id === k.id;
    return row(k.name, `<button class="key ${asks ? 'asks' : ''}" data-key="${esc(k.id)}" data-plugin="${esc(k.plugin)}" aria-label="${esc(k.name)}">${asks ? '按下新的组合' : (k.taken ? '<span class="bad">被其他程序占用</span>' : '') + k.press.split('+').map(t => `<kbd>${esc(t)}</kbd>`).join('')}</button>`, k.tip);
  }).join('');
  const fetches = o.fetch.map(f => row(`下载${f.name}`, lever(`data-fetch="${esc(f.plugin)}"`, `下载${f.name}`, f.on), f.from)
    + (f.on && f.live ? row(`${f.name.split('、')[0]}数据`, `<span class="dim" title="${esc(f.live.why)}">${f.live.busy ? '更新中' : f.live.why ? '更新失败' : when(f.live.at)}</span><button class="lnk" data-data="${esc(f.plugin)}" ${f.live.busy ? 'disabled' : ''}>更新</button>` ) : '')).join('');
  return `<div class="show"><div class="stage"><div><div id="screen" data-wide="${wide}">${pic(game(), '', game().seen || game().picture)}<div id="panels">${panels()}</div></div></div></div><div class="opts scroll" data-of="opts">${panel}${keys && `<h3>快捷键</h3>${keys}`}<h3>其他</h3>${all.filter(([p, s]) => !of(p, s)).map(([p, s]) => setting(p, s, several ? `${p.name} · ${s.name}` : s.name)).join('')}${fetches}${row('窗口背景', seg('data-ground', [...art ? [['art', '官方图']] : [], ['seen', '游戏画面'], ['own', '自选'], ['none', '无']], !art && game().ground === 'art' ? 'seen' : game().ground))}</div></div>`;
}

/* ---- the plaza: what there is for which game ---- */
const guest = id => M.guests.all.find(q => q.id === id);
/** What a plugin is for, see TAGS in words.rs. One that is not known here is passed over. */
const TAGS = { collect: '收集', fight: '战斗', puzzle: '解谜', build: '养成', timer: '计时', count: '统计', tool: '工具' };
/** What a game is called, also one that only somebody else's plugin brings. */
const called = g => (M.games.find(m => m.id === g) || M.shop.games.find(m => m.id === g) || M.guests.all.find(q => q.brings && q.games.includes(g)))?.name || g;
/** Every plugin looks the same: its picture, below it its name and the one thing to do with it. The rest is behind it. */
const cover = (g, word, file, name, small, does, { tags = [], info = '', title = '', off = false } = {}) => `<div class="cv ${off ? 'off' : ''} ${info ? 'opens' : ''}" title="${esc(title)}">${pic(g, word, file)}${tags.length ? `<div class="tags">${tags.map(t => `<i>${t}</i>`).join('')}</div>` : ''}${info ? `<button class="all" data-info="${esc(info)}" aria-label="${esc(name)}"></button>` : ''}
    <div class="ft"><div><h3>${esc(name)}</h3><p>${small}</p></div>${does}</div></div>`;
/** One that somebody else has made. */
function theirs(q) {
  // Among those of one game it stands with that one's picture.
  const [g, ...more] = [...q.games].sort((a, b) => (b === S.ofgame) - (a === S.ofgame)), own = g && (M.games.find(m => m.id === g) || M.shop.games.find(m => m.id === g)) || { id: q.id, name: q.name };
  const does = !q.there ? `<button class="btn main" data-add="${esc(q.id)}" data-how="community" title="${mb(q.size)}">下载</button>` : q.new ? `<button class="btn main" data-add="${esc(q.id)}" data-how="id" title="${esc(q.new)}">更新</button>`
    : q.brings ? `<button class="btn" data-enter="${esc(g)}">进入</button>` : g ? lever(`data-use="${esc(q.id)}"`, q.name, q.on.length) : '';
  const small = [q.author, S.ofgame ? '' : !g ? '没有适用的游戏' : more.length ? `${called(g)}等 ${q.games.length} 个游戏` : called(g)].filter(Boolean).map(esc).join(' · ');
  return cover(own, [...q.name][0], q.cover || own.picture || M.shop.games.find(m => m.id === g)?.picture, q.name, small, does, { tags: [q.community ? '社区' : '导入', ...q.tags.map(t => TAGS[t]).filter(Boolean)], info: q.id, off: q.there && !q.brings && !q.on.length });
}
/** A dialog about one plugin. */
const about = (head, body, foot) => `<div class="dlg guest box2 look" role="dialog" aria-modal="true" aria-label="${esc(head)}" style="${look(null)}"><header><h2>${esc(head)}</h2><button class="icon" data-shut aria-label="关闭">${CROSS}</button></header><div class="fb">${body}</div><footer>${foot}</footer></div>`;
/** What it does, as the program has read it in the package. `more`: only what is new. */
function facts(q, d, games, more = '') {
  const line = (name, all) => all?.length ? `<div class="row"><span class="dim">${name}</span><span>${all.join('')}</span></div>` : '', words = l => l.map(t => `<b>${esc(t)}</b>`);
  return `<p class="dim">${[q.author, q.old && q.old !== q.version ? `${q.old} → ${q.version}` : q.version].filter(Boolean).map(esc).join(' · ')}</p>${q.about ? `<p>${esc(q.about)}</p>` : ''}
    <div class="facts">${line('用于', d.window ? words(d.window) : games.length ? words(games) : ['没有适用的游戏'])}${line(`${more}按键`, d.keys.map(([name, key]) => `<b>${esc(name)} <kbd>${esc(key)}</kbd></b>`))}${line(`${more}下载来源`, words(d.from))}${line('仓库', q.repo ? words([q.repo]) : [])}</div>`;
}
function info(q) {
  return about(q.name, facts(q, q.does, q.games.map(called)), q.there ? `<button class="btn big" data-delete="${esc(q.id)}">删除</button>` : `<button class="btn main big" data-add="${esc(q.id)}" data-how="community">下载</button>`);
}
function adding() {
  const n = M.guests.now, c = n?.card;
  if (c) {
    const d = c.new && (c.new.keys.length || c.new.from.length || c.new.window) ? c.new : c.does;
    return about(c.name, facts(c, d, c.games, d === c.new ? '新增' : ''), `${c.community ? '' : '<span class="bad">未经审核，只安装你信任的</span>'}<button class="btn big" data-shut>取消</button><button class="btn main big" data-accept>${c.old ? '更新' : '安装'}</button>`);
  }
  if (n && !n.fault) return about(n.what, `<div class="wait">${n.done === null ? '<p class="dim">正在下载</p>' : progress(n.done)}</div>`, '<button class="btn big" data-shut>取消</button>');
  return about('导入插件', `<input id="repo" aria-label="GitHub 仓库地址" placeholder="GitHub 仓库地址" maxlength="200" spellcheck="false">${n ? `<p class="bad" role="alert" title="${esc(n.fault.why)}">${esc(n.fault.say)}${n.fault.far ? '，可以选择已经下载好的插件包' : ''}</p>` : ''}`,
    '<button class="btn big" data-add="" data-how="file">选择文件</button><button class="btn main big" data-add="" data-how="repo" id="fetch">下载</button>');
}
/** All there is, ours first, and by which game and which tag the player finds it. */
function stock(act) {
  const s = M.shop, word = g => [...g.name.split(/[：:]/).pop()][0], small = l => l.filter(Boolean).map(esc).join(' · ');
  const ours = s.games.flatMap(g => { const own = M.games.find(m => m.id === g.id) || g; return g.plugins.map(q => ({ games: [g.id], tags: q.tags, card: () => cover(own, word(g), g.picture || own.picture, S.ofgame ? q.name : g.name, small([S.ofgame ? '官方' : q.name, q.trial && '测试版']) + (q.why ? ' · <span class="bad">下载失败</span>' : ''), `<div class="do">${act(g, q)}</div>`, { title: q.versions }) })); });
  const others = [...M.guests.all].sort((a, b) => b.there - a.there).map(q => ({ games: q.games, tags: q.tags, card: () => theirs(q) }));
  // What cannot be used has no game and no tag.
  const bad = known => s.bad.filter(b => !!b.known === known).map(b => ({ games: [], tags: [], card: () => cover({ id: b.id }, known ? [...b.name][0] : '?', '', b.name, `<span class="bad">${known ? esc(b.why) : '读不出来'}</span>`, known ? `<button class="btn" data-delete="${esc(b.id)}">删除</button>` : '', { title: b.why }) }));
  return [[...ours, ...bad(false)], [...others, ...bad(true)]];
}
function plaza() {
  const s = M.shop, busy = s.games.some(g => g.plugins.some(q => q.done !== null));
  const act = (g, q) => {
    const at = `data-game="${esc(g.id)}" data-id="${esc(q.id)}"`, menu = `${g.id}/${q.id}`, more = q.there && q.listed ? `<button class="icon" data-menu="${esc(menu)}" aria-label="更多" aria-expanded="${S.menu === menu}">${DOTS}</button>${S.menu === menu ? `<div class="menu"><button data-remove ${at}>删除</button></div>` : ''}` : '';
    if (q.done !== null) return progress(q.done);
    const get = q.there && !q.new ? '' : q.early ? '<span class="dim">先更新浮标</span>' : `<button class="btn main" data-get ${at} title="${esc(q.why || mb(q.size))}">${q.why ? '重试' : q.there ? '更新' : '下载'}</button>`;
    return (get || `<button class="btn" data-enter="${esc(g.id)}">进入</button>`) + more;
  };
  const [ours, others] = stock(act), all = [...ours, ...others], games = [...new Set(all.flatMap(x => x.games))];
  if (!games.includes(S.ofgame)) S.ofgame = '';
  const of = l => l.filter(x => !S.ofgame || x.games.includes(S.ofgame)), tags = Object.keys(TAGS).filter(t => of(all).some(x => x.tags.includes(t)));
  if (!tags.includes(S.oftag)) S.oftag = '';
  const draw = l => of(l).filter(x => !S.oftag || x.tags.includes(S.oftag)).map(x => x.card()).join(''), pick = (what, l) => l.map(([v, name]) => `<button data-${what}="${esc(v)}" class="${S[what] === v ? 'on' : ''}" aria-pressed="${S[what] === v}">${esc(name)}</button>`).join('');
  const first = draw(ours), theirs = draw(others), cards = all.length && (tags.length > 1 ? `<div class="chips">${pick('oftag', [['', '全部'], ...tags.map(t => [t, TAGS[t]])])}</div>` : '') + first + (first && theirs && !S.ofgame ? '<h2>大家写的插件</h2>' : '') + theirs;
  const list = cards ? `<div class="shelf scroll" data-of="shelf">${cards}</div>` : `<div class="wait">${s.why ? `<h2 title="${esc(s.why)}">连不上插件广场</h2><button class="btn" data-do="look">重试</button>` : `<p class="dim">${s.looks || !s.known ? '正在加载' : '暂时没有能用的游戏'}</p>`}</div>`;
  return `<div class="plaza fill"><div class="head"><h1>插件广场</h1>${M.games.length ? '' : `<span class="dim">免费使用 · QQ 群 ${GROUP}</span>`}${cards && s.why ? `<button class="lnk" data-do="look" title="${esc(s.why)}">连不上，重试</button>` : ''}<button class="lnk" data-do="folder">插件文件夹</button><button class="btn" data-adds>导入插件</button>${s.news > 1 && !busy ? '<button class="btn main" data-renew="plugins">全部更新</button>' : ''}</div>${games.length > 1 ? `<div class="tabs">${pick('ofgame', [['', '全部'], ...games.map(g => [g, called(g)])])}</div>` : ''}${list}</div>`;
}

/* ---- the frame ---- */
const MARK = '<span class="mark"><svg width="15" height="22" viewBox="0 0 17 24" stroke-width="1.700"><path d="M8.5 20V2"/><path d="M8.5 2h7v5h-7" fill="currentColor"/><ellipse cx="8.5" cy="20" rx="7.500" ry="3"/></svg>浮标</span>';
const GEAR = '<svg width="18" height="18" viewBox="0 0 18 18"><circle cx="9" cy="9" r="5.300" stroke-width="1.600"/><circle cx="9" cy="9" r="7.300" stroke-width="2.200" stroke-dasharray="2.600 3.133" stroke-dashoffset="1.300"/><circle cx="9" cy="9" r="1.900" stroke-width="1.400"/></svg>';
function chromeOf() {
  // Where one is on the left, where one can go from anywhere on the right.
  const up = S.view === 'plaza' ? M.games.length && (M.games.find(g => g.id === (only() || S.from))?.name || '全部游戏') : S.view === 'game' && !only() && '全部游戏', p = M.shop.program;
  return (up ? `<button id="back">${LEFT}${esc(up)}</button>` : MARK)
    + `<div id="right"><button class="at" data-feedback>反馈${(M.feedback.code || M.feedback.why) && !S.fb ? '<i></i>' : ''}</button>${S.view !== 'plaza' && M.games.length ? `<button class="at" data-plaza>插件广场${M.shop.news ? `<b class="num">${M.shop.news}</b>` : ''}</button>` : ''}<button class="at" data-settings aria-label="设置" title="设置">${GEAR}${p.new && p.done == null ? '<i></i>' : ''}</button><button id="mi" aria-label="最小化">${svg(11, 11, 'M0 5.5h11')}</button><button id="x" aria-label="关闭">${svg(11, 11, 'M.5.5l10 10m0-10-10 10')}</button></div>`;
}
/** What lies over the page, the most urgent alone: its kind and itself. */
function above() {
  const box = (inside, role) => `<div class="box2 look" style="${look(S.view === 'game' ? game() : null)}" role="${role}">${inside}</div>`, c = S.view === 'game' && fn()?.choice;
  if (S.sure) return ['ask', box(`<h2>${esc(S.sure.text)}</h2><p>${esc(S.sure.small)}</p><div><button class="btn" data-sure="0">取消</button><button class="btn main" data-sure="1">${esc(S.sure.word)}</button></div>`, 'dialog')];
  if (S.ask) return ['ask', box(`<h2>要下载${S.ask.map(f => `「${esc(f.name)}」`).join('、')}吗？</h2><p>来自 ${[...new Set(S.ask.map(f => esc(f.from)))].join('、')}</p><div><button class="btn" data-let="0">不用</button><button class="btn main" data-let="1">下载</button></div>`, 'dialog')];
  if (S.add || M.guests.now) return ['mid', adding()];
  if (guest(S.info)) return ['mid', info(guest(S.info))];
  if (S.notes) return ['mid', notes()];
  if (S.fb) return ['mid', feedback()];
  if (S.set) return ['', settings()];
  if (S.recent && c) return ['', sheet(c)];
  if (S.note) return ['note', box(esc(S.note), 'status')];
  if (M.crashed) return ['note', box(`上次意外退出<button class="btn" data-feedback>反馈</button><button class="lnk" data-do="calm">忽略</button>`, 'status')];
  return ['', ''];
}
/** The focused control stays focused when it is drawn anew. */
const tag = e => !e || e === document.body ? null : e.id ? '#' + e.id : Object.entries(e.dataset).map(([k, v]) => `[data-${k}="${CSS.escape(v)}"]`).join('') || null;
let drawn = [], was = '';
function render(anew) {
  if (mapped()) map.take(fn(), open().pictures, colors(game()));
  const at = [S.view, S.view === 'game' ? tab() : ''].join('/'), moves = at !== was, [kind, lies] = above();
  const all = [{ pick, game: page, plaza }[S.view](), chromeOf(), kind + lies, look(S.view === 'game' ? game() : null)];
  if (!anew && all.every((t, i) => t === drawn[i])) return;
  const on = document.activeElement, caret = ['words', 'contact', 'repo'].includes(on?.id) ? [on.selectionStart, on.selectionEnd] : null, focus = tag(on), kept = new Map($$('.scroll').map(e => [e.dataset.of, e.scrollTop])), over0 = drawn[2];
  view.style.cssText = bar.style.cssText = all[3]; view.className = 'look' + (moves ? ' in' : ''); bar.className = 'look';
  if (all[0] !== drawn[0]) { view.innerHTML = all[0]; shape(); const e = $('#map'); if (e) map.into(e); }
  if (all[1] !== drawn[1]) bar.innerHTML = all[1];
  if (all[2] !== over0) { over.className = kind + (over0?.length > 4 ? '' : ' in'); over.innerHTML = lies; fill(); }
  drawn = all; was = at;
  if (!moves) for (const e of $$('.scroll')) e.scrollTop = kept.get(e.dataset.of) || 0;
  if (S.ask || S.sure) ($(focus || ':not(*)', over) || $('.main', over)).focus(); else if (focus && !document.activeElement?.matches(focus)) $(focus, win)?.focus({ preventScroll: true });
  if (caret && document.activeElement !== on && tag(document.activeElement) === focus) document.activeElement.setSelectionRange(...caret);
}
function size() { const k = Math.min(innerWidth / 1180, innerHeight / 760); win.style.zoom = Math.min(1.6, Math.max(1, k)); win.classList.toggle('small', k < .9); shape(); map.redraw(); }
/** The game's screen as large as its place allows, in its own shape. */
function shape() { const s = $('#screen'); if (!s) return; const { clientWidth: w, clientHeight: h } = s.parentNode, wide = +s.dataset.wide, own = Math.min(w, h * wide); s.style.width = own + 'px'; s.style.height = own / wide + 'px'; }
/** For what is drawn and not laid out. */
function colors(g) { const own = COLOR.test(g?.face?.shade) ? g.face.shade : '#0c1317', [, c, h] = lch(own); return { accent: COLOR.test(g?.face?.accent) ? g.face.accent : '#f0cd84', disc: `rgb(${rgb(.2, Math.min(c, .022), h)})`, veil: rgb(.235, Math.min(c, .022), h).split(' ').map(Number) }; }
/** To another page. The panels are painted only while they are seen. */
function go(to, o = {}) {
  const seen = () => S.view === 'game' && !!open() && tab() === SHOW, before = seen();
  if (to === 'pick' && S.view !== 'pick') S.first = foremost();
  Object.assign(S, { recent: false, set: false, key: null, menu: '' }, o, { view: to });
  if (seen() !== before) tell({ do: 'panels', on: !before });
  render();
}
function enter(id) { S.stuck = ''; if (id !== S.game) map.forget(); tell({ do: 'enter', game: id }); go('game', { game: id, tab: '', panel: '' }); }
/** To the games. Without any, to where they are to be had. */
function home() { if (!M.games.length) DO.plaza(); else if (only()) enter(only()); else { go('pick'); tell({ do: 'leave' }); } }

/* ---- from the host ---- */
let wait = 0, next = null, began = false;
/** What was just changed here is already drawn; what the host sends until it has taken it in would flicker. */
function mine(change) { change?.(); wait = performance.now() + 400; render(); setTimeout(() => next && take(next), 420); }
function take(m) {
  if (began && (performance.now() < wait || S.drag)) { next = m; if (S.drag && m.open) { M = m; const e = $('#panels'); if (e) e.innerHTML = panels(); } return; }
  next = null;
  // It has arrived: what comes next is another.
  if (m.feedback.code && !M.feedback.code) S.words = '';
  if (M.guests.now && !m.guests.now) S.add = false;
  M = m;
  if (m.says[0] > S.said) { S.said = m.says[0]; S.note = m.says[1]; clearTimeout(take.note); take.note = setTimeout(() => { S.note = ''; render(); }, S.back ? 12000 : 6000); if (S.view === 'game' && !open()) { if (only()) S.stuck = S.note; else S.view = 'pick'; } }
  if (!began) {
    began = true; S.first = foremost(); S.words = m.feedback.text; S.contact = m.feedback.contact;
    // A game that is open is guided: the window was closed meanwhile.
    if (m.open) Object.assign(S, { view: 'game', game: m.open.game });
    // Only what is known by now: a list that comes later would step between the player and what he does.
    S.notes = !running() && !m.notes.quiet;
  }
  if (!M.games.some(g => g.id === S.first)) S.first = foremost();
  if (S.view === 'game' ? !game() : S.view === 'pick' && M.games.length < 2) home(); else render();
}
chrome.webview.addEventListener('message', e => take(e.data));

/* ---- from the player ---- */
function back() {
  if (S.view === 'pick' || S.view === 'game' && only() || !M.games.length) return false;
  if (S.view === 'plaza' && open() && S.from === S.game && game()) go('game'); else home();
  return true;
}
/** Shuts what lies on top, or goes back; false: there is nothing to leave. A phone's button for it asks too. */
function leave() {
  if (S.add || M.guests.now || S.info) { DO.shut(); return true; }
  if (S.notes) { DO.notes(); return true; }
  if (S.fb && !S.ask && !S.sure) { S.log !== null ? DO.logs({ logs: '' }) : DO.feedback(); return true; }
  for (const [k, none] of [['ask', null], ['sure', null], ['menu', ''], ['set', false]]) if (S[k]) { S[k] = none; render(); return true; }
  if (S.recent) { S.out.size ? DO.none() : DO.recent(); return true; }
  return back();
}
window.leave = leave;
function run() {
  if (running()) return tell({ do: 'start', on: false });
  const f = lacking();
  if (f) return f.on || mine(() => { f.on = true; tell({ do: 'fetch', plugin: f.plugin, on: true }); });
  const ask = open().fetch.filter(f => f.on === null);
  if (ask.length) { S.ask = ask; return render(); }
  tell({ do: 'start', on: true });
}
const change = (id, list, on) => { const p = fn().id; for (const x of list) if (x.on !== on(x)) { x.on = on(x); tell({ do: 'page', plugin: p, id, value: { id: x.id, on: x.on } }); } };
/** An area is put to those chosen or taken from them; with `only` it stays alone, and a second time brings all back. */
function area(id, only) {
  const all = fn().choice.areas, whole = all.every(a => a.on), under = within(all, id), own = new Set(under.length > 1 ? [id, ...under.map(a => a.id)] : [id]);
  const alone = !whole && all.every(a => a.on === own.has(a.id)), to = whole || !all.every(a => a.on || !own.has(a.id));
  let on = a => only ? !alone && own.has(a.id) : own.has(a.id) ? to : !whole && a.on;
  if (!id || !all.some(on)) on = () => true;
  const want = new Map(all.map(a => [a.id, on(a)]));
  if (only && under.length > 1 && !alone) S.more.add(id);
  mine(() => change('area', all, a => want.get(a.id)));
}
const DO = {
  plaza: () => { tell({ do: 'plaza' }); go('plaza', { from: S.view === 'game' ? S.game : only() }); },
  enter: d => enter(d.enter),
  tab: d => go('game', { tab: d.tab }),
  again: d => tell({ do: 'again', plugin: d.again }),
  area: d => area(d.area, false), only: d => { area(d.only, true); if (mapped()) map.fly(d.only); },
  more: d => { S.more.has(d.more) ? S.more.delete(d.more) : S.more.add(d.more); render(); },
  group: d => { const l = fn().choice.groups[d.group].kinds, on = !l.every(k => k.on); mine(() => change('kind', l, () => on)); },
  kind: d => mine(() => { const g = fn().choice.groups.find(g => g.kinds.some(k => k.id === d.kind)); change('kind', g.kinds, k => k.id === d.kind ? !k.on : k.on); }),
  spot: () => map.choose(null),
  zoom: d => map.zoom(+d.zoom),
  veil: () => mine(() => { const p = fn(); p.map.veil = !p.map.veil; tell({ do: 'page', plugin: p.id, id: 'veil', value: { on: p.map.veil } }); }),
  mark: d => { const q = map.chosen(), p = fn(); if (!q) return; tell({ do: 'page', plugin: p.id, id: 'mark', value: { id: q.id, got: !q.got } }); map.mark(+d.mark, !q.got); wait = performance.now() + 400; render(true); setTimeout(() => next && take(next), 420); },
  feedback: () => {
    kept(); S.fb = !S.fb; S.note = '';
    if (M.crashed) { M.crashed = false; tell({ do: 'calm' }); }
    if (S.log !== null) { S.log = null; tell({ do: 'logs', on: false }); }
    // Once seen it is over: next time the page is for something new.
    if (!S.fb && (M.feedback.code || M.feedback.why)) mine(() => { M.feedback.code = M.feedback.why = null; tell({ do: 'seen' }); });
    render();
    if (S.fb && !matchMedia('(pointer:coarse)').matches) $('#words')?.focus();
  },
  notes: () => { S.notes = !S.notes; render(); },
  read: () => mine(() => { M.notes.quiet = !M.notes.quiet; tell({ do: 'read', on: M.notes.quiet }); }),
  shot: () => file.click(),
  unshot: d => mine(() => { M.feedback.pictures = M.feedback.pictures.filter(p => p.id !== d.unshot); tell({ do: 'unshot', id: d.unshot }); }),
  log: () => mine(() => { M.feedback.log = !M.feedback.log; keep(true); }),
  logs: d => { kept(); S.log = d.logs ? '' : null; fill.of = null; tell({ do: 'logs', on: !!d.logs }); if (!d.logs) M.feedback.runs = []; render(); },
  post: () => { keep(true); S.note = ''; mine(() => { M.feedback.sends = 0; M.feedback.why = null; tell({ do: 'send' }); }); },
  settings: () => { S.set = !S.set; S.copied = false; render(); },
  copy: d => { navigator.clipboard?.writeText(d.copy).catch(() => {}); S.copied = true; render(); },
  recent: () => { Object.assign(S, { recent: !S.recent, where: '', back: false, note: '' }); S.out.clear(); render(); },
  /** With Shift all from the one before. */
  out: (d, e) => { const l = listed(fn().choice).map(r => r.id), on = !S.out.has(d.out), a = l.indexOf(d.out), b = e.shiftKey ? l.indexOf(S.last) : -1; for (const id of b < 0 ? [d.out] : l.slice(Math.min(a, b), Math.max(a, b) + 1)) on ? S.out.add(id) : S.out.delete(id); S.last = d.out; render(); },
  every: () => { const l = listed(fn().choice), on = !l.every(r => S.out.has(r.id)); S.out = new Set(on ? l.map(r => r.id) : []); render(); },
  none: () => { S.out.clear(); render(); },
  takeout: () => mine(() => { const p = fn(), ids = listed(p.choice).filter(r => S.out.has(r.id)).map(r => r.id); p.choice.recent = p.choice.recent.filter(r => !S.out.has(r.id)); S.out.clear(); Object.assign(S, { back: true, note: '' }); if (!listed(p.choice).length) S.where = ''; tell({ do: 'page', plugin: p.id, id: 'back', value: { ids } }); }),
  restore: () => { Object.assign(S, { back: false, note: '' }); tell({ do: 'page', plugin: fn().id, id: 'restore', value: {} }); render(); },
  export: () => { S.back = false; const p = fn(), t = new Date(); tell({ do: 'export', plugin: p.id, file: p.choice.export, name: `${game().name}收集进度 ${t.getFullYear()}-${t.getMonth() + 1}-${t.getDate()}` }); },
  panel: d => { S.panel = d.panel; render(); },
  reset: () => { const p = chosenPanel(); tell({ do: 'put', plugin: p.plugin, id: p.id }); },
  key: d => { S.key = S.key?.id === d.key && S.key.plugin === d.plugin ? null : { id: d.key, plugin: d.plugin }; render(); },
  set: d => mine(() => { const s = plugins().find(p => p.id === d.plugin).settings.find(s => s.id === d.set); s.value = d.value ?? String(s.value !== 'true'); tell({ do: 'set', plugin: d.plugin, id: d.set, value: s.value }); }),
  fetch: d => mine(() => { const f = open().fetch.find(f => f.plugin === d.fetch); f.on = !f.on; tell({ do: 'fetch', plugin: d.fetch, on: f.on }); }),
  data: d => mine(() => { open().fetch.find(f => f.plugin === d.data).live.busy = true; tell({ do: 'data', plugin: d.data }); }),
  ground: d => tell({ do: 'ground', game: S.game, how: d.value }),
  quiet: () => mine(() => { M.shop.quiet = !M.shop.quiet; tell({ do: 'quiet', on: M.shop.quiet }); }),
  renew: d => tell({ do: 'renew', what: d.renew }),
  adds: () => { S.add = true; S.repo = ''; render(); $('#repo')?.focus(); },
  /** A file is asked for by the window; until there is one nothing changes. */
  add: d => { const go = { do: 'add', how: d.how, [d.how]: d.how === 'repo' ? S.repo : d.add }; S.add = true; S.info = ''; d.how === 'file' ? tell({ do: 'add', how: 'file' }) : mine(() => { M.guests.now = { what: d.how === 'repo' ? S.repo.trim() : guest(d.add).name, done: null, fault: null, card: null }; tell(go); }); },
  shut: () => mine(() => { S.add = false; S.info = ''; if (M.guests.now) { M.guests.now = null; tell({ do: 'refuse' }); } }),
  accept: () => mine(() => { S.add = false; M.guests.now = null; tell({ do: 'accept' }); }),
  /** In all the games that it fits. */
  use: d => mine(() => { const q = guest(d.use), on = !q.on.length; q.on = on ? [...q.games] : []; for (const game of q.games) tell({ do: 'use', game, id: q.id, on }); }),
  info: d => { S.info = d.info; render(); },
  ofgame: d => { S.ofgame = d.ofgame; S.oftag = ''; render(); $('.shelf').scrollTop = 0; },
  oftag: d => { S.oftag = d.oftag; render(); $('.shelf').scrollTop = 0; },
  delete: d => { S.info = ''; S.sure = { text: `删除「${(guest(d.delete) || M.shop.bad.find(b => b.id === d.delete)).name}」？`, small: '记录会留着，重新安装后还在', word: '删除', tell: { do: 'delete', id: d.delete } }; render(); },
  menu: d => { S.menu = S.menu === d.menu ? '' : d.menu; render(); },
  get: d => tell({ do: 'get', game: d.game, id: d.id }),
  remove: d => { const g = M.shop.games.find(g => g.id === d.game), q = g.plugins.find(q => q.id === d.id); S.menu = ''; S.sure = { text: `删除${g.name}的「${q.name}」插件？`, small: '记录会留着，重新下载后还在', word: '删除', tell: { do: 'remove', game: g.id, id: q.id } }; render(); },
  sure: d => { const s = S.sure; S.sure = null; if (d.sure === '1') tell(s.tell); render(); },
  let: d => { for (const f of S.ask) { f.on = d.let === '1'; tell({ do: 'fetch', plugin: f.plugin, on: f.on }); } S.ask = null; render(); tell({ do: 'start', on: true }); },
  do: d => { S.back = false; tell({ do: d.do, plugin: fn()?.id }); },
};
/** Whoever marks words and lets go outside has not clicked there. */
let down = null;
document.addEventListener('pointerdown', e => { down = e.target; }, true);
document.addEventListener('click', e => {
  const b = e.target.closest('button'), d = b?.dataset;
  if (S.menu && !d?.menu && d?.remove === undefined) { S.menu = ''; render(); if (!b) return; }
  if (!b) { if (S.add || M.guests.now) return; if (S.info && !S.sure) return e.target === over && down === over && DO.shut(); if (S.notes) return e.target === over && down === over && DO.notes(); if (S.fb) return e.target === over && down === over && DO.feedback(); if (e.target === over && !S.ask && !S.sure && (S.set || S.recent)) S.set ? DO.settings() : DO.recent(); return; }
  if (S.key && !d.key) { S.key = null; if (!Object.keys(d).length) render(); }
  if (b.id === 'x') kept();
  if (b.id === 'x') return tell({ do: 'close' });
  if (b.id === 'mi') return tell({ do: 'minimize' });
  if (b.id === 'back') return back();
  // The second click of a double click would take back the first.
  if (b.id === 'go') return e.detail < 2 && run();
  if (e.detail > 1 && (d.do || d.renew || d.post !== undefined)) return;
  // Some have `game`, `id`, `plugin` and `value` besides what they do.
  const what = Object.keys(d).find(k => DO[k]); if (what) DO[what](d, e);
});
document.addEventListener('change', e => { if (e.target.id === 'run') { S.log = e.target.value; return render(); } if (e.target.id === 'chart') return map.see(e.target.value); if (e.target.id === 'where') { S.where = e.target.value; S.out.clear(); return render(); } const d = e.target.dataset; if (d.slide) { S.drag = false; send.now?.(); if (next) take(next); } else if (d.set) tell({ do: 'set', plugin: d.plugin, id: d.set, value: e.target.value }); });
/** Every change of a slider is painted anew by the host, so not more than it can keep up with. */
function send(m) { send.now = () => { clearTimeout(send.timer); send.timer = 0; send.now = null; tell(m); }; if (!send.timer) send.timer = setTimeout(() => send.now?.(), 60); }
document.addEventListener('input', e => {
  const i = e.target;
  if (i.id === 'repo') { S.repo = i.value; return sendable(); }
  if (i.id === 'words' || i.id === 'contact') { S[i.id] = i.value; sendable(); return keep(); }
  if (!i.dataset.slide) return;
  S.drag = true; i.nextElementSibling.textContent = i.value + '%';
  const p = chosenPanel(), v = n => $(`[data-slide=${n}]`).value / 100;
  send({ do: 'put', plugin: p.plugin, id: p.id, size: v('size'), shade: v('shade') });
});
const KEY = { PageUp: 'PageUp', PageDown: 'PageDown', End: 'End', Home: 'Home', ArrowLeft: 'Left', ArrowUp: 'Up', ArrowRight: 'Right', ArrowDown: 'Down', Insert: 'Insert', Delete: 'Delete' };
function pressed(e) {
  const c = e.code, last = /^Key([A-Z])$/.exec(c)?.[1] || /^Digit(\d)$/.exec(c)?.[1] || (/^Numpad(\d)$/.test(c) ? 'Num' + c.slice(-1) : /^F\d+$/.test(c) ? c : KEY[c]);
  if (!last) return null;
  // Without these the game itself may need it.
  if (!e.ctrlKey && !e.altKey && !/^(F|Num)\d/.test(last)) return null;
  return [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', last].filter(Boolean).join('+');
}
addEventListener('keydown', e => {
  if (S.key) {
    e.preventDefault();
    if (e.key === 'Escape') { S.key = null; return render(); }
    const press = pressed(e); if (!press) return;
    tell({ do: 'key', plugin: S.key.plugin, id: S.key.id, press }); S.key = null; return render();
  }
  if (e.key === 'Escape') leave();
  if (e.key === 'Enter' && e.target.id === 'repo' && !e.isComposing) $('#fetch')?.click();
});
// He may have put a plugin into the folder.
addEventListener('focus', () => { if (S.view !== 'game') tell({ do: 'scan' }); });
addEventListener('blur', kept);
addEventListener('pagehide', kept);
addEventListener('resize', size);
size(); tell({ do: 'hello' });

// The map: the ground with what is left on it, one place, the floors, the areas and worlds, and the way. The ground itself is ground.js.
// Each side of it answers one question: above at the left where one is, at the right how high and how near, below that in which order
// and that he is led (lead.js), at the left edge what is to be collected, a drawer (runs.js), and below that how far one has come, the record (caps.js).
// Each opens where it stands.
import { $, $$, I, M, S, called, esc, game, percent, phone, round, sign, tip } from './base.js';
import { collect, hear, hold, land, mark, onout, ontap, say, there } from './land.js';
import { his, mine, paint, pile, read, set } from './own.js';
import { open as edit } from './edit.js';
import * as mark_ from './mark.js';
import * as net from './commons.js';
import * as runs from './runs.js';
import * as caps from './caps.js';
import * as lead from './lead.js';
import { thick } from './space.js';

/** What is seen over the ground: '', 'floors', 'worlds', 'runs', 'caps' or 'way'. */
let sub = '';
/** Whether what is written at the place has all the room beside it; and the place to be opened as soon as the map is here. */
let talk = false, want = '';
let large = '', root, find = null, back = false, step = 0, floors = [], eyes = [], worlds = [], past = false, whole = false, seek = false, undo = null, more = null;
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
/** Whether he sees what has grown again, and not what was never collected. */
export const again = () => back;
/** What is left, or what has grown again. */
export const swap = on => { back = on; land.mode(on); };
export const both = () => { const l = land.all().kinds; return l.some(k => k.again) && l.some(k => !k.again); };
/** The area he looks at; a way goes through all of them. */
const part = () => sub === 'way' && !land.chosen() ? null : now_ ? now_.area : land.area();
/** What the ground is asked for once while the page is written, and not for every line of it. */
let now_ = null;
/** The names of this area and of all that lie in it. */
const inside_ = a => { const all = land.all(), own = new Set(), go = i => { own.add(all.areas[i].id); all.areas[i].kids.forEach(go); }; go(a); return own; };
/** The areas of a world that have something in them: the largest, or where one has all of it, those in that. */
export function regions(w) { const all = land.all(), n = all.area[w], has = i => n[i][1]; let l = all.areas.map((_, i) => i).filter(i => all.areas[i].up === undefined && has(i)); while (l.length === 1) l = all.areas[l[0]].kids.filter(has); return l; }
/** The one area that he collects in, if it is one. */
function only() {
  const l = there().choice.areas, on = l.filter(a => a.on), all = land.all(); if (!on.length || on.length === l.length) return null;
  for (let a = all.areas.findIndex(a => a.id === on[0].id); a >= 0; a = all.areas[a].up) { const own = inside_(a); if (on.every(o => own.has(o.id))) return on.some(o => o.id === all.areas[a].id) ? a : null; }
  return null;
}
const plain = t => t.replace(/·/g, ' ');
export const title = () => { if (sub === 'caps') return '收集册'; if (sub === 'worlds') return worlds[step].name; const a = part(), all = land.all(), w = all.worlds[all.charts[land.where().chart].in]; return sub !== 'way' && land.pile() ? land.pile().name : a !== null ? plain(all.areas[a].name) : all.worlds.length > 1 && w.name || called(game().name)[1] || game().name; };
/** When it is there again, by the clock of this PC. */
const time = t => { const d = new Date(t), day = new Date(); day.setHours(0, 0, 0, 0); const n = Math.floor((t - day) / 864e5); return `${n < 1 ? '' : n < 2 ? '明天 ' : `${d.getMonth() + 1} 月 ${d.getDate()} 日 `}${d.getHours()}:${String(d.getMinutes()).padStart(2, '0')} 刷新`; };
const pictures = () => new Map(there().choice.groups.flatMap(g => g.kinds).map(k => [k.id, k.image]));
/** A kind as it is seen everywhere: its picture, or its first character. */
export const image = (src, name) => src ? `<img src="shelf/${encodeURI(src)}" alt="">` : `<u class="ini">${esc([...name][0])}</u>`;
const tick = (on, act, word, more = '') => `<button class="swt ${on ? 'on' : ''}" data-act="${act}" role="switch" aria-checked="${on}"><i>${sign(I.tick, 14, 4.4)}</i>${word}${more}</button>`;
/** What is left to mark in these areas, or with `had` what is marked there, by the same rule as `part` in data.rs of plugins/collect: with what lies on
    their floors, or on a floor that he looks at all that lie there. null: where he is now. */
function those(of, had) {
  const all = land.all(), hall = of === null ? land.pile() : null, l_ = (of || [hall ? hall.charts[0].of : land.area()]).filter(a => a !== null); if (!hall && !l_.length) return null;
  const ids = new Set(l_.flatMap(land.under)), on = new Set(l_), name = a => plain(all.areas[a].name), l = all.places.filter(p => { const c = all.charts[p.on[0]]; return !p.cut && (had || !p.maybe) && (ids.has(p.area) || c.of !== null && on.has(c.of) || hall && c.pile === hall) && !!all.kinds[p.kind].again === back && land.wants(p) && land.got(p.i) === had; });
  return l.length ? {
    of: hall ? { chart: hall.charts[0].id } : l_.length > 1 ? { areas: l_.map(a => all.areas[a].id) } : { area: all.areas[l_[0]].id },
    name: hall ? hall.name : l_.length < 2 ? name(l_[0]) : all.areas.every((a, i) => a.up !== undefined || on.has(i)) ? '整张地图' : l_.length < 3 ? l_.map(name).join('、') : `${name(l_[0])}等 ${l_.length} 个区域`,
    number: l.length, kinds: [...new Set(l.map(p => all.kinds[p.kind].id))] } : null;
}
export const bulkable = (of = null) => those(of, false);
/** What grows again comes back by itself: only what is collected for good can be collected anew. */
export const clearable = of => back ? null : those(of, true);

/** The chart as which plugins know this one. */
const ground = id => { const all = land.all(); return all.charts[all.chart.get(id)]?.under || id; };
/** Whether that is the ground that he is led to. */
const goes = p => { const g = there().way?.spot; return !!p && !!g && ground(p.chart) === g.chart && Math.hypot(p.x - g.x, p.y - g.y) < .01; };

export function draw(r) {
  root = r; root.classList.add('city'); draw.was = {};
  root.innerHTML = `<div class="land"></div><div class="mist"></div><div class="ovr"></div><div class="cpg"></div><div class="hud">${['std', 'tp0', 'ins', 'bdg', 'wrds', 'l-box', 'tsts', 'pinb'].map(n => `<div class="${n}"></div>`).join('')}</div><button class="drt" data-act="runs"></button><aside class="drw"></aside>`;
  // The thing's own side: its colour half way to white, which older browsers cannot reckon.
  const v = colours(); root.style.setProperty('--side', v.mid.split(' ').map(c => Math.round(255 - (255 - c) * .62)).join(' '));
  land.into($('.land', root));
  // Whoever begins to write, or reads on, has the room for it.
  root.addEventListener('focusin', e => { if (!talk && e.target.matches('.wr input')) { talk = true; update(); } });
  // The window has another size: the place goes where it belongs in that one.
  const p = land.chosen(); if (p) { land.choose(null); land.choose(p.i); }
  // The photo goes with the ground that it stands on.
  const moves = e => { if (land.chosen() && (e.type === 'wheel' || e.buttons)) follow(); }; for (const what of ['pointermove', 'wheel']) root.addEventListener(what, moves, { capture: true, passive: true });
  update();
}
/** From another page: as it was left, but at the ground. */
/** What is to be open when he comes the next time. */
let first = ''; export const first_ = s => { first = s; };
export function begin() { seek = false; mark_.only(null); land.pick(null); sub = first; first = ''; talk = false; find = null; caps.begin(); lead.begin(update); land.find(''); land.line(null); land.choose(null); land.unpin(); land.meet(); }
/** Shows only what somebody cannot find, wherever it is, or all again. */
function looked(on) { seek = on; looked.k = ''; if (!on) { land.pick(null); mark_.only(null); } }
/** One that he has just put down. */
export const shows = id => { want = id; };
/** All that is called so, seen in one area. */
export function seeks(name, a) { sub = ''; find = name; land.find(name); land.fly(a); update(); }
/** What he has collected on one day, `name`, on the map in the order in which he did. */
export function walked(ids, name) {
  sub = 'way'; past = { ids, name }; lead.sight(ids.map(id => land.all().place.get(id)).filter(p => p && !p.cut)); update();
}
export function gone() { net.looks(''); land.look?.(null); }
/** Whether there is a map; without one the page for maps is the one to see. */
export const has = () => !!there();
const put = (name, html) => { const e = $(`.${name}`, root); if (draw.was[name] !== html) { e.innerHTML = draw.was[name] = html; return e; } return null; };

export function update() {
  now_ = null; if (!there()) return;
  net.looks(net.online().ours ? 'marks' : ''); hear(); read(); const all = land.all(); root.classList.toggle('ready', !!all?.area);
  if (!all?.area) return;
  if (back && !both()) { back = false; land.mode(false); }
  if (seek) { const l = new Set(net.sought().keys()), k = [...l].join(); if (!l.size) looked(false); else if (looked.k !== k) { looked.k = k; land.pick(l); mark_.only(l); } }
  if (want && !land.chosen() && all.place.get(want)) { const p = all.place.get(want); want = ''; land.choose(p.i); }
  // A place that he touches beside the open drawer is what he wants to see now.
  const p = land.chosen(); if (p && sub !== 'way') sub = ''; if (!p) talk = false; if (whole && !(p && leaves(p)[leaf]?.src)) whole = false; root.classList.toggle('talks', talk);
  const here = p ? 'one' : sub, wide = !here || here === 'way' || here === 'runs', pin = !here && find === null && land.pin(), off = goes(pin), clear = !p && find === null; root.classList.toggle('pins', !!pin); root.classList.toggle('whole', whole || !!large); root.dataset.of = here || 'city';
  now_ = { area: land.area() }; land.look?.({ only: here === 'runs' ? null : only() });
  if (!clear || !wide) lead.shut();
  head(p); put('ins', wide ? high() : '') && paint(root); caps.badge(root, wide && here !== 'way' && find === null); runs.lay(root, here === 'runs', !here && find === null); caps.lay(root, here === 'caps'); one(p); said(here, pin); over();
  lead.lay(root, clear && wide && !(here === 'runs' && S.tall), here === 'way', here === 'way' && past);
  put('pinb', pin ? `${there().maps && !off ? '<button class="qt" data-act="post">放标记</button>' : ''}${phone && M.open.state === 'off' ? '' : `<button class="go ${off ? 'off' : ''}" data-act="spot">${off ? '不去了' : '去这里'}</button>`}` : ''); now_ = null;
}
const colours = () => { const s = getComputedStyle($('#win')), c = {}; for (const n of ['pa', 'pb', 'in', 'mid', 'deep']) c[n] = s.getPropertyValue(`--${n}`).trim(); return c; };
const hits = all => !find ? '' : all.hits.length + all.named.length ? `${all.hits.length + all.named.length} 处` : '没找到';
/** Where he is. Out of its name unfold the other areas and worlds; beside it stands whether others are to be seen there, and what was not marked. */
function head(p) {
  const all = land.all(), a = part(), w = all.charts[land.where().chart].in;
  let html = `<button class="ic" data-act="leave" title="返回" aria-label="返回">${sign(I.back, 28, 3)}</button>`;
  if (find !== null && !p) { if ($('.tp0 input', root)) { $('.tp0 b', root).textContent = hits(all); return; } put('tp0', html + '<label><input id="q" placeholder="搜索" aria-label="搜索" spellcheck="false" maxlength="30"><b class="num"></b></label>'); const q = $('#q', root); q.value = find; if (!find || !phone) q.focus(); $('.tp0 b', root).textContent = hits(all); return; }
  const name = title(), h1 = `<h1 class="${name.length > 7 ? 'long' : ''}">${esc(name)}</h1>`;
  html += !p && !['floors', 'caps', 'worlds'].includes(sub) && (there().maps || all.worlds.length > 1 || regions(w).length) ? `<button class="loc" data-act="quick" data-to="areas" title="换地区" aria-expanded="${lead.is('areas')}">${h1}${sign(I.open, 22, 3.2)}</button>` : h1;
  if (!p && ['', 'way'].includes(sub)) {
    html += net.badge();
    // What the game counts here and he has not marked; which ones they are nobody can say.
    const own = a !== null && there().choice.areas.find(x => x.id === all.areas[a].id), less = (own?.differs || []).reduce((n, d) => n + Math.max(0, d.game - d.here), 0); if (less) html += `<div class="tp1"><b class="num">漏标 ${less} 个</b></div>`;
  } else if (sub === 'worlds') { const n = worlds[step].left; if (n) html += `<div class="tp1"><span><b class="num">${n}</b>${back ? '已刷新' : '待收集'}</span></div>`; }
  const t = tools(p); if (t) html += `<span class="by0">${t}</span>`; put('tp0', html);
}

/** The cover over what he has not seen yet lies on one chart alone. */
const fog = () => { const m = there().map; return m.ground && land.all().charts[land.where().chart].id === m.ground.chart ? `<button class="${m.veil ? 'on' : ''}" data-act="fog" aria-pressed="${!!m.veil}" title="探索迷雾" aria-label="探索迷雾">${sign(I.fog, 25, 2.3)}</button>` : ''; };
/** How high, how much of it, and how near. */
const high = () => pile('data-act="floors"') + fog() + (S.tall ? '' : `<button data-act="near" title="放大" aria-label="放大">${sign(I.plus, 22, 2.6)}</button><button data-act="far" title="缩小" aria-label="缩小">${sign(I.min, 22, 2.8)}</button>`);

/* ---- the pictures of kinds ---- */
const sharp = () => Math.min(2.2, (devicePixelRatio || 1) * (+$('#win').style.zoom || 1));
/** Some games have white pictures only: those lie on dark ground, or nobody would see them; and one that fills its square is cut round. */
const pales = new Map();
export function pale(e, src) {
  const i = $('img', e); if (!i) return; const set = () => { const [light, full] = pales.get(src); e.classList.toggle('dark', light); e.classList.toggle('sqr', full); }; if (pales.has(src)) return set();
  const look = () => { const c = document.createElement('canvas'); c.width = c.height = 16; const t = c.getContext('2d', { willReadFrequently: true }); t.drawImage(i, 0, 0, 16, 16); const p = t.getImageData(0, 0, 16, 16).data; let sum = 0, all = 0; for (let k = 0; k < p.length; k += 4) { all += p[k + 3]; sum += p[k + 3] * (p[k] * .3 + p[k + 1] * .59 + p[k + 2] * .11); } pales.set(src, [all > 0 && sum / all > 196, [3, 63, 963, 1023].every(k => p[k] > 200)]); set(); };
  if (i.complete && i.naturalWidth) look(); else i.onload = look;
}

/* ---- one place ---- */
/** Its pictures, one behind the other: its own, and those that others have put to it. */
let leaf = 0, of = '';
function leaves(p) {
  if (of !== p.id) { of = p.id; leaf = 0; talk = false; }
  // A part of the map that stands in for a photo shows what the land below shows better.
  const l = [...p.real ? [{ src: p.photo }] : [], ...p.photos.map(o => ({ src: o.src, text: o.text, by: o.by }))]; leaf = clamp(leaf, 0, Math.max(0, l.length - 1)); return l;
}
const leafed = by => { const p = land.chosen(); if (!p) return; const l = leaves(p), n = l.length; if (n < 2 || whole && !l.some(o => o.src)) return; do leaf = (leaf + by + n) % n; while (whole && !l[leaf].src); update(); };
/** Where the place is seen now, and the photo with it. */
const spot = () => land.stand?.() || [S.W * (S.tall ? .5 : .378), S.H * (S.tall ? .44 : .755)];
/** While the ground moves the photo goes with it; when it rests, so does this. */
function follow() {
  follow.n = 30; if (follow.on) return; follow.on = true;
  const go = () => { const e = root?.isConnected && $('.std>div', root); if (!e || follow.n-- < 0) { follow.on = false; return; } const [x, y] = spot(), t = `translate(${x.toFixed(1)}px,${y.toFixed(1)}px)`; if (e.was !== t) { e.style.transform = e.was = t; follow.n = 30; } requestAnimationFrame(go); }; go();
}
/** Whether he has moved a place, or given it another kind, and has not told the others of that: he may have said only that it is still there.
    The same as in `changes` in program/commons.rs. */
const untold = (id, e) => {
  if (!e?.was || net.lies(`change/${id}`)) return false;
  const moved = e.chart != null && e.chart !== e.was.chart || ['x', 'y'].some(k => e[k] != null && !(Math.abs(e[k] - e.was[k]) < .01)), other = e.kind && e.kind !== e.was.kind;
  return moved && !net.lies(`change/at/${id}`) || !!other && !net.lies(`change/kind/${id}`);
};
/** Where it is, each thing once: the hall and its floor, or how far above or below the ground. */
function stood(p) {
  const at = p.at || p.hall || plain(p.area.name), high = typeof p.lies === 'number' ? Math.round(p.lies) : null, how = p.lies === 'below' ? '地下' : p.lies === 'above' ? '高处' : !high ? '' : high < 0 ? `地下 ${-high} 米` : `高出地面 ${high} 米`;
  return [at === title() ? '' : at, at.includes(p.floor) ? '' : p.floor, high === null && at.includes(how) ? '' : how];
}
/** What he has to do with the others about it: `key` is his thing there, `can` whether it is to be given or taken back. */
function shares(p) {
  const id = p.id, own = his(id), mine_ = mine().places?.[id], key = own ? `mark/${id}` : ['at', 'kind', 'gone'].map(w => `change/${w}/${id}`).find(net.lies) || `change/${id}`;
  return { key, can: net.online().ours && (own || mine_?.was) ? !own && untold(id, mine_) && net.gives(`change/${id}`) || net.gives(key) : '', moved: !own && !mine_ && net.changed(id)?.was?.chart };
}
const talks = p => net.talks() && (!his(p.id) || net.out(`mark/${p.id}`));
function one(p) {
  if (!p) { put('std', ''); put('wrds', ''); return; }
  const l = leaves(p), now = l[leaf], src = pictures().get(p.kind.id), n = l.length, code = p.code?.length ? p.code.join(' ') : '', card = o => `<i></i><span class="${o.src ? '' : 'none'}" ${o.src ? `style="background-image:url('shelf/${encodeURI(o.src)}')"` : ''}></span>`;
  // A photo that has not come yet, or never will, leaves the land free.
  const plates = l.some(o => o.src) ? `<div class="plt">${Array.from({ length: Math.min(2, n - 1) }, (_, i) => `<button class="b${i + 1}" data-act="leaf" data-by="${i + 1}" title="下一张" aria-label="下一张" ${i ? 'tabindex="-1"' : ''}>${card(l[(leaf + i + 1) % n])}</button>`).reverse().join('')}${now.src ? `<button data-act="whole" title="放大" aria-label="放大">${card(now)}</button>` : `<div>${card(now)}</div>`}</div>` : '';
  if (put('std', `<div><u></u>${plates}<em>${image(src, p.kind.name)}</em></div>`)) pale($('.std em', root), src); follow();
  words(p, now, code);
}
/** What it is and what he can do there; below that what is written there, which takes the room of all but the name once he reads or writes it. */
function words(p, now, code) {
  const { key, can: gives, moved } = shares(p), where = [p.gone ? '大家说没了' : p.maybe && '可能有', p.until && time(p.until), ...stood(p), net.online().ours && net.stands(key)].filter(Boolean).join('　'), aims = there().way?.aim === p.id, name = p.name || p.kind.name, mine_ = his(p.id);
  const id = net.known(p.id), can = talks(p), asks = can && net.his().asks[id], text = [p.way, p.tip, p.told].filter(Boolean); if (!$('.brd', root)) put('wrds', '<div class="inf"></div><div class="brd"></div>');
  net.lay($('.inf', root), `<h2 class="${name.length > 8 ? 'long' : ''}">${esc(name)}</h2><div class="det">${where ? `<p class="at">${esc(where)}</p>` : ''}<div class="tx0">${code ? `<b>${esc(code)}</b>` : ''}${text.map(t => `<p>${esc(t)}</p>`).join('')}${now?.text || now?.by ? `<p>${esc(now.text || '')}${now.by ? `<small>${esc(now.by)}</small>` : ''}</p>` : ''}</div>`
    + `<div class="ac0">${p.gone ? '<button class="go" data-act="there">还在</button>' : `${phone && M.open.state === 'off' || p.got ? '' : `<button class="go ${aims ? 'off' : ''}" data-act="aim">${aims ? '不去了' : '去这里'}</button>`}${tick(p.got, 'got', '已收集')}`}</div>`
    + `<div class="tlk">${!can || p.got && !asks || net.online().game.off ? '' : asks ? `<b>${net.plea(asks)}</b><button class="qt" data-act="found">找到了</button>` : p.gone ? '' : round('lost', I.ask, '找不到')}${round('edit', I.pen, '编辑地点')}${gives === 'back' ? round('hide', I.undo, '收回') : gives ? round('share', I.share, '分享') : moved ? round('put_back', I.undo, '放回原处') : ''}${mine_ ? round('away', I.bin, '删除') : ''}</div></div>`);
  if (talk && can) net.told(id);
  net.lay($('.brd', root), net.board({ of: id, to: p.id, kind: p.kind.id, chart: land.all().charts[p.on[0]].id, x: p.x, y: p.y, z: p.z, loud: can }, talk ? 0 : S.tall ? 1 : 2), p.id); root.classList.toggle('speaks', !!$('.brd .ls p', root));
}

/* ---- what has just been ---- */
/** One line at the top: what he has just done and can take back, or what he waits for. */
function said(here, pin) {
  const answer = !here && !more && !undo ? net.answered().map(of => land.all().place.get(of.replace('@', '')) || land.all().place.get(Object.entries(net.his().things).find(([, t]) => t.id === of)?.[0].slice(5))).find(Boolean) : null;
  const r = (!here || here === 'way') && there().way?.round, k = r && land.all().kinds.find(k => k.id === r.kind);
  put('tsts', pin || here === 'worlds' || here === 'floors' ? '' : more ? `<div class="tst" role="status"><span>${esc(more.name)} 已收集 ${more.got} 处</span><button data-act="round">再走一遍</button></div>` : undo ? `<div class="tst" role="status"><span>${undo.bulk ? esc(undo.bulk) : undo.full ? `「${esc(undo.full)}」集齐了` : `已收集「${esc(undo.name)}」`}</span><button data-act="takeback">撤回</button></div>` : answer ? `<div class="tst" role="status"><span>有人回答了「${esc(answer.name || land.all().kinds[answer.kind].name)}」</span><button data-act="answer_" data-id="${esc(answer.id)}">查看</button></div>` : k ? `<div class="tst"><span>${esc(k.name)} 还剩 <b class="num">${r.left}</b> 处</span><button data-act="unround">不走了</button></div>` : '');
}

/** Of a kind that is all marked here, or of which the game counts fewer than he has: he can go to all of them once more, and find the one. */
export function offer(id, a) {
  const all = land.all(), k = all.kinds.find(k => k.id === id); more = null; if (a === null || k.again || there().way?.round) return;
  const [got, most] = land.tally(a)[k.i], less = there().choice.areas.find(x => x.id === all.areas[a].id)?.differs?.some(f => f.here > f.game && (f.name === k.name || f.name === k.group));
  if (!got || got < most && !less) return;
  clearTimeout(DO.t); undo = null; more = { kind: id, area: all.areas[a].id, name: k.name, got }; DO.t = setTimeout(() => { more = null; if (root?.isConnected) update(); }, 6000);
}

/* ---- land cut out of its map: the same thick thing that it is on the ground, for the pages that show several ---- */
/** Cells: the longest side of the grid on which its edge is found. */
const GRID = 340;
/** Those made, by what they show: `e` the canvas, `w` and `h` its size in pixels of the design, `spot` where on it a point of the ground lies. */
const isles = new Map();
const board = (w, h) => Object.assign(document.createElement('canvas'), { width: Math.max(1, Math.round(w)), height: Math.max(1, Math.round(h)) });
/** The mean around each cell, twice, which leaves no corners. */
function soft(a, w, h, r) {
  const run = (n, lines, step, next) => { const b = new Float32Array(a.length); for (let l = 0; l < lines; l++) { let sum = 0; const v = i => a[l * next + Math.min(n - 1, Math.max(0, i)) * step]; for (let i = -r; i <= r; i++) sum += v(i); for (let i = 0; i < n; i++) { b[l * next + i * step] = sum / (2 * r + 1); sum += v(i + r + 1) - v(i - r); } } a = b; };
  for (let i = 0; i < 2; i++) { run(w, h, 1, w); run(h, w, w, 1); } return a;
}
/** Which cells of a picture are land: what is left once the one colour in which it ends is taken away from outside. A picture that ends in many is
    land up to its edges, and then it is a sheet with round corners. `pins`: cells on which something lies. */
function mainland(d, w, h, pins) {
  const N = w * h, out = Uint8Array.from({ length: N }, (_, i) => d[i * 4 + 3] < 128 ? 1 : 0), beside = i => [i % w ? i - 1 : -1, i % w < w - 1 ? i + 1 : -1, i - w, i + w < N ? i + w : -1], off = (i, c) => Math.hypot(d[i * 4] - c[0], d[i * 4 + 1] - c[1], d[i * 4 + 2] - c[2]);
  const rim = [], n = new Map(); let gone = 0; for (let i = 0; i < N; i++) if (out[i]) gone++; else if (beside(i).some(j => j < 0 || out[j])) { rim.push(i); const id = (d[i * 4] >> 4) << 8 | (d[i * 4 + 1] >> 4) << 4 | d[i * 4 + 2] >> 4; let c = n.get(id); if (!c) n.set(id, c = [0, 0, 0, 0]); c[0]++; for (let j = 0; j < 3; j++) c[j + 1] += d[i * 4 + j]; }
  const top = [...n.values()].sort((a, b) => b[0] - a[0])[0]; if (!top) return null;
  const c = top.slice(1).map(v => v / top[0]), near = Math.max(...c) < 64 ? 16 : 34; let whole = gone < N * .12;
  if (rim.filter(i => off(i, c) < near).length > rim.length * .42) {
    // It may grow lighter or darker on its way, as water does.
    const step = (i, j) => Math.abs(d[i * 4] - d[j * 4]) + Math.abs(d[i * 4 + 1] - d[j * 4 + 1]) + Math.abs(d[i * 4 + 2] - d[j * 4 + 2]), sea = out.slice(), next = rim.filter(i => off(i, c) < near * 1.6); for (const i of next) sea[i] = 1;
    while (next.length) { const i = next.pop(); for (const j of beside(i)) if (j >= 0 && !sea[j] && (off(j, c) < near * 1.25 || off(j, c) < near * 2.2 && step(i, j) < 7)) { sea[j] = 1; next.push(j); } }
    if (sea.reduce((s, v) => s + v, 0) < N * .985) { out.set(sea); whole = false; }
  }
  // Crumbs on which nothing lies are no land, nor is what reaches in from beside the picture, and ponds are no sea.
  const seen = new Uint8Array(N), pin = new Uint8Array(N); for (const i of pins) pin[i] = 1;
  for (let i = 0; i < N; i++) if (!seen[i]) { const k = out[i], q = [i]; let has = false, open = false; seen[i] = 1; for (let m = 0; m < q.length; m++) { if (pin[q[m]]) has = true; for (const j of beside(q[m])) if (j < 0) open = true; else if (!seen[j] && out[j] === k) { seen[j] = 1; q.push(j); } } if (k ? !open && q.length < N * .002 : !has && q.length < N * (open ? .025 : .0008)) for (const j of q) out[j] = 1 - k; }
  return { whole, f: soft(Float32Array.from(out, v => 1 - v), w, h, 1) };
}
/** The part `b` of a chart, as large as a box of `w` by `h` lets it be, leant back until `flat` of its height is left; with `lamps` as it is seen from
    afar, in the dusk with a light for all that is left. `done` gets it at once if it was made before, and whenever more of its pictures have come. */
function isle(box, chart, b, { w, h, flat, deep, lamps }, done) {
  const c = land.all().charts[chart], key = [S.game, there().maps?.now, land.all().places.length, chart, b.map(Math.round), w, h, flat, lamps && c.left].join(), had = isles.get(key); if (had) { done(had); if (had.sure) return; }
  const q = Math.min(2, sharp()), r = (b[1] - b[0]) / (b[3] - b[2]), W = Math.min(w, h / flat * r) * q * 1.4, k = Math.min(1, 1900 / Math.max(W, W / r)), e = board(W * k, W * k / r), look_ = board(24, 24).getContext('2d', { willReadFrequently: true }); let was = '', wait = 0, end = 0;
  const look = () => {
    if (!e.isConnected) return; look_.clearRect(0, 0, 24, 24); look_.drawImage(e, 0, 0, 24, 24); const d = look_.getImageData(0, 0, 24, 24).data, is = d.join(); if (is === was || !d.some(v => v)) return; was = is;
    const o = press(e, c, b, { w, h, flat, deep, lamps, q }); if (!o) return; isles.delete(key); isles.set(key, o); if (isles.size > 24) isles.delete(isles.keys().next().value); done(o); clearTimeout(end); end = setTimeout(() => { o.sure = true; e.remove(); }, 4000);
  };
  box.append(e); const p = land.plate(e, chart, b, false), draw = p.draw; p.draw = () => { draw(); clearTimeout(wait); wait = setTimeout(look, was ? 260 : 60); };
}
function press(e, c, b, { w, h, flat, deep, lamps, q }) {
  const z = GRID / Math.max(e.width, e.height), gw = Math.max(1, Math.round(e.width * z)), gh = Math.max(1, Math.round(e.height * z)), low = board(gw, gh), t = low.getContext('2d', { willReadFrequently: true }); t.imageSmoothingQuality = 'high'; t.drawImage(e, 0, 0, gw, gh); const px = t.getImageData(0, 0, gw, gh), d = px.data;
  const m = Math.min(e.width / (b[1] - b[0]), e.height / (b[3] - b[2])) * .96, X = x => (x - (b[0] + b[1]) / 2) * m + e.width / 2, Y = y => (y - (b[2] + b[3]) / 2) * m + e.height / 2, pins = c.places.map(p => [Math.floor(X(p.x) * z), Math.floor(Y(p.y) * z)]).filter(([x, y]) => x >= 0 && y >= 0 && x < gw && y < gh).map(([x, y]) => y * gw + x);
  const l = mainland(d, gw, gh, pins); if (!l) return null; let x0 = gw, x1 = 0, y0 = gh, y1 = 0, light = 0, n = 0;
  for (let i = 0; i < gw * gh; i++) { const v = l.f[i]; if (v > .3) { const x = i % gw, y = Math.floor(i / gw); x0 = Math.min(x0, x); x1 = Math.max(x1, x + 1); y0 = Math.min(y0, y); y1 = Math.max(y1, y + 1); } if (v > .5) { light += d[i * 4] * .3 + d[i * 4 + 1] * .59 + d[i * 4 + 2] * .11; n++; } d.set([0, 0, 0, 255 * clamp((v - .4) * 4 + .5, 0, 1)], i * 4); }
  if (x1 <= x0) return null; t.putImageData(px, 0, 0); [x0, x1, y0, y1] = [x0 / z, x1 / z, y0 / z, y1 / z]; light /= n || 1;
  const s = Math.min(w / (x1 - x0), h / flat / (y1 - y0)), top = board((x1 - x0) * s * q, (y1 - y0) * s * flat * q), g = top.getContext('2d'), v = colours(), put = i => g.drawImage(i, x0 * i.width / e.width, y0 * i.height / e.height, (x1 - x0) * i.width / e.width, (y1 - y0) * i.height / e.height, 0, 0, top.width, top.height);
  // A dark map is brought to the light in which it is seen on the ground.
  g.imageSmoothingQuality = 'high'; g.filter = `brightness(${clamp(96 / light, 1, 1.9).toFixed(2)}) saturate(1.08)`; put(e); g.filter = 'none'; g.globalCompositeOperation = 'destination-in';
  if (l.whole) { const r = 24 * q, [a, o] = [top.width, top.height]; g.beginPath(); g.moveTo(r, 0); g.arcTo(a, 0, a, o, r); g.arcTo(a, o, 0, o, r); g.arcTo(0, o, 0, 0, r); g.arcTo(0, 0, a, 0, r); g.fill(); } else put(low);
  const place_ = (x, y) => [(X(x) - x0) * s, (Y(y) - y0) * s * flat];
  if (lamps) {
    g.globalCompositeOperation = 'source-atop'; g.fillStyle = `rgb(${v.deep} / ${clamp((Math.max(96, light) - 50) / 190, .2, .52).toFixed(2)})`; g.fillRect(0, 0, top.width, top.height);
    const l = (c.shows || []).filter(p => !p.gone && !p.maybe), every = Math.ceil(l.length / 1400), r = (S.tall ? 5 : 7) * q, o = board(r * 2, r * 2), a = o.getContext('2d'), f = a.createRadialGradient(r, r, 0, r, r, r); for (const [i, c] of [[0, '255 240 196'], [.2, '255 205 104'], [.34, '255 176 56 / .5'], [1, '255 160 40 / 0']]) f.addColorStop(i, `rgb(${c})`); a.fillStyle = f; a.fillRect(0, 0, r * 2, r * 2);
    for (let i = 0; i < l.length; i += every) { const [x, y] = place_(l[i].x, l[i].y); g.drawImage(o, x * q - r, y * q - r); }
  }
  const o = thick(top, { deep: Math.round(deep * q), rim: (S.tall ? 4 : 6) * q, side: v.mid.split(' ').map(c => Math.round(255 - (255 - c) * .64)).join(' '), dusk: v.in, soft: (S.tall ? 11 : 17) * q });
  return { e: o, w: o.width / q, h: o.height / q, spot: (x, y) => place_(x, y).map(v => v + o.pad / q) };
}

/* ---- floors, areas and worlds, a photo: over the ground ---- */
function over() {
  const e = $('.ovr', root), p = land.chosen(), lay_ = (key, html) => { if (e.was === key) return false; e.innerHTML = html; e.className = `ovr ${key.split(' ')[0]}`; e.was = key; return true; }, photo = large || whole && p && `shelf/${encodeURI(leaves(p)[leaf].src)}`;
  if (photo) return lay_(`photo ${photo}`, `<button class="full0" data-act="small" tabindex="-1" aria-hidden="true"><img src="${esc(photo)}" alt=""></button><button class="ic" data-act="small" title="返回" aria-label="返回">${sign(I.back, 28, 3)}</button>`);
  if (sub === 'floors') return tower(e, lay_);
  if (sub === 'worlds') return places(e, lay_);
  if (e.was) { e.innerHTML = e.was = ''; e.className = 'ovr'; }
}
/** The floors of a hall, one above the other as they lie, each cut out as the land is. */
function tower(e, lay_) {
  const t = S.tall, [w, h] = t ? [S.W * .84, S.H * .3] : [S.W * .45, S.H * .5];
  if (lay_('floors ' + floors.map(f => f.chart).join(), `<div class="raws" hidden></div><div class="twr">${floors.map(() => '<div class="pl"></div>').join('')}</div><div class="nmb"></div><div class="rlr"></div>`)) {
    // Of the ground the part that the floors take up, or all of it where they are not much smaller.
    const low = floors.filter(f => f.area !== null).map(f => land.extent(f.chart)), main_ = land.extent(floors.find(f => f.area === null)?.chart ?? floors[0].chart), b = low.length ? [Math.min(...low.map(b => b[0])), Math.max(...low.map(b => b[1])), Math.min(...low.map(b => b[2])), Math.max(...low.map(b => b[3]))] : main_;
    const wide = Math.max(b[1] - b[0], (b[3] - b[2]) * 1.5), x = (b[0] + b[1]) / 2, y = (b[2] + b[3]) / 2; eyes = floors.map(f => f.area !== null ? land.extent(f.chart) : wide > (main_[1] - main_[0]) * .3 ? main_ : [x - wide * .65, x + wide * .65, y - wide * .43, y + wide * .43]);
  }
  const f = floors[step], n = floors.length;
  floors.forEach((f, i) => {
    const q = i - step, s = Math.sign(q), a = Math.abs(q), c = $(`.pl:nth-child(${i + 1})`, e); c.style.transform = `translate(0,${q ? s * ((t ? .13 : .25) + (t ? .11 : .13) * a) * S.H : 0}px) scale(${[1, t ? .62 : .74, .5, .4][a] || .36})`; c.style.opacity = [1, .62, t ? 0 : .3, 0][a] || 0; c.classList.toggle('far', a > 1); c.classList.toggle('mid', !a); c.style.zIndex = 20 - a;
    if (a < 3 && !c.asked) { c.asked = true; isle($('.raws', e), f.chart, eyes[i], { w, h, flat: .62, deep: t ? 10 : 16 }, o => { Object.assign(o.e.dataset, { act: 'enter', to: i }); o.e.setAttribute('role', 'button'); o.e.setAttribute('aria-label', f.name); o.e.style.cssText = `left:${-o.w / 2}px;top:${-o.h / 2}px;width:${o.w}px;height:${o.h}px`; c.textContent = ''; c.append(o.e); }); }
  });
  const name = `<h2 class="${f.name.length > 6 ? 'long' : ''}">${esc(f.name)}</h2>${f.area && f.area !== f.name && f.area !== title() ? `<p>${esc(f.area)}</p>` : ''}${f.left ? `<b class="num">${f.left}<small>${back ? '已刷新' : '待收集'}</small></b>` : ''}`, l = $('.nmb', e); if (l.was !== name) l.innerHTML = l.was = name;
  // The one that is seen has its name beside it. Where they have room the others have theirs too, else those at the ends.
  const d = $('.rlr', e), all = Math.min((S.H - (t ? 420 : 250)) / Math.max(1, n - 1), 56), named = i => i !== step && (all > 25 || (i === 0 || i === n - 1) && Math.abs(i - step) * all > 28); d.style.height = `${all * (n - 1)}px`;
  const rule = floors.map((o, i) => `<button data-act="floor" data-to="${i}" class="${i === step ? 'on' : ''}" title="${esc(o.name)}" aria-label="${esc(o.name)}" style="top:${i * all}px;--h:${Math.max(t ? 44 : 20, Math.min(46, all))}px">${named(i) ? `<span>${esc(o.name)}</span>` : ''}</button>`).join(''); if (d.was !== rule) d.innerHTML = d.was = rule;
}
/** Where the middle of the present world is: higher on a phone, where the next lie below it. */
const heart = few => [S.W / 2, S.H * (S.tall ? few ? .5 : .42 : .5)];
/** The worlds as lands: the present one large with the names of its areas on it, those beside it small. Its own name is the heading. */
function places(e, lay_) {
  lay_('worlds', '<div class="raws" hidden></div><div class="wls"></div><div class="lbs"></div><div class="grps"></div>'); step = clamp(step, 0, Math.max(0, worlds.length - 1));
  const t = S.tall, few = worlds.length < 2, size = t ? { w: S.W - 30, h: S.H * .5 } : { w: S.W * (few ? .74 : .58), h: S.H - (few ? 190 : 230) }, box = $('.wls', e), had = new Map($$('button', box).map(b => [b.dataset.key, b])), middle = heart(few);
  const stand = b => {
    const q = b.q, a = Math.abs(q), s = Math.sign(q), o = b.isle || { w: size.w, h: size.h }, k = [1, t ? .36 : .34, t ? .2 : .22, .1][a], x = middle[0] + s * (t ? [0, .29, .5, .7] : [0, .385, .51, .6])[a] * S.W, y = a ? S.H * (t ? .765 : [0, .72, .5, .4][a]) : middle[1];
    b.style.cssText = `width:${o.w}px;height:${o.h}px;--k:${k};z-index:${9 - a};opacity:${[1, 1, .6, 0][a]};transform:translate(${(x - o.w * k / 2).toFixed(1)}px,${(y - o.h * k / 2).toFixed(1)}px) scale(${k})`; b.className = a ? a > 2 ? 'gone' : a > 1 ? 'far' : '' : 'mid';
  };
  worlds.forEach((w, i) => {
    const q = i - step; if (Math.abs(q) > 3) return; let b = had.get(w.key); had.delete(w.key);
    if (!b) { b = document.createElement('button'); Object.assign(b.dataset, { act: 'deal', key: w.key }); b.innerHTML = `<i></i><span>${esc(w.name)}</span>`; b.setAttribute('aria-label', w.name); box.append(b); } b.q = q; stand(b);
    if (Math.abs(q) < 3 && !b.asked) { b.asked = true; isle($('.raws', e), w.chart, w.part || land.extent(w.chart), { ...size, flat: .83, deep: t ? 12 : 19, lamps: true }, o => { b.isle = o; b.firstChild.textContent = ''; b.firstChild.append(o.e); stand(b); if (!b.q) names_(e, b); }); }
    if (!q) names_(e, b);
  });
  for (const b of had.values()) b.remove();
  // Many are told apart by where they belong.
  const parts = []; worlds.forEach((w, i) => { const g = parts[parts.length - 1]; if (g?.name !== w.group) parts.push({ name: w.group, i }); }); const on = parts.filter(p => p.i <= step).pop(), g = $('.grps', e), html = parts.length < 2 ? '' : parts.map(p => `<button class="${p === on ? 'on' : ''}" data-act="jump" data-to="${p.i}">${esc(p.name)}</button>`).join(''); if (g.was !== html) g.innerHTML = g.was = html; const b = $('.on', g); if (b) g.scrollLeft = b.offsetLeft + b.offsetWidth / 2 - g.clientWidth / 2;
}
/** The areas where they lie on the present one, those with the most first; one that has no room there is found on the land itself. */
function names_(e, b) {
  const all = land.all(), w = worlds[step], o = b.isle, l = regions(w.w.i), here = land.area(), now = all.area[w.w.i], box = $('.lbs', e); let html = '';
  if (o && l.length > 1) {
    const taken = [], t = S.tall, size = t ? 14 : 16, [cx, cy] = heart(worlds.length < 2);
    if (!w.spots) { const own = new Map(l.map(i => [i, []])), up = all.areas.map((_, i) => { let a = i; while (a !== undefined && !own.has(a)) a = all.areas[a].up; return a; }); for (const p of all.charts[w.chart].places) own.get(up[p.area])?.push(p); w.spots = [...own].filter(([, l]) => l.length).map(([i, l]) => { const mid = k => l.map(p => p[k]).sort((a, b) => a - b)[l.length >> 1]; return [i, mid('x'), mid('y')]; }); }
    for (const [i, x, y] of [...w.spots].sort((a, b) => now[b[0]][1] - now[b[0]][0] - now[a[0]][1] + now[a[0]][0])) {
      const name = plain(all.areas[i].name), left = now[i][1] - now[i][0], [u, v] = o.spot(x, y), X = clamp(cx - o.w / 2 + u, 40, S.W - 40), Y = cy - o.h / 2 + v, W = Math.max([...name].length * size, String(left).length * size) / 2 + 5, H = t ? 23 : 25; 
      // Beside where it lies, if something lies there already.
      const free = [[0, 0], [0, -1], [0, 1], [-1, 0], [1, 0], [-1, -1], [1, -1], [-1, 1], [1, 1]].map(([a, b]) => [clamp(X + a * W * 1.1, 40, S.W - 40), Y + b * H * 1.1]).find(([a, b]) => !taken.some(q => Math.abs(q[0] - a) < q[2] + W && Math.abs(q[1] - b) < H * 2)); if (!free) continue;
      const [A, B] = free; taken.push([A, B, W]); html += `<button class="${i === here ? 'on' : ''}" data-act="region" data-to="${i}" style="left:${A.toFixed(1)}px;top:${B.toFixed(1)}px">${left ? `<b class="num">${left}</b>` : ''}<span>${esc(name)}</span></button>`;
    }
  }
  if (box.was !== html) box.innerHTML = box.was = html;
}
/** The hand that came here by zooming out still turns the wheel for a moment. */
let came = 0;
/** With the drawer open an area is put to those that he collects in, and nothing else of the land is meant but a place. */
ontap(o => { if (!o && find !== null && root?.isConnected && land.chosen() === null) { unfind(); update(); return true; } if (sub !== 'runs' || !root?.isConnected) return false; const a = o && o.kind === undefined ? o.pile ? o.pile.charts[0].of : o.a : undefined; if (a !== undefined && a !== null) runs.toggle(a); return !o || a !== undefined; });
onout(() => { if (sub || find !== null || !root?.isConnected || land.all().worlds.length < 2) return; came = performance.now(); open_worlds(); });
/** All worlds that have something, each with the one that it belongs to, its `group`, where there are many. */
export function lands() {
  const all = land.all(), order = w => w.top ?? 1e6, now = all.charts[land.where().chart].in;
  const worlds = all.worlds.filter(w => w.main.name || w.i === now || w.charts.some(c => c.places.length)).map(w => ({ key: String(w.i), chart: w.main.i, name: w.name || (w.top !== null ? all.areas[w.top].name : '地图'), group: '', w, left: w.charts.reduce((n, c) => n + (c.left || 0), 0) }));
  // The only one is called as the land itself.
  if (worlds.length === 1) worlds[0].name = called(game().name)[1] || game().name;
  // Many are told apart by where they belong; else their names say it all.
  if (worlds.length > 8) { for (const w of worlds) w.group = w.w.top !== null ? all.areas[w.w.top].name : '其他'; worlds.sort((a, b) => order(a.w) - order(b.w)); if (new Set(worlds.map(w => w.group)).size === worlds.length) for (const w of worlds) w.group = ''; }
  return worlds;
}
function open_worlds() {
  const all = land.all(), now = all.charts[land.where().chart].in; worlds = lands();
  // Each as far as its places lie, and some of the land around them.
  for (const w of worlds) { const l = all.charts[w.chart].places; if (l.length) { const [x0, x1, y0, y1] = land.around(l), m = Math.max(60, x1 - x0, y1 - y0) * .14; w.part = [x0 - m, x1 + m, y0 - m, y1 + m]; } }
  step = Math.max(0, worlds.findIndex(w => w.w.i === now)); sub = 'worlds'; update();
}

/* ---- the player ---- */
/** Beside the name of the land. */
const tools = p => p || sub || find !== null || large || whole || !land.all()?.area ? '' : `<button class="ic" data-act="search" title="搜索" aria-label="搜索">${sign(I.find, 25)}</button>`;
const unfind = () => { find = null; land.find(''); };
/** False: nothing to shut here. */
export function shut() {
  if (!there()) return false;
  if (lead.shut()); else if (sub === 'caps' && caps.shut() || sub === 'runs' && runs.shut()); else if (large) large = ''; else if (whole) whole = false; else if (talk) talk = false; else if (land.chosen()) land.choose(null); else if (sub) sub = ''; else if (find !== null) unfind(); else if (land.where().chart !== land.gate()) land.see(land.gate()); else if (land.area() !== null && land.all().areas.length > 2) return land.home(); else return false;
  update(); return true;
}
function wheel_(by, e) {
  if (sub === 'worlds' && performance.now() - came < 500) { came = performance.now(); return; }
  const long = e.target?.closest?.('.ls,.tx0,.drw,.cpg,.kds'); if (long && long.scrollHeight > long.clientHeight + 1) return;
  if (sub === 'floors') { step = clamp(step + by, 0, floors.length - 1); return over(); }
  if (sub === 'worlds') { step = clamp(step + by, 0, worlds.length - 1); return update(); }
  if (e.target?.closest?.('.std, .full0')) leafed(by);
}
/** The number of a floor as it is typed, digit after digit: its own, above the ground before below; where none has one, counted from the top. */
let typed = '', typed_at = 0;
function level(d, now) {
  const find_ = t => { const n = +t; if (!floors.some(f => f.no)) return n && n <= floors.length ? n - 1 : -1; if (!n) return floors.findIndex(f => f.area === null); const i = floors.findIndex(f => f.no === n); return i >= 0 ? i : floors.findIndex(f => f.no === -n); };
  // Of 12 the 1 may be no floor; and whoever has typed 3 before, and means another one now, begins anew.
  typed = now - typed_at < 900 ? typed + d : d; typed_at = now; let i = find_(typed); if (i < 0 && typed.length > 1) { i = find_(d); typed = d; } if (i >= 0) { step = i; over(); }
}
export function key(e) {
  const by = { ArrowUp: -1, ArrowLeft: -1, ArrowDown: 1, ArrowRight: 1 }[e.key]; if (lead.key(e)) return;
  if (e.target.matches('.wr input')) { if (e.key === 'Enter' && !e.isComposing) DO.send(); return; }
  if (e.target.id === 'q' && e.key === 'Enter' && !e.isComposing) { clearTimeout(input.t); land.reach([...land.all().hits, ...land.all().named]); if (phone) e.target.blur(); return; }
  if (e.target.matches('input, textarea') || e.isComposing) return;
  if (sub === 'caps' || sub === 'runs') return;
  if (sub === 'floors' || sub === 'worlds') { if (by) { e.preventDefault(); wheel_(by, {}); } else if (e.key === 'Enter' && !e.target.closest('button')) DO.lands(); else if (/^\d$/.test(e.key) && sub === 'floors') level(e.key, performance.now()); return; }
  if (land.chosen()) { if (by) { e.preventDefault(); leafed(by); } return; }
  if (e.key === '+' || e.key === '=') land.zoom(1.5); else if (e.key === '-') land.zoom(1 / 1.5);
  else if (e.key.length === 1 && e.key !== ' ' && !e.ctrlKey && !e.altKey && !e.metaKey && !sub) DO.search();
}
export function input(e) { if (e.target.id === 'q') { find = e.target.value.trim(); land.find(find); update(); clearTimeout(input.t); if (find) input.t = setTimeout(() => { if (root?.isConnected && find) land.reach([...land.all().hits, ...land.all().named], true); }, 300); } }
/** The mouse over a mark of the floors' ruler shows that floor. */
function hover(t) { const b = sub === 'floors' && t.closest?.('.rlr button'); if (b && +b.dataset.to !== step) { step = +b.dataset.to; over(); } }
export { hover as over };
/** A finger over the floors, the worlds or the photos, or one that pushes the drawer back. */
export const swipe = (x, y, t) => { if (sub === 'runs') { if (t.closest?.('.drw') && (S.tall ? t.closest('.grip,header') && y > 40 : x < -60 && Math.abs(x) > Math.abs(y) * 2)) DO.runs(); } else if (sub === 'floors') { if (Math.abs(y) > 24) wheel_(y > 0 ? -1 : 1, {}); } else if (sub === 'worlds') { if (Math.abs(x) > 40 && Math.abs(x) > Math.abs(y)) wheel_(x > 0 ? -1 : 1, {}); } else if (t.closest?.('.std, .full0') && Math.abs(x) > 40 && Math.abs(x) > Math.abs(y)) leafed(x > 0 ? -1 : 1); };

/** Where he goes now: to a place, to a spot, or nowhere. */
const go_ = (aim, spot) => hold('go', p => { Object.assign(p.way || (p.way = { order: [] }), { aim, spot }); });

export const DO = {
  ...runs.DO, ...caps.DO, ...lead.DO,
  round: () => { const { kind, area } = more, c = there().choice, l = c.picks?.find(p => p.area === area)?.kinds || c.groups.flatMap(g => g.kinds).filter(k => k.on).map(k => k.id); more = null; if (!l.includes(kind)) collect(c.picks?.length ? area : '', [...l, kind]); hold('round', () => {}); say('round', { kind, area }); sub = ''; update(); },
  unround: () => { hold('round', p => { if (p.way) delete p.way.round; }); say('round', { kind: '' }); update(); },
  help: () => { looked(!seek); if (seek) sub = ''; update(); if (seek) { const l = [...net.sought().keys()].map(id => land.all().place.get(id) || net.find(id)).filter(Boolean); land.reach(l); } },
  runs: () => { if (sub === 'runs') sub = ''; else { land.choose(null); sub = 'runs'; runs.begin(); } land.unpin(); update(); },
  caps: () => { sub = sub === 'caps' ? '' : 'caps'; caps.begin(); land.unpin(); update(); },
  mode: d => { swap(d.to === '1'); update(); },
  near: () => land.zoom(1.5), far: () => land.zoom(1 / 1.5),
  search: () => { find = ''; land.choose(null); update(); },
  floors: () => { floors = land.floors() || []; if (!floors.length) return; step = Math.max(0, floors.findIndex(f => f.chart === land.where().chart)); sub = 'floors'; land.unpin(); update(); },
  /** A mark of the ruler moves the floors; one that is there already is entered, and so is a floor itself. */
  floor: d => { if (+d.to === step) return DO.lands(); step = +d.to; over(); },
  enter: d => { step = +d.to; DO.lands(); },
  lands: () => { const to = sub === 'floors' ? floors[step].chart : worlds[step].chart; sub = ''; land.see(to); update(); },
  deal: d => { const i = worlds.findIndex(w => w.key === d.key); if (i >= 0) { step = i; DO.lands(); } },
  region: d => { const w = worlds[step].w; sub = ''; if (w.i !== land.all().charts[land.where().chart].in) land.see(w.main.i); land.fly(+d.to); update(); },
  jump: d => { step = +d.to; update(); },
  fog: () => { const on = !there().map.veil; hold('veil', p => { p.map.veil = on; }); say('veil', { on }); update(); tip('.ins [data-act=fog]', on ? `遮住未探索的区域${land.known() ? `，已探明 ${percent(land.known())}%` : ''}` : ''); },
  leaf: d => leafed(+d.by),
  whole: () => { whole = true; update(); }, small: () => { whole = false; large = ''; update(); },
  talk: () => { talk = true; update(); },
  /** One that he has put there himself. */
  away: () => { const p = land.chosen(), e = mine().places[p.id], lay = on => { set([['places', p.id, on ? e : null]]); land.alter([[p.id, on ? { kind: e.kind, chart: e.chart, x: e.x, y: e.y, tip: e.tip, cut: false } : null]]); if (root?.isConnected) update(); }; land.choose(null); lay(false); net.undone('已删除', () => lay(true)); },
  got: () => { const p = land.chosen(), got = !p.got, c = there().choice, l = (c.recent || []).filter(r => r.id !== p.id); c.recent = got ? [{ id: p.id, at: Date.now() }, ...l] : l; mark(p.i, p.id, got); const [n, most] = land.tally(null)[p.kind.i]; clearTimeout(DO.t); more = null; undo = got ? { i: p.i, id: p.id, name: p.name || p.kind.name, full: !p.kind.again && most > 1 && n === most && p.kind.name } : null; if (got) { DO.t = setTimeout(() => { undo = null; if (root?.isConnected) update(); }, 6000); land.choose(null); large = ''; } update(); },
  takeback: () => { if (undo?.bulk) say('bulk-undo', {}); else if (undo) mark(undo.i, undo.id, false); undo = null; update(); },
  aim: () => { const p = land.chosen(), off = there().way?.aim === p.id, to = off ? '' : p.id; go_(to, null); say('go', { id: to }); if (to) lead.guide(true); update(); },
  spot: () => { const l = land.pin(), p = l && { ...l, chart: ground(l.chart) }; if (!p) return; const off = goes(p); go_('', off ? null : p); land.unpin(); say('go', off ? { id: '' } : p); if (!off) lead.guide(true); update(); },
  /** It is put down where he has touched, once he has said what it says. */
  post: (d, e, go) => { const p = land.pin(); if (p) { mark_.open(p); go('mark'); } },
  ...net.BOARD, bad: (d, e, go) => net.DO.bad(d, '这个标记', go),
  /** A picture that somebody has put there, large. */
  large: d => { const src = net.photo(d.id); if (src) { large = src; update(); } },
  share: (d, e, go) => { const p = land.chosen(), own = his(p.id); net.give(`${own ? 'mark' : 'change'}/${p.id}`, go, own ? '这个标记' : '这处改动'); update(); },
  hide: () => { const p = land.chosen(); net.leave(`${his(p.id) ? 'mark' : 'change'}/${p.id}`); update(); },
  /** What others have moved is where it was, for him at once, and for all when enough say so. */
  put_back: () => { const p = land.chosen(), c = net.changed(p.id), w = c.was; set([['places', p.id, { ...c.at && { chart: w.chart, x: w.x, y: w.y, ...w.z != null && { z: w.z } }, ...c.kind && { kind: w.kind }, was: w }]]); land.alter([[p.id, { kind: w.kind, chart: w.chart, x: w.x, y: w.y }]]); net.publish(`change/${p.id}`); update(); },
  /** Others say that it is gone: he has it there from now on, and tells them. */
  there: () => {
    const p = land.chosen(), key = `change/${p.id}`, at = { chart: land.all().charts[p.on[0]].id, x: p.x, y: p.y, ...p.z != null && { z: p.z } }, w = net.changed(p.id)?.was;
    set([['places', p.id, { ...at, was: w?.chart ? w : { kind: p.kind.id, ...at } }]]); land.alter([[p.id, { gone: false, maybe: false }]]);
    if (net.gives(key) === 'give') { net.publish(key); net.his().things[`change/gone/${p.id}`] = { state: '' }; } update();
  },
  answer_: d => { const p = land.all().place.get(d.id); if (!p) return; land.choose(p.i); leaves(land.chosen()); talk = true; update(); },
  edit: (d, e, go) => { edit(land.chosen()?.id); go('edit'); }, remake: (d, e, go) => { edit(); go('edit'); },
  /** The route on the map, or the map without it again. */
  way: () => { if (sub === 'way') sub = ''; else { sub = 'way'; past = false; land.choose(null); land.unpin(); lead.look(); } update(); },
  take: d => { lead.choose(d.key); sub = 'way'; past = false; land.unpin(); update(); },
  bulk: (d, e, go) => together('bulk', d.in, go, done_),
  // His record of the area is emptied, and he is led to all of it again.
  clear: (d, e, go) => together('clear', d.in, go, done_),
};
const done_ = text => { clearTimeout(DO.t); more = null; undo = { bulk: text }; DO.t = setTimeout(() => { undo = null; if (root?.isConnected) update(); }, 6000); update(); };
/** His record of all that is meant by `in_` (`meant` in runs.js) is filled or emptied at once, after he has said yes; `done` says what has been, and
    `bulk-undo` takes it back like one. */
export function together(id, in_, go, done) {
  const clear = id === 'clear', b = (clear ? clearable : bulkable)(runs.meant(in_)), name = b && `${b.name} ${b.number} 处`; if (!b) return;
  S.sure = { text: name, small: '', word: clear ? '清空记录' : '标为已收集', red: clear, tell: { do: 'page', plugin: there().id, id, value: JSON.stringify({ ...b.of, kinds: b.kinds }) }, done: () => done(clear ? `已清空 ${name}的记录` : `已收集 ${name}`) }; go();
}
export { wheel_ as wheel };

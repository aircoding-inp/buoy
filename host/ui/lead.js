// The way, and that he is led along it: a plate of two parts below at the right of the map. At the left the route he goes along, at the right the button
// that begins and pauses. The left one slides in under the right one. What a name leads to at once, another route or another part of the map, unfolds
// out of it and folds back (`pop`), also on the page of one route.
import { $, $$, I, M, S, esc, phone, round, sign, tell, tip } from './base.js';
import { hold, land, say, sort, there } from './land.js';
import { followed, routes, titled, world } from './own.js';
import { again, lands, regions, update } from './city.js';
import { count, take, uses, whole } from './routes.js';
export { whole };
import { measure } from './trace.js';
import { any, chips, within } from './runs.js';
import { show } from './route.js';

/** `quick`: what is open to be chosen, 'routes', 'areas' or ''; `folded`: whether only the right part is seen; `due`: what waits until the order is
    reckoned, a route to be taken or 'lock'; `fast`: whether the program's own route is locked, which is not said while he goes along another. */
let quick = '', folded = false, due = null, fast = false, renew = () => {};
/** Another page begins, which is drawn anew by `f`. */
export const begin = f => { quick = ''; due = null; renew = f; };
export const is = what => quick === what;
/** False: nothing to shut here. */
export const shut = () => { const was = quick; quick = ''; return !!was; };

/* ---- the order of it ---- */
const plans = {};
/** What is left, in the order in which he is led there, `high`: from the top down. The plugin that leads him says it a moment later (`ready`). A route
    that is locked stays as it was: only what he has collected goes. */
export function tour(high = false) {
  const all = land.all(), way = there().way, r = way?.round, w = all.worlds[all.charts[land.where().chart].in], of = high ? 'high' : 'auto', had = plans[of], locked = !high && !followed() && !!way?.locked, key = JSON.stringify([way?.order?.slice(0, 1), r, locked, all.sum, there().map.got, again(), there().maps?.now, w.i]);
  if (had?.key === key) return had;
  // Once more to one kind in one area leads nowhere else.
  const goes = p => { if (!r) return true; if (all.kinds[p.kind].id !== r.kind) return false; for (let a = p.area; a !== undefined; a = all.areas[a].up) if (all.areas[a].id === r.area) return true; return false; };
  const left = new Map(); let heights = 0; for (const c of w.charts) for (const p of c.shows) if (p.on[0] === c.i && !p.maybe && goes(p)) { left.set(p.id, p); if (p.z != null) heights++; }
  const lay = (ids, ready) => { const places = ids.map(id => left.get(id)).filter(Boolean); return plans[of] = { key, world: w.i, places, long: measure(places.map(p => ({ ...p, chart: all.charts[p.on[0]].id })), false, world).long, left: left.size, heights: heights > left.size / 2, ready }; };
  const was = had?.world === w.i ? had.places.map(p => p.id) : null, first = ids => [...new Set([...way.order || [], ...ids])];
  if (locked && was && had.ready) return lay(first(was), true);
  sort(of, { chart: w.main.id, again: again(), high, from: M.open.here || undefined }, ids => { if (plans[of]?.key === key) lay(locked ? first(ids) : ids, true); });
  return lay(was || (high ? [] : way?.order || []));
}

/* ---- on the map ---- */
/** Whether he goes along the whole of his route, or only to what he has chosen and has not collected; the plugin keeps that for each route. */
export const entire = () => there().way?.locked !== false;
export function wholly(on) { if (entire() === on) return; hold('lock', p => { way_(p).locked = on; }); say('lock', { on }); }
const goes = s => { const p = !entire() && s.id && land.all().place.get(s.id); return !p || land.wants(p) && !land.got(p.i); };
/** To how many places it leads him now. */
export const ahead = r => r.stops.filter(s => s.id && goes(s)).length;
/** The stops of a route of his as the ground draws them: one that is no place is a point of the line. `at`: to which he is led next. */
function stops(r) {
  const all = land.all(), next = there().way?.order?.[0], l = r.stops.filter(goes).map(s => { const p = s.id && all.place.get(s.id), c = all.chart.get(s.chart), jump = s.how === 'teleport'; return p && !p.cut ? { ...p, jump } : c === undefined ? null : { on: [c], x: s.x, y: s.y, jump }; }).filter(Boolean);
  if (r.loop && l.length > 2) l.push({ on: l[0].on, x: l[0].x, y: l[0].y, jump: l[0].jump });
  return { places: l, at: Math.max(0, l.findIndex(p => p.id && p.id === next)) };
}
/** All of these in sight, on the chart where most of them lie. */
export function sight(l) {
  const n = new Map(); for (const p of l) n.set(p.on[0], (n.get(p.on[0]) || 0) + 1); const [c] = [...n].sort((a, b) => b[1] - a[1])[0] || []; if (c === undefined) return;
  if (land.where().chart !== c) land.see(c); const [x0, x1, y0, y1] = land.around(l.filter(p => p.on[0] === c)), more = Math.max(0, 300 - Math.max(x1 - x0, y1 - y0)) / 2; land.sight([x0 - more, x1 + more, y0 - more, y1 + more]);
}
/** The route he goes along, as a whole. */
export function look() { const r = followed(); if (r) sight(stops(routes()[r]).places); else land.home(); }

/* ---- the plate ---- */
/** On a phone he is led only while the program can see the game. */
const off = () => phone && M.open.state === 'off', leads = () => !!there().way?.leading && !off();
const way_ = p => p.way || (p.way = { order: [] });
/** He begins or pauses; also where he asks for a place, so that it is seen in the game. */
export function guide(on) { if (!!there().way?.leading === on) return; hold('lead', p => { way_(p).leading = on; }); say('lead', { on }); }
function lock(on) { const order = on ? tour().places.map(p => p.id) : []; hold('lock', p => { way_(p).locked = on; if (on) way_(p).order = order; }); say('lock', on ? { on, order } : { on }); }
/** Draws only what is another, and whoever goes by the keyboard stays where he was. */
function put(e, html) {
  if (e.was === html) return; const b = e.contains(document.activeElement) && document.activeElement, key = b && JSON.stringify(b.dataset); e.innerHTML = e.was = html;
  if (b) $$('button', e).find(o => JSON.stringify(o.dataset) === key)?.focus({ preventScroll: true });
}
/** Its name; a long one in two lines. */
const called = own => { const t = own ? titled(own) : '自动路线'; return `<b class="${[...t].length > 6 ? 'two1' : ''}">${esc(t)}</b>`; };
/** What had to wait for the order is done as soon as that is there. */
function wait() { if (due === 'lock') { const t = tour(); if (t.ready) { due = null; if (t.places.length) lock(true); } } else if (due && take(due)) { due = null; if (S.view === 'map') look(); } }
/** `on`: whether it stands there; `seen`: whether the route is on the map; `past`: the day whose record is there instead. */
export function lay(root, on, seen, past) {
  const e = $('.l-box', root), all = land.all(); if (due) wait(); e.classList.toggle('off', !on); if (!on) { if (is('routes')) quick = ''; land.line(null); return choices(root); }
  if (!e.firstChild) { e.innerHTML = '<div class="l-clip"><div class="l-way"></div><button class="l-fold" data-act="fold"></button></div><button class="l-go" data-act="lead"></button>'; }
  e.classList.toggle('day', !!past); e.classList.toggle('shut', folded && !past);
  if (past) { const l = past.ids.map(id => all.place.get(id)).filter(p => p && !p.cut); land.line({ places: l, done: past }); put($('.l-way', e), `<h2>${esc(past.name)}</h2><b class="num">${l.length} 处</b>`); return choices(root); }
  const r = followed(), own = r && routes()[r], t = !own && (seen || due === 'lock') ? tour() : null, left = own || all.worlds[all.charts[land.where().chart].in].charts.reduce((n, c) => n + (c.left || 0), 0), none = own ? !entire() && !ahead(own) : !left || t?.ready && !t.places.length, locked = own ? entire() : !!there().way?.locked; if (!own) fast = locked;
  land.line(!seen ? null : own ? stops(own) : { places: t.places });
  put($('.l-way', e), `<button class="l-see ${seen ? 'on' : ''}" data-act="way" aria-pressed="${seen}" title="在地图上看" aria-label="在地图上看"></button><button class="l-nm" data-act="quick" data-to="routes" title="换路线" aria-expanded="${is('routes')}">${called(own)}${sign(I.open, 18, 3.2)}</button>`
    + `${none ? '<small>已收集完</small>' : due || t && !t.places.length ? '<small>正在规划</small>' : ''}<span>${round('lock', locked ? I.lock : I.unlock, own ? locked ? '只走待收集' : '走完整条' : locked ? '解除锁定' : '锁定路线', `aria-pressed="${locked}" ${!own && none && !locked ? 'disabled' : ''}`, locked ? 'on' : '')}${round('alter', I.pen, '修改路线', !own && none ? 'disabled' : '')}</span>`);
  const f = $('.l-fold', e), word = folded ? '展开路线' : '收起路线'; f.title = word; f.setAttribute('aria-label', word); f.setAttribute('aria-expanded', !folded); put(f, sign(folded ? I.back : I.next, 17, 3.6));
  button($('.l-go', e), leads()); told(e);
  choices(root);
}

/* ---- what is chosen at once ---- */
/** The routes to choose from, `now` says which one is there already. */
const roads = (l, now) => `<div class="l-ls">${l.map(c => { const on = now(c), n = count(c); return `<button class="l-row ${on ? 'on' : ''}" data-act="take" data-key="${esc(c.key)}" aria-pressed="${on}"><i>${on ? sign(I.tick, 18, 3.8) : ''}</i><b>${esc(c.name)}</b>${n && !/^(auto|high)$/.test(c.key) ? `<small class="num">${n} 处</small>` : ''}</button>`; }).join('')}</div><button class="l-more" data-act="routes">更多路线${sign(I.next, 18, 3)}</button>`;
const plain = t => t.replace(/·/g, ' ');
/** The parts of the map: each world with its areas and the regions of the one where he is, and worlds that are one piece side by side. */
function parts() {
  const all = land.all(), now = all.charts[land.where().chart].in, out = []; let here = land.area();
  for (const w of lands()) {
    const l = regions(w.w.i), many = l.length > 1, in_ = w.w.i === now, act = `data-act="area" data-w="${w.w.i}"`, chip = (name, on) => `<button ${act} class="${on ? 'on' : ''}" aria-pressed="${on}"><span>${esc(plain(name))}</span>${w.left ? `<small class="num">${w.left}</small>` : ''}</button>`;
    const seen = a => l.includes(a) || all.areas[a].up !== undefined && within(all.areas[a].up, w.w.i).includes(a) && seen(all.areas[a].up); let at = in_ ? here : null; while (at !== null && !seen(at)) at = all.areas[at].up ?? null;
    const how = a => a === at ? 'on' : at !== null && land.under(a).includes(at) ? 'some' : '';
    if (many) out.push({ name: w.name, html: [chip('全图', in_ && at === null), chips(l, act, how, w.w.i)] });
    else { const last = out[out.length - 1], html = chip(w.name, in_); if (last?.one && last.name === w.group) last.html.push(html); else out.push({ one: true, name: w.group, html: [html] }); }
  }
  return `<div class="l-ls">${out.map(o => `${out.length > 1 && o.name ? `<h3>${esc(plain(o.name))}</h3>` : ''}<div class="chs">${o.html.join('')}</div>`).join('')}</div>${there().maps ? `<button class="l-more" data-act="remake">修改这张地图${sign(I.next, 18, 3)}</button><button class="l-more" data-act="maps">更多地图${sign(I.next, 18, 3)}</button>` : ''}`;
}
const choices = root => pop(root, quick === 'areas', () => quick === 'areas' ? parts() : roads(whole(), uses));
/** The floors of this world, one below the other as they lie. */
export const floors = root => pop(root, false, () => `<div class="l-ls">${(land.floors() || []).map(f => { const on = f.chart === land.where().chart; return `<button class="l-row ${on ? 'on' : ''}" data-act="floor" data-to="${f.chart}" aria-pressed="${on}"><i>${on ? sign(I.tick, 18, 3.8) : ''}</i><b>${esc(f.name)}</b></button>`; }).join('')}</div>`);
/** On the page of one route: those that can be shown there. */
export const others = (root, now) => quick === 'floors' ? floors(root) : pop(root, true, () => roads(whole().filter(c => !c.o || uses(c)), now));
/** `low`: it hangs below the title, and does not stand on the plate. */
function pop(root, low, html) {
  let e = $('.l-pop', root); if (!e) { if (!quick) return; root.insertAdjacentHTML('beforeend', '<div class="l-veil" data-act="unquick" tabindex="-1" aria-hidden="true"></div><div class="l-pop"></div>'); e = $('.l-pop', root); }
  const was = e.classList.contains('open'), held = e.contains(document.activeElement); $('.l-veil', root).hidden = !quick; if (!quick) { if (was) { e.classList.remove('open'); if (held) $(`[data-act=quick][data-to=${e.dataset.is}]`, root)?.focus({ preventScroll: true }); } return; }
  const far = was ? $('.l-ls', e)?.scrollTop : 0; e.dataset.is = quick; put(e, html()); const box = $('.l-ls', e), on = $('.on', box); box.scrollTop = far; if (was) return;
  // From where its name stands, and with the present one in sight.
  e.classList.toggle('low', low); void e.offsetWidth; e.classList.add('open'); if (on) box.scrollTop = on.offsetTop - box.clientHeight / 2 + on.offsetHeight / 2; (on || $('button', e)).focus({ preventScroll: true });
}
/** Whether the key was for what is open. */
export function key(e) {
  if (!quick) return false; const l = $$('.l-pop button'), by = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
  if (by) { e.preventDefault(); l[(l.indexOf(document.activeElement) + by + l.length) % l.length]?.focus(); } return true;
}

/** On a phone it is also what lets Buoy see the screen and what ends that: Android asks him each time. */
const button = (go, run) => { go.classList.toggle('on', run); put(go, run ? `${sign(I.pause, 24, 5)}<span>${phone ? '停止指引' : '暂停指引'}</span>` : `${sign(I.play, 24, 2.6)}<span>开始指引</span>`); };
/** On a PC he is led and the game is not there: why nothing is seen of it stands at the button as long as that is so. */
const waits = () => !phone && leads() && M.open?.state === 'gone';
function told(e) {
  let p = $('.l-say', e); if (!waits()) return p?.remove();
  if (!p) { p = document.createElement('p'); p.className = 'l-say'; p.setAttribute('role', 'status'); p.textContent = '没找到游戏，打开后自动开始'; e.append(p); }
}
/** The plate on the page without a map: the same button, and the whole of the other part is the route. `n`: how many places there are for it. */
export function simple(root, n) {
  const e = $('.l-box', root), r = followed(), own = r && routes()[r]; if (due) wait();
  if (!e.firstChild) e.innerHTML = '<div class="l-clip"><div class="l-way"></div></div><button class="l-go" data-act="lead"></button>';
  if (own) n = ahead(own);
  put($('.l-way', e), `<button class="l-nm" data-act="quick" data-to="routes" title="换路线" aria-expanded="${is('routes')}">${called(own)}${due ? '<small>正在规划</small>' : n || !any() ? '' : '<small>已收集完</small>'}${sign(I.open, 18, 3.2)}</button>`);
  const go = $('.l-go', e), no = !n && !leads(); go.classList.toggle('no', no); go.setAttribute('aria-disabled', no); button(go, leads()); told(e); choices(root);
}
/** On a route of his, above what is to be collected: whether that counts for it. */
export const extent = () => followed() ? `<button class="swt ${entire() ? '' : 'on'}" data-act="extent" role="switch" aria-checked="${!entire()}"><i>${sign(I.tick, 16, 3.5)}</i>只走待收集</button>` : '';
/** One of the routes is taken into use, and seen. A lock on the program's own holds while he goes along another, and after that. */
export function choose(key) {
  const c = whole().find(c => c.key === key); quick = ''; if (!c) return;
  if (!uses(c)) { due = take(c) ? null : c; if (c.key === 'auto') hold('lock', p => { way_(p).locked = fast; }); } if (S.view === 'map') look();
}
export const DO = {
  quick: d => { quick = quick === d.to ? '' : d.to; renew(); }, unquick: () => { quick = ''; renew(); },
  fold: () => { folded = !folded; quick = ''; renew(); },
  // On a PC nothing else tells that it has begun: the guide is seen in the game alone. A phone says it itself once Android has asked him.
  lead: (d, e) => {
    // With nothing to lead to it says why, and what he does about it.
    if (e?.target?.closest?.('.l-go.no')) return tip('.l-go', any() ? '已收集完，换个区域或种类' : '先选要收集的');
    const on = !leads(); guide(on); if (phone && on === off()) tell({ do: 'start', on }); renew(); if (on && !phone && !waits()) tip('.l-go', '指引已开始，进入游戏即可');
  },
  lock: () => {
    const own = !!followed(), on = own ? !entire() : due !== 'lock' && !there().way?.locked; if (own) wholly(on); else if (!on && due === 'lock') due = null; else if (on) due = 'lock'; else lock(false);
    renew(); tip('.l-way [data-act=lock]', own ? on ? '走完整条路线，包括已收集的' : '跳过已收集的，只走待收集的' : on ? '已固定路线，收集时不会更新' : '自动路线会随收集进度更新');
  },
  /** The one that the program makes becomes his when he changes it. */
  alter: (d, e, go) => { show(followed() || 'auto'); go('route'); },
  /** To an area, or to all of its world. */
  /** Where regions lie in it they are there to be chosen next. */
  area: d => { const all = land.all(), w = all.worlds[+d.w]; quick = d.to && +d.to !== land.area() && within(+d.to, w.i).length ? 'areas' : ''; land.choose(null); if (w.i !== all.charts[land.where().chart].in || land.where().chart !== land.gate()) land.see(w.main.i); if (d.to) land.fly(+d.to); else land.home(); update(); },
};

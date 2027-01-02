// What he collects where: a drawer beside the map, pulled up from below on a phone. Each area has kinds of its own; with none chosen it is all of the map.
// While it is open an area that he touches on the map is put to them or taken away.
import { $, $$, I, S, esc, oneof, round, sign } from './base.js';
import { collects, land, there } from './land.js';
import { again, both, bulkable, clearable, image, offer, pale, regions, update } from './city.js';
import * as net from './commons.js';

/** The area whose kinds are seen, '' for all of the map; whether areas are chosen from a list now. */
let open = '', adding = false;
export const begin = () => { adding = false; const l = picks(); open = l.length === 1 ? l[0].area : ''; };
/** False: nothing to shut here. */
export const shut = () => { const was = adding; adding = false; return was; };
const picks = () => there().choice.picks || [], index = id => land.all().areas.findIndex(a => a.id === id), plain = t => t.replace(/·/g, ' ');
/** The kinds that are seen now, in their groups: those that grow again apart from the rest. */
const groups = () => { const of = new Map(land.all().kinds.map(k => [k.id, k])); return there().choice.groups.map((g, i) => ({ i, name: g.name, kinds: g.kinds.map(k => ({ ...k, of: of.get(k.id) })).filter(k => k.of && !!k.of.again === again()) })).filter(g => g.kinds.length); };
/** All that is wanted there, of both sorts; with '*' in every area that he has chosen, as on the page without a map. */
export const wants = id => id === '*' ? picks().length ? new Set(picks()[0].kinds.filter(k => picks().every(p => p.kinds.includes(k)))) : wants('') : new Set(id ? picks().find(p => p.area === id)?.kinds : there().choice.groups.flatMap(g => g.kinds.filter(k => k.on).map(k => k.id)));
/** What is there of each kind; areas of their own are not counted in the one around them. */
const counts = id => { if (id === '*') return picks().length ? picks().map(p => counts(p.area)).reduce((s, l) => s.map((c, i) => [c[0] + l[i][0], c[1] + l[i][1]])) : counts(''); if (!id) return land.tally(null); const a = index(id); return land.tally(a, picks().map(p => index(p.area)).filter(b => b !== a && b >= 0 && land.under(a).includes(b))); };
const left = c => c[1] - c[0];
/** Whether there is anything at all of what he has chosen, collected or not, of the sort that he sees now: a kind of which nothing lies there is not seen. */
export const any = () => { const want = wants('*'), sum = counts('*'); return land.all().kinds.some(k => !!k.again === again() && want.has(k.id) && sum[k.i][1] > 0); };

/** The grid of kinds, as it is where he says what a mark is, and how many are left at each. */
export function grid(id, gs = groups(), want = wants(id), sum = counts(id)) {
  return gs.map(g => {
    const l = g.kinds.filter(k => sum[k.of.i][1] || id === '' && want.has(k.id)), on = l.filter(k => want.has(k.id)).length; if (!l.length) return '';
    return `${gs.length > 1 ? `<button class="gp ${on === l.length ? 'on' : on ? 'some' : ''}" data-act="group" data-in="${esc(id)}" data-g="${g.i}" aria-pressed="${on === l.length}" title="${on === l.length ? '全部不选' : '全选'}">${esc(g.name || '其他')}<i>${sign(I.tick, 11, 4.5)}</i></button>` : ''}<div class="kds">${l.map(k => { const n = left(sum[k.of.i]); return `<button data-act="kind" data-in="${esc(id)}" data-id="${esc(k.id)}" class="${want.has(k.id) ? 'on' : ''}" aria-pressed="${want.has(k.id)}" title="${esc(k.name)}"><i>${image(k.image, k.name)}${n ? `<em class="num">${n}</em>` : `<em class="ok">${sign(I.tick, 11, 4.5)}</em>`}</i><span>${esc(k.name)}</span></button>`; }).join('')}</div>`;
  }).join('');
}
/** The areas that are meant: one, with '*' all that he has chosen, or the whole map; null with '' is where he looks. */
export const meant = id => id === '*' ? picks().length ? picks().map(p => index(p.area)) : land.all().areas.flatMap((a, i) => a.up === undefined ? [i] : []) : id ? [index(id)] : null;
/** His record of them, and what can be done to it, written out: as signs they were taken for something else. Where nothing is left the golden line says
    how it goes on. */
export function record(id) {
  const had = id && clearable(meant(id)), all = bulkable(meant(id)), to = (act, word, c = '') => `<button class="${c}" data-act="${act}" data-in="${esc(id)}">${word}</button>`;
  return had || all ? `<p class="dsa">${had ? `<span class="num">已收集 ${had.number}</span>${to('clear', '重新收集', all ? '' : 'on')}` : ''}${all ? to('bulk', `${id ? '' : esc(all.name)}全部标为已收集`, 'all') : ''}</p>` : '';
}
/** One area: its name and what is left there, and its kinds, or only their pictures. */
function row(id, gs) {
  const want = wants(id), sum = counts(id), l = gs.flatMap(g => g.kinds).filter(k => want.has(k.id)), n = l.reduce((n, k) => n + left(sum[k.of.i]), 0), here = id === open, name = id ? plain(land.all().areas[index(id)].name) : '整张地图';
  const less = (there().choice.areas.find(x => x.id === id)?.differs || []).reduce((n, d) => n + Math.max(0, d.game - d.here), 0), shows = l.filter(k => left(sum[k.of.i]));
  return `<section class="dst ${here ? 'open' : ''}"><div><button data-act="unfold" data-in="${esc(id)}" aria-expanded="${here}"><b>${esc(name)}</b><span class="num">${n ? `${again() ? '已刷新' : '还剩'} ${n}` : again() ? '' : '收集完了'}${less ? `　漏标 ${less}` : ''}</span>${id || picks().length ? sign(I.open, 18, 3.2) : ''}</button>${here && id ? round('drop', I.less, '移除区域', `data-in="${esc(id)}"`) : ''}</div>${here ? record(id) : ''}`
    + (here ? grid(id, gs, want, sum) : shows.length ? `<button class="fws" data-act="unfold" data-in="${esc(id)}" tabindex="-1" aria-hidden="true">${shows.slice(0, 7).map(k => `<i>${image(k.image, k.name)}</i>`).join('')}${shows.length > 7 ? `<em class="num">+${shows.length - 7}</em>` : ''}</button>` : '') + '</section>';
}
/** How much is left in an area of what he wants, of the sort that he sees now: the number, or a tick where he has all of it. */
export function rest(a) { const all = land.all(), on = all.want.any, mode = again(), [got, n] = land.tally(a).reduce(([g, n], c, k) => on[k] && !!all.kinds[k].again === mode ? [g + c[0], n + c[1]] : [g, n], [0, 0]); return n > got ? `<small class="num">${n - got}</small>` : n ? `<small class="ok">${sign(I.tick, 15, 4)}</small>` : ''; }
/** Whether an area is a country, chosen whole or by its regions: more lies in those than in itself. A house or a cellar of a quarter is none. */
function split(a) {
  const all = land.all();
  if (split.of !== all) { const n = all.areas.map(() => 0), sum = a => all.areas[a].kids.reduce((s, b) => s + n[b] + sum(b), 0); for (const p of all.places) if (p.area !== undefined) n[p.area]++; split.of = all; split.is = all.areas.map((_, a) => sum(a) > n[a]); }
  return split.is[a];
}
const regions_ = a => split(a) ? land.all().areas[a].kids : [], beneath = a => regions_(a).flatMap(b => [b, ...beneath(b)]), pick = a => picks().find(p => p.area === land.all().areas[a].id);
/** Whether he collects in an area, or in some of its regions only. */
export const chosen = a => pick(a) ? 'on' : beneath(a).some(b => pick(b)) ? 'some' : '';
/** The regions to choose from in an area, by the same rule as `regions`; `w`: those of one world. One alone is no choice. */
export function within(a, w) { const l = regions_(a).filter(b => (w === undefined ? land.all().area : [land.all().area[w]]).some(n => n[b][1]) || w === undefined && chosen(b)); return l.length > 1 ? l : []; }
/** Areas as buttons, and below one that is chosen its regions. `how` says which are, `of` in which area they lie. */
export const chips = (l, act, how, w, of) => l.map(a => { const is = how(a), more = is ? within(a, w) : []; return `<button ${act} data-to="${a}"${of === undefined ? '' : ` data-of="${of}"`} class="${is}" aria-pressed="${is === 'some' ? 'mixed' : is === 'on'}"><span>${esc(plain(land.all().areas[a].name))}</span>${rest(a)}</button>${more.length ? `<div class="chs">${chips(more, act, how, w, a)}</div>` : ''}`; }).join('');
/** Every area of the map to choose from, those of one world together. Where worlds are no more than one region each, the countries that they lie in. */
export function worlds() {
  const all = land.all(), ws = all.worlds.map(w => ({ name: w.name || (w.top !== null ? all.areas[w.top].name : ''), top: w.top, i: w.i, l: regions(w.i) })), had = new Set(ws.flatMap(w => w.l));
  const lone = new Set(ws.filter(w => !w.l.length && w.top !== null && all.area[w.i][w.top][1] && !had.has(w.top)).map(w => w.top));
  return [...lone.size ? [{ name: '', l: [...lone] }] : [], ...ws.filter(w => w.l.length && !lone.has(w.top))];
}
/** All of them, as on both pages where they are chosen; `whole`: the button for all of the map. */
export function list(act, whole = '') { const ws = worlds(), many = ws.length > 1; return (many && whole ? `<div class="chs">${whole}</div>` : '') + ws.map(w => `${many && w.name ? `<h3>${esc(plain(w.name))}</h3>` : ''}<div class="chs">${many ? '' : whole}${chips(w.l, act, chosen)}</div>`).join(''); }
/** What the choice becomes when an area is pressed, for `collects`. One that is chosen goes, and its regions with it; the last region of a country that
    was pressed below it, `of`, leaves all of that. A region takes the place of the country around it, with its kinds; else they are `kinds`. */
export function press(a, of, kinds) {
  const all = land.all(), had = [a, ...beneath(a)].map(pick).filter(Boolean), id = a => all.areas[a].id, over = a => { const up = all.areas[a].up; return up === undefined || !split(up) ? [] : [up, ...over(up)]; };
  // What comes stands first, so that the choice is never empty between, which would be all of the map.
  if (!had.length) { const l = over(a).map(pick).filter(Boolean); return [[id(a), [...l[0]?.kinds || kinds]], ...l.map(p => [p.area, null])]; }
  const last = of !== undefined && ![of, ...over(of)].some(pick) && beneath(of).filter(pick).length === had.length;
  return [...last ? [[id(of), [...had[0].kinds]]] : [], ...had.map(p => [p.area, null])];
}
/** What is to be collected for good, and what has grown again. */
export const modes = () => oneof('mode', [[0, '待收集'], [1, '已刷新']], +again());
/** `on`: whether it is open; `seen`: whether its handle stands at the edge. */
export function lay(root, on, seen) {
  const e = $('.drw', root), tab = $('.drt', root), all = land.all(), put = (e, html) => { if (e.was !== html) { e.innerHTML = e.was = html; return true; } return false; };
  e.classList.toggle('open', on); tab.classList.toggle('open', on); tab.classList.toggle('off', !seen && !on); tab.setAttribute('aria-expanded', on); tab.setAttribute('aria-label', on ? '收起' : '收集目标'); tab.title = on ? '收起' : '收集目标'; put(tab, sign(I.back, 18, 3.4));
  land.corner(S.tall ? 200 : on ? 620 : 246); if (!on) return;
  if (!$('.lst', e)) e.innerHTML = '<button class="grip" data-act="runs" aria-label="收起"></button><header></header><div class="lst"></div><footer></footer>';
  const l = picks(), gs = groups(), help = net.sought().size; if (open && !l.some(p => p.area === open)) open = ''; if (l.length && !open && !begin.shut) open = l[l.length - 1].area;
  put($('header', e), `<h2>${adding ? '添加区域' : '收集目标'}</h2>${both() && !adding ? modes() : ''}`);
  const box = $('.lst', e), far = box.scrollTop; if (put(box, adding ? list('data-act="toggle"') : l.length ? l.map(p => row(p.area, gs)).join('') : row('', gs))) { box.scrollTop = far; for (const b of $$('.kds button, .fws i', box)) { const i = $('img', b); if (i) pale(b, i.getAttribute('src')); } }
  put($('footer', e), `${all.areas.length > 1 ? `<button class="qt" data-act="adding">${adding ? '完成' : '添加区域'}</button>` : ''}${help && !adding ? `<button class="qt" data-act="help">有人求助<small class="num">${help}</small></button>` : ''}`);
}
/** An area of the map becomes one of them, with the kinds of the one before, or is none any more. */
export function toggle(a, of) { const l = picks(), had = chosen(a), new_ = press(a, of, l.length ? l[l.length - 1].kinds : wants('')); begin.shut = false; if (new_[0][1]) open = new_[0][0]; if (had) remove(a, new_); else collects(new_); update(); }
function remove(a, new_) { const was = new Map(picks().map(p => [p.area, p.kinds])); collects(new_); net.undone(`已移除${plain(land.all().areas[a].name)}`, () => { collects(new_.map(([id]) => [id, was.get(id) || null]).sort((a, b) => !a[1] - !b[1])); update(); }); }
export const change = (id, kinds, on) => collects((id === '*' && picks().length ? picks().map(p => p.area) : [id === '*' ? '' : id]).map(a => { const l = wants(a); for (const k of kinds) if (on) l.add(k); else l.delete(k); return [a, [...l]]; }));
/** All of a group, or none of it. */
export function group(d) { const sum = counts(d.in), l = groups().find(g => g.i === +d.g).kinds.filter(k => sum[k.of.i][1]).map(k => k.id), had = wants(d.in); change(d.in, l, !l.every(k => had.has(k))); }
export const DO = {
  unfold: d => { const was = open === d.in; if (!picks().length) return; begin.shut = was; open = was ? '' : d.in; update(); },
  kind: d => { const on = !wants(d.in).has(d.id); change(d.in, [d.id], on); offer(d.id, d.in ? index(d.in) : land.area()); update(); },
  group: d => { group(d); update(); },
  adding: () => { adding = !adding; update(); },
  toggle: d => toggle(+d.to, d.of && +d.of), drop: d => { remove(index(d.in), [[d.in, null]]); update(); },
};

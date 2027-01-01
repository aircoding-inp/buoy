// What the player has made himself: the entries of the map in use, as maps.rs has them, and what belongs to the game whatever map that is:
// his routes in `routes.json` and his ways in `ways.json`. The page holds them, changes them at once and tells the host.
import { called, esc, game, tell } from './base.js';
import { land, there } from './land.js';

let heard = () => {};
export const onown = f => { heard = f; };
/** One of the files; `key` says of which map and which state, and before it is read it is as if there were nothing. */
function kept(none, now) {
  let had = '', asked = '', all = null;
  const key = m => { const [f, id] = now(m); return f ? `${f.file} ${f.version}` : `none ${id}`; };
  return {
    get() {
      const m = there()?.maps; if (!m) return none();
      const k = key(m), f = now(m)[0];
      if (k !== had && k !== asked) {
        asked = k;
        if (!f) { all = null; had = k; } else fetch('shelf/' + f.file).then(r => r.json()).then(v => { if (asked !== k) return; all = v; had = k; heard(); }, e => tell({ do: 'fault', text: 'own map: ' + e }));
      }
      return all || (all = none());
    },
    read() { this.get(); const m = there()?.maps; return !!m && had === key(m); },
  };
}
const map = kept(() => ({ places: {}, kinds: {}, areas: {}, grounds: {}, notes: {} }), m => [m.mine, m.now]);
const roads = kept(() => ({ routes: {} }), m => [m.roads, 'routes']);
const ground = kept(() => ({ ways: {} }), m => [m.lit, 'ways']);
const given = kept(() => ({ ways: {} }), m => [m.led, 'led']);
const last = kept(() => ({}), m => [m.trail, 'trail']);
/** Of the map in use. */
export const mine = () => map.get();
export const routes = () => roads.get().routes || {};
export const ways = () => ground.get().ways || (ground.get().ways = {});
const HEX = /^[0-9a-f]{16}$/;
/** Whether he has put it there himself; what he has only changed says how it was. */
export const his = id => { const e = HEX.test(id) && mine().places[id]; return !!e && !e.was; };
/** Which sign an entry has, '' for a place that is no mark. */
const sign_of = e => /^sign\.(\w+)$/.exec(e?.kind || e?.was?.kind || '')?.[1] || '';
const seen = e => ({ ...e.was, ...e, sign: sign_of(e), words: e.tip });
/** The marks on this map that he has put there or changed, `[id, mark]` each. */
export const marks = () => Object.entries(mine().places || {}).filter(([, e]) => e && sign_of(e)).map(([id, e]) => [id, seen(e)]);
export const mark = id => { const e = mine().places?.[id]; return e && sign_of(e) ? seen(e) : null; };
/** The way by which he is led to each place, also one that others have walked. */
export const led = () => given.get().ways || {};
/** The way that he went last, as a route, if he went anywhere. */
export const trail = () => { const t = last.get(); return t?.stops ? t : null; };
/** Whether that is what the files say. */
export const read = () => { const a = map.read(), b = roads.read(), c = ground.read(); return a && b && c; };
/** An id for one more thing: nothing else has it, here or with another player. */
export const another = () => [...crypto.getRandomValues(new Uint8Array(8))].map(b => b.toString(16).padStart(2, '0')).join('');
/** `[part, id, entry]` each; null takes one away. */
export function set(of) { for (const [part, id, e] of of) { const m = part === 'ways' ? ground.get() : part === 'routes' ? roads.get() : mine(), l = m[part] || (m[part] = {}); if (e === null) delete l[id]; else l[id] = e; } tell({ do: 'map', what: 'set', id: there().maps.now, of }); }
export const follow = id => { there().maps.route = id; tell({ do: 'map', what: 'follow', route: id }); };
/** The route that he follows, if it is there. */
export const followed = () => { const r = there()?.maps?.route; return r && routes()[r] ? r : ''; };

/** What was changed on a page and what of it was taken back, for each map: it outlives the page, not the program. */
export const steps = () => { const all = new Map(); return of => all.get(of) || (all.set(of, [[], []]), all.get(of)); };
/** Whether an entry is still as a step has left it. What was changed elsewhere since, over the game or by a new map, is not undone from here. */
export const still = (now, left) => !now === !left && (!left || ['chart', 'x', 'y', 'kind', 'name', 'tip'].every(k => left[k] == null || left[k] === now[k]));
/** Brings a spot into sight, if it is not. */
export function seek({ chart, x, y }) {
  const c = land.all().chart.get(chart); if (c === undefined || x == null) return; if (c !== land.where().chart) land.see(c);
  const [a, b] = land.put(x, y), [w, h] = land.size(); if (a < 90 || b < 110 || a > w - 90 || b > h - 150) land.nearer({ x, y }, 1);
}

/** What a route without a name is called: where most of its places are, and when it was made. */
export function titled(r) {
  if (r.name) return r.name; if (!r.stops.length) return '新路线';
  const a = land.all(), n = new Map(); for (const s of r.stops) { const p = s.id && a?.place.get(s.id); if (p) n.set(p.area, (n.get(p.area) || 0) + 1); }
  // One area only if that is where it is; else the whole of it has a name too.
  const [most] = [...n].sort((x, y) => y[1] - x[1]), sum = [...n.values()].reduce((x, y) => x + y, 0), w = a?.worlds[world(r.stops[0]?.chart)], where = !most ? '' : most[1] > sum / 2 ? a.areas[most[0]].name.replace(/·/g, ' ') : a.worlds.length > 1 && w?.name || called(game().name)[1], t = new Date(r.at || 0), when = r.at ? `${t.getMonth() + 1}月${t.getDate()}日` : '';
  return [where, when].filter(Boolean).join(' ');
}
/** The world that a chart belongs to. */
export const world = chart => { const a = land.all(), i = a.chart.get(chart); return i === undefined ? -1 : a.charts[i].in; };
export const km = m => m < 995 ? `${Math.round(m / 10) * 10} 米` : `${(m / 1000).toFixed(m < 9950 ? 2 : 1)} 公里`;
const PILE = [[0, 19, 34], [0, 17, 34], [0, 15, 34]];
/** How high: the floors as a pile of three thin sheets, however many there are, the present one with its ground on it. `act`: what a press on it does. */
export function pile(act) {
  const l = land.floors(), i = l ? l.findIndex(f => f.chart === land.where().chart) : -1; if (!l || l.length < 2 || i < 0) return ''; const at = !i ? 0 : i === l.length - 1 ? 2 : 1;
  return `<button class="flo" ${act} title="换层" aria-label="换层，现在${esc(l[i].name)}"><span>${PILE[at].map((y, j) => `<i class="${j === at ? 'on' : ''}" style="top:${y}px;z-index:${j === at ? 9 : 8 - j}">${j === at ? `<canvas width="96" height="96" data-of="${l[i].chart}"></canvas>` : ''}</i>`).join('')}</span><b>${esc(l[i].name)}</b></button>`;
}
/** The ground on the present one. */
export function paint(root) { const c = root.querySelector('.flo canvas'); if (!c) return; const [x0, x1, y0, y1] = land.extent(+c.dataset.of), r = Math.min(x1 - x0, y1 - y0) * .32, x = (x0 + x1) / 2, y = (y0 + y1) / 2; land.plate(c, +c.dataset.of, [x - r, x + r, y - r, y + r], false, true); }

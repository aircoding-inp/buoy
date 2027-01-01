// What the map pages share: the ground of the present game, and the plugin that knows what lies on it.
import { M, S, dress, open, tell } from './base.js';
import { ground } from './ground.js';

let heard = () => {}, out = () => {}, tap = () => false;
export const land = ground({ tell, changed: () => heard(), beyond: () => out(), tapped: o => tap(o) });
export const onland = f => { heard = f; };
/** Whoever zooms out further than the map goes. */
export const onout = f => { out = f; };
/** Asked first when he touches the land, with the sign or place that he has hit: true if that meant something else. */
export const ontap = f => { tap = f; };
/** The part that collects, whose pages say what the map shows. */
export const holder = () => { const l = open()?.plugins || []; return l.find(p => p.map && p.choice) || l.find(p => p.maps || p.choice) || null; };
/** What the game's own map still needs: the player's word, the time to come, or another try. */
export const wanted = () => open()?.fetch.find(f => f.missing || f.on == null || f.on === false && !holder()?.map);
export const there = () => { const p = holder(); return p && p.map && p.choice ? p : null; };
/* How long an answer of the host may still be one from before what the player has just done. */
const LAG = 450;
let marked = 0, waits = 0;
const held = new Map();
/** What the player sets is so at once, and stays so against an older answer. `what`: a later word on the same takes its place. */
export function hold(what, set) { held.set(what, { set, game: S.game, till: performance.now() + LAG }); set(there()); }
/** What the host says goes to the ground, but not what is older than what the player has just done. */
export function hear() {
  const p = there(); if (!p) return false;
  for (const [what, h] of held) if (h.game !== S.game || h.till < performance.now()) held.delete(what); else h.set(p);
  const rest = marked + LAG - performance.now(); if (rest > 0) { clearTimeout(waits); waits = setTimeout(() => { hear(); heard(); }, rest); return true; }
  const c = dress(S.game), num = n => new RegExp(`--${n}:([\\d ]+)`).exec(c)[1], a = /--a:([^;]+)/.exec(c)[1];
  land.take(p, M.open.pictures, { accent: a, ink: num('in'), paper: num('pa'), mist: num('pb').split(' ').map(Number), mid: num('mid') }, M.open.here);
  answered(); return true;
}
/** To the part that collects. */
export const say = (id, value) => tell({ do: 'page', plugin: holder().id, id, value });
/** In which order he is best led along something only that plugin reckons, one question after the other; the answer stands in `way.sorted`.
    `of`: what it is for; a newer question for the same takes the place of the old one. */
let asks = [], asked = 0;
export function sort(of, value, done) { asks = [...asks.filter(a => a.of !== of && a.game === S.game), { of, value, done, game: S.game }]; ask(); }
function ask() { const a = asks[0]; if (!a || a.at) return; a.at = Date.now(); a.ask = `${a.at} ${++asked}`; say('order', { ...a.value, ask: a.ask }); }
/** A plugin that has begun anew meanwhile answers nothing: it is asked again. */
function answered() { const a = asks[0]; if (!a?.at || a.game !== S.game) return; const s = there().way?.sorted; if (s?.ask === a.ask) { asks.shift(); a.done(s.order); } else if (Date.now() - a.at < 10000) return; else a.at = 0; ask(); }
/** These kinds, by their ids, and no others are collected in an area, or with '' on all of the map; null: that area is none of them any more. */
export const collect = (area, kinds) => collects([[area, kinds]]);
/** The same of several areas in one go. */
export function collects(all) {
  hold('collect', p => { for (const [area, kinds] of all) {
    const c = p.choice, l = c.picks || (c.picks = []), i = l.findIndex(o => o.area === area); if (area) { if (!kinds) { if (i >= 0) l.splice(i, 1); } else if (i >= 0) l[i].kinds = kinds; else l.push({ area, kinds }); }
    // With the last one gone it is what it was on all of the map before, which the host says in a moment.
    const on = l.length ? new Set(l.flatMap(o => o.kinds)) : area ? null : new Set(kinds); if (on) for (const g of c.groups) for (const k of g.kinds) k.on = on.has(k.id);
  } });
  for (const [area, kinds] of all) say('collect', { in: area, ...kinds && { kinds } });
}
export function mark(i, id, got) { marked = performance.now(); land.mark(i, got); say('mark', { id, got }); }

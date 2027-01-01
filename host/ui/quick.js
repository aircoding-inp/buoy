// To begin at once, without the map: which areas and which kinds, along which route, and the button that begins. It is the same choice as in the drawer
// and on the plate of the map (runs.js, lead.js), only that all areas have the same kinds here.
import { $, $$, I, S, come, esc, mb, open, percent, sign, tell } from './base.js';
import { both, again, pale, swap } from './city.js';
import { collects, hear, land, there, wanted } from './land.js';
import * as lead from './lead.js';
import { followed, read } from './own.js';
import { set, stage } from './nav.js';
import * as runs from './runs.js';

let root, asked = false;
const picks = () => there().choice.picks || [], plain = t => t.replace(/·/g, ' ');
/** What its map still needs is fetched without a question: that is why he is here. */
function fetch_() { const l = (open()?.fetch || []).filter(f => f.missing || !f.on); for (const f of l) { const again = f.on; f.on = true; f.why = null; tell(again ? { do: 'again', plugin: f.plugin } : { do: 'fetch', plugin: f.plugin, on: true }); } asked = true; }
export function begin() { asked = false; lead.begin(() => update()); if (wanted()) fetch_(); }
export function draw(r) {
  root = r;
  root.innerHTML = `${stage()}${set('quick')}<div class="q-bd"><div class="q-hd"></div><div class="q-rw"><section class="q-ar"></section><section class="q-kd"></section></div></div><div class="l-box"></div><div class="q-wt"></div>`;
  update();
}
const put = (s, html) => { const e = $(s, root); if (e.was === html) return null; const b = e.contains(document.activeElement) && JSON.stringify(document.activeElement.dataset), far = e.scrollTop; e.innerHTML = e.was = html; e.scrollTop = far; if (b) $$('button', e).find(o => JSON.stringify(o.dataset) === b)?.focus({ preventScroll: true }); return e; };
/** Until the map is there: how far it has come. */
function waits() {
  const f = wanted(); if (f && !f.on && !asked) fetch_();
  const how = open()?.fetch.find(f => f.missing || f.why), n = how && come(how);
  put('.q-wt', how?.why ? '<h2>地图没下完</h2><button class="go" data-act="more">继续下载</button>' : f ? `<h2>正在下载地图</h2><b class="num">${n === undefined ? how?.got ? mb(how.got) : '' : `${percent(n)}%`}</b>${n === undefined ? '' : `<s style="--p:${percent(n)}%"><i></i></s>`}` : '<h2>正在打开</h2>');
}
export function update() {
  if (!root) return; const on = !!there() && hear() && read() && !!land.all()?.area; root.classList.toggle('ready', on); if (!on) return waits();
  const all = land.all(), l = picks(), had = new Set(l.map(p => p.area)), n = all.left[+again()], to = (data, name, on, n) => `<button ${data} class="${on ? 'on' : ''}" aria-pressed="${on}">${esc(plain(name))}${n ? `<small class="num">${n}</small>` : ''}</button>`, whole = to('data-act="all"', '全图', !l.length, 0);
  put('.q-ar', `<h2>区域</h2>${runs.worlds().length > 1 ? `<div class="chs">${whole}</div>` : ''}${runs.worlds().map((w, _, ws) => `${ws.length > 1 && w.name ? `<h3>${esc(plain(w.name))}</h3>` : ''}<div class="chs">${ws.length > 1 ? '' : whole}${w.l.map(a => to(`data-act="area" data-to="${a}"`, all.areas[a].name, had.has(all.areas[a].id), runs.rests(a))).join('')}</div>`).join('')}`);
  const e = put('.q-kd', `<div class="dst">${runs.grid('*')}</div>`); if (e) for (const b of $$('.kds button', e)) { const i = $('img', b); if (i) pale(b, i.getAttribute('src')); }
  // Along the whole of a route of his it does not count what is chosen.
  put('.q-hd', (both() && !rests() ? runs.modes() : '') + lead.extent()); $('.q-rw', root).inert = rests(); $('.q-rw', root).classList.toggle('rest', rests());
  lead.simple(root, n);
}
const rests = () => !!followed() && lead.entire();
export const gone = () => { root = null; }, shut = () => { const was = lead.shut(); if (was) update(); return was; }, key = e => lead.key(e);
export const DO = {
  quick: lead.DO.quick, unquick: lead.DO.unquick, take: d => { lead.choose(d.key); update(); }, extent: () => { lead.wholly(!lead.entire()); update(); },
  more: () => { fetch_(); update(); },
  mode: d => { swap(d.to === '1'); update(); },
  all: () => { if (rests()) return; const l = picks(), kinds = [...runs.wants('*')]; if (!l.length) return; collects([...l.map(p => [p.area, null]), ['', kinds]]); update(); },
  area: d => { if (rests()) return; const id = land.all().areas[+d.to].id; collects([[id, picks().some(p => p.area === id) ? null : [...runs.wants('*')]]]); update(); },
  kind: d => { if (rests()) return; runs.change('*', [d.id], !runs.wants('*').has(d.id)); update(); },
  group: d => { if (rests()) return; runs.group(d); update(); },
  lead: lead.DO.lead, routes: (d, e, go) => { S.from = 'quick'; go('routes'); },
};

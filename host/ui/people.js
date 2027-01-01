// Whose records there are, for who plays with more than one account: a dial with what the chosen one has gathered, his name at its edge and those
// of the others above and below him; what he calls them, and to give one to the account that plays.
import { $, $$, I, S, art, esc, open, round, tell } from './base.js';
import { nav } from './nav.js';

/** How long a name is for its height, and as much of one as is not longer than `most`. */
const pen = document.createElement('canvas').getContext('2d'), long = t => { pen.font = `900 100px ${getComputedStyle($('#win')).fontFamily}`; return pen.measureText(t).width / 100; }, cut = (t, most) => { if (long(t) <= most) return t; const l = [...t]; while (l.length > 1 && long(`${l.join('')}…`) > most) l.pop(); return `${l.join('')}…`; };
let root, at = 0, key_ = '', names = null;
/** Nothing while only one plays here. */
export const known = () => open()?.people || null;
export const who = () => { const p = known(); return p && p.all.find(a => a.id === p.now); };
const all = () => known()?.all || [], here = () => { const l = all(), i = l.findIndex(a => a.id === key_); at = i >= 0 ? i : Math.max(0, Math.min(l.length - 1, at)); key_ = l[at]?.id || ''; return l[at]; };
export function begin() { names = null; key_ = known()?.now || ''; }
/** The dial: its middle and how large it is. */
const dial = () => S.tall ? { x: S.W / 2, y: 236, r: 144 } : { x: S.W - 340, y: S.H * .53, r: Math.min(292, S.H * .385) };
export function draw(r) {
  root = r; draw.is = {}; draw.of = S.game;
  const p = art(S.game), { x, y, r: R } = dial(), high = R * 2 * 1.3, wide = high * (p?.wide || 1.78), of = (c, w, to) => Math.min(0, Math.max(R * 2 - w, to - c * w));
  root.innerHTML = `<div class="dia" style="left:${x - R}px;top:${y - R}px;width:${R * 2}px;height:${R * 2}px"><i></i><div ${p ? `style="background:${esc(p.url)} ${of(p.x, wide, R)}px ${of(p.y, high, R * .74)}px/${wide}px ${high}px"` : ''}></div><p><b class="num"></b><span>已收集</span></p></div><div class="nms"></div><div class="say0"></div>${nav('people')}`;
  update();
}
/** Where the name of the one that lies `q` further than the chosen one stands: its left end and its middle, and how large it is. On a phone the others stand below him. */
function spot(q) {
  const { y, r } = dial();
  if (S.tall) { const n = q < 0 ? at + q : at + q - 1, rest = all().length - 1, from = Math.max(0, Math.min(at - 1, rest - 4)); return q ? [24, 618 + (n - from) * 56, .5, n >= from && n < from + 4 && 618 + (n - from) * 56 < S.H - 24] : [24, 457, 1, true]; }
  const far = q < 0 ? -52 + q * 56 : q ? 90 + q * 56 : 0, R = r + 40; return [170 + (Math.abs(far) < R ? R - Math.sqrt(R * R - far * far) : R), y - 28 + far, q ? .46 : 1, Math.abs(q) < 4 && y + far > 96 && y + far < S.H - 12];
}
export function update() {
  if (draw.of !== S.game) return draw(root); const c = here(), now = who(); if (!c) return;
  const say = $('.say0', root), html = `${names === null ? '' : `<input value="${esc(names)}" maxlength="16" spellcheck="false" aria-label="名字">`}${names !== null ? '' : round('name', I.pen, '改名')}<div>${names !== null ? '<button class="go" data-act="named">保存</button>' : `${c.id === now?.id ? '' : '<button class="go" data-act="give">转移记录</button>'}${known().back === c.id ? '<button class="ln0" data-act="back">撤回转移</button>' : ''}`}</div>`, [sx, sy] = spot(0), room = S.tall ? S.W - 48 : dial().x - dial().r - 234;
  say.style.cssText = `left:${sx}px;top:${sy}px;--mw:${room}px`; if (html !== draw.is.say) { say.innerHTML = draw.is.say = html; const i = $('input', say); if (i) { i.focus(); i.select(); } }
  const box = $('.nms', root), had = new Map($$('.nmo', box).map(e => [e.dataset.key, e]));
  all().forEach((a, i) => {
    if (Math.abs(i - at) > 7) return; let e = had.get(a.id); had.delete(a.id);
    if (!e) { e = document.createElement('button'); e.className = 'nmo'; e.dataset.key = a.id; e.dataset.act = 'deal'; box.append(e); }
    const [x, y, k, seen] = spot(i - at), on = i === at, is = a.id === now?.id, free = on ? room - 60 - (is ? 84 : 0) : Math.min(480, room / k - (is ? 400 : 260)), size = S.tall ? 42 : 58, wide = long(a.name), [one, two] = S.tall ? [50, 30] : [62, 38];
    const html = `<b>${esc(on ? a.name : cut(a.name, free / size))}</b>${is ? '<u>使用中</u>' : ''}<small class="num">${a.number} 处</small>`; if (e.was !== html) e.innerHTML = e.was = html;
    e.classList.toggle('on', on); e.classList.toggle('out', !seen || on && names !== null); e.disabled = !seen; e.style.transform = `translate(${x.toFixed(1)}px,${y.toFixed(1)}px) scale(${k})`; e.style.setProperty('--mw', `${free}px`); e.style.setProperty('--fs', `${free / wide > two ? Math.min(one, free / wide) : Math.min(two, 2 * free / (wide + 1.2))}px`); e.setAttribute('aria-pressed', on);
  });
  for (const e of had.values()) e.remove();
  say.style.setProperty('--end', `${$('.nmo.on', box).offsetWidth + 14}px`);
  $('.dia b', root).textContent = c.number;
}
export const wheel = by => { if (names !== null) return; at = Math.max(0, Math.min(all().length - 1, at + by)); key_ = all()[at]?.id; update(); };
export function shut() { if (names === null) return false; names = null; update(); return true; }
export function key(e) { if (names !== null) { if (e.key === 'Enter' && !e.isComposing) DO.named(); return; } const by = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[e.key]; if (by) { e.preventDefault(); wheel(by); } }
export const DO = {
  deal: d => { names = null; key_ = d.key; update(); },
  name: () => { names = here().name; update(); },
  named: () => { const c = here(), t = $('.say0 input', root)?.value.trim(); names = null; if (t && t !== c.name) { tell({ do: 'account', what: 'name', id: c.id, name: t }); c.name = t; } update(); },
  give: (d, e, go) => { const c = here(), to = who(); S.sure = { text: `把「${c.name}」的 ${c.number} 处转给「${to.name}」？`, word: '转移', tell: { do: 'account', what: 'give', id: c.id, to: to.id }, done: () => { key_ = to.id; } }; go(); },
  back: () => tell({ do: 'account', what: 'back' }),
};

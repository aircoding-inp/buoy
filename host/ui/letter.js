// What lies over all pages: what the player tells us, and what is new.
import { $, I, M, S, art, esc, phone, sign, tell } from './base.js';
import { stage } from './nav.js';
import * as news from './news.js';

const PICTURES = 3;
/** Which of them is open: '', 'words' or 'news'. */
let on = '', words = '', contact = '', box, timer = 0;
export const seen = () => on;
export { notes } from './news.js';
/** `own`: what this version has brought, as it opens by itself. */
export function open(what, own = false) {
  if (what === 'words' && !on) { words = M.feedback.text || ''; contact = M.feedback.contact || ''; }
  if (what === 'news' && !news.open(own)) return;
  on = what; draw.was = null; draw();
  if (on === 'words' && !phone) $('textarea', box)?.focus();
}
/** False: nothing was open. */
export function shut() {
  if (!on) return false;
  if (on === 'words') { if (timer) keep(true); if (M.feedback.code || M.feedback.why) { M.feedback.code = M.feedback.why = null; tell({ do: 'seen' }); } }
  if (on === 'news') { news.shut(); if (!M.notes.quiet) { M.notes.quiet = true; tell({ do: 'read', on: true }); } }
  on = ''; draw(); return true;
}
/** Kept by the host, so that nothing is lost; not at every letter. */
function keep(now) { clearTimeout(timer); timer = 0; const go = () => { timer = 0; tell({ do: 'draft', text: words, contact }); }; if (now) go(); else timer = setTimeout(go, 400); }

/** A page like the others, over the one he was on. Whoever the art shows looks past the letter: beside it, on a phone above it; `to` is where the letter ends at the right. */
const page = (name, to, body) => `<div class="pg ltr0" role="dialog" aria-modal="true" aria-label="${name}">${art(S.game) ? stage(seat(to)) : her(to)}<div class="nav"><button class="ic" data-act="shut" title="返回" aria-label="返回">${sign(I.back, 28, 3)}</button><h1>${name}</h1></div>${body}</div>`;
/** Before he has been to a game it is Buoy. */
const her = to => { const { W, H, tall } = S, w = tall ? 190 : Math.min(390, (W - to) * 1.3); return `<img class="hr" src="buoy.webp" alt="" draggable="false" style="width:${w}px;left:${tall ? (W - w) / 2 : (to + W - w) / 2 + 20}px;top:${tall ? 54 : H * .18}px">`; };
function seat(to) {
  const p = art(S.game), { W, H, tall, cut: [l, r] } = S;
  const in_ = (v, a, b) => Math.min(b, Math.max(a, v)), h = tall ? Math.max(430, (W + l + r) / p.wide) : Math.max(H * 1.05, (W * .54 + r) / p.wide), w = h * p.wide;
  return [tall ? in_(W / 2 - p.x * w, W + r - w, -l) : in_((to + W) / 2 + 24 - p.x * w, W + r - w, W * .46), in_((tall ? 128 : H * .33) - p.y * h, (tall ? 480 : H * .78) - h, 0), w];
}
/** The front of an envelope: open above, with a notch in which the letter stands, or closed under its flap. */
const front = (w, h, shut) => `<svg viewBox="0 0 ${w} ${h}" aria-hidden="true"><path class="e1" d="${shut ? `M24 0H${w - 24}Q${w} 0 ${w} 24` : `M12 1L${w / 2 - 30} ${h * .36}Q${w / 2} ${h * .44} ${w / 2 + 30} ${h * .36}L${w - 12} 1Q${w} -2 ${w} 14`}V${h - 26}Q${w} ${h} ${w - 26} ${h}H26Q0 ${h} 0 ${h - 26}V${shut ? 24 : 14}Q0 ${shut ? 0 : -2} ${shut ? 24 : 12} ${shut ? 0 : 1}Z"/><path class="e2" d="M16 ${h - 6}L${w / 2 - 20} ${h * .46}Q${w / 2} ${h * .4} ${w / 2 + 20} ${h * .46}L${w - 16} ${h - 6}Z"/>${shut ? `<path class="e3" d="M8 9Q14 0 26 0H${w - 26}Q${w - 14} 0 ${w - 8} 9L${w / 2 + 34} ${h * .55}Q${w / 2} ${h * .62} ${w / 2 - 34} ${h * .55}Z"/>` : ''}</svg>`;
/** The letter as it stands in its envelope: what is wrong is on the sheet, the pictures are clipped to it, and to whom the answer goes is the address.
    As it is sent the sheet goes down into the envelope. */
function letter() {
  const f = M.feedback, busy = f.sends != null, { W, H, tall } = S, w = f.code ? tall ? W - 40 : 640 : tall ? W - 20 : Math.min(780, W - 430), x = f.code ? tall ? 20 : 170 : tall ? 10 : 150, h = f.code ? tall ? 360 : 392 : tall ? 218 : 196, y = f.code ? (H - h) * .5 : H - h - (tall ? 14 : 44);
  const at = `left:${x}px;top:${y}px;width:${w}px;height:${h}px`;
  if (f.code) return page('反馈', x + w, `<div class="env shut" style="${at}">${front(w, h, true)}<i class="seal">${sign(I.tick, 34, 3.4)}</i><h2>收到了</h2><p>编号 <b class="num">${esc(f.code)}</b></p><button class="go" data-act="shut">完成</button></div>`);
  const pics = f.pictures.map(p => `<span class="prt"><img src="shelf/${esc(p.image)}" alt="">${busy ? '' : `<button data-act="unshot" data-id="${esc(p.id)}" title="移除" aria-label="移除">${sign(I.x, 14, 3)}</button>`}</span>`).join('');
  const why = !f.why || busy ? '' : f.why === '没发出去' ? '<p>没发出去<button class="ln0" data-act="pack">导出</button></p>' : `<p>${esc(f.why)}</p>`, m = tall ? 14 : 44, top = tall ? 74 + Math.max(0, H - 750) : 84;
  // Above each other at the edge of the sheet, each as far below the one before as there is room.
  const n = f.pictures.length + (f.pictures.length < PICTURES && !busy), step = Math.min(108, (y - top - 120) / Math.max(1, n - 1));
  return page('反馈', x + w - m, `<div class="flap" style="left:${x}px;top:${y - w * .24}px;width:${w}px;height:${w * .24 + 20}px"></div><div class="slot" style="height:${y + h - 8}px"><div class="sht0 ${busy ? 'goes' : ''}" style="left:${x + m}px;top:${top}px;width:${w - m * 2}px;height:${y + h * .5 - top}px"><textarea maxlength="4000" placeholder="哪里不对，想要什么" aria-label="反馈" style="height:${y - top - (tall ? 118 : 8)}px" ${busy ? 'readonly' : ''}></textarea>
    <div class="pcs0" style="bottom:${tall ? h * .5 + 13 : h * .5 + 22}px;--up:${Math.round(step - 120)}px">${pics}${f.pictures.length < PICTURES && !busy ? `<button class="prt" data-act="shot"><i>${sign(I.plus, 26, 2.6)}</i><b>加截图</b></button>` : ''}</div></div></div>
    <div class="env" style="${at}">${front(w, h)}${why}<div class="adr"><label class="fld">回复到 QQ<input id="contact" maxlength="100" placeholder="选填" ${busy ? 'readonly' : ''}></label>${busy ? '<b class="num pct"></b>' : `<button class="go" data-act="send">${f.why ? '重试' : '发送'}</button>`}</div></div>`);
}
/** How far it has gone: said beside what is drawn, or the sheet would begin anew at every step. */
function goes() { const n = M.feedback.sends, e = on === 'words' && n != null && $('.pct', box); if (!e) return; e.textContent = `正在发送 ${Math.floor(n * 100)}%`; $('.sht0', box).style.transform = `translateY(${Math.round(n * (S.H * .62))}px)`; }

/** What the player writes is never drawn anew: that would take the caret, and half a word of whoever writes Chinese. */
export function draw(b = box) {
  box = b; if (!box) return;
  if (on === 'news') { draw.was = on; return news.draw(box); }
  const html = on ? letter() : '';
  if (html !== draw.was) {
    const f = document.activeElement, [who, a, z] = box.contains(f) ? [f.id || f.tagName, f.selectionStart, f.selectionEnd] : [], t = $('textarea', box);
    // While it is only written in, what is around it can wait for the end of the word.
    if (draw.half && t) return; draw.was = html;
    box.innerHTML = html;
    const w = $('textarea', box), c = $('#contact', box); if (w) w.value = words; if (c) c.value = contact;
    const back = who === 'TEXTAREA' ? w : who === 'contact' ? c : null; if (back) { back.focus(); back.setSelectionRange(a, z); }
  }
  const s = $('[data-act=send]', box); if (s) s.disabled = !words.trim(); goes();
}
export function input(e) {
  if (e.target.matches('textarea')) words = e.target.value; else if (e.target.id === 'contact') contact = e.target.value; else return;
  keep(); const s = $('[data-act=send]', box); if (s) s.disabled = !words.trim();
}
export function key(e) { if (on === 'news') news.key(e); }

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
document.addEventListener('paste', e => { const all = [...e.clipboardData?.files || []].filter(f => f.type.startsWith('image/')); if (on !== 'words' || M.feedback.sends != null || M.feedback.code || !all.length) return; e.preventDefault(); shots(all); });
document.addEventListener('compositionstart', () => { draw.half = true; });
document.addEventListener('compositionend', () => { draw.half = false; if (on) draw(); });

export const DO = {
  ...news.DO, shut, tellus: () => open('words'), news: () => open('news'),
  renew_: () => { shut(); M.shop.program.done = 0; M.shop.program.why = null; tell({ do: 'renew', what: 'program' }); },
  shot: () => file.click(), unshot: d => tell({ do: 'unshot', id: d.id }),
  send: () => { if (!words.trim()) return; keep(true); M.feedback.why = null; tell({ do: 'send' }); }, pack: () => tell({ do: 'pack' }),
};

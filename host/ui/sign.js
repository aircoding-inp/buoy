// Who he is for the others and on his other devices: what is asked of him for it, wherever he needs it, and a page of its own in 设置.
import { $, I, M, S, esc, oneof, sign, tell } from './base.js';
import { air, set } from './nav.js';
import { low } from './screen.js';

const me = () => M.commons?.account;
export const signed = () => !!me()?.in;
/** Which question is open, what goes on once he is in, what he has typed so far, and how many orders had been taken before this one. */
let now = '', next = null, sent = -1, copied = false, root;
const typed = { name: '', user: '', word: '', new: '' };
const SIDES = [['enter', '登录'], ['join', '注册']];
const ASK = {
  enter: { word: '登录', f: [['user', '用户名'], ['word', '密码']], more: [['spare', '忘记密码']] },
  join: { word: '注册', f: [['user', '用户名'], ['name', '昵称'], ['word', '密码']] },
  spare: { head: '重设密码', word: '重设', f: [['user', '用户名'], ['word', '找回码'], ['new', '新密码']], more: [['enter', '返回']] },
  lock: { head: '改密码', word: '保存', small: '其他设备要重新登录', f: [['word', '新密码']] },
  name: { head: '账号', word: '保存', f: [['name', '昵称'], ['user', '用户名']], more: [['lock', '改密码'], ['gone', '删除账号']] },
};
const WHY = { short: '密码至少 8 位', often: '试得太多了，过一会儿再来', away: '没连上，再试一次', user: '用户名要 4 到 16 位，只用英文和数字', taken: '这个用户名已经有人用了', rude: '换一个昵称', kept: '换一个昵称', words: '昵称最多 20 个字', contact: '昵称里不能有联系方式', early: '用户名 7 天能换一次', shut: '这个账号已停用', net: '当前网络暂时不能注册', goes: '原来的账号还在删除，稍后再试' };
const why = () => { const w = me()?.why; return !w ? '' : w === 'word' ? `用户名或${now === 'spare' ? '找回码' : '密码'}不对` : WHY[w] || '没成功，再试一次'; };
const open = (what, then = null) => { now = what; next = then; sent = -1; typed.word = typed.new = ''; if (what === 'name') { typed.name = M.commons.name || ''; typed.user = me().user || ''; } if (me()) me().why = ''; };
/** From this day on he may sign in by another name; nothing: now. */
const until = () => { const t = new Date(me().until * 1000); return me().until * 1000 > Date.now() ? `${t.getMonth() + 1}月${t.getDate()}日` : ''; };
/** Whether he may: who is not in is asked to come in first, and then it goes on by itself. */
export function need(then) { if (signed()) return true; open('enter', then); return false; }
/** What he is asked now. What he types is never part of it: it is put back by `filled`. */
export function dialog() {
  const a = me(); if (!a) return '';
  const box = (head, small, body, yes, no) => `<div class="dim" data-act="sg_x"></div><div class="dlg sgn" role="dialog" aria-modal="true"><h2>${head}</h2>${small ? `<p>${esc(small)}</p>` : ''}${body}<div>${yes}${no}</div></div>`;
  if (a.spare) return box('找回码', '忘记密码时靠它重设，只显示这一次', `<p class="sg_c num">${esc(a.spare)}</p>`, '<button class="go" data-act="sg_kept">记好了</button>', `<button class="qt" data-act="sg_copy">${copied ? '已复制' : '复制'}</button>`);
  if (now) {
    const q = ASK[now], bad = a.busy ? '' : why(), fixed = k => now === 'name' && k === 'user' && until();
    return box(q.head ? esc(q.head) : oneof('sg_to', SIDES, now, 'large'), q.small, `${q.f.map(([k, name]) => `<label class="fld"><span>${name}</span><input data-of="${k}" ${k === 'name' || k === 'user' || now === 'spare' && k === 'word' ? 'type="text"' : 'type="password"'} maxlength="${{ name: 20, user: 16 }[k] || 64}" autocomplete="off" autocapitalize="off" spellcheck="false" ${fixed(k) ? 'disabled' : ''}>${fixed(k) ? `<small>${until()}起能换</small>` : ''}</label>`).join('')}${bad ? `<p class="bad" role="alert">${bad}</p>` : ''}`,
      `<button class="go" data-act="sg_go" ${a.busy ? 'disabled' : ''}>${a.busy ? '请稍等' : q.word}</button>`, (q.more || []).map(([to, word]) => `<button class="sg_w" data-act="sg_to" data-to="${to}">${word}</button>`).join('') || (now === 'lock' ? '<button class="qt" data-act="sg_x">取消</button>' : ''));
  }
  if (a.which) return box('是同一个游戏账号吗？', `${a.which.game}：这台设备收集了 ${a.which.here} 个，你的账号里有 ${a.which.there} 个`, '', '<button class="go" data-act="sg_same" data-to="1">是，合在一起</button>', '<button class="qt" data-act="sg_same">不是，分开记</button>');
  return '';
}
/** After it was drawn anew: what he had typed, and the field that he goes on with. */
export function filled(box) {
  const l = [...box.querySelectorAll('.sgn input')]; for (const i of l) i.value = typed[i.dataset.of];
  (l.find(i => !i.value && !i.disabled && i.dataset.of !== 'name') || l.find(i => !i.disabled) || $('.sgn .go', box))?.focus();
}
/** What the host says of it: once it was taken, what he was about to do goes on. */
export function heard() { const a = me(); if (a && sent >= 0 && !a.busy && a.done !== sent) { const go = next; now = ''; next = null; sent = -1; typed.word = typed.new = ''; if (a.in) go?.(); } }
/** Whether something was shut; the words for getting back in stay until he says so. */
export function shut() { const a = me(); if (a?.spare || !now && a?.which) return true; if (!now) return false; now = ''; next = null; return true; }
function go() {
  const a = me(), q = ASK[now]; if (!q || a.busy) return;
  const empty = q.f.find(([k]) => k !== 'name' && !typed[k].trim()); if (empty) return $(`.sgn [data-of="${empty[0]}"]`)?.focus();
  if ((now === 'join' || now === 'name') && !/^[a-z0-9]{4,16}$/i.test(typed.user.trim())) { a.why = 'user'; return; }
  Object.assign(a, { busy: true, why: '' }); sent = a.done; tell({ do: 'sign', what: now, user: typed.user.trim(), name: typed.name.trim(), word: now === 'spare' ? typed.word.trim() : typed.word, new: typed.new });
}
document.addEventListener('input', e => { const k = e.target.closest?.('.sgn') && e.target.dataset.of; if (k) typed[k] = e.target.value; });
document.addEventListener('keydown', e => { if (e.key === 'Enter' && !e.isComposing && e.target.closest?.('.sgn') && e.target.dataset.of) { e.preventDefault(); $('.sgn .go')?.click(); } });
export const ASKS = {
  sg_to: (d, e, go) => { if (d.to === 'gone') { now = ''; DO.forget_(d, e, go); return; } const then = next; open(d.to, then); }, sg_go: go, sg_x: shut,
  sg_kept: () => { me().spare = null; copied = false; tell({ do: 'sign', what: 'seen' }); }, sg_copy: () => { navigator.clipboard?.writeText(me().spare).then(() => { copied = true; $('.sgn .qt').textContent = '已复制'; }, () => {}); },
  sg_same: d => { me().which = null; tell({ do: 'sign', what: 'same', on: !!d.to }); },
};

/* ---- the page ---- */
const CLOUD = '<path d="M7 18.500a4.500 4.500 0 0 1-.6-8.960 6 6 0 0 1 11.500 1.060A4 4 0 0 1 17.500 18.500z"/>', DONE = `${CLOUD}<path d="M9 13.800l2.300 2.300 4-4.200"/>`;
/** What he can do something about, or has to wait for; nothing while all is well. */
function state(a) {
  if (!a.in) return a.out ? '密码改过了，重新登录就好' : '';
  return a.astray ? '这台设备的时间不准，调准后继续同步' : a.later ? '更新 Buoy 后继续同步' : a.away ? '没连上，连上后自动同步' : '';
}
export function draw(r) {
  root = r; low(r); draw.is = {};
  root.innerHTML = `${air()}<div class="cfg0"><div class="vs0"></div><p class="sg_s"></p><div class="acts"></div><div class="sg_e"></div></div>${set('sign')}`; update();
}
const put = (of, html) => { if (draw.is[of] !== html) $(of, root).innerHTML = draw.is[of] = html; };
export function update() {
  const a = me(), c = M.commons; if (!a) return; const name = a.in ? c.name || a.user || '' : '登录 Buoy 即可', long = a.in ? [...name].length : 5, b = (act, word, cls = 'sg_w', to = '') => `<button class="${cls}" data-act="${act}" ${to && `data-to="${to}"`}>${word}</button>`, well = a.alike ? '收集记录已同步' : '正在同步';
  put('.vs0', a.in ? `<button class="sg_n" data-act="sg_name" title="账号"><h2 class="${long > 8 ? 'long most' : long > 4 ? 'long' : ''}">${esc(name)}</h2>${sign(I.pen, 24, 2.4)}</button><p class="sg_u">${c.name ? `<span class="num">${esc(a.user || '')}</span>` : ''}${state(a) ? '' : `<i class="${a.alike ? 'well' : ''}" role="img" title="${well}" aria-label="${well}">${sign(a.alike ? DONE : CLOUD, 26, 2)}</i>`}</p>` : `<h2 class="long">${name}</h2><p class="sg_y">双端、跨设备收集进度同步</p><p class="sg_y">共创在线交互地图</p>`);
  put('.sg_s', state(a)); put('.acts', a.in ? '' : b('sg_to', '登录', 'go', 'enter') + b('sg_to', '注册', 'sg_w', 'join'));
  put('.sg_e', a.in ? b('sg_off', '退出登录') : c.forget ? '<p>正在删除</p>' : '');
}
export const DO = {
  sg_name: () => open('name'),
  sg_off: (d, e, go) => { S.sure = { text: '退出登录？', small: '收集记录留在这台设备上', word: '退出', tell: { do: 'sign', what: 'leave' } }; go(); },
  forget_: (d, e, go) => { S.sure = { text: '删除账号？', small: '账号、分享过的和同步的记录都会删掉，这台设备上的记录还在', word: '删除', no: '留着', red: true, tell: { do: 'commons', what: 'forget' } }; go(); },
};

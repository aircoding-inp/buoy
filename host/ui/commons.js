// What other players put down: marks on our map, what they say to a place, routes and maps. The host lays the list of what is seen now on the
// shelf, see program/commons.rs; here it is read, and what the player says to one of them goes back.
import { $, I, M, S, called, esc, game, sign, tell } from './base.js';
import { land, there } from './land.js';
import { another, mine, set } from './own.js';
import { need, signed } from './sign.js';

export const UP = '<path d="M7 10.500l4-7.500c1.800 0 2.800 1.200 2.500 3L13 9h5.500c1.300 0 2.200 1.200 1.900 2.500l-1.500 6.500c-.2 1.200-1.200 2-2.400 2H7zM7 10.500H3.500V20H7"/>', FLAG = '<path d="M5 21V4M5 4.500h13l-3 4.500 3 4.500H5"/>',
  HIM = '<circle cx="10" cy="8" r="4"/><path d="M3 20.500c0-4 3-6.500 7-6.500 1 0 2 .2 2.800.5M15.500 15.500l5.500 5.500M21 15.500l-5.500 5.500"/>';
let had = '', kind = '', wants = '', all = [], charts = new Map(), under = new Map(), other = new Map(), heard = () => {};
export const oncommons = f => { heard = f; };
export const online = () => M.commons || {};
/** What the player has there of this game: `things` by `mark/<id>` and the like, `voices` by number, what he has said, and what he
    cannot find. */
export const his = () => online().game || { things: {}, voices: {}, says: [], asks: {} };
/** Whether there is anything of sharing at all: without an address the player sees nothing of it. */
export const shared = () => !!online().on;
/** Whether this game's things are to be had: not before the first index came, and not while the game is closed there. */
const reached = () => !!online().game?.is;

/** Which of them the page wants: 'marks', 'routes', 'maps', or '' for none. */
export function looks(what) { const c = online(); wants = what; if (c.looks === what) return; c.looks = what; c.file = null; tell({ do: 'commons', what: 'looks', value: what }); }
/** Those of this kind, his own too, the most useful first. */
export function list(what) {
  // Another game was opened after the page had said it.
  if (what === wants && online().game && online().looks !== what) looks(what);
  const f = online().looks === what && online().file; if (!f) return [];
  if (f !== had) {
    had = f; fetch('shelf/' + f).then(r => r.json()).then(l => {
      if (had !== f) return; kind = what; charts = new Map(); under = new Map(); other = new Map();
      if (what === 'marks') { for (const u of l.says) under.set(u.place, u); for (const c of l.changed) other.set(c.place, c); l = l.marks; }
      all = l.sort((a, b) => good(b) - good(a));
      for (const o of l) if (!o.own && what === 'marks') { const c = charts.get(o.chart); c ? c.push(o) : charts.set(o.chart, [o]); } heard();
    }, () => { had = ''; });
  }
  return kind === what ? all : [];
}
export const others = what => list(what).filter(o => !o.own);
/** On our map alone, and only while others are to be seen there. */
export const on = chart => list('marks').length ? charts.get(chart) || [] : [];
export const find = id => all.find(o => o.id === id);
const good = o => o.up + (o.more || 0) - (o.down || 0);
/** What others have changed at a place, with how it `was`. */
export const changed = id => { list('marks'); return other.get(id); };
/** The places and marks that somebody cannot find, each with how many. */
export function sought() { const l = list('marks'), out = new Map(); for (const [id, u] of under) if (u.lost) out.set(id, u.lost); for (const m of l) if (m.lost) out.set(m.id, m.lost); return out; }
/** So many people say the same here. */
export const times = o => o.more > 1 ? `×${o.more}` : '';

/** Where a picture beside the map in use lies, once it is here. */
export const beside = name => { const src = name && land.src(`my/${there().maps.now || 'own'}/${name}`); return src ? `shelf/${encodeURI(src)}` : ''; };
/** The pictures that are seen now, by the number of the mark, of what was said or of a note: an address once it is here. */
let want = new Set(), asked = '', /** The pictures that went along with what he has said, until they come back from there. */ sent = new Map();
export function photo(id) { const [base, n] = id.split('+'), own = mine().notes?.[base]; if (own) return beside(n ? own.more?.[n - 1] : own.photo); const f = online().photos?.[id], s = !f && his().says.find(s => s.id === id); if (id) ask(id); return f ? `shelf/${f}` : s ? sent.get(`${s.of} ${s.words}`) || '' : ''; }
function ask(id) { if (!want.size) setTimeout(() => { const l = [...want].sort(), k = l.join(); want = new Set(); if (k !== asked) { asked = k; tell({ do: 'commons', what: 'photos', ids: l }); } }); want.add(id); }

/* ---- what he says to one ---- */
export const voice = id => his().voices[id] || {};
/** Saying it again takes it back. */
export function judge(id, up, of = '') { if (!need(() => judge(id, up, of))) return; const v = voice(id), now = v.up === up ? null : up; if (online().game) online().game.voices[id] = { ...v, up: now }; tell({ do: 'commons', what: 'judge', id, of, up: now }); }
/** How many like a map and have fetched it, and whether he likes it; nothing for one that only he has. `ours`, `game`: the two that are no player's. */
export const counts = (c, maps = list('maps')) => c.none || c.add ? null : c.o || (c.id && !c.ours ? maps.find(o => o.own === `map/${c.id}`) : online().game?.maps?.[c.ours ? 'ours' : 'game']) || null;
/** Whether he can say so now: of one that is not his, while it can go there and he wants to have to do with others. */
export const likable = c => reached() && !online().game.off && !online().alone && !online().away && !c.o?.mine && (c.ours || !c.id) && !!counts(c);
export function like(c) { if (!need(() => like(c))) return; const n = counts(c); n.like = !n.like; n.liked = Math.max(0, (n.liked || 0) + (n.like ? 1 : -1)); tell({ do: 'commons', what: 'like', id: c.o ? c.o.id : c.ours ? 'ours' : 'game', on: n.like }); }
/** He has pressed to fetch one of those two. */
export const takes = c => { if (shared() && !online().alone && !c.o && (c.ours || !c.id)) tell({ do: 'commons', what: 'took', id: c.ours ? 'ours' : 'game' }); };
const report = (id, what) => { S.sure = { text: `举报${what}？`, word: '举报', no: '算了', need: true, tell: { do: 'commons', what: 'bad', id } }; };
/** Against one by somebody else, and against all that is by him. */
export const flag = o => `<button class="ic" data-act="bad" data-id="${o.id}" title="举报" aria-label="举报">${sign(FLAG)}</button>${o.who ? `<button class="ic" data-act="unsee" data-who="${o.who}" title="屏蔽这个玩家" aria-label="屏蔽这个玩家">${sign(HIM)}</button>` : ''}`;
/** The signs in the corner for a route of somebody else; whether it is of use says who has taken it. */
export const signs = o => { if (!o || o.mine) return ''; const on = voice(o.id).up === true; return (o.been ? `<button class="ic ${on ? 'lit0' : ''}" data-act="yes" data-id="${o.id}" title="有用" aria-label="有用" aria-pressed="${on}">${sign(UP)}</button>` : '') + flag(o); };
/** What he has just done stands there for a moment, and one press takes it back, on whatever page he is by then; `foot`: below, beside the plate. */
let line = null;
export function undone(text, back, foot) {
  clearTimeout(undone.t); line?.remove(); line = document.createElement('div'); line.className = foot ? 'tst foot' : 'tst'; line.setAttribute('role', 'status'); line.innerHTML = `<span>${esc(text)}</span><button>撤回</button>`;
  $('button', line).onclick = () => { clearTimeout(undone.t); line.remove(); back(); }; $('#win').append(line); undone.t = setTimeout(() => line.remove(), 6000);
}
function unsee(who) { const say = on => tell({ do: 'commons', what: 'unsee', who, on }); say(true); undone('已屏蔽这个玩家', () => say(false)); }

/* ---- what is said of a place or a mark: one level ---- */
const FEW = 3, MOST = 80, READY = ['在上面', '在下面', '在里面', '要先开机关', '要先打败敌人', '晚上才有', '找到了，谢谢'], AWAY = '<path d="M5 5l14 14M19 5L5 19"/>',
  SEND = '<path fill="currentColor" d="M3.500 11.200L20.500 3.500 15 20.500 11 13z"/>';
/** By what others know it: a thing that was shared by its number there, a place of the game's map by its own. */
export const known = id => his().things[`mark/${id}`]?.id || (find(id) ? id : `@${id}`);
const about = of => of[0] === '@' ? under.get(of.slice(1)) : find(of);
/** Whether something can be said here: on our map, and not of what only he has. */
export const talks = () => reached() && !!online().ours;
/** `now`: of what it is, where that lies and what it is `to` on his map; `pic`: whether the picture of the game goes with it;
    `ready`: the sentences that lie open to be taken. */
let now = null, open = '', ready = false, flips = false, /** The pictures that go along, by their files: three at most; '' is what he saw last. */ picks = [];
/** So many pictures one comment has at most. */
export const MOST_PICS = 3; const ROW = 12;
export { MOST };
/** Who made the map in use, for what it says itself. */
export const source = () => { const m = there()?.maps, l = m?.maps || []; return (l.find(o => o.id === m.now && o.id !== 'ours') || l.find(o => !o.id))?.name || '地图'; };
/** The pictures that go along, by their files; and which are to. */
export const picked = () => chosen().slice();
export const pick = files => { picks = files.slice(0, MOST_PICS); };
/** The pictures of the game that he has made with the key, the newest first; where he has none, what the program saw last. */
export const shots = () => { const l = M.open?.shots?.all || []; return l.length ? l : online().view ? [{ file: '', src: online().view }] : []; };
const chosen = () => { const l = shots(); return picks = picks.filter(f => l.some(s => s.file === f)); };
/** Two heads, filled: others are there. */
const ONE = '<svg width="17" height="17" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="12" cy="7.500" r="4.700"/><path d="M3.500 21c0-5 3.600-8 8.500-8s8.500 3 8.500 8z"/></svg>', BOTH = '<svg width="19" height="19" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="9" cy="8" r="4.200"/><path d="M1.500 20c0-4.300 3.200-7 7.500-7s7.500 2.700 7.500 7z"/><path d="M15.300 4.100a4.200 4.200 0 0 1 0 7.800 6.600 6.600 0 0 0 0-7.800zM18.300 20h4.200c0-3.800-2.300-6.400-5.900-6.900 1.200 1.700 1.700 4 1.700 6.900z"/></svg>';
/** Whether what others put down is seen on our map, which need not be the one in use. */
export const meets = (ours = online().ours) => !!ours && reached() && !online().game.off && !(online().ours && online().alone);
/** The sign of a map that shows it. `bare`: only the picture, where there is no room for the word. */
export const badge = (is = meets(), bare = false) => is ? `<span class="onl ${bare ? 'bar0' : ''}" tabindex="0" role="note" aria-label="在线，可以看到其他玩家的标记" data-tip="可以看到其他玩家的标记">${BOTH}${bare ? '' : '<b>在线</b>'}</span>` : '';
/** Whether what he writes is for all: only where others can read it, and as he chose last. */
export const aloud = () => signed() && talks() && !online().game.off && !!online().aloud;
/** The first picture that goes along, if he wants one; `keep` puts the first `most` of them beside his map, the first under this number, and says their names. */
export const shown = () => { const f = chosen()[0]; return f == null ? '' : `shelf/${shots().find(s => s.file === f).src}`; };
export const plain = () => { picks = []; ready = false; };
export function keep(id, most = MOST_PICS) {
  const l = chosen().splice(0, most).map((from, i) => { const file = `${i ? another() : id}.jpg`; tell({ do: 'map', what: 'shot', id: there().maps.now, file, ...from && { from } }); return file; });
  return l.length ? l : undefined;
}
/** What he has chosen beyond the picture of a new mark stays under it, for himself. */
export function rest(at) { const id = another(), l = keep(id); if (l) set([['notes', id, { ...at, text: '', at: Date.now(), photo: l[0], ...l[1] && { more: l.slice(1) } }]]); }
/** For whom it is: a coin with two sides, turned by a press; and what the others call him, where that matters. */
function seenby() {
  const on = aloud(), name = online().name, turns = flips; flips = false;
  return `<button class="coin ${on ? 'on' : ''} ${turns ? 'turn' : ''}" data-act="aloud" data-to="${on ? '' : '1'}" role="switch" aria-checked="${on}" title="${on ? '改成仅自己看' : '改成给所有人看'}"><i>${on ? BOTH : ONE}</i>${on ? '所有人' : '仅自己'}</button>${on && name ? `<span class="nmd">${esc(name)}</span>` : ''}`;
}
/** Away from a board: all that is said here, one after the other, as what it is. What only he reads first, then the others', then what he has said to all.
    `drop`: the sign that takes one of his away; `can`: he may say that it is of use. */
export function entries({ of, to, loud }) {
  const own = loud ? his().says.filter(s => s.of === of) : [], ids = new Set(own.map(s => s.id)), l = loud ? (about(of)?.says || []).filter(s => !ids.has(s.id)) : [], may = loud && (of[0] === '@' || about(of)?.been || about(of)?.mine);
  const pics = s => !s.photo ? [] : [s.id, ...Array.from({ length: s.id ? s.more?.length ?? (s.more || 0) : 0 }, (_, i) => `${s.id}+${i + 1}`)].map(id => ({ id, src: photo(id) }));
  return [...notes(to).map(([id, n]) => ({ id, mine: true, by: '仅自己', words: [n.text], pics: pics({ id, photo: n.photo, more: n.more }), drop: 'unnote' })),
    ...l.map(s => ({ id: s.id, by: s.by || '玩家', who: s.who, words: [s.words], pics: pics(s), can: !!may, up: !!voice(s.id).up })),
    ...own.map(s => ({ id: s.id, mine: true, by: online().name || '我', note: waits(s).replace(/<[^>]+>/g, ''), words: [s.words], pics: pics(s), drop: 'unsay' }))];
}
/** What is written next is about this; whether others read it. */
export function spoken(at_) { const loud = at_.loud = at_.loud && talks(); if (now?.of !== at_.of) { plain(); open = ''; } now = at_; return loud; }
/** He has written it: for all, or for himself. */
export const send = t => { now?.loud && aloud() ? said('say', t) : noted(t); };
export { seenby as forwhom };

/** Where he writes, the same everywhere: the picture, the words, ready ones to fill in, for whom it is, and the button `act` that says `word` if it is the
    main thing there. `src`: a picture that is there already; `loud`: whether others can read it. */
export function writing({ act = 'send', word = '发送', most = MOST, hint, text = '', loud, src = '', says = READY }) {
  const on = chosen(), full = on.length >= MOST_PICS, row = shots().slice(0, ROW).map(s => `<span class="sh ${on.includes(s.file) ? 'on' : full ? 'off' : ''}"><button class="pk" data-act="attach" data-file="${s.file}" style="background-image:url('shelf/${s.src}')" title="${on.includes(s.file) ? '不附这张' : full ? `一条最多 ${MOST_PICS} 张` : '附上这张'}" aria-label="附上这张" aria-pressed="${on.includes(s.file)}">${on.includes(s.file) ? sign(I.tick, 15, 3.4) : ''}</button>${s.file ? `<button class="ic" data-act="toss" data-file="${s.file}" title="删除截图" aria-label="删除截图">${sign(I.bin, 13, 2.4)}</button>` : ''}</span>`).join('');
  return `<div class="wr">${src ? `<div class="pcv" style="background-image:url('${src}')"><button class="ic" data-act="unframe" title="去掉画面" aria-label="去掉画面">${sign(AWAY, 15, 3)}</button></div>` : ''}${row ? `<div class="sht">${row}</div>` : ''}`
    + `<input maxlength="${most}" value="${esc(text)}" placeholder="${esc(hint)}" aria-label="${esc(hint)}" spellcheck="false" autocomplete="off"><span class="rdy">${ready ? `<span class="rds">${says.map((s, i) => `<button data-act="fill" data-to="${esc(s)}" style="animation-delay:${(says.length - 1 - i) * 22}ms">${esc(s)}</button>`).join('')}</span>` : ''}<button class="ic ${ready ? 'on' : ''}" data-act="ready" title="常用语" aria-label="常用语" aria-expanded="${ready}">${sign(I.talk, 22, 2.2)}</button></span>`
    + `<div>${loud && !online().game.off ? `${seenby()}` : ''}`
    + `<button class="ic snd" data-act="${act}" title="${word}" aria-label="${word}">${word === '保存' ? sign(I.tick, 23, 3) : sign(SEND, 22, 1.8)}</button></div></div>`;
}
/** Why nothing of his goes there. */
const BARRED = { shut: '分享已停用', net: '当前网络暂停分享' };
const waits = s => s.why ? `<small class="why">${{ contact: '去掉联系方式再发', words: '换个说法再发', rude: '换个说法再发', ...BARRED }[s.why] || '没发出去'}</small>` : s.state === 'hidden' || s.state === 'gone' ? '<small class="why">已隐藏</small>' : '';
/** Who says it: a round head in a colour that stays the same for him. */
const TONES = ['#2f7fd6', '#d2577a', '#2c9a83', '#8a63d2', '#c9762b', '#4b6cb7', '#3c9a4e'];
const head = (name, key) => `<i class="hd" style="background:${TONES[[...key].reduce((n, c) => (n * 31 + c.charCodeAt(0)) >>> 0, 7) % TONES.length]}">${esc([...name][0])}</i>`, me = '<i class="hd me">我</i>';
/** What he has written for himself, the newest first. */
const notes = to => Object.entries(mine().notes || {}).filter(([, n]) => n.to === to).sort((a, b) => (b[1].at || 0) - (a[1].at || 0));
/** `few`: only so many, beside all else that the card says. */
function lines({ of, to, loud }, few) {
  const own = loud ? his().says.filter(s => s.of === of) : [], ids = new Set(own.map(s => s.id)), l = loud ? (about(of)?.says || []).filter(s => !ids.has(s.id)) : [], some = open === of || few ? l : l.slice(0, FEW), more = l.length - some.length, off = online().game?.off;
  const view = s => !s.photo ? '' : `<span class="ths">${[s.id, ...Array.from({ length: s.id ? s.more?.length ?? (s.more || 0) : 0 }, (_, i) => `${s.id}+${i + 1}`)].map(id => { const src = photo(id); return `<button class="th" data-act="large" data-id="${id}" aria-label="放大" ${src ? `style="background-image:url('${src}')"` : ''}></button>`; }).join('')}</span>`, no = (act, id, text, d, size, more = '') => `<button class="no" data-act="${act}" data-id="${id}" title="${text}" aria-label="${text}" ${more}>${sign(d, size, 2.6)}</button>`;
  /** For whom words of his own are: the coin, which a press turns. */
  const side = (act, id, on) => `<button class="coin sm ${on ? 'on' : ''}" data-act="${act}" data-id="${id}" role="switch" aria-checked="${on}" title="${on ? '改成仅自己看' : '改成给所有人看'}"><i>${on ? BOTH : ONE}</i>${on ? '所有人' : '仅自己'}</button>`;
  const may = loud && (of[0] === '@' || about(of)?.been || about(of)?.mine);
  const all = [...notes(to).map(([id, n]) => `<p class="pv">${me}${loud && !off && [...n.text].length <= MOST ? side('shout', id, false) : '<small>仅自己</small>'}${n.text ? `<span>${esc(n.text)}</span>` : ''}${view({ id, photo: n.photo, more: n.more })}${no('unnote', id, '删除', AWAY, 13)}</p>`),
    ...some.map(s => { const v = voice(s.id); return `<p>${head(s.by || '玩家', s.who || s.by || s.id)}<small>${esc(s.by || '玩家')}</small>${s.words ? `<span>${esc(s.words)}</span>` : ''}${view(s)}${may ? `<button class="no ${v.up ? 'on' : ''}" data-act="good" data-id="${s.id}" title="有用" aria-label="有用" aria-pressed="${!!v.up}">${sign(UP, 18, 2.2)}</button>` : ''}${no('bad', s.id, '举报', FLAG, 14, 'data-of="1"')}${s.who ? `<button class="no" data-act="unsee" data-who="${s.who}" title="屏蔽这个玩家" aria-label="屏蔽这个玩家">${sign(HIM, 15, 2.4)}</button>` : ''}</p>`; }),
    ...own.map(s => `<p>${me}${s.id && !s.asks ? side('hush', s.id, true) : `<small>${esc(online().name || '我')}</small>`}${s.words ? `<span>${esc(s.words)}</span>` : ''}${view(s)}${waits(s)}${no('unsay', s.id, '删除', AWAY, 13)}</p>`)];
  const lost = loud && about(of)?.lost || 0, rest = few ? all.length - few : more;
  return all.slice(0, few || all.length).join('') + (rest > 0 || few && lost ? `<button class="mor" data-act="${few ? 'talk' : 'more'}">${[rest > 0 && `还有 ${rest} 条`, few && lost && `${lost} 人找不到`].filter(Boolean).join('　')}</button>` : '');
}
/** How it stands with his asking: without a network it goes later. */
export const plea = a => a.answers ? '有人回答了' : a.due && online().away ? '联网后发出求助' : '已求助';
/** What was said, who cannot find it, and where he writes himself. `at`: where it lies; `to`: the place or mark on his map, of which `kind`; `loud`: whether
    others can read and write here. */
export function board(at_, few = 0) {
  const loud = spoken(at_), { of } = now;
  const a = loud && his().asks[of], lost = loud && about(of)?.lost || 0;
  const who = few ? '' : a ? `<b>${plea(a)}</b><button class="qt" data-act="found">找到了</button>` : lost ? `<b><span class="num">${lost}</span> 人找不到</b>` : '';
  return `<div class="cms"><div class="ls">${lines(now, few)}</div>${who ? `<div class="wh0">${who}</div>` : ''}${writing({ hint: loud ? '实景提示' : '实景提示，只有自己看得到', loud })}</div>`;
}
/** Puts it into its place and leaves alone what he is writing there, as long as it is about the same `of`. */
export function lay(e, html, of = '') {
  if (!e || e.was === html && e.of === of) return; const i = e.of === of && $('.wr input', e), on = i && i === document.activeElement, at = on && [i.selectionStart, i.selectionEnd], far = e.of === of && $('.rds', e)?.scrollTop || 0;
  e.innerHTML = e.was = html; e.of = of; const n = $('.wr input', e); if (n && i) n.value = i.value; if (n && on) { n.focus(); n.setSelectionRange(...at); } if (far && $('.rds', e)) $('.rds', e).scrollTop = far;
}
const text = () => { const i = $('.wr input'), t = i?.value.trim() || ''; if (i) i.value = ''; return t; };
/** It stands there at once; the host says when others see it. */
function said(what, words, pics = chosen().slice(), note = '') {
  if (!now) return; const { of, x, y, z, chart } = now, asks = what === 'lost', photo = note ? !!mine().notes[note].photo : pics.length > 0, more = (note ? mine().notes[note].more?.length : pics.length - 1) || 0; if (!words && !photo && !asks) return;
  if (asks) his().asks[of] = { answers: 0, told: false };
  if (photo) sent.set(`${of} ${words}`, note ? beside(mine().notes[note].photo) : shown()); if (words || photo) his().says.push({ id: '', of, words, photo, more, asks, state: '' }); plain();
  tell({ do: 'commons', what, id: of, at: { chart, x, y, ...z != null && { z } }, ...words && { words }, ...photo && (note || !pics[0] ? { photo: true } : { shots: pics }), ...note && { note } }); heard();
}
/** For himself: it stays on his map. */
function noted(words) {
  if (!now || !words && !shown()) return; const { to, kind, chart, x, y } = now, id = another(), l = keep(id); plain();
  set([['notes', id, { to, kind, chart, x, y, text: words, at: Date.now(), ...l && { photo: l[0] }, ...l?.[1] && { more: l.slice(1) } }]]); heard();
}
/** Of what he has asked and somebody has answered since: he hears of each once. */
export const answered = () => talks() ? Object.entries(his().asks).filter(([, a]) => a.answers && !a.told).map(([of]) => of) : [];
export function told(of) { const a = his().asks[of]; if (a && a.answers && !a.told) { a.told = true; tell({ do: 'commons', what: 'told', id: of }); } }

/* ---- his own there ---- */
/** How one of his stands there, in a line; nothing while it is on its way. */
export function stands(key) {
  const t = his().things[key]; if (!t) return '';
  if (t.out) return '正在收回';
  if (online().game.off) return '暂停分享';
  if (t.why) return { full: '分享已满，先收回一个', words: '换个说法再分享', rude: { route: '换个名字再分享', map: '地图里有句话要改' }[key.split('/')[0]] || '换个说法再分享', contact: '去掉联系方式再分享', large: '太大，删掉一些再分享', ...BARRED }[t.why] || '没发出去';
  if (!t.state && M.commons.away) return '联网后发出';
  return { hidden: '已隐藏，仅自己可见', gone: '已隐藏，仅自己可见' }[t.state] ?? [t.led ? `帮到 ${t.led} 人` : '', t.up ? `${t.up} 人觉得有用` : ''].filter(Boolean).join('　');
}
/** Of a map, his or theirs: its maker sees a ground that whoever takes it over does not get. */
export const bare = (id, o) => (o || his().things[`map/${id}`])?.bare ? '不含底图' : '';
/** Whether it lies there, or is on its way. */
export const lies = key => { const t = his().things[key]; return !!t && !t.out; };
/** The same, but for one that was not taken there. */
export const out = key => { const t = his().things[key]; return lies(key) && !(t.why && !t.state); };
/** What he can do with one of his: 'back' for 收回, 'give' for 分享, or nothing. */
export const gives = key => out(key) ? 'back' : reached() ? 'give' : '';
/** What he gives a friend, who types it where he looks for a name; pressing it copies it. */
let copied = '';
export const code = key => { const t = his().things[key], c = t && !t.out && t.state === 'lit' && !online().game.off && t.code; return c ? `<button class="qt" data-act="code" data-id="${c}" title="复制">${copied === c ? '已复制' : `分享码 ${c}`}</button>` : ''; };
/* ---- one of many, by its name, its maker or its short code ---- */
export const field = (find, what = shared() ? '搜索名字或分享码' : '搜索名字') => `<input class="find" value="${esc(find)}" placeholder="${what}" aria-label="${what}" spellcheck="false" maxlength="40">`;
/** Where there are few there is nothing to be searched, and on a phone the art takes the room of the field. */
export const few = (root, on) => { $('.find', root).classList.toggle('idle', on); root.classList.toggle('finds', !on); };
export const hits = (find, c, key) => `${c.name} ${c.o?.by || c.by || ''} ${c.o?.code || his().things[key]?.code || ''}`.toLowerCase().includes(find.toLowerCase());
/** One that a friend has given him may be of another game, stand on the other page, or not be in the list yet: the host looks for it. */
const CODE = /^[2-9A-HJ-NP-Z]{8}$/i;
export function seek(find) { if (CODE.test(find)) { online().code = { is: find.toUpperCase(), what: 'busy' }; tell({ do: 'commons', what: 'code', value: find }); } }
/** The card where nothing is found. `part`: 'route' or 'map', what this page is about. */
export function none(find, part) {
  const c = online().code, card = (name, more) => ({ key: 'none', none: true, name, ...more });
  if (!CODE.test(find) || c?.is === find.toUpperCase() && c.what === 'none') return card('没找到');
  if (c?.is !== find.toUpperCase() || c.what === 'busy' || c.what === 'here' || c.what === 'there' && c.game === S.game && c.part === part) return card('正在搜索');
  if (c.what === 'away') return card('没连上', { again: find });
  if (c.what === 'unfit') return card('和你的地图对不上', {});
  const name = game(c.game)?.name;
  return card(`在${c.game === S.game ? '' : name ? `「${called(name)[1]}」的` : '别的游戏的'}${c.part === 'map' ? '地图' : '路线'}里`, name && { to: c });
}
/** To where it belongs; a game that is not here yet is to be had on the page of games. */
export const wish = { page: '', game: '', code: '' };
export function went(c, go) {
  if (c.again) { seek(c.again); return go(''); }
  if (!c.to) return;
  if (!game(c.to.game)) return go('games');
  Object.assign(wish, { page: c.to.part === 'map' ? 'maps' : 'routes', game: c.to.game, code: c.to.is });
  go(wish.page, c.to.game);
}
/** What the page is to look for as it opens. */
export function wished(page) { const code = wish.page === page && wish.game === S.game ? wish.code : ''; if (code) wish.page = ''; return code; }
/** Letters that he types go there. Whether the key was one for the field alone. */
export function types(e, find, root) {
  if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight' || e.key === 'Delete') && e.target.matches('.find') && find) return true;
  if (e.key.length === 1 && e.key !== ' ' && !e.ctrlKey && !e.altKey && !e.metaKey && !e.target.matches('input') && !$('.find', root).classList.contains('idle')) $('.find', root).focus();
  return false;
}
/** What a question before sharing says of his name: who he is for the others. Who is not signed in does that first. */
export const signs_ = (small = '') => ({ small: [small, online().name && signed() && `名字 ${online().name}`].filter(Boolean).join('　'), need: true });
/** Seen at once: the host says a moment later how it went. */
export const publish = key => { his().things[key] = { state: '' }; tell({ do: 'commons', what: 'publish', id: key }); };
/** The first time he is told what it may lead to. */
export function give(key, go, name = '这个标记') {
  if (Object.keys(his().things).some(k => /^(mark|change)\//.test(k))) { publish(key); return heard(); }
  S.sure = { text: `分享${name}？`, ...signs_('放到共创地图上，大家都能看到'), word: '分享', tell: { do: 'commons', what: 'publish', id: key }, done: () => { his().things[key] = { state: '' }; heard(); } }; go();
}
export const leave = key => { const t = his().things[key]; if (t) t.out = true; tell({ do: 'commons', what: 'leave', id: key }); };
/** Below the question whether to publish: who the others will see. */
export const take = (part, id) => { online().takes = id; tell({ do: 'commons', what: 'take', part, id }); };
/** What every page does with these signs. */
export const DO = {
  code: d => { navigator.clipboard?.writeText(d.id).then(() => { copied = d.id; heard(); setTimeout(() => { copied = ''; heard(); }, 2000); }, () => {}); },
  yes: d => judge(d.id, true), bad: (d, what, go) => { report(d.id, d.of ? '这句话' : what); go(); }, unsee: d => unsee(d.who),
};
/** And what every page with a board does. */
export const BOARD = {
  unsee: DO.unsee, good: d => { judge(d.id, true, now?.of); heard(); }, more: () => { open = now?.of || ''; heard(); },
  /** One more picture goes along, or this one no longer. */
  attach: d => { const i = picks.indexOf(d.file); if (i >= 0) picks.splice(i, 1); else if (picks.length < MOST_PICS) picks.push(d.file); else return; heard(); },
  /** The file is deleted. */
  toss: d => { const all = M.open?.shots?.all || []; M.open.shots.all = all.filter(s => s.file !== d.file); tell({ do: 'shots', what: 'drop', game: M.open.game, files: [d.file] }); heard(); },
  unsay: d => { const h = his(); h.says = h.says.filter(s => s.id !== d.id); tell({ do: 'commons', what: 'unsay', id: d.id }); heard(); },
  send: () => send(text()),
  ready: () => { ready = !ready; heard(); },
  /** A ready sentence takes the place of another one, and follows what he has written himself; then the others are gone. */
  fill: d => { ready = false; const i = $('.wr input'), t = i.value.trim(), had = !t || [...i.closest('.wr').querySelectorAll('.rds button')].some(b => b.dataset.to === t); i.value = (had ? d.to : `${t}，${d.to}`).slice(0, i.maxLength); i.dispatchEvent(new Event('input', { bubbles: true })); ready = false; heard(); const n = $('.wr input'); n.focus(); n.setSelectionRange(n.value.length, n.value.length); },
  lost: () => said('lost', '', []),

  aloud: d => { if (d.to && !need(() => BOARD.aloud(d))) return; flips = true; online().aloud = !!d.to; tell({ do: 'commons', what: 'aloud', on: !!d.to }); heard(); },
  shout: d => { if (!need(() => BOARD.shout(d))) return; const n = mine().notes[d.id]; if (!n) return; said('say', n.text, [], d.id); set([['notes', d.id, null]]); heard(); },
  /** Words of his that all could read are for himself from now on: they go from there, with what was thought of them, and stay on his map. */
  hush: d => {
    const s = his().says.find(s => s.id === d.id); if (!s || !now) return; const { to, kind, chart, x, y } = now, id = another();
    const files = Array.from({ length: s.photo ? 1 + (s.more || 0) : 0 }, (_, i) => `${i ? another() : id}.jpg`);
    // The program does all of it or nothing: what it has done comes back with his map.
    tell({ do: 'map', what: 'hush', id: there().maps.now, say: s.id, note: id, files, entry: { to, kind, chart, x, y, text: s.words, at: Date.now(), ...files[0] && { photo: files[0] }, ...files[1] && { more: files.slice(1) } } });
  },
  unnote: d => { const n = mine().notes[d.id], put = e => { set([['notes', d.id, e]]); heard(); }; if (n) { put(null); undone('已删除', () => put(n)); } },
  found: () => { if (!now) return; delete his().asks[now.of]; tell({ do: 'commons', what: 'found', id: now.of }); heard(); },
};

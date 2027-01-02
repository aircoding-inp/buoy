// The program's window: which page is seen, and what the host and the player say. The host sends everything it knows as one value
// whenever something in it changes, see program.rs; what the player does goes back as `{do: …}`.
import { $, $$, I, M, S, calm, dress, esc, game, know, onshape, open, phone, sign, tell, tip } from './base.js';
import { beside } from './nav.js';
import * as home from './home.js';
import * as games from './games.js';
import { favour, first } from './games.js';
import * as quick from './quick.js';
import * as deck from './deck.js';
import * as city from './city.js';
import * as maps from './maps.js';
import * as panels from './screen.js';
import * as backdrop from './backdrop.js';
import * as store from './store.js';
import * as ring from './ring.js';
import * as buoy from './buoy.js';
import * as letter from './letter.js';
import * as pad from './pad.js';
import * as edit from './edit.js';
import * as mark from './mark.js';
import * as zone from './zone.js';
import * as route from './route.js';
import * as routes from './routes.js';
import * as people from './people.js';
import * as sign_ from './sign.js';
import { land, onland } from './land.js';
import { onown } from './own.js';
import { oncommons, wish } from './commons.js';

const PAGES = { home, games, deck, map: city, maps, edit, mark, route, routes, people, quick, screen: panels, backdrop, store, ring, sign: sign_, buoy, zone }, win = $('#win'), view = $('#view'), tools = $('#tools'), over = $('#over'), top_ = $('#top'), wipe = $('#wipe');

/* ---- what is seen ---- */
/** Every page but the first is light all over, with one thing of its own on it: see stage.css. */
function stand() {
  const v = letter.seen(), lit = !!v || !!S.view && S.view !== 'home';
  win.classList.toggle('lit', lit);
  // Android's own bars are of what they lie against.
  const c = v === 'news' ? '98 171 249' : win.style.getPropertyValue(lit ? '--pa' : '--deep').trim(); if (phone && c && stand.was !== c) { stand.was = c; tell({ do: 'edge', color: c.split(' ').map(Number) }); }
}
const renews = () => M.shop.program?.new && M.shop.program.done == null;
/** Whose window it is, also in the pictures and videos that are made of it. A phone has room for it on the first page only. */
const BRAND = '<button class="brd1" data-act="first" title="首页"><img src="logo.webp" alt="" draggable="false"><b>Buoy</b></button>';
/** Here is only what belongs to the program; what a page can do stands at its title, or at what it does it with. */
function bar() {
  const p = M.shop.program, newer = p?.new && p.done == null && S.view !== 'buoy', news = M.feedback?.code || M.feedback?.why, quiet = letter.seen();
  stand();
  const own_ = !S.tall || S.view === 'home' || S.view === 'games', html = (newer && !quiet ? `<button class="ic" data-act="buoy" title="更新到 ${esc(p.new)}" aria-label="更新到 ${esc(p.new)}">${sign(I.take)}<i class="new"></i></button>` : '') + (own_ ? `${BRAND}<button class="ic" data-act="tellus" title="反馈" aria-label="反馈">${sign(I.talk)}${news ? '<i class="new"></i>' : ''}</button><button class="ic" data-act="set" title="设置" aria-label="设置">${sign(I.gear)}</button>` : '') + (phone ? '' : `<button class="ic" data-act="min" title="最小化" aria-label="最小化">${sign(I.min)}</button><button class="ic" data-act="close" title="关闭" aria-label="关闭">${sign(I.x)}</button>`);
  const by = $('.nav .by', view), own = by && PAGES[S.view]?.tools?.() || ''; if (by && by.was !== own) by.innerHTML = by.was = own;
  if (html !== bar.was) { tools.innerHTML = bar.was = html; win.style.setProperty('--tb', html.split('class="ic"').length - 1 + 2 * own_); }
}
/** What lies over the page: one question, or one line. */
function above() {
  // That what he walks helps others is on from the beginning, on whichever map he plays, and nothing goes before he has read so.
  const c = M.commons; if (c?.on && !c.told && !c.share && (c.game?.walks || c.game?.lost) && !S.note && !S.sure && !letter.seen() && !document.hidden) { c.told = c.share = true; tell({ do: 'commons', what: 'share', on: true }); note('「一起完善地图」已开启，匿名上传路线与识别数据，可在「地图」中关闭', 12000); }
  letter.draw(top_); if (above.on !== letter.seen()) { above.on = letter.seen(); wear(); }
  const box = (head, small, no, yes) => `<div class="dim"></div><div class="dlg" role="dialog" aria-modal="true"><h2>${esc(head)}</h2>${small ? `<p>${esc(small)}</p>` : ''}${S.sure.tick ? `<button class="swt ${S.sure.tick.on ? 'on' : ''}" data-act="tick" role="checkbox" aria-checked="${!!S.sure.tick.on}"><i>${sign(I.tick, 22, 3.6)}</i>${esc(S.sure.tick.word)}</button>` : ''}<div><button class="go ${S.sure.red ? 'red' : ''}" data-act="answer" data-yes="1">${esc(yes)}</button>${S.sure.or ? `<button class="qt" data-act="answer" data-or="1">${esc(S.sure.or.word)}</button>` : ''}<button class="qt" data-act="answer">${esc(no)}</button></div></div>`;
  const ask = S.sure ? '' : sign_.dialog(), html = ask || (S.sure ? box(S.sure.text, S.sure.small, S.sure.no || '取消', S.sure.word)
    : S.note ? `<div class="tst long" role="status">${esc(S.note)}</div>` : M.crashed && S.view === 'home' && !letter.seen() ? `<div class="tst" role="status">上次意外退出<button data-act="tellus">反馈</button><button data-act="calm">忽略</button></div>` : '');
  if (html !== above.was) { over.innerHTML = above.was = html; if (ask) sign_.filled(over); else if (S.sure) (S.sure.red ? [...$$('.dlg .qt', over)].pop() : $('.go', over)).focus(); }
  bar(); hold();
}
/** The keyboard stays in what lies on top, and comes back to where it was below it. */
const held = [];
document.addEventListener('focusin', e => { held[view.contains(e.target) ? 0 : top_.contains(e.target) ? 1 : 2] = e.target; });
function hold() {
  const n = S.sure || $('.dlg', over) ? 2 : letter.seen() ? 1 : 0, was = hold.n || 0, e = held[n]; if (n === was) return; hold.n = n;
  view.inert = n > 0; top_.inert = n > 1; if (n < was && e?.isConnected && document.activeElement === document.body) e.focus({ preventScroll: true });
}
/** The colours of the game, or on the page about the program itself ours; a letter that is written there has the art of the game on it. */
const wear = () => { win.style.cssText += `;${dress(sets() && letter.seen() !== 'words' ? '' : S.game)}`; };
function draw() {
  wear();
  bar();
  const r = document.createElement('div'); r.className = `page ${S.view}`; view.textContent = ''; view.append(r);
  PAGES[S.view].draw(r); above();
}
function update() { if (!S.view) return above(); wear(); bar(); PAGES[S.view].update(); above(); }
/** To another page, while a sheet of its colour passes. */
function to(v) {
  if (to.next === v) return;
  const go = () => {
    to.next = ''; if (v === 'home' && !game()) v = 'games'; if (['map', 'routes'].includes(v) && !city.has()) v = 'maps';
    PAGES[S.view]?.gone?.(); tip(); S.view = v; tell({ do: 'at', page: v }); draw();
  };
  if (['map', 'routes'].includes(v) && !city.has()) v = 'maps';
  if (v !== 'maps' && v !== wish.page) wish.page = '';
  if (v !== 'routes' && v !== 'route') S.from = '';
  if (v !== 'home') PAGES[v]?.begin?.();
  if (v === 'games' || v === 'deck') tell({ do: 'plaza' });
  // From one to the other on the same plate nothing passes over them.
  if (!S.view || calm.matches || beside().some(p => p[0] === v) && beside().some(p => p[0] === S.view)) return go();
  to.next = v;
  wipe.className = ''; void wipe.offsetWidth; wipe.className = 'on'; clearTimeout(to.timer); to.timer = setTimeout(go, 260);
}

/** What is said where he is lies on the game: the window is small and shows nothing else. A phone has no window there, and shows it as a page. */
const ZONE = 450, zoned = () => S.view === 'zone' && !phone;
/** There with it, or back at the page that he left; `whole`: as the whole window, in front. */
function lays(on, was, whole = false) {
  PAGES[S.view]?.gone?.(); tip(); S.view = on ? 'zone' : PAGES[was] && was !== 'zone' ? was : 'home'; if (!on && S.view !== 'home') PAGES[S.view].begin?.();
  document.documentElement.classList.toggle('zoned', zoned());
  // It opens where the panel stands that shows some of it.
  if (!phone) tell({ do: 'zone', on, ...whole && { whole }, ...on && { at: M.open?.shots?.come?.at } });
  tell({ do: 'at', page: S.view }); draw(); size();
}
const unlaid = () => zone.leave(lays);
zone.onwhole(then => { zone.leave((on, was) => lays(on, was, true)); if (sign_.need(then)) then(); above(); });
/** Android's keyboard takes its place from the window. What is laid out stays as it is and moves up as far as the field needs to be seen. */
function lift() {
  const e = document.activeElement, low = phone && size.of && innerWidth === size.of[0] && innerHeight < size.of[1] - 90 && !!e?.matches('input,textarea,select'); win.style.transform = ''; win.style.height = low ? `${S.H}px` : '';
  if (low) { const r = e.getBoundingClientRect(), by = Math.max(0, Math.min(r.bottom + 12 - innerHeight, r.top - 60)); if (by) win.style.transform = `translateY(${-by / size.zoom}px)`; }
  const was = lift.on; lift.on = low; return low || was && `${size.of}` === `${[innerWidth, innerHeight]}`;
}
function size() {
  const { innerWidth, innerHeight: h } = window, [l, r] = size.cut || [0, 0], w = innerWidth - l - r; if (!innerWidth || !h || lift()) return;
  size.of = [innerWidth, h];
  // On the game the window is small, and all of it is one plate as wide as it.
  const small = zoned();
  S.tall = !small && w < h * .9;
  // A phone that lies has little height: there the pages are lower, or the words would be too small to read.
  const k = small ? w / ZONE : S.tall ? Math.min(w / 400, h / 720) : Math.min(w / 1180, h / (h < 500 ? 560 : 760), 2);
  S.W = Math.round(w / k); S.H = Math.round(h / k); win.style.zoom = k; size.zoom = k; win.classList.toggle('tall', S.tall); win.classList.toggle('lies', !small && !S.tall && h < 500);
  win.style.setProperty('--W', `${S.W}px`); win.style.setProperty('--H', `${S.H}px`);
  S.cut = [l / k, r / k]; win.style.setProperty('--cl', `${l / k}px`); win.style.setProperty('--cr', `${r / k}px`);
  if (S.view && (S.view !== 'home' || game())) draw();
}

/* ---- from the host ---- */
let said = 0, asked = '', noted = 0;
function choose(id) { S.game = id; S.plugin = ''; asked = id; if (M.open?.game !== id) tell({ do: 'enter', game: id }); else asked = ''; }
const note = (text, ms = 6000) => { S.note = text; clearTimeout(noted); noted = setTimeout(() => { S.note = ''; above(); }, ms); };
function take(m) {
  const first = !S.view, bare = !M.games.length; know(m); sign_.heard();
  if (m.says[0] > said) { said = m.says[0]; if (!first && m.says[1]) note(m.says[1], m.says[2] || undefined); asked = ''; }
  // Also when the window has just been opened: it was found at the start.
  if (m.healed) { note(m.healed, 12000); tell({ do: 'healed', text: m.healed }); }
  if (m.open?.game === asked) asked = '';
  // The game that is played is the one that is seen, if it is another.
  // When the window opens his favourite comes before one that is open and does not run.
  const runs = !!m.open && (phone ? m.open.state !== 'off' : ['front', 'covered'].includes(m.open.state) || !!m.games.find(g => g.id === m.open.game)?.there);
  const was = S.game; if (m.open && !asked && m.open.game !== S.game && !(first && m.ordered && !runs)) S.game = m.open.game;
  // Who has never been to one chooses himself, unless one of them runs; his favourite is for the start, not for the moment in which he names it.
  if (!game()) { const last = m.games.find(g => g.id === m.last), g = last?.there ? last : m.games.find(g => g.there) || (bare && m.ordered ? m.games[0] : last); g ? choose(g.id) : S.game = ''; }
  // He has called the window with a key in the game: for what is said where he is, or for a new mark where he stands.
  const c = m.open?.shots?.come?.n !== called.n ? m.open?.shots?.come : null, near = c && !c.put;
  // A page that was made for the key alone has nothing else to show first.
  if (first) { to(S.game ? 'home' : 'games'); if (!near) { if (S.game && !m.notes.quiet && letter.notes().length) { letter.open('news', true); above(); } return; } }
  maps.laid();
  if (c) {
    called.n = c.n; tell({ do: 'shots', what: 'came' });
    if (near) { const none = () => phone ? note('附近没有点位') : tell({ do: 'zone', on: false, none: true }); return c.game === S.game || zone.on() ? zone.call(c.spot, lays, none) : none(); }
    unlaid();
    if (c.game === S.game && city.has() && !letter.seen() && !S.sure) { if (sets() && came.at) { S.of = came.at[1]; came.at = null; } mark.open(c.spot, true); return to('mark'); }
  }
  if (S.view === 'zone') { if (zone.fits()) update(); else unlaid(); return; }
  if (!S.game && ['home', 'deck', 'map', 'maps', 'edit', 'mark', 'route', 'routes', 'people', 'quick', 'screen'].includes(S.view)) return to('games');
  if (S.view === 'games' && !was && S.game || S.view === 'deck' && deck.came()) { update(); return to('home'); }
  if (['map', 'edit', 'mark', 'route', 'routes'].includes(S.view) && !city.has()) return to('maps');
  if (S.view === 'route' && !route.fits()) return to('map');
  if (S.view === 'people' && !people.known()) return to('map');
  if (S.view === 'mark' && !mark.fits()) return to('map');
  if (S.view === 'edit' && !edit.fits()) return to('maps');
  // He was on his way to something in a game that had to be opened first.
  if (S.view === 'maps' && wish.page && wish.game === S.game && city.has()) return to(wish.page);
  if (S.view === 'maps' && maps.came()) return to(maps.came.edit ? 'edit' : 'map');
  update();
}
// The host alone says that the window has left the game: he has asked for all of it there.
chrome.webview.addEventListener('message', e => e.data.zone === false ? unlaid() : take(e.data));

/* ---- from the player ---- */
const DO = {
  home: () => to('home'), ...sign_.ASKS, love: d => { favour(d.id); update(); if (first(d.id)) note(`以后打开就是${game(d.id).name}`, 3000); }, games: () => to('games'), deck: () => to('deck'), maps: () => to('maps'), routes: () => to('routes'), people: () => to('people'), leave: () => leave(),
  to: d => { if (d.to !== S.game) { choose(d.to); update(); } },
  /** 设置: where there is something new that is what he comes for. */
  /** The name of the program leads to where it begins, from 设置 too. */
  first: () => { if (letter.seen()) return; if (sets() && came.at) { S.of = came.at[1]; came.at = null; } to('games'); },
  set: () => { if (letter.seen() || sets()) return; came(); to(renews() || !S.game ? 'buoy' : beside()[0][0]); }, buoy: () => { if (!sets()) came(); to('buoy'); }, store: () => { if (!sets()) came(); to('store'); }, page: d => to(d.to),
  tellus: () => { if (M.crashed) DO.calm(); letter.open('words'); }, calm: () => { M.crashed = false; tell({ do: 'calm' }); above(); },
  min: () => tell({ do: 'minimize' }), close: () => tell({ do: 'close' }), zone_off: unlaid,
  tick: () => { S.sure.tick.on = !S.sure.tick.on; above(); $('.dlg .swt', over).focus(); },
  answer: d => {
    const s = S.sure; S.sure = null; const run = () => { if (s.tell) tell(s.tick ? { ...s.tell, [s.tick.as]: !!s.tick.on } : s.tell); s.done?.(); PAGES[S.view].update?.(); };
    if (d.yes) { if (!s.need || sign_.need(run)) run(); } else if (d.or) tell(s.or.tell); above();
  },
};
/** Another page asks for one, of another game too, or for its question. */
const go = (v, id) => id && id !== S.game ? (choose(id), to(v)) : v ? to(v) : v === undefined ? above() : update();
/** What the present page does with it, or what all do. */
const act = (b, e) => { const d = b.dataset; tell({ do: 'press', act: d.act, id: d.act === 'code' ? '' : d.id, to: d.act === 'fill' ? '' : d.to, of: d.of }); if (!letter.seen()) PAGES[S.view]?.written?.(); ((letter.seen() ? 0 : PAGES[S.view]?.DO[b.dataset.act] || DO[b.dataset.act]) || letter.DO[b.dataset.act] || DO[b.dataset.act])?.(b.dataset, e, go); };
/** Shuts what lies on top, or goes back; false: there is nothing to leave. A phone's button for it asks too. */
function leave() {
  if (!S.view) return false;
  if (S.sure) { DO.answer({}); return true; }
  if (sign_.shut()) { above(); return true; }
  if (letter.shut()) { above(); return true; }
  if (S.view === 'home') return false;
  if (PAGES[S.view].shut?.()) { bar(); return true; }
  if (S.view === 'zone') { unlaid(); return true; }
  if (S.view === 'edit') { to(edit.came() && city.has() ? 'map' : 'maps'); return true; }
  if (S.view === 'routes' && S.from === 'quick') { to('quick'); return true; }
  if (['maps', 'mark', 'route', 'routes', 'people'].includes(S.view) && city.has()) { to('map'); return true; }
  if (sets() && came.at) { const [v, of] = came.at; came.at = null; S.of = of; to(v); return true; }
  if (!S.game) return false;
  to('home'); return true;
}
window.leave = leave;
/** The pages of the program itself can be asked for everywhere, and lead back to where he was. */
const called = { n: 0 };
const sets = () => S.of === 'set' && ['backdrop', 'sign', 'store', 'buoy'].includes(S.view);
const came = () => { came.at = [['mark', 'route', 'edit'].includes(S.view) ? 'map' : S.view, S.of]; S.of = 'set'; };
/** On a phone, before Android asks in words that do not say what he is to do: with his yes the order goes again, with what he was told. */
const ASKS = { over: ['允许 Buoy 显示在游戏上', '在接下来的列表里找到 Buoy，打开开关后返回', '去打开'], share: ['共享游戏画面', '接下来选「单个应用」，再选游戏', '继续'] };
window.sure = what => { const a = ASKS[what]; if (!a || S.sure) return; S.sure = { text: a[0], small: a[1], word: a[2], tell: { do: 'start', on: true, told: what } }; above(); };
/** How much of the window a phone's camera takes at the left and at the right. */
window.cut = (l, r) => { if (`${size.cut}` !== `${[l, r]}`) { size.cut = [l, r]; size(); } };

const acts = e => e.target.closest?.('#win [data-act]');
// A ring around what has the focus is for whoever goes by the keyboard, also where the page gives the focus itself.
const keys = on => document.documentElement.classList.toggle('keys', on);
// A button that has become a key does nothing else: no click, no page back. A press that has gone further than a hand trembles is none.
let took = false, far = 0, still = 0;
const mine = e => { if (took || e.type === 'click' && e.detail && far > still) { e.preventDefault(); e.stopPropagation(); } };
document.addEventListener('mousedown', e => { took = !S.sure && !letter.seen() && !!PAGES[S.view]?.mouse?.(e); mine(e); }, true);
for (const what of ['mouseup', 'click', 'auxclick', 'contextmenu']) document.addEventListener(what, mine, true);
// The mouse's own key for going back.
document.addEventListener('mouseup', e => { if (e.button === 3) { e.preventDefault(); leave(); bar(); } });
document.addEventListener('click', e => {
  const b = acts(e); if (!b) { if (e.target.matches?.('.dim')) DO.answer({}); else if (!S.sure && !letter.seen()) PAGES[S.view]?.beside?.(e); return; }
  if (e.detail > 1 && b.matches('.go,.qt,.l-go')) return;
  // What is chosen on a plate is carried there by its dark piece.
  const was = b.closest('.sgm') && $('.on i', b.parentElement)?.getBoundingClientRect();
  act(b, e); above(); if (was && !calm.matches) slide(b.dataset, was);
});
function slide({ act, to }, was) {
  const e = $$(`.sgm .on[data-act="${act}"]`, win).find(e => e.dataset.to === to && e.offsetWidth), i = e && $('i', e), now = i?.getBoundingClientRect(); if (!i || !i.animate || Math.abs(was.top - now.top) > 9) return;
  const k = i.offsetWidth / now.width || 1; i.animate([{ transform: `translateX(${(was.left - now.left) * k}px) scaleX(${was.width / now.width})`, transformOrigin: '0 50%' }, { transform: 'none', transformOrigin: '0 50%' }], { duration: 240, easing: 'cubic-bezier(.3,1.25,.4,1)' });
}
document.addEventListener('keydown', e => {
  if (/^(Tab|Enter| |Arrow.*)$/.test(e.key)) keys(true);
  if (!S.view) return;
  if (e.key === 'Escape') return leave();
  if (!S.sure && !letter.seen() && PAGES[S.view].waits?.()) return PAGES[S.view].key(e);
  if (S.sure || $('.dlg', over)) return;
  if (letter.seen()) { letter.key(e); return above(); }
  const b = acts(e);
  if ((e.key === 'Enter' || e.key === ' ') && b && b.tagName !== 'BUTTON' && e.target === b) { e.preventDefault(); act(b, e); return above(); }
  PAGES[S.view].key?.(e); bar();
});
document.addEventListener('input', e => { if (letter.seen()) letter.input(e); else PAGES[S.view]?.input?.(e); });
let turned = 0;
document.addEventListener('wheel', e => { const by = Math.sign(e.deltaY || e.deltaX), now = performance.now(); if (!by || now - turned < (S.view === 'map' ? 70 : 130) || S.sure || letter.seen()) return; turned = now; PAGES[S.view]?.wheel?.(by, e); bar(); }, { passive: true });
/** A finger or the mouse draws the pile along. */
let down = null;
document.addEventListener('pointerdown', e => { if (!e.isPrimary) return; keys(false); far = 0; still = e.pointerType === 'mouse' ? 5 : 16; down = [e.clientX, e.clientY, e.target]; });
document.addEventListener('pointermove', e => { if (down && e.isPrimary) far = Math.max(far, Math.hypot(e.clientX - down[0], e.clientY - down[1])); });
document.addEventListener('pointercancel', e => { if (e.isPrimary) down = null; });
document.addEventListener('pointerup', e => { if (!down || !e.isPrimary) return; const x = e.clientX - down[0], y = e.clientY - down[1], t = down[2]; down = null; if (e.button || S.sure || letter.seen() || t.closest('.land,input,textarea,select')) return; if (S.view === 'map' || S.view === 'edit') return PAGES[S.view].swipe(x, y, t); if (['games', 'maps', 'routes', 'people'].includes(S.view) && !PAGES[S.view].dragged?.() && Math.abs(x) > 40 && Math.abs(x) > 1.5 * Math.abs(y)) { PAGES[S.view].wheel(x > 0 ? -1 : 1); bar(); } });
document.addEventListener('mousemove', e => { if (S.view === 'home') home.lean(e.clientX / innerWidth); });
// A mouse that rests is said to be over whatever is drawn anew below it; only one that moves chooses.
let spot = ''; const spot_ = e => `${Math.floor(e.clientX)} ${Math.floor(e.clientY)}`;
document.addEventListener('pointermove', e => { spot = spot_(e); });
document.addEventListener('pointerover', e => { if (e.pointerType === 'mouse' && S.view === 'map' && spot !== spot_(e)) city.over(e.target); });
document.addEventListener('dragstart', e => e.preventDefault());

/* ---- */
function wake() { PAGES[S.view]?.motes?.(); }
// He may have put a plugin into the folder.
addEventListener('focus', () => { wake(); tell({ do: 'scan' }); });
addEventListener('blur', wake);
document.addEventListener('visibilitychange', wake);
addEventListener('resize', size); document.addEventListener('focusin', () => { if (lift.on) lift(); });
// The ground has moved, or something of it has come.
land.signs({ draw: mark.quiet, over: mark.sought, touch: id => { mark.open(id.replace('@', '')); to('mark'); } }); mark.onleft(id => { if (id) city.shows(id); if (S.view === 'mark') to('map'); });
const moved = () => { if (!to.next && ['map', 'maps', 'edit', 'mark', 'route', 'routes', 'quick', 'zone'].includes(S.view)) { bar(); PAGES[S.view].update(); } };
onland(moved); onown(moved); oncommons(() => { land.redraw(); moved(); });
onshape(() => { if (S.view) update(); });
pad.walk({
  view: () => `${S.view} ${S.sure ? 1 : 0} ${letter.seen() ? 1 : 0}`, leave: () => { leave(); bar(); }, awaits: () => S.view === 'ring' && !S.sure && !letter.seen() && ring.awaits(), takes: b => ring.takes(b),
  turn: (by, e) => { if (!S.sure && !letter.seen()) PAGES[S.view]?.wheel?.(by, { target: e }); },
});
size(); wake(); tell({ do: 'hello' });

// The program itself on one page: its version and what is new in it, from where it comes, and where we are.
import { $, M, awake, esc, I, percent, phone, S, sign, tell } from './base.js';
import { air, set } from './nav.js';
import { low } from './screen.js';

const GROUP = '1134761752', solid = (box, size, d) => `<svg width="${size}" height="${size}" viewBox="0 0 ${box} ${box}" fill="currentColor" fill-rule="evenodd" style="stroke:none">${d}</svg>`;
const QQ = solid(24, 26, '<path d="M21.395 15.035a39.548 39.548 0 0 0-.803-2.264l-1.079-2.695c.001-.032.014-.562.014-.836C19.526 4.632 17.351 0 12 0S4.474 4.632 4.474 9.241c0 .274.013.804.014.836l-1.080 2.695a38.970 38.970 0 0 0-.802 2.264c-1.021 3.283-.690 4.643-.438 4.673.540.065 2.103-2.472 2.103-2.472 0 1.469.756 3.387 2.394 4.771-.612.188-1.363.479-1.845.835-.434.320-.379.646-.301.778.343.578 5.883.369 7.482.189 1.600.180 7.140.389 7.483-.189.078-.132.132-.458-.301-.778-.483-.356-1.233-.646-1.846-.836 1.637-1.384 2.393-3.302 2.393-4.771 0 0 1.563 2.537 2.103 2.472.251-.030.581-1.390-.438-4.673z"/>');
const GITHUB = solid(16, 27, '<path d="M8 0C3.580 0 0 3.580 0 8c0 3.540 2.290 6.530 5.470 7.590.4.070.55-.170.55-.380 0-.190-.010-.820-.010-1.490-2.010.370-2.530-.490-2.690-.940-.090-.230-.480-.940-.820-1.130-.280-.150-.680-.520-.010-.530.630-.010 1.080.580 1.230.820.720 1.210 1.870.870 2.330.660.070-.520.280-.870.510-1.070-1.780-.2-3.640-.890-3.640-3.950 0-.870.310-1.590.820-2.150-.080-.2-.360-1.020.080-2.120 0 0 .670-.210 2.200.820.640-.180 1.320-.270 2-.270s1.360.090 2 .270c1.530-1.040 2.200-.820 2.200-.820.440 1.100.160 1.920.080 2.120.510.560.820 1.270.820 2.150 0 3.070-1.870 3.750-3.650 3.950.290.250.540.730.540 1.480 0 1.070-.010 1.930-.010 2.200 0 .210.150.460.550.380A8.010 8.010 0 0 0 16 8c0-4.420-3.580-8-8-8z"/>');
const BOLT = solid(24, 34, '<path d="M13.800 1.500L4 14.200h6.600L9.200 22.500 20 9.300h-7z"/>');
let root, turn = 0, high = 0, copied = false, half = false;
/** The key for Mirror 酱 as he writes it: it goes to the program and never comes back. `paid`: he went off to get one. */
let cdk = '', later = 0, paid = false;
/** Whether the field for the key is open. */
let wide = false, flips = false;

/** How it stands with the version, and what helps: `main` the one button that is filled, `side` one of words, each with what it does. */
function now() {
  const s = M.shop, p = s.program, m = s.mirror || { on: false }, some = M.games.flatMap(g => g.plugins).filter(q => q.there && q.done != null), all = p.done != null ? [p.done] : p.new ? [] : some.map(q => q.done);
  if (all.length) { const done = all.reduce((n, d) => n + d, 0) / all.length; return { done, says: `下载中 ${percent(done)}%` }; }
  if (p.new) {
    const free = ['free', '用默认下载源'], bad = m.cdk === 'wrong' || m.cdk === 'expired';
    if (p.fault && p.fault !== 'disk') return { says: p.why, main: free };
    if (p.why?.startsWith('not put')) return { says: '没装上', main: [p.by === 'mirror' ? 'renew' : 'free', '重试'] };
    if (p.why) return { says: p.fault || p.by === 'mirror' ? p.why : '没下完', main: [p.by === 'mirror' ? 'renew' : 'free', '重试'] };
    return m.on && bad ? { says: m.why, main: free } : { says: p.says || '', main: ['renew', `更新到 ${p.new}`] };
  }
  if (s.news) return { says: `${s.news} 个插件可更新`, main: ['plugins', '全部更新'] };
  return s.looks ? { says: '正在检查更新' } : s.why ? { says: '没连上', side: ['look', '重试'] } : { says: s.known ? '已是最新版' : '' };
}
const row = (label, html) => `<div class="opt0"><span>${label}</span>${html}</div>`;
/** The faster way for who has a key: one line, and the field below it when he wants it. */
function source() {
  const m = M.shop.mirror; if (!m) return '';
  const until = m.until && new Date(m.until), two = n => String(n).padStart(2, '0'), none = m.cdk === 'none', bad = m.cdk === 'wrong' || m.cdk === 'expired', on = wide || bad;
  const is = m.checks ? '正在验证' : m.why ? m.why : m.cdk === 'good' && until ? `${until.getFullYear()}-${two(until.getMonth() + 1)}-${two(until.getDate())} 到期` : '国内高速下载';
  const fast = `<i>${BOLT}</i>`, turns = flips; flips = false;
  return `<div class="tkt ${on ? 'back' : ''} ${turns ? 'turn' : ''}">${on
    ? `<div><label class="fld ${bad ? 'bad' : ''}"><input id="cdk" type="password" autocomplete="off" spellcheck="false" aria-label="CDK" placeholder="${none ? '粘贴 CDK' : '粘贴新的 CDK'}"></label><p>${bad || m.checks || m.why ? `<span class="${m.checks ? '' : 'bad'}">${esc(is)}</span>` : ''}${m.why && !bad && !m.checks ? '<button data-act="check">重新验证</button>' : ''}<button data-act="buy">${m.cdk === 'expired' ? '续费' : '购买 CDK'}</button></p></div><button class="stb" data-act="wide" ${bad ? 'disabled' : ''} title="翻回去" aria-label="翻回去">${fast}</button>`
    : `<button data-act="wide"><b>${none ? '已有 Mirror 酱 CDK？' : 'Mirror 酱高速下载'}</b><small>${none ? '体验国内高速下载' : esc(is)}</small></button>${none ? `<button class="stb" data-act="wide" tabindex="-1" aria-hidden="true">${fast}</button>` : `<button class="stb ${m.on ? '' : 'off'}" data-act="line" role="switch" aria-checked="${!!m.on}">${fast}<b>${m.on ? '使用中' : '未使用'}</b></button>`}`}</div>`;
}
export function begin() { wide = false; cdk = ''; copied = false; }
export function gone() { if (later) give(); }
export function draw(r) {
  root = r; low(r); draw.is = {};
  root.innerHTML = `${air()}<div class="cfg0"><div class="vs0"><h2>Buoy</h2><p></p></div><div class="acts"></div><div class="opts"><div class="tk0"></div><div class="use0"></div></div></div><div class="ends0"></div>${set('buoy')}`;
  update(); fly();
}
const put = (of, html) => { if (draw.is[of] === html) return false; $(of, root).innerHTML = draw.is[of] = html; return true; };
export function update() {
  const n = now(), b = (a, c) => a ? `<button class="${c}" data-act="${a[0]}">${esc(a[1])}</button>` : '';
  put('.vs0 p', `<b class="num">${esc(M.shop.program.version || '')}</b>${esc(n.says || '')}`);
  put('.acts', b(n.main, 'go') + b(n.side, 'sg_w') + b(['news', '更新内容'], 'sg_w'));
  const end = (act, n, icon, word, more = '') => `<button data-act="${act}"><i class="of${n}">${icon}</i><span>${word}${more && `<small class="num">${more}</small>`}</span></button>`;
  put('.ends0', end('copy', 2, QQ, 'QQ 群', copied ? '已复制' : GROUP) + end('web', 3, GITHUB, 'GitHub'));
  put('.use0', `<button class="swt ${M.usage ? 'on' : ''}" data-act="usage" role="switch" aria-checked="${!!M.usage}"><i>${sign(I.tick, 14, 4.4)}</i>发送使用记录</button>`);
  // What he writes is never drawn anew while he is at half a word, and else the caret stays where it was.
  const html = source(), f = document.activeElement, [who, a, z] = root.contains(f) && f.id ? [f.id, f.selectionStart, f.selectionEnd] : [];
  if (html === draw.is['.tk0'] || half && who) return;
  put('.tk0', html);
  const k = $('#cdk', root);
  // Once the program has it, what he wrote is put away.
  if (k) { if (cdk && !later && M.shop.mirror.cdk !== 'none') cdk = ''; k.value = cdk; }
  const back = who === 'cdk' ? k : null; if (back) { back.focus(); back.setSelectionRange(a, z); }
}
/** Only in the field `cdk`: it alone is not written into the log. */
function give() { clearTimeout(later); later = 0; const v = cdk.trim(); if (!v) return; if (!M.shop.mirror.on) { M.shop.mirror.on = true; tell({ do: 'line', how: 'mirror' }); } tell({ do: 'cdk', cdk: v }); }
/** Back from paying: the same key may be good again. */
addEventListener('focus', () => { if (paid) { paid = false; DO.check(); } });
document.addEventListener('compositionstart', () => { half = true; });
document.addEventListener('compositionend', () => { half = false; if (root?.isConnected) update(); });
export function input(e) {
  if (e.target.id === 'cdk') { cdk = e.target.value; clearTimeout(later); later = setTimeout(give, 700); }
}
export function key(e) { if (e.key !== 'Enter' || e.isComposing) return; if (e.target.id === 'cdk') give(); }
/** Her flight: a slow rise and fall, and as much further up as has come of what is being fetched. She stands still whenever nobody looks. */
function fly() {
  cancelAnimationFrame(turn); turn = 0;
  const paint = ms => {
    turn = 0; const e = root && $('.hr', root); if (!e || !e.isConnected) return;
    const t = ms / 1e3, d = now().done; high += ((d == null ? 0 : d) - high) * .05; e.style.transform = `translate(${high * 14}px,${Math.sin(t * .9) * 7 - high * 26}px) rotate(${Math.sin(t * .9 - .7) * 1.1 - high * 5}deg)`;
    if (awake()) turn = requestAnimationFrame(paint);
  };
  paint(performance.now() + 1e3);
}
export { fly as motes };
export const DO = {
  renew: () => { M.shop.program.done = 0; M.shop.program.why = null; tell({ do: 'renew', what: 'program', ...M.shop.mirror?.cdk === 'none' && { line: 'free' } }); update(); },
  free: () => { M.shop.program.done = 0; tell({ do: 'renew', what: 'program', line: 'free' }); update(); },
  plugins: () => tell({ do: 'renew', what: 'plugins' }), look: () => { M.shop.looks = true; tell({ do: 'look' }); update(); },
  // Choosing it again also forgets that it failed.
  line: () => { const m = M.shop.mirror; m.on = !m.on; tell({ do: 'line', how: m.on ? 'mirror' : 'free' }); update(); },
  wide: () => { wide = !wide; flips = true; update(); if (wide && !phone) $('#cdk', root)?.focus(); },
  check: () => { if (M.shop.mirror?.cdk !== 'none') tell({ do: 'cdk-check' }); }, buy: () => { paid = true; tell({ do: 'visit', to: M.shop.mirror.buy }); },
  usage: () => { M.usage = !M.usage; tell({ do: 'usage', on: M.usage }); update(); $('.use0 button', root).focus(); },
  web: () => tell({ do: 'visit', to: 'https://github.com/aircoding-inp/buoy' }),
  copy: () => { navigator.clipboard?.writeText(GROUP).then(() => { copied = true; if (root?.isConnected) update(); }, () => {}); },
};

// Between the program and the service for marks, comments, routes, maps, ways walked, moments in which somebody was lost and the text of runs (commons.py), where there is no address of our own that
// Cloudflare stands before (nginx.conf). On the pages of the shop it is functions/commons/write.js, walk.js, lost.js and log.js; it only takes what is
// written, for each call counts against the hundred thousand a day that feedback lives on too. What is read are plain files beside it.
// COMMONS (where the service is, ending with a slash) and COMMONS_KEY (what it is let in with) are secrets of that project; nothing is kept
// or written down here.
// Only against floods, in bytes: how large a map may be the service says itself (`map_kb` in numbers.json), and this lies above it.
const LARGE = { '/commons/write': 4 * 1024 * 1024, '/commons/walk': 64 * 1024, '/commons/lost': 4 * 1024 * 1024, '/commons/log': 384 * 1024 };
const answer = (status, body = '{}') => new Response(body, { status, headers: { 'content-type': 'application/json', 'cache-control': 'no-store' } });
const hex = b => [...new Uint8Array(b)].map(n => n.toString(16).padStart(2, '0')).join('');

/** Eight pieces of an IPv6 address, or four of an IPv4 one, also where that is written as an IPv6 address. */
function pieces(a) {
  if (/^::ffff:[\d.]+$/i.test(a)) a = a.slice(7);
  if (!a.includes(':')) return a.split('.');
  const [head, tail] = a.split('::').map(s => s ? s.split(':') : []);
  const all = tail ? [...head, ...Array(Math.max(0, 8 - head.length - tail.length)).fill('0'), ...tail] : head;
  return all.map(p => parseInt(p, 16).toString(16));
}

export async function onRequestPost({ request, env }) {
  const path = new URL(request.url).pathname, most = LARGE[path];
  if (!most) return answer(404);
  if (!env.COMMONS || !env.COMMONS_KEY) return answer(503);
  const size = Number(request.headers.get('content-length'));
  if (!(request.headers.get('content-type') || '').startsWith('application/json') || !request.body) return answer(400);
  if (!(size > 0)) return answer(411);
  if (size > most) return answer(413);
  // Only hashes go on, so that one sender and one network can be counted without anybody knowing who it is: of the address another one each
  // day and at each entrance, or signs and ways walked would be one player's, and of an IPv6 address only the half that its owner cannot change at will.
  // `who` in commons.py makes the same ones, letter for letter, where nginx hands it the address: a network is the same whichever way it comes.
  const key = await crypto.subtle.importKey('raw', new TextEncoder().encode(env.COMMONS_KEY), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  const hash = async t => hex(await crypto.subtle.sign('HMAC', key, new TextEncoder().encode(t))).slice(0, 32);
  const from = pieces(request.headers.get('cf-connecting-ip') || ''), six = from.length > 4, entrance = path.slice('/commons'.length);
  const cut = n => six ? `${from.slice(0, n / 16).join(':').replace(/(^|:)0(:0)*$/, '')}::/${n}` : `${[...from.slice(0, n / 8), 0, 0, 0].slice(0, 4).join('.')}/${n}`;
  const who = await hash(`${entrance} ${Math.floor(Date.now() / 864e5)} ${cut(six ? 64 : 32)}`), net = await hash(`${entrance} net ${cut(six ? 48 : 24)}`);
  try {
    const { readable, writable } = new FixedLengthStream(size);
    request.body.pipeTo(writable).catch(() => {});
    const r = await fetch(env.COMMONS + path.slice('/commons/'.length), { method: 'POST', body: readable, redirect: 'manual', headers: { 'content-type': 'application/json', 'x-key': env.COMMONS_KEY, 'x-who': who, 'x-net': net } });
    // What it says of itself when something is wrong with it is nobody's business.
    return [200, 400, 413, 429].includes(r.status) ? answer(r.status, await r.arrayBuffer()) : answer(502);
  } catch { return answer(502); }
}
export const onRequest = () => answer(405);

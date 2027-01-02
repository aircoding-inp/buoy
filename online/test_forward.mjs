// What the forwarder promises, with commons.py behind it: node online/test_forward.mjs. Nothing leaves this PC.
import assert from 'node:assert/strict'
import http from 'node:http'
import { createHash, createPublicKey, verify } from 'node:crypto'
import { readFileSync, rmSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { gzipSync } from 'node:zlib'
import { dirname } from 'node:path'
import { fileURLToPath } from 'node:url'
import { commons, gate, pages, forward, KEY, PY } from './trial.mjs'
const P = 9471, box = await commons(P + 1, undefined, { address_hour: 30 }), g = await gate(P + 3, P + 1), env = { COMMONS: `http://127.0.0.1:${P + 3}/`, COMMONS_KEY: KEY }, how = { mode: 'ok' }, s = await pages(P, env, box.folder, how)
const at = `http://127.0.0.1:${P}`, me = 'ab'.repeat(32), id = n => String(n).padStart(16, '0'), mark = (n, more) => ({ do: 'mark', id: id(n), game: 'silver', chart: 'g', grid: 1, x: 100 * n, y: 0, kind: 'sign.eye', words: '留意这里', ...more })
let key
const send = async (v, ip = '198.51.100.1', path = '/write') => { const r = await fetch(`${at}/commons${path}`, { method: 'POST', body: typeof v === 'string' ? v : JSON.stringify(v.me ? { key, ...v } : v), headers: { 'content-type': 'application/json', 'x-test-ip': ip } }); return [r.status, await r.json().catch(() => null)] }
const file = async n => { const r = await fetch(`${at}/commons/${n}`); return r.ok ? Buffer.from(await r.arrayBuffer()) : null }
const list = async () => { const b = await file('list.json'); if (!b) return null; const i = b.indexOf(10); return { seal: b.subarray(0, i).toString(), text: b.subarray(i + 1), ...JSON.parse(b.subarray(i + 1)) } }
const read = async (g, n) => { const b = await file(`${g}/${n}`); assert.equal(createHash('sha256').update(b).digest('hex').slice(0, 32) + '.json', n); return JSON.parse(b) }
const until = async f => { for (let i = 0; i < 80; i++) { const v = await f(); if (v) return v; await new Promise(r => setTimeout(r, 100)) } assert.fail('it never came') }
// He has an account, without which nobody shares anything.
key = (await send({ me, do: [{ do: 'join', user: 'ade2027', name: '', salt: '1'.repeat(32), proof: '2'.repeat(64), box: '3'.repeat(224), spare: '4'.repeat(64), spare_box: '5'.repeat(224) }] }))[1].did[0].key; assert.ok(key)
// A mark goes there and is read by everybody, over a list that only the holder of the key can seal.
assert.deepEqual((await send({ me, do: [mark(1), mark(2, { words: '加群 123' })] }))[1].did, [{ ok: 1, state: 'lit' }, { ok: 0, why: 'contact' }])
const silver = await until(async () => { const l = await list(), i = l && await read('silver', l.games.silver); return i?.marks.length && i })
assert.equal((await read('silver', silver.marks[0].file))[0].words, '留意这里')
const xy = readFileSync(`${box.folder}/public.txt`, 'utf8').trim(), b64 = h => Buffer.from(h, 'hex').toString('base64url'), seal = createPublicKey({ format: 'jwk', key: { kty: 'EC', crv: 'P-256', x: b64(xy.slice(0, 64)), y: b64(xy.slice(64)) } }), l = await list()
const good = (t, s) => verify('sha256', t, { key: seal, dsaEncoding: 'ieee-p1363' }, Buffer.from(s, 'hex'))
assert.ok(good(l.text, l.seal)); assert.ok(!good(Buffer.from(l.text.toString().replace('"number":', '"number":1')), l.seal))
// A way walked goes by the other entrance and says nothing of who walked it.
const spots = [[0, 0, 0], [80, 40, 0], [140, 40, 30], [180, 20, 30], [200, 20, 20]], word = 'w'.repeat(40), way = n => ({ id: id(n), game: 'silver', what: 'took', chart: 'g', grid: 1, plugin: 'test', place: 'p', led: 'straight', voice: 'c'.repeat(32), gone: createHash('sha256').update(word).digest('hex'), spots })
assert.deepEqual((await send({ walks: [way(50)] }, undefined, '/walk'))[1], { did: [{ ok: 1 }], back: [] })
const ways = async () => { const i = await read('silver', (await list()).games.silver); return i.ground.length ? (await read('silver', i.ground[0].file))[0].ways || [] : [] }
await until(async () => (await ways()).length === 1); assert.deepEqual((await send({ back: [{ id: id(50), word }] }, undefined, '/walk'))[1].back, [{ ok: 1 }]); await until(async () => !(await ways()).length)
// The text of a run goes by an entrance of its own, as the program packs it, and nobody reads it here.
const run = { of: '5'.repeat(32), run: '20270101-120000', text: gzipSync(JSON.stringify({ 'log.txt': 'buoy 0.4.4 interface 0.3\nwindows\n' })).toString('base64') }
assert.deepEqual((await send({ log: [run] }, undefined, '/log'))[1], { did: [{ ok: 1 }] }); assert.equal(await file(`logs/${run.of}.${run.run}.json.gz`), null)
// No other way in, and nothing is read through here.
for (const p of ['/x', '/walk/x', '/../key']) assert.equal((await send({}, undefined, p))[0], 404, p)
assert.equal((await fetch(at + '/commons/write', { method: 'DELETE' })).status, 405); assert.equal((await fetch(at + '/commons/write', { method: 'POST', body: 'x', headers: { 'content-type': 'text/plain' } })).status, 400)
const large = (p, n) => new Request('https://x' + p, { method: 'POST', body: 'x', headers: { 'content-type': 'application/json', 'content-length': String(n) } })
assert.equal((await forward.onRequestPost({ request: large('/commons/write', 5 << 20), env })).status, 413); assert.equal((await forward.onRequestPost({ request: large('/commons/walk', 65 << 10), env })).status, 413); assert.equal((await forward.onRequestPost({ request: large('/commons/write', 1), env: {} })).status, 503)
// Whatever the service takes gets as far as the service.
const most = (JSON.parse(readFileSync(new URL('numbers.json', import.meta.url))).map_kb << 10) + (256 << 10), nginx = [...readFileSync(new URL('nginx.conf', import.meta.url), 'utf8').matchAll(/\/write.*client_max_body_size (\d+)m/g)]
assert.equal((await forward.onRequestPost({ request: large('/commons/write', most), env: { ...env, COMMONS: 'http://127.0.0.1:1/' } })).status, 502); assert.equal(nginx.length, 2); for (const n of nginx) assert.ok(n[1] << 20 >= most)
const small = () => new Request('https://x/commons/write', { method: 'POST', body: '{"do":[{}]}', headers: { 'content-type': 'application/json', 'content-length': '11' } })
assert.equal((await forward.onRequestPost({ request: small(), env: { ...env, COMMONS: 'http://127.0.0.1:1/' } })).status, 502)
assert.equal((await forward.onRequestPost({ request: small(), env: { ...env, COMMONS_KEY: 'x'.repeat(40) } })).status, 502, 'a wrong key is our own affair')
// One address, or one household, is one sender, however its address is written.
assert.equal((await send('{'))[0], 400)
let last; for (let i = 0; i < 40; i++) last = (await send({ me, do: [{ do: 'mine' }] }, i % 2 ? `2001:db8:1:2::${i}` : `2001:0db8:1:2:0:0:${i}:1`))[0]
assert.equal(last, 429); assert.equal((await send({ me, do: [{ do: 'mine' }] }, '2001:db8:1:3::1'))[0], 200)
// By what goes on from here nobody can tell that a mark and a way came from one address.
const heard = [], ear = http.createServer((q, a) => { heard.push([q.headers['x-who'], q.headers['x-net']]); q.resume(); a.end('{}') }); await new Promise(r => ear.listen(P + 5, '127.0.0.1', r))
const from = (path, ip) => forward.onRequestPost({ request: new Request('https://x' + path, { method: 'POST', body: '{}', headers: { 'content-type': 'application/json', 'content-length': '2', 'cf-connecting-ip': ip } }), env: { ...env, COMMONS: `http://127.0.0.1:${P + 5}/` } })
for (const [p, ip] of [['/commons/write', '203.0.113.9'], ['/commons/walk', '203.0.113.9'], ['/commons/walk', '203.0.113.77']]) await from(p, ip)
assert.equal(new Set(heard.slice(0, 2).flat()).size, 4); assert.equal(heard[1][1], heard[2][1]); assert.notEqual(heard[1][0], heard[2][0])
// Where nginx hands the address to commons.py it makes the very same hashes, and that of the network is the same on every day.
const some = ['203.0.113.9', '::ffff:203.0.113.9', '2001:db8:1:2::5', '2001:0DB8:0:0:1::5', '2001:db8::7', '2400:0:0:3::1', '::1', '2408:8000:10:20:30:40:50:60'], day = Date.now; heard.length = 0
for (const p of ['/commons/write', '/commons/walk', '/commons/lost', '/commons/log']) for (const ip of some) await from(p, ip)
const there = spawnSync(...(([a, ...b]) => [a, [...b, '-c', `import sys,json,time;sys.path.insert(0,sys.argv[1]);sys.dont_write_bytecode=True;import commons as C
class H: pass
h=H();h.server=H();h.server.key=sys.argv[2].encode();h.server.commons=H();h.server.commons.now=lambda:int(sys.argv[3]);out=[]
for h.path in ('/write','/walk','/lost','/log'):
    for ip in sys.argv[4:]:h.headers={'X-Key':sys.argv[2],'X-From':ip};out.append(C.Ask.who(h))
print(json.dumps(out))`, dirname(fileURLToPath(import.meta.url)), KEY, String(Math.floor(day() / 1000)), ...some]])(PY), { encoding: 'utf8' })
assert.deepEqual(heard, JSON.parse(there.stdout)); assert.equal(heard[0][1], heard[1][1])
Date.now = () => day() + 5 * 864e5; const before = heard[0]; heard.length = 0; await from('/commons/write', some[0]); Date.now = day; assert.equal(heard[0][1], before[1]); assert.notEqual(heard[0][0], before[0]); ear.close()
// Whoever floods one entrance leaves the other open.
assert.equal((await send({ back: [{ id: id(1), word }] }, '2001:db8:1:2::1', '/walk'))[0], 200)
// The answer is lost on its way: sent again it is there once.
how.mode = 'lost'; await assert.rejects(send({ me, do: [mark(3)] }, '198.51.100.7')); how.mode = 'ok'
assert.deepEqual((await send({ me, do: [mark(3), { do: 'mine' }] }, '198.51.100.7'))[1].did.map(d => d.mine?.length ?? d.state), ['lit', 2])
await box.end(); s.close(); g.close(); rmSync(box.folder, { recursive: true, maxRetries: 30, retryDelay: 100 }); console.log('all as promised'); process.exit(0)

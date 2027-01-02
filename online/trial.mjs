// The whole of it on this PC alone: the forwarder as Cloudflare runs it, the files as any host of files hands them out, and commons.py behind.
//   node online/trial.mjs [port] [folder]     then: buoy-dev window … --commons http://127.0.0.1:<port>/commons
// The owner's page is at <port + 2>/look/, its password "for trying out". http://127.0.0.1:<port + 3>/<ok|off|silent|500> says how it all behaves;
// `build` there lays the files now. NUMBERS='{"build_every":2}' changes numbers.
import http from 'node:http'
import { Readable } from 'node:stream'
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, dirname } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
const HERE = dirname(fileURLToPath(import.meta.url))
export const PY = process.platform === 'win32' ? ['py', '-3'] : ['python3'], KEY = 'k'.repeat(40), PASSWORD = 'for trying out'
// Cloudflare has them, Node has not.
globalThis.FixedLengthStream = class { constructor(n) { let left = n; const t = new TransformStream({ transform(b, c) { left -= b.length; if (left < 0) throw Error('too long'); c.enqueue(b) }, flush() { if (left) throw Error('too short') } }); t.readable.long = n; return t } }
const real = globalThis.fetch
globalThis.fetch = (u, o) => real(u, o?.body?.long ? { ...o, duplex: 'half', headers: { ...o.headers, 'content-length': String(o.body.long) } } : o)
export const forward = await import(pathToFileURL(join(HERE, 'forward.js')))

/** commons.py with a folder of its own. */
export async function commons(port, folder = mkdtempSync(join(tmpdir(), 'commons-')), more = {}) {
  mkdirSync(join(folder, 'kept'), { recursive: true }); mkdirSync(join(folder, 'public'), { recursive: true })
  const f = n => join(folder, n)
  mkdirSync(f('secret'), { recursive: true }); writeFileSync(f('secret/key'), KEY + '\n')
  if (!existsSync(f('secret/seal.pem'))) writeFileSync(f('public.txt'), spawnSync(PY[0], [...PY.slice(1), join(HERE, 'commons.py'), 'seal', f('secret/seal.pem')]).stdout)
  writeFileSync(f('numbers.json'), JSON.stringify({ ...JSON.parse(readFileSync(join(HERE, 'numbers.json'), 'utf8')), spare_mb: 100, build_every: 1, ...more }))
  if (!existsSync(f('secret/password'))) spawnSync(PY[0], [...PY.slice(1), '-c', `import sys;sys.path.insert(0,sys.argv[1]);import commons,secrets;s=secrets.token_bytes(16);open(sys.argv[2],'w').write(s.hex()+' '+commons.scramble(sys.argv[3],s).hex())`, HERE, f('secret/password'), PASSWORD], { stdio: 'inherit' })
  const p = spawn(PY[0], [...PY.slice(1), join(HERE, 'commons.py'), 'serve', f('kept'), f('public'), f('numbers.json'), join(HERE, '../host/ui/signs.js'), f('secret'), String(port), String(port + 1)], { stdio: 'inherit', env: { ...process.env, COMMONS_PLAIN: '1', PYTHONDONTWRITEBYTECODE: '1' } })
  for (let i = 0; i < 100; i++) { try { await real(`http://127.0.0.1:${port}/`); break } catch { await new Promise(r => setTimeout(r, 100)) } }
  return { folder, end: () => new Promise(done => { p.on('exit', done); p.kill() }) }
}
/** What nginx does with what is written. */
export function gate(port, to) {
  const s = http.createServer((q, a) => {
    if (q.method !== 'POST' || !['/write', '/walk', '/lost', '/log'].includes(q.url)) return a.writeHead(404).end()
    const on = http.request({ port: to, host: '127.0.0.1', method: 'POST', path: q.url, headers: q.headers }, r => { a.writeHead(r.statusCode, r.headers); r.pipe(a) })
    on.on('error', () => a.headersSent ? a.destroy() : a.writeHead(502).end()); q.pipe(on)
  })
  return new Promise(done => s.listen(port, '127.0.0.1', () => done(s)))
}
/** `how.mode` may be changed while it runs: ok, off, silent, a status, or `lost`: what is sent arrives, and the answer does not. */
export function pages(port, env, folder, how = { mode: 'ok' }) {
  const s = http.createServer(async (q, a) => {
    how.asked = (how.asked || 0) + 1
    if (how.mode === 'off') return q.socket.destroy()
    if (how.mode === 'silent') return q.resume()
    if (typeof how.mode === 'number') { q.resume(); return q.on('end', () => a.writeHead(how.mode).end('{}')) }
    const file = q.method === 'GET' && /^\/commons\/((?:[a-z]+\/)?[a-z0-9]+\.(json|jpg))(\?|$)/.exec(q.url)
    if (file) { let b; try { b = readFileSync(join(folder, 'public', file[1])) } catch { return a.writeHead(404).end() } return a.writeHead(200, { 'content-type': file[2] === 'jpg' ? 'image/jpeg' : 'application/json' }).end(b) }
    const body = q.method === 'POST' ? Readable.toWeb(q) : undefined
    const request = new Request('https://buoy-shop.pages.dev' + q.url, { method: q.method, headers: { ...q.headers, 'cf-connecting-ip': q.headers['x-test-ip'] || '203.0.113.9' }, body, duplex: 'half' })
    const r = await (q.method === 'POST' ? forward.onRequestPost : forward.onRequest)({ request, env })
    if (how.mode === 'lost' && q.method === 'POST') return q.socket.destroy()
    a.writeHead(r.status, Object.fromEntries(r.headers)).end(Buffer.from(await r.arrayBuffer()))
  })
  return new Promise(done => s.listen(port, '127.0.0.1', () => done(s)))
}
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const port = +(process.argv[2] || 9461), how = { mode: 'ok' }, i = await commons(port + 1, process.argv[3], JSON.parse(process.env.NUMBERS || '{}'))
  await gate(port + 4, port + 1); await pages(port, { COMMONS: `http://127.0.0.1:${port + 4}/`, COMMONS_KEY: KEY }, i.folder, how)
  http.createServer((q, a) => { const m = q.url.slice(1); a.end(m); if (m === 'end') return i.end().then(() => process.exit(0)); how.mode = +m || m }).listen(port + 3, '127.0.0.1')
  console.log('ready', i.folder)
}

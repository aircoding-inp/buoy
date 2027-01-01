// What the page shows of sharing, and what it tells the program of the cards and settings he leaves. Run by `cargo test --test page`: the few things of a window that the modules touch when they are read stand here.
import assert from 'node:assert/strict'
// A canvas that takes whatever is painted on it.
const brush = new Proxy({}, { get: (o, k) => k in o ? o[k] : k === 'measureText' ? () => ({ width: 10 }) : k === 'getImageData' ? (x, y, w, h) => ({ data: new Uint8ClampedArray(w * h * 4) }) : () => brush, set: (o, k, v) => { o[k] = v; return true; } });
const told = [], element = () => { const has = {}; return { getContext: () => brush, style: { setProperty() {}, getPropertyValue: () => '0 0 0', removeProperty() {} }, dataset: {}, wide: [], classList: { toggle() {}, add() {}, remove() {}, contains: () => false }, innerHTML: '', append() {}, before() {}, after() {}, prepend() {}, replaceWith() {}, focus() {}, closest: () => null, matches: () => false, getBoundingClientRect: () => ({ left: 0, top: 0, width: 10, height: 10 }), remove() {}, getAttribute: () => null, removeAttribute() {}, toggleAttribute() {}, setAttribute() {}, addEventListener() {}, contains: () => false, querySelector: q => has[q] ??= element(), querySelectorAll: () => Array.from({ length: 9 }, element), get parentNode() { return element() } } }
Object.assign(globalThis, { window: globalThis, addEventListener() {}, cancelAnimationFrame() {}, matchMedia: () => ({ matches: false }), devicePixelRatio: 1, innerWidth: 1280, innerHeight: 800, requestAnimationFrame: () => 0, getComputedStyle: () => ({ getPropertyValue: () => '0 0 0' }), Path2D: class { addPath() {} }, Image: class { decode() { return new Promise(() => {}); } }, DOMMatrix: class {}, chrome: { webview: { postMessage: m => told.push(m) } } })
globalThis.document = { ...element(), hidden: true, hasFocus: () => false, createElement: element, body: element() }
const { know, S } = await import('../../ui/base.js'), deck = await import('../../ui/deck.js'), screen = await import('../../ui/screen.js'), net = await import('../../ui/commons.js'), sign = await import('../../ui/sign.js'), nav = await import('../../ui/nav.js')
const thing = more => ({ id: 'a1', state: 'lit', why: '', photo: '', code: 'abcd2345', up: 0, led: 0, out: false, ...more }), key = 'route/a1'
const is = (game, more) => know({ games: [], open: null, shop: { games: [], bad: [], program: { version: '0.4.0' } }, guests: { all: [] }, notes: { all: [], quiet: true }, feedback: { pictures: [] }, commons: { on: true, name: '', looks: '', photo: ['', null], ...more, game: game && { is: true, off: false, walks: true, things: {}, voices: {}, says: [], ...game } } })

// Taken back it is no longer shared, and the page says so before the service has answered.
is({ things: { [key]: thing() } })
assert.ok(net.lies(key) && net.code(key).includes('abcd2345')); assert.equal(net.stands(key), '')
net.leave(key)
assert.deepEqual(told.pop(), { do: 'commons', what: 'leave', id: key })
assert.ok(!net.lies(key)); assert.equal(net.code(key), ''); assert.equal(net.stands(key), '正在收回')
is({ things: { [key]: thing({ out: true, up: 3 }) } })
assert.equal(net.stands(key), '正在收回')

// A game that is closed there: nothing new is offered, what he has shared can still be taken back and says how it stands.
is({}); assert.equal(net.gives(key), 'give')
is({ things: { [key]: thing() } }); assert.equal(net.gives(key), 'back')
is({ is: false, off: true, walks: false, things: { [key]: thing({ up: 3 }) } })
assert.deepEqual([net.gives(key), net.gives('route/b2'), net.stands(key), net.stands('route/b2'), net.code(key)], ['back', '', '暂停分享', '', ''])
// Before anything was read nobody knows, and nothing is offered.
is({ is: false }); assert.equal(net.gives(key), '')

// Without an address there is nothing of it on any page.
const root = element(), rows = () => root.querySelector('.sg_e').innerHTML, acc = more => ({ in: false, busy: false, why: '', done: 0, spare: null, which: null, alike: true, until: 0, ...more })
S.of = 'set'; is({}, { account: acc() }); sign.draw(root); assert.ok(!rows().includes('删除分享过的'), 'he has shared nothing'); assert.ok(net.field('').includes('分享码') && nav.beside().some(p => p[0] === 'sign'))
is({}, { ways: 2, account: acc() }); sign.update(); assert.ok(!rows().includes('删除'), 'who is not signed in has nothing to delete here: his ways go with the switch on the page of maps')
is(null, { on: false, account: acc() }); assert.ok(!nav.beside().some(p => p[0] === 'sign'))
assert.ok(!net.field('').includes('分享')); assert.equal(net.gives(key) + net.stands(key) + net.code(key), '')

// What others are to see needs an account: he is asked, and once he is in it goes on by itself. What he types is in no picture of the page.
is({ voices: {} }, { account: acc() }); told.length = 0
net.judge('b2', true); assert.equal(told.length, 0); assert.ok(sign.dialog().includes('登录'))
is({ voices: {} }, { account: acc({ in: true }) }); sign.heard(); assert.equal(told.length, 0, 'nothing was sent yet, so nothing was taken')
sign.shut(); is({ voices: {} }, { account: acc({ in: true }) }); net.judge('b2', true); assert.deepEqual(told.pop(), { do: 'commons', what: 'judge', id: 'b2', of: '', up: true })
// The words for getting back in stay until he has them.
is({}, { account: acc({ in: true, spare: 'ABCD-EFGH' }) }); assert.ok(sign.shut() && sign.dialog().includes('ABCD-EFGH')); sign.ASKS.sg_kept(); assert.ok(!sign.dialog())

// What is being fetched for a card goes on when he turns to another. A card that asks him is refused by leaving it, not by coming to it.
const on = (now, open = null) => know({ games: [{ id: 'g', name: 'G', plugins: [] }], open, shop: { bad: [] }, guests: { all: ['Theirs', 'More'].map(name => ({ id: name.toLowerCase(), game: 'g', name, tags: ['tool'], there: false, on: false })), now } }), refused = () => told.splice(0).filter(m => m.do === 'refuse').length
S.game = 'g'; on({ what: 'Theirs', done: .3 }); deck.draw(element()); told.length = 0
deck.wheel(1); assert.equal(refused(), 0, 'it is still coming')
on({ what: 'Theirs', card: { id: 'theirs', name: 'Theirs' } }); deck.wheel(-1); assert.equal(refused(), 0, 'he comes to the card that asks')
deck.wheel(1); assert.equal(refused(), 1, 'he leaves it')
// Behind the last card there is nothing to go to.
on({ what: 'More', card: { id: 'more', name: 'More' } }); deck.wheel(1); assert.equal(refused(), 0, 'he is still at it')

// Two things changed within half a second are both told, and a shade goes to the panel it was meant for, whichever he has taken since.
const panel = id => ({ plugin: 'p', id, name: id, image: id, x: 0, y: 0, size: 1, shade: .5, unit: 1, locked: false, at: { x: 0, y: 0, w: 10, h: 10, wide: 160, high: 90 } }), page = element()
on(null, { game: 'g', plugins: [{ id: 's', panels: [panel('a'), panel('b')], parts: [{ id: 'p', settings: [{ id: 'word', name: 'word', value: '', choices: [] }] }] }] }); screen.draw(page); screen.DO.pick({ key: 's/p/a' }); told.length = 0
screen.input({ target: { matches: q => q === '.txt', dataset: { in: 's', plugin: 'p', id: 'word' }, value: 'abc' } })
screen.input({ target: { matches: q => q === '.shd input', value: '70' } })
screen.DO.pick({ key: 's/p/b' })
await new Promise(done => setTimeout(done, 700))
assert.deepEqual(told.map(m => [m.do, m.id, m.value ?? m.shade]), [['put', 'a', .7], ['set', 'word', 'abc']])

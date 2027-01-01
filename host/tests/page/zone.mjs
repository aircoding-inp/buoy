// Which place's words the key opens over the game. Run by `cargo test --test page`: the few things of a window that the modules touch when
// they are read stand here.
import assert from 'node:assert/strict'
// A canvas that takes whatever is painted on it.
const brush = new Proxy({}, { get: (o, k) => k in o ? o[k] : k === 'measureText' ? () => ({ width: 10 }) : k === 'getImageData' ? (x, y, w, h) => ({ data: new Uint8ClampedArray(w * h * 4) }) : () => brush, set: (o, k, v) => { o[k] = v; return true; } });
const told = [], element = () => { const has = {}; return { children: [], insertBefore() {}, getContext: () => brush, style: { setProperty() {}, getPropertyValue: () => '0 0 0', removeProperty() {} }, dataset: {}, wide: [], classList: { toggle() {}, add() {}, remove() {}, contains: () => false }, innerHTML: '', append() {}, before() {}, after() {}, prepend() {}, replaceWith() {}, focus() {}, closest: () => null, matches: () => false, getBoundingClientRect: () => ({ left: 0, top: 0, width: 10, height: 10 }), remove() {}, getAttribute: () => null, removeAttribute() {}, toggleAttribute() {}, setAttribute() {}, addEventListener() {}, contains: () => false, querySelector: q => has[q] ??= element(), querySelectorAll: () => Array.from({ length: 9 }, element), get parentNode() { return element() } } }
Object.assign(globalThis, { window: globalThis, addEventListener() {}, cancelAnimationFrame() {}, matchMedia: () => ({ matches: false }), devicePixelRatio: 1, innerWidth: 1280, innerHeight: 800, requestAnimationFrame: () => 0, getComputedStyle: () => ({ getPropertyValue: () => '0 0 0' }), Path2D: class { addPath() {} }, Image: class { decode() { return new Promise(() => {}); } }, DOMMatrix: class {}, chrome: { webview: { postMessage: m => told.push(m) } } })
globalThis.document = { ...element(), hidden: true, hasFocus: () => false, createElement: element, body: element() }
const { choose } = await import('../../ui/zone.js')
const place = (id, x, y, more) => ({ id, x, y, on: [0], ...more }), here = { chart: 'street', x: 0, y: 0 }
const all = [place('far', 300, 0), place('next', 5, 0), place('led', 30, 20), place('cellar', 2, 0, { on: [1] }), place('gone', 1, 0, { cut: true })]
// The one he is led to is what he asks about, also where another lies nearer.
assert.deepEqual(choose(all[2], all, [], 0, here), { of: 'led' })
// Led to one far away, he means what is beside him; nothing of another floor, and nothing that the map has taken out.
assert.deepEqual(choose(all[0], all, [], 0, here), { of: 'next' })
assert.deepEqual(choose(null, all, [], 1, here), { of: 'cellar' })
// A mark counts like a place.
assert.deepEqual(choose(null, all, [{ id: 'm1', x: 1, y: 1 }], 0, here), { of: 'm1', sign: true })
// One far above him is not where he is.
assert.deepEqual(choose(null, [place('roof', 3, 0, { z: 60 })], [], 0, { ...here, z: 0 }), null)
assert.deepEqual(choose(null, [place('roof', 3, 0, { z: 60 })], [], 0, here), { of: 'roof' })
// Nothing near: he is told so, and no window comes.
assert.equal(choose(all[0], [all[0]], [], 0, here), null)

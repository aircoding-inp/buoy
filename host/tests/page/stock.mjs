// What 存储 shows of the data of a game's maps, and what it tells the program when he fetches the rest or takes some away. Run by `cargo test --test page`: the few things
// of a window that the modules touch when they are read stand here.
import assert from 'node:assert/strict'
// A canvas that takes whatever is painted on it.
const brush = new Proxy({}, { get: (o, k) => k in o ? o[k] : k === 'measureText' ? () => ({ width: 10 }) : k === 'getImageData' ? (x, y, w, h) => ({ data: new Uint8ClampedArray(w * h * 4) }) : () => brush, set: (o, k, v) => { o[k] = v; return true; } });
const told = [], element = () => { const has = {}; return { children: [], insertBefore() {}, getContext: () => brush, style: { setProperty() {}, getPropertyValue: () => '0 0 0', removeProperty() {} }, dataset: {}, wide: [], classList: { toggle() {}, add() {}, remove() {}, contains: () => false }, innerHTML: '', append() {}, before() {}, after() {}, prepend() {}, replaceWith() {}, focus() {}, closest: () => null, matches: () => false, getBoundingClientRect: () => ({ left: 0, top: 0, width: 10, height: 10 }), remove() {}, getAttribute: () => null, removeAttribute() {}, toggleAttribute() {}, setAttribute() {}, addEventListener() {}, contains: () => false, querySelector: q => has[q] ??= element(), querySelectorAll: () => Array.from({ length: 9 }, element), get parentNode() { return element() } } }
Object.assign(globalThis, { window: globalThis, addEventListener() {}, cancelAnimationFrame() {}, matchMedia: () => ({ matches: false }), devicePixelRatio: 1, innerWidth: 1280, innerHeight: 800, requestAnimationFrame: () => 0, getComputedStyle: () => ({ getPropertyValue: () => '0 0 0' }), Path2D: class { addPath() {} }, Image: class { decode() { return new Promise(() => {}); } }, DOMMatrix: class {}, chrome: { webview: { postMessage: m => told.push(m) } } })
globalThis.document = { ...element(), hidden: true, hasFocus: () => false, createElement: element, body: element() }
const { know, S } = await import('../../ui/base.js'), maps = await import('../../ui/maps.js'), store = await import('../../ui/store.js')
const part = (name, more) => ({ name, whole: false, all: 10, here: 10, bytes: 2e6, failed: 0, busy: false, ...more })
// `pictures`: what the program has of the pictures of players; `now`: the map in use, 'o' is the one of all players.
const is = (parts, pictures, now = 'o') => { S.game = 'g'; know({ games: [{ id: 'g', name: '游戏', plugins: [] }], open: { game: 'g', state: 'front', plugins: [{ id: 's', parts: [], panels: [], maps: { now, ours: 'o', maps: [] }, fetch: [{ plugin: 'p', on: true, parts }] }] }, shop: { games: [], bad: [], program: { version: '0.4.0' } }, guests: { all: [] }, notes: { all: [], quiet: true }, feedback: { pictures: [] }, commons: { on: false, pictures }, weighed: [{ game: 'g', plugins: 0, shots: [], parts: parts.map(p => ({ plugin: 's', part: 'p', name: p.name, whole: p.whole, all: p.all, here: p.here, bytes: p.bytes })) }] }) }
const rows = () => store.leaves('g').split('<div class="sto-m">').slice(1), acts = row => [...row.matchAll(/data-act="(\w+)"/g)].map(m => m[1])
// What he reads of a row: no sign, and no name that a sign has only under the hand.
const says = row => row.replace(/<svg.*?<\/svg>|<[^>]*>/g, ' ').replace(/\s+/g, ' ').trim(), bar = row => row.match(/<u><i style="width:([\d.]+)%/)?.[1]

// What the map cannot do without is only counted. Of the rest: what is not here can be fetched, what is here can go, and what did not come is said with its number.
// No number stands without its word, and nothing is written on what he presses.
is([part('地图', { whole: true, bytes: 64e6 }), part('图标'), part('实景照片', { here: 3, failed: 2 }), part('录音', { here: 4, bytes: 0, busy: true }), part('高度', { all: null, here: 0, bytes: 0 })])
const [ground, icons, photos, sounds, heights] = rows()
assert.deepEqual([acts(ground), says(ground)], [[], '地图 已下完 64.0 MB'])
assert.deepEqual([acts(icons), says(icons)], [['spare'], '图标 已下完 2.0 MB'])
assert.deepEqual([acts(photos), says(photos), bar(photos)], [['retry', 'whole', 'spare'], '实景照片 已下 3 / 10 2 个没下到 2.0 MB', undefined])
assert.deepEqual([acts(sounds), says(sounds), bar(sounds)], [['halt', 'spare'], '录音 正在下载 4 / 10', '40.0'])
assert.deepEqual([acts(heights), says(heights)], [['whole'], '高度'])
store.begin(); told.length = 0; store.draw(document.createElement())
// What he presses there is told of the plugin and of the name that he sees; the page does not wait for the answer to say so.
store.DO.retry({ of: '2' })
assert.deepEqual(told.pop(), { in: 's', do: 'data', plugin: 'p', name: '实景照片', what: 'again' })
assert.deepEqual([acts(rows()[2]), says(rows()[2])], [['halt', 'spare'], '实景照片 正在下载 3 / 10 2.0 MB'])
store.DO.halt({ of: '2' })
assert.deepEqual(told.pop(), { in: 's', do: 'data', plugin: 'p', name: '实景照片', what: 'stop' })
store.DO.whole({ of: '4' })
assert.deepEqual(told.pop(), { in: 's', do: 'data', plugin: 'p', name: '高度', what: 'all' })
// Taking away is asked first, and nothing is told before he says yes.
const before = told.length
store.DO.spare({ of: '1' }, null, () => {})
assert.equal(told.length, before)
assert.deepEqual([S.sure.text, S.sure.small, S.sure.word, S.sure.red, S.sure.no], ['删除「图标」？', '要用时会再下载', '删除', true, undefined])
assert.deepEqual(S.sure.tell, { do: 'data', plugin: 'p', name: '图标', what: 'drop' })
assert.deepEqual(acts(rows()[1]), ['spare'], 'it is there until he has said yes')
S.sure.done(); S.sure = null
assert.deepEqual([acts(rows()[1]), says(rows()[1])], [['whole'], '图标 已下 0 / 10'])

// Whoever has stopped the plugin from fetching and asks for all lets it fetch again.
is([part('实景照片', { here: 3 })]); maps.stock()[0].f.on = false
store.DO.whole({ of: '0' })
assert.deepEqual(told.splice(-2), [{ in: 's', do: 'fetch', plugin: 'p', on: true }, { in: 's', do: 'data', plugin: 'p', name: '实景照片', what: 'all' }])

// On the map of all players their pictures are one kind more, which the program fetches itself: what he does with it is told to the program, not to a plugin.
const theirs = what => ({ do: 'commons', what: 'pictures', value: what }), last = () => rows().pop()
is([part('地图', { whole: true })], { all: 40, here: 10, bytes: 3e6, failed: 0, on: false })
assert.deepEqual([rows().length, acts(last()), says(last())], [2, ['whole', 'spare'], '玩家的图片 已下 10 / 40 3.0 MB'])
store.DO.whole({ of: '1' })
assert.deepEqual([told.pop(), acts(last()), says(last()), bar(last())], [theirs('all'), ['halt', 'spare'], '玩家的图片 正在下载 10 / 40 3.0 MB', '25.0'])
store.DO.halt({ of: '1' })
assert.deepEqual([told.pop(), acts(last())], [theirs('stop'), ['whole', 'spare']])
// The network was away: the rest did not come, and he tries at once.
is([part('地图', { whole: true })], { all: 40, here: 10, bytes: 3e6, failed: 30, on: true })
assert.deepEqual([acts(last()), says(last())], [['retry', 'whole', 'spare'], '玩家的图片 已下 10 / 40 30 个没下到 3.0 MB'])
store.DO.retry({ of: '1' })
assert.deepEqual([told.pop(), acts(last())], [theirs('again'), ['halt', 'spare']])
store.DO.spare({ of: '1' }, null, () => {})
assert.deepEqual([S.sure.text, S.sure.small, S.sure.tell], ['删除「玩家的图片」？', '要用时会再下载', { do: 'commons', what: 'pictures', value: 'drop' }])
S.sure.done(); S.sure = null
assert.deepEqual([acts(last()), says(last())], [['whole'], '玩家的图片 已下 0 / 40'], 'none is here, and none comes by itself any more')
// On another map they are not counted, nor where there are none.
is([part('地图', { whole: true })], { all: 40, here: 10, bytes: 3e6, failed: 0, on: false }, '')
assert.equal(rows().length, 1)
is([part('地图', { whole: true })], { all: 0, here: 0, bytes: 0, failed: 0, on: true })
assert.equal(rows().length, 1)

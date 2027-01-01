// What trace.js reckons. Run by `cargo test --test page`.
import * as T from '../../ui/trace.js'
import assert from 'node:assert/strict'
const w = c => c === 'far' ? 1 : 0, cost = T.costs(w, { climb: .5, floor: 23 }), p = (id, x, y, more = {}) => ({ id, chart: 'g', x, y, ...more }), via = (x, y, more) => ({ chart: 'g', x, y, ...more })
const l = [p('a', 0, 0), p('b', 100, 0), p('c', 200, 0)]
assert.equal(T.place(l, p('n', 50, 5), false, cost), 1); assert.equal(T.place(l, p('n', 250, 0), false, cost), 3); assert.equal(T.place(l, p('n', -9, 0), false, cost), 0)
assert.equal(T.place([], p('n', 1, 1), false, cost), 0); assert.equal(T.place([p('a', 0, 0), p('b', 100, 0), p('c', 100, 100)], p('n', 50, 55), true, cost), 3)
assert.equal(T.measure(l, true, w).long, 400)
let m = T.measure([p('a', 0, 0, { z: 0 }), p('b', 10, 0, { z: 9 }), via(20, 0), p('c', 30, 0, { z: 1 }), p('d', 40, 0, { z: 3 })], false, w); assert.equal(m.climbs, 2); assert.equal(m.places, 4)
assert.equal(T.measure(l, false, w).climbs, null); assert.equal(T.measure([p('a', 0, 0), { ...p('b', 0, 0), chart: 'u1' }], false, w).floors, 1)
// Pulled to another number, a place loses what was said of the way to it, and so does the one behind it; a point keeps its door.
const hand = [p('a', 0, 0), p('b', 1, 0, { how: 'up' }), via(2, 0, { how: 'door' }), p('c', 3, 0, { how: 'jump' }), p('d', 4, 0, { how: 'hook' })], said = l => l.map(s => (s.id || '.') + (s.how ? ':' + s.how : '')).join(' ')
assert.equal(said(T.moved(hand, 1, 4, false)), 'a .:door c:jump d:hook b'); assert.equal(said(T.moved(hand, 4, 1, false)), 'a d b .:door c:jump'); assert.equal(said(T.moved(hand, 1, 1, false)), said(hand)); assert.equal(said(hand), 'a b:up .:door c:jump d:hook')
assert.equal(said(T.moved([p('a', 0, 0, { how: 'up' }), p('b', 1, 0), p('c', 2, 0)], 2, 1, true)), 'a c b')
// What the plugin answers is only taken if it has every stop once.
assert.equal(said(T.arranged(hand, [0, 2, 3, 1, 4], false)), 'a .:door c:jump b d'); for (const wrong of [[0, 1], [0, 1, 2, 3, 3], [0, 1, 2, 3, 9]]) assert.equal(T.arranged(hand, wrong, false), hand)
// Where nothing is known of heights there is no line of them, and one that is not known lies between its neighbours.
assert.equal(T.heights(l, false, w), null); assert.deepEqual(T.heights([p('a', 0, 0, { z: 0 }), via(10, 0), p('b', 20, 0, { z: 8 })], false, w).at.map(p => p[1]).map(Math.round), [0, 4, 8])

// A picture that lies turned by 20 degrees at 0.8 metres a pixel is found again from two of its points, and every other point follows.
const turn = 20 * Math.PI / 180, lay = [.8 * Math.cos(turn), .8 * Math.sin(turn), 1200, 640], near = (a, b) => a.forEach((v, i) => assert.ok(Math.abs(v - b[i]) < 1e-6, `${a} is not ${b}`))
const found = T.through([60, 60], T.lies(lay, [60, 60]), [240, 70], T.lies(lay, [240, 70])); near(found, lay)
near(T.lies(found, [140, 180]), T.lies(lay, [140, 180])); near(T.back(found, T.lies(lay, [7, 9])), [7, 9])

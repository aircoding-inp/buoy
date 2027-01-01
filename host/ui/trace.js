// The reckoning of a route: where a new stop costs least, how far it is, how often up and down. In which order it is shortest says the plugin
// that leads along it.
// Stops are as in `routes` of a map: `{id?, chart, x, y, z?, how?}`, one without an id is only passed. None of them is ever changed.

/** Another world is further away than all of this one. */
const WORLD = 1e6;
/** Metres up or down that are worth telling. */
const CLIMB = 5;

const far = (a, b) => Math.hypot(a.x - b.x, a.y - b.y), high = (a, b) => a.z != null && b.z != null ? Math.abs(a.z - b.z) : 0;
/** `world`: which one a chart belongs to. What a metre up or down and another floor cost the guide knows, as `way@1` says it. */
export const costs = (world, { climb = 0, floor = 0 } = {}) => (a, b) => b.how === 'teleport' ? floor : world(a.chart) !== world(b.chart) ? WORLD : far(a, b) + high(a, b) * climb + (a.chart !== b.chart ? floor : 0);

/** Before which stop this one lengthens the way least. */
export function place(stops, s, loop, cost) {
  const n = stops.length, round = loop && n > 1; let best = n, least = Infinity;
  for (let i = n; i >= (round ? 1 : 0); i--) {
    const a = stops[i - 1], b = stops[i] || (round ? stops[0] : null), c = (a ? cost(a, s) : 0) + (b ? cost(s, b) : 0) - (a && b ? cost(a, b) : 0);
    if (c < least - .001) [best, least] = [i, c];
  }
  return best;
}
/** The same stops with one of them elsewhere in the line, where `to` is its number. */
export function moved(stops, i, to, loop) { const l = [...stops.keys()]; l.splice(to, 0, l.splice(i, 1)[0]); return arranged(stops, l, loop); }
/** The same stops in this order, which is their numbers. How one comes to a place was said of the way from the one before it. */
export function arranged(stops, order, loop) {
  const l = order.map(i => stops[i]); if (new Set(l).size !== stops.length || l.includes(undefined)) return stops;
  const before = (l, j) => l[j - 1] || (loop ? l[l.length - 1] : undefined), was = new Map(stops.map((s, j) => [s, before(stops, j)]));
  return l.map((s, j) => s.id && s.how && was.get(s) !== before(l, j) ? { ...s, how: undefined } : s);
}
/** Each step of the way: from and to which stop. */
export const legs = (stops, loop) => stops.length < 2 ? [] : [...stops.slice(1).map((_, i) => [i, i + 1]), ...loop ? [[stops.length - 1, 0]] : []];

/** How long it is, how many stops are places, and how often one goes up or down, or to another floor where no heights are known. */
export function measure(stops, loop, world) {
  let long = 0, floors = 0; for (const [i, j] of legs(stops, loop)) { const a = stops[i], b = stops[j]; if (a.chart !== b.chart) floors++; if (b.how !== 'teleport' && world(a.chart) === world(b.chart)) long += Math.hypot(far(a, b), high(a, b)); }
  const h = heights(stops, loop, world); let climbs = 0;
  if (h) { let low = h.at[0][1], top = low, way = 0; for (const [, z] of h.at) { if (way >= 0 && z > top) top = z; if (way <= 0 && z < low) low = z; if (way <= 0 && z - low >= CLIMB) { climbs++; way = 1; top = z; } else if (way >= 0 && top - z >= CLIMB) { climbs++; way = -1; low = z; } } }
  return { long, floors, climbs: h ? climbs : null, places: stops.filter(s => s.id).length };
}
/** The height along the way, `at`: how far from the beginning, how high, and which stop; null where too little is known of it. */
export function heights(stops, loop, world) {
  const known = stops.filter(s => s.z != null).length; if (known < 2 || known < stops.filter(s => s.id).length / 2) return null;
  const l = loop ? [...stops, stops[0]] : stops, at = []; let long = 0, last = -1;
  l.forEach((s, i) => { if (i && s.how !== 'teleport' && world(l[i - 1].chart) === world(s.chart)) long += Math.hypot(far(l[i - 1], s), high(l[i - 1], s)); at.push([long, s.z ?? null, i % stops.length]); });
  // Between two that are known it is as even as it can be.
  at.forEach((p, i) => { if (p[1] === null) return; for (let j = last + 1; j < i; j++) at[j][1] = last < 0 ? p[1] : at[last][1] + (p[1] - at[last][1]) * (at[j][0] - at[last][0]) / (p[0] - at[last][0] || 1); last = i; });
  for (let j = last + 1; j < at.length; j++) at[j][1] = at[last][1];
  return { at, long };
}

/* How a picture lies on the ground: `[a, b, x, y]` turns its pixels into metres, x' = a u - b v + x, y' = b u + a v + y. */
export const lies = ([a, b, x, y], [u, v]) => [a * u - b * v + x, b * u + a * v + y];
export const back = ([a, b, x, y], [X, Y]) => { const d = a * a + b * b; return [(a * (X - x) + b * (Y - y)) / d, (a * (Y - y) - b * (X - x)) / d]; };
/** How it lies when p of it is at P and q at Q. */
export function through(p, P, q, Q) { const u = q[0] - p[0], v = q[1] - p[1], x = Q[0] - P[0], y = Q[1] - P[1], d = u * u + v * v || 1, a = (x * u + y * v) / d, b = (y * u - x * v) / d; return [a, b, P[0] - a * p[0] + b * p[1], P[1] - b * p[0] - a * p[1]]; }

/** Moves points that are closer than `d` to each other aside, until each is free. */
export function spread(l, d) {
  for (let t = 0, any = true; any && t < 60; t++) {
    any = false; const cells = new Map(), at = p => [Math.floor(p.x / d), Math.floor(p.y / d)];
    l.forEach((p, i) => { const k = at(p).join(); if (!cells.has(k)) cells.set(k, []); cells.get(k).push(i); });
    l.forEach((a, i) => {
      const [u, v] = at(a); for (const s of [-1, 0, 1]) for (const r of [-1, 0, 1]) for (const j of cells.get(`${u + s},${v + r}`) || []) {
        const b = l[j]; if (j <= i) continue; let x = b.x - a.x, y = b.y - a.y, n = Math.hypot(x, y); if (n > d * .97) continue;
        // Two on one spot go side by side, more of them around it.
        const gap = d - n; if (n < d * .01) { const w = (j - i - 1) * 2.4; [x, y, n] = [Math.cos(w), Math.sin(w), 1]; }
        any = true; x *= gap / n / 2; y *= gap / n / 2; a.x -= x; a.y -= y; b.x += x; b.y += y;
      }
    });
  }
  return l;
}

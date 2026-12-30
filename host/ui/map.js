// The map of a game with all its places, drawn on a canvas that outlives the page around it. The places come from the file that
// `places@1` names, the pictures one by one as they are seen; see `map@1` and `picture` in interface/names.md.
const TAU = Math.PI * 2;
/** Pixels: the longest side of the picture of a whole chart. */
const WHOLE = 3000;
/** Pixels: how large a mark is drawn, how far apart two are at least, and how close a click has to be. */
const MARK = 28, APART = 34, NEAR = 20;
/** Metres: streets belong to nobody, so the cover reaches that far over the edge of an area. The same in plugins/collect/src/ground.rs. */
const STREET = 32;

export function atlas({ tell, changed }) {
  const canvas = document.createElement('canvas'), g = canvas.getContext('2d');
  let all = null, file = '', plugin = '', now = null, names = {}, asked = '', skin = {}, shown = null, veil = null, dirty = false, chosen = null, first = true;
  /** The chart that is seen, the point in the middle, and pixels for a metre; of each chart where it was left. */
  let at = { chart: 0, x: 0, y: 0, k: 1 };
  const left = new Map(), images = new Map(), wants = new Set();

  const bits = t => Uint8Array.from(atob(t), c => c.charCodeAt(0)), has = (b, i) => !!(b[i >> 3] & 128 >> (i & 7));
  /** A picture of the plugin's, or null as long as it is not there. */
  function picture(name) {
    wants.add(name);
    const n = names[name]; if (!n) return null;
    let i = images.get(name);
    if (!i || i.of !== n) { i = Object.assign(new Image(), { of: n }); i.onload = redraw; i.src = 'shelf/' + n; }
    // The one used last stands last, so that the oldest go first.
    images.delete(name); images.set(name, i);
    if (images.size > 400) images.delete(images.keys().next().value);
    return i.complete && i.naturalWidth ? i : null;
  }
  function redraw() { if (!dirty) { dirty = true; requestAnimationFrame(draw); } }

  async function load(name) {
    const d = await (await fetch('shelf/' + name)).json();
    if (name !== file) return;
    const ids = l => new Map(l.map((e, i) => [e.id, i])), charts = ids(d.charts), kinds = ids(d.kinds), areas = ids(d.areas);
    const aerial = new Map(d.charts.filter(c => c.aerial).map(c => [c.id, c.picture]))
    // As `around` in data.rs of plugins/collect.
    const around = p => aerial.has(p.chart) ? `${aerial.get(p.chart)}#${(p.x - 40).toFixed(1)},${(p.y - 22.5).toFixed(1)},80,45,o` : ''
    const places = d.places.map((p, i) => ({ ...p, photo: p.photo || around(p), i, kind: kinds.get(p.kind), area: areas.get(p.area), on: [p.chart, ...p.or || []].map(c => charts.get(c)) }));
    for (const c of d.charts) c.of = c.area === undefined ? null : areas.get(c.area);
    const d2 = { ...d, places };
    d.charts.forEach((c, i) => { c.named = title(d2, i); });
    if (!all) { chosen = null; first = true; }
    all = d2; veil = null;
    redraw(); changed();
  }
  /** What a chart is called: its own name, its area and floor, or where most of its places are. */
  function title(d, i) {
    const c = d.charts[i], up = a => d.areas.find(b => b.id === a.in) || a;
    if (c.name) return c.name;
    if (c.of !== null) return d.areas[c.of].name.replace(/·/g, ' ') + (c.floor ? ' ' + c.floor : '');
    if (d.charts.length === 1 || d.charts.filter(o => o.of === null).length === 1) return '地面';
    const n = new Map(); for (const p of d.places) if (p.on[0] === i) { const a = up(d.areas[p.area]).name; n.set(a, (n.get(a) || 0) + 1); }
    const [most] = [...n].sort((a, b) => b[1] - a[1]), all = [...n.values()].reduce((a, b) => a + b, 0);
    return !most ? c.id : most[1] > all * .9 ? most[0] : '大世界';
  }

  const size = () => { const e = canvas.parentNode; return e ? [e.clientWidth, e.clientHeight] : [0, 0]; };
  /** The edges of some places, without the few that lie far from all others. */
  function around(places) {
    const edge = key => { const v = places.map(p => p[key]).sort((a, b) => a - b), n = v.length, cut = Math.floor(n * .01); return [v[cut], v[n - 1 - cut]]; };
    return [...edge('x'), ...edge('y')];
  }
  function see(chart, whole) {
    if (!all?.charts[chart]) return;
    left.set(at.chart, { ...at });
    if (!whole && left.has(chart)) at = { ...left.get(chart) };
    else { const on = all.places.filter(p => p.on[0] === chart); at.chart = chart; if (on.length) fit(around(on)); }
    veil = null; redraw();
  }
  function fit([x0, x1, y0, y1]) {
    const [w, h] = size();
    if (!w) { first = true; return; }
    first = false;
    Object.assign(at, { x: (x0 + x1) / 2, y: (y0 + y1) / 2, k: Math.min(20, w * .88 / Math.max(x1 - x0, 60), h * .84 / Math.max(y1 - y0, 60)) });
  }
  /** What the player wants to collect, on the chart where most of it lies. */
  function begin() {
    const on = all.places.filter(p => now.areas.has(all.areas[p.area].id)), of = on.length ? on : all.places; if (!of.length) return;
    const chart = most(of); at = { ...at, chart }; fit(around(of.filter(p => p.on[0] === chart))); setTimeout(changed);
  }
  const most = places => { const n = new Map(); for (const p of places) n.set(p.on[0], (n.get(p.on[0]) || 0) + 1); return [...n].sort((a, b) => b[1] - a[1])[0][0]; };
  /** To an area, on the chart where most of it lies. */
  function fly(id) {
    if (!all) return;
    const own = new Set(all.areas.flatMap((a, i) => a.id === id || a.in === id ? [i] : [])), of = all.places.filter(p => !id || own.has(p.area)); if (!of.length) return;
    const chart = most(of);
    if (chart !== at.chart) { left.set(at.chart, { ...at }); at = { ...at, chart }; veil = null; }
    fit(around(of.filter(p => p.on[0] === chart))); redraw(); changed();
  }

  // ---- drawing

  /** All that is not known, one pixel for a cell. */
  function covered() {
    if (!all || !now) return null;
    const v = now.ground, c = all.charts[at.chart];
    if (!v || !now.veil || v.chart !== c.id) return null;
    if (veil?.of === v.bits) return veil;
    const known = bits(v.bits), high = Math.floor(known.length * 8 / v.wide), e = Object.assign(document.createElement('canvas'), { width: v.wide, height: high }), t = e.getContext('2d');
    t.fillStyle = t.strokeStyle = '#000'; t.lineWidth = STREET * 2 / v.cell; t.lineJoin = 'round';
    for (const a of all.areas) if (a.shape) { t.beginPath(); for (const [x, y] of a.shape) t.lineTo((x - v.x) / v.cell, (y - v.y) / v.cell); t.closePath(); t.fill(); t.stroke(); }
    const px = t.getImageData(0, 0, v.wide, high), inside = new Uint8Array(v.wide * high), [r, gr, b] = skin.veil;
    for (let i = 0; i < inside.length; i++) { inside[i] = px.data[i * 4 + 3] > 127; px.data.set([r, gr, b, inside[i] && !has(known, i) ? 200 : 0], i * 4); }
    t.putImageData(px, 0, 0);
    // How much of each area is known.
    const share = new Map(); let sum = [0, 0];
    for (const [i, a] of all.areas.entries()) {
      if (!a.shape) continue;
      const m = Object.assign(document.createElement('canvas'), { width: v.wide, height: high }).getContext('2d'); m.beginPath(); for (const [x, y] of a.shape) m.lineTo((x - v.x) / v.cell, (y - v.y) / v.cell); m.fill();
      const d = m.getImageData(0, 0, v.wide, high).data; let n = 0, k = 0; for (let j = 0; j < inside.length; j++) if (d[j * 4 + 3] > 127) { n++; k += has(known, j); }
      share.set(i, k / n); sum = [sum[0] + k, sum[1] + n];
    }
    return veil = { of: v.bits, e, x: v.x, y: v.y, w: v.wide * v.cell, h: high * v.cell, share, sum: sum[0] / sum[1] };
  }
  /** All of a chart, small, on one canvas: the coarsest pictures are hundreds, and each of them would be kept unpacked. */
  function overview(chart, level) {
    let o = overviews.get(chart);
    if (o?.of !== level) {
      const l = level.tiles, x0 = Math.min(...l.map(t => t[1])), y0 = Math.min(...l.map(t => t[2])), w = Math.max(...l.map(t => t[1] + t[3])) - x0, h = Math.max(...l.map(t => t[2] + t[4])) - y0, k = Math.min(1 / level.per, WHOLE / Math.max(w, h));
      const e = Object.assign(document.createElement('canvas'), { width: Math.ceil(w * k), height: Math.ceil(h * k) });
      overviews.set(chart, o = { of: level, e, x: x0, y: y0, w, h, k, rest: [...l], ground: '', dodge: 0 });
    }
    if (o.rest.length) {
      const t = o.e.getContext('2d'); t.imageSmoothingQuality = 'high';
      o.rest = o.rest.filter(([name, x, y, w, h], i) => {
        const p = i < 300 && picture(name); if (!p) return true;
        const l = Math.floor((x - o.x) * o.k), u = Math.floor((y - o.y) * o.k);
        t.drawImage(p, l, u, Math.ceil((x + w - o.x) * o.k) - l, Math.ceil((y + h - o.y) * o.k) - u); images.delete(name); wants.delete(name); return false;
      });
      if (o.rest.length < level.tiles.length) redraw_soon();
      // What the pictures have where nothing is drawn goes on around them, if it is one colour at all their outer corners.
      if (!o.rest.length) {
        const L = level.tiles, corner = f => L.reduce((a, b) => f(b) < f(a) ? b : a), at = (T, right, down) => t.getImageData(...[T[1] + (right ? T[3] : 0) - o.x, T[2] + (down ? T[4] : 0) - o.y].map((v, i) => Math.round(v * o.k) + ((i ? down : right) ? -3 : 2)), 1, 1).data;
        const all = [at(corner(T => T[1] + T[2]), 0, 0), at(corner(T => T[2] - T[1] - T[3]), 1, 0), at(corner(T => T[1] - T[2] - T[4]), 0, 1), at(corner(T => -T[1] - T[3] - T[2] - T[4]), 1, 1)], c = all[0];
        if (all.every(d => d[3] > 250 && [0, 1, 2].every(i => Math.abs(d[i] - c[i]) < 10))) o.ground = `rgb(${c[0]},${c[1]},${c[2]})`;
        // Some games draw their map almost black.
        const px = t.getImageData(0, 0, o.e.width, o.e.height).data, n = new Uint32Array(256); let count = 0;
        for (let i = 0; i < px.length; i += 28) if (px[i + 3] > 250) { n[Math.max(px[i], px[i + 1], px[i + 2])]++; count++; }
        let top = 255; for (let above = 0; top > 1 && (above += n[top]) < count * .02; top--);
        o.dodge = top < 90 ? Math.round(255 * (1 - Math.max(1 / 3, top / 150))) : 0;
      }
    }
    return o;
  }
  let soon = 0; const redraw_soon = () => { clearTimeout(soon); soon = setTimeout(redraw, 60); };
  function tiles(chart, X, Y, w, h) {
    const plan = picture_plan(chart); if (!plan) return;
    const fine = Math.min(devicePixelRatio || 1, 2), upto = plan.levels.findIndex(l => l.per * at.k * fine <= 1.5), last = upto < 0 ? plan.levels.length - 1 : upto;
    if (!plan.levels[0]?.tiles.length) return;
    const whole = plan.levels[0].tiles[0].length < 4;
    if (whole) {
      // One picture of all: the coarser one until the finer is there.
      const [p, l] = [last, 0].map(i => [picture(plan.levels[i].tiles[0][0]), plan.levels[i]]).find(e => e[0]) || [];
      if (p) { const [, x, y] = l.tiles[0]; g.drawImage(p, X(x), Y(y), p.naturalWidth * l.per * at.k, p.naturalHeight * l.per * at.k); }
      return;
    }
    const o = overview(chart, plan.levels[0]);
    if (o.dodge && !o.ground) o.ground = '#000';
    if (o.ground) { g.fillStyle = o.ground; g.fillRect(0, 0, w, h); }
    // Tiles may go on after the map has ended.
    g.save();
    if (plan.within) { const [x, y, w, h] = plan.within; g.beginPath(); g.rect(X(x), Y(y), w * at.k, h * at.k); g.clip(); }
    g.drawImage(o.e, X(o.x), Y(o.y), o.w * at.k, o.h * at.k);
    for (let i = at.k * fine > o.k ? 0 : last + 1; i <= last; i++) {
      const seen = plan.levels[i].tiles.filter(([, x, y, tw, th]) => X(x) < w && X(x + tw) > 0 && Y(y) < h && Y(y + th) > 0);
      if (seen.length > 160) continue;
      for (const [name, x, y, tw, th] of seen) { const p = picture(name); if (p) { const l = Math.floor(X(x)), t = Math.floor(Y(y)); g.drawImage(p, l, t, Math.ceil(X(x + tw)) - l, Math.ceil(Y(y + th)) - t); } }
    }
    g.restore();
    if (o.dodge) { g.globalCompositeOperation = 'color-dodge'; g.fillStyle = `rgb(${o.dodge},${o.dodge},${o.dodge})`; g.fillRect(0, 0, w, h); g.globalCompositeOperation = 'source-over'; }
  }
  const plans = new Map(), overviews = new Map(), words = new Map();
  /** What stands in the file of a place's `told`; '' as long as it is not here. */
  function word(name) {
    if (!name) return '';
    const n = names[name], had = words.get(name);
    if (n && (!had || had.of !== n)) {
      words.set(name, { of: n, text: '' });
      fetch('shelf/' + n).then(r => r.json()).then(v => { const t = all.told.split('/').slice(1).reduce((v, k) => v && v[k], v); words.set(name, { of: n, text: typeof t === 'string' ? t.trim() : '' }); changed(); }, () => {});
    }
    return had ? had.text : '';
  }
  function picture_plan(chart) {
    const name = all.charts[chart].picture; if (!name) return null;
    wants.add(name);
    const n = names[name], had = plans.get(name); if (!n || had?.of === n) return had?.plan || null;
    plans.set(name, { of: n, plan: had?.plan || null }); fetch('shelf/' + n).then(r => r.json()).then(plan => { plans.set(name, { of: n, plan }); redraw(); }, () => {});
    return had?.plan || null;
  }
  function draw() {
    dirty = false; wants.clear();
    const [w, h] = size(); if (!w || !all || !now) return;
    if (first) begin();
    const fine = Math.min(devicePixelRatio || 1, 2) * (Number(getComputedStyle(document.getElementById('win')).zoom) || 1);
    if (canvas.width !== Math.round(w * fine) || canvas.height !== Math.round(h * fine)) { canvas.width = Math.round(w * fine); canvas.height = Math.round(h * fine); }
    g.setTransform(fine, 0, 0, fine, 0, 0); g.clearRect(0, 0, w, h);
    const X = x => (x - at.x) * at.k + w / 2, Y = y => (y - at.y) * at.k + h / 2;
    g.imageSmoothingQuality = 'high';
    tiles(at.chart, X, Y, w, h);
    const fog = covered();
    if (fog) g.drawImage(fog.e, X(fog.x), Y(fog.y), fog.w * at.k, fog.h * at.k);
    marks(X, Y, w, h);
    names_of_areas(X, Y, w, h, fog);
    if (all.places[chosen]?.photo) picture(all.places[chosen].photo);
    if (all.places[chosen]?.told) wants.add(all.places[chosen].told);
    const list = [...wants].sort(), text = plugin + list.join('\n');
    if (text !== asked) { asked = text; tell({ do: 'pictures', plugin, files: list }); }
  }
  function marks(X, Y, w, h) {
    const got = now.bits, taken = new Set(), seen = []; shown = [];
    let mark = MARK;
    const put = p => {
      const x = X(p.x), y = Y(p.y); shown.push([p, x, y]);
      const on = p.i === chosen, r = mark / 2 + (on ? 5 : 0), icon = picture(all.kinds[p.kind].image);
      g.globalAlpha = has(got, p.i) ? .5 : 1;
      g.beginPath(); g.arc(x, y, r, 0, TAU); g.fillStyle = skin.disc; g.fill(); g.lineWidth = on ? 3 : 1.5; g.strokeStyle = on ? skin.accent : '#ffffffd0'; g.stroke();
      if (icon) { const s = r * 1.5, k = Math.min(s / icon.naturalWidth, s / icon.naturalHeight); g.drawImage(icon, x - icon.naturalWidth * k / 2, y - icon.naturalHeight * k / 2, icon.naturalWidth * k, icon.naturalHeight * k); }
      else { g.beginPath(); g.arc(x, y, r * .35, 0, TAU); g.fillStyle = skin.accent; g.fill(); }
      g.globalAlpha = 1;
    };
    // The cells belong to the ground, so that marks do not jump while it is moved.
    const cell = APART / 2 ** (Math.round(Math.log2(at.k) * 2) / 2);
    for (const p of all.places) {
      if (!p.on.includes(at.chart) || p.i === chosen || has(got, p.i) || !now.kinds.has(all.kinds[p.kind].id) || !now.areas.has(all.areas[p.area].id)) continue;
      const x = X(p.x), y = Y(p.y); if (x < -MARK || y < -MARK || x > w + MARK || y > h + MARK) continue;
      const c = Math.floor(p.x / cell) + ':' + Math.floor(p.y / cell); if (taken.has(c)) continue;
      taken.add(c); seen.push(p);
    }
    // Many together are drawn smaller, or nothing of the map is seen.
    mark = seen.length > 140 ? MARK * .78 : MARK;
    seen.forEach(put);
    const p = all.places[chosen]; if (p?.on.includes(at.chart)) put(p);
  }
  function names_of_areas(X, Y, w, h, fog) {
    const of = middle(); if (of.length < 2) return;
    g.textAlign = 'center'; g.textBaseline = 'middle'; g.lineJoin = 'round';
    const taken = [];
    for (const [i, x, y, wide] of of) {
      const px = X(x), py = Y(y); if (px < 0 || py < 0 || px > w || py > h || wide * at.k < 60 || wide * at.k > Math.max(w, h) * .55) continue;
      if (taken.some(t => Math.abs(t[0] - px) < 90 && Math.abs(t[1] - py) < 34)) continue;
      taken.push([px, py]);
      const share = fog?.share.get(i), lines = [[all.areas[i].name, '700 14px', 0], ...share === undefined ? [] : [[Math.floor(share * 100) + '%', '600 12px', 18]]];
      for (const [t, font, down] of lines) { g.font = font + ' "Microsoft YaHei UI",sans-serif'; g.lineWidth = 4; g.strokeStyle = '#000000b0'; g.strokeText(t, px, py + down); g.fillStyle = '#fff'; g.fillText(t, px, py + down); }
    }
  }
  /** Where the name of each area on this chart stands, and how wide it is. */
  function middle() {
    const c = all.charts[at.chart]; if (c.middle) return c.middle;
    const by = new Map(); for (const p of all.places) if (p.on[0] === at.chart) { if (!by.has(p.area)) by.set(p.area, []); by.get(p.area).push(p); }
    return c.middle = [...by].filter(([, l]) => l.length > 2).map(([i, l]) => { const s = all.areas[i].shape, [x0, x1, y0, y1] = around(s ? s.map(([x, y]) => ({ x, y })) : l), m = key => l.map(p => p[key]).sort((a, b) => a - b)[l.length >> 1]; return [i, s ? (x0 + x1) / 2 : m('x'), s ? (y0 + y1) / 2 : m('y'), Math.max(x1 - x0, y1 - y0)]; }).sort((a, b) => b[3] - a[3]);
  }

  // ---- the player's hand

  const hands = new Map(); let moved = 0;
  const spot = e => { const r = canvas.getBoundingClientRect(), k = r.width / (canvas.clientWidth || 1) || 1; return [(e.clientX - r.left) / k, (e.clientY - r.top) / k]; };
  function zoom(by, [x, y]) {
    const [w, h] = size(), wx = at.x + (x - w / 2) / at.k, wy = at.y + (y - h / 2) / at.k;
    at.k = Math.min(40, Math.max(.004, at.k * by)); at.x = wx - (x - w / 2) / at.k; at.y = wy - (y - h / 2) / at.k; redraw();
  }
  canvas.addEventListener('wheel', e => { e.preventDefault(); zoom(Math.exp(-Math.max(-120, Math.min(120, e.deltaY)) * .0022), spot(e)); }, { passive: false });
  canvas.addEventListener('pointerdown', e => { canvas.setPointerCapture(e.pointerId); if (!hands.size) moved = 0; hands.set(e.pointerId, spot(e)); });
  canvas.addEventListener('pointermove', e => {
    const old = hands.get(e.pointerId); if (!old) { if (e.pointerType === 'mouse') canvas.style.cursor = under(spot(e)) ? 'pointer' : 'grab'; return; }
    const to = spot(e), other = [...hands].find(([id]) => id !== e.pointerId)?.[1];
    moved += Math.hypot(to[0] - old[0], to[1] - old[1]);
    hands.set(e.pointerId, to);
    const half = other ? 2 : 1; at.x -= (to[0] - old[0]) / at.k / half; at.y -= (to[1] - old[1]) / at.k / half;
    if (other) { const d = p => Math.hypot(p[0] - other[0], p[1] - other[1]) || 1; zoom(d(to) / d(old), [(to[0] + other[0]) / 2, (to[1] + other[1]) / 2]); }
    redraw();
  });
  const up = e => { const own = hands.delete(e.pointerId); if (own && e.type === 'pointerup' && !hands.size && moved < 6) choose(under(spot(e))?.i ?? null); };
  canvas.addEventListener('pointerup', up); canvas.addEventListener('pointercancel', up);
  const under = ([x, y]) => (shown || []).map(([p, a, b]) => [p, Math.hypot(a - x, b - y)]).filter(e => e[1] < NEAR).sort((a, b) => a[1] - b[1])[0]?.[0];
  function choose(i) { if (i === chosen) return; chosen = i; redraw(); changed(); }

  return {
    /** What the host knows now. `p`: the plugin; `pictures`: the names of those asked for. */
    take(p, pictures, colors) {
      const c = p.choice, m = p.map;
      if (plugin !== p.id || file !== m.file) { if (plugin !== p.id) { all = null; first = true; left.clear(); } plugin = p.id; file = m.file; asked = ''; load(file).catch(e => tell({ do: 'fault', text: 'map: ' + e })); }
      now = { ...m, bits: bits(m.got), kinds: new Set(c.groups.flatMap(g => g.kinds.filter(k => k.on).map(k => k.id))), areas: new Set(c.areas.filter(a => a.on).map(a => a.id)) };
      names = pictures || {}; skin = colors; redraw();
    },
    /** Into this part of the page, after it was made anew. */
    into(e) { if (canvas.parentNode !== e) e.prepend(canvas); redraw(); },
    forget() { all = null; file = plugin = asked = ''; chosen = null; first = true; left.clear(); plans.clear(); words.clear(); overviews.clear(); images.clear(); },
    see: i => { chosen = null; see(+i); changed(); }, fly, choose, zoom: by => { const [w, h] = size(); zoom(by, [w / 2, h / 2]); }, redraw,
    charts: () => all?.charts.map((c, i) => [i, c.named]) || [], chart: () => at.chart,
    /** The place that is chosen: its own lines, its kind and area, whether it is collected, and its photo if that is here. */
    chosen() {
      const p = all?.places[chosen]; if (!p) return null;
      return { ...p, kind: all.kinds[p.kind], area: all.areas[p.area], got: has(now.bits, p.i), photo: p.photo && names[p.photo], told: word(p.told), floor: all.charts[p.on[0]].floor };
    },
    known: () => covered()?.sum,
    mark(i, got) { now.bits[i >> 3] = got ? now.bits[i >> 3] | 128 >> (i & 7) : now.bits[i >> 3] & ~(128 >> (i & 7)); redraw(); },
  };
}

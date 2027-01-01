// What players have put down, the newest first: it was seen by all at once, and here one press takes it away again. Everything here was
// written by strangers, so it is only ever set as text.
import { SIGNS } from './signs.js'
const $ = id => document.getElementById(id), door = $('door'), none = $('none')
const GAMES = { silver: '白银之城', genshin: '原神', endfield: '终末地', wuwa: '鸣潮', nikki: '无限暖暖', starrail: '星穹铁道', nte: '异环', promilia: '蓝色星原', yysls: '燕云十六声' }
const read = async path => { const r = await ask(path); return r?.ok ? r.json() : {} }
const ask = (path, body) => fetch('/look/' + path, body ? { method: 'POST', headers: { 'X-Look': '1', 'Content-Type': 'application/json' }, body: JSON.stringify(body) } : {}).catch(() => null)
const make = (tag, text, name) => { const e = document.createElement(tag); if (text) e.textContent = text; if (name) e.className = name; return e }
const press = (text, name, does) => { const b = make('button', text, name); b.onclick = async () => { b.disabled = true; await does(); b.disabled = false }; return b }
const image = src => { const i = make('img'); i.src = src; i.alt = ''; i.loading = 'lazy'; return i }

/** One thing. What was taken away stays in its place, dark, so that it can be brought back. */
function card(o, hidden, edition) {
  const c = make('article', '', `one ${o.what}`), s = o.kind?.startsWith('sign.') && SIGNS[o.kind.slice(5)]
  c.dataset.player = o.player
  // One that has changed since he saw it is refused, and then all is read anew.
  const say = async (to, dark) => {
    const r = await ask('do', { id: o.id, do: to, mark: o.mark }); if (!r?.ok || to === 'back') return load()
    // With one press all of his goes, and the way back is on this one.
    if (to === 'all') for (const b of document.querySelectorAll(`article[data-player="${o.player}"]`)) b.classList.add('gone')
    c.classList.toggle('gone', dark); c.classList.add('done')
  }
  for (const n of (o.photo || '').split(' ').filter(Boolean)) c.append(image(`/look/picture/${n}`))
  for (const p of o.pictures || []) c.append(image(`/look/picture/${p}`))
  const line = make('p')
  if (s) { const v = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), p = document.createElementNS('http://www.w3.org/2000/svg', 'path'); v.setAttribute('viewBox', '0 0 24 24'); p.setAttribute('d', s.d); v.append(p); line.append(v) }
  line.append(o.words || (o.what === 'route' ? '一条路线' : s ? '' : o.kind || '')); if (line.childNodes.length && (s || line.textContent)) c.append(line)
  const said = make('div', (o.said || []).join('\n')); if (said.textContent || o.rest) c.append(said)
  const what = { route: '路线', map: '地图' }[o.what]
  c.append(make('small', [what && o.number ? `${what} ${o.number} 处` : '', GAMES[o.game] || o.game, o.by, o.of && `回「${o.of}」`, o.up ? `${o.up} 人说有用` : '', o.down ? `${o.down} 人说没用` : '', o.led ? `帮到 ${o.led} 人` : '', o.reports ? `${o.reports} 人举报` : ''].filter(Boolean).join(' · ')))
  const foot = make('footer')
  // Of a large map only the beginning is here.
  if (o.rest) { const all = press('全部内容', 'all', async () => { const m = await read(`map/${o.id}`); if (!m.said) return; said.textContent = m.said.join('\n'); for (const i of c.querySelectorAll('img')) i.remove(); c.prepend(...m.pictures.map(p => image(`/look/picture/${p}`))); all.hidden = true }); foot.append(all) }
  if (edition) foot.append(press('不收进来', '', () => say('barred', true)))
  else {
    if (hidden) foot.append(press(o.state === 'lit' ? '留着' : '放回去', '', () => say('stay', false)))
    foot.append(press('删除', '', () => say('go', true)), press('删掉这个人的全部', 'all', () => confirm(`${o.by || '这个人'}放的全部删掉，以后也不能再放？`) && say('all', true)))
    const who = press('这个人', 'all', async () => { const p = await read(`people/${o.player}`); if (p.player) { c.after(person(p)); who.hidden = true } })
    foot.append(who)
    // Harm is done by both.
    const harm = [o.reports && '谁举报的', o.down && '谁说没用'].filter(Boolean).join('、')
    if (harm) { const by = press(harm, 'all', async () => { const { people = [] } = await read(`reports/${o.id}`); if (people.length) { c.after(...people.map(person)); by.hidden = true } }); foot.append(by) }
  }
  foot.append(press('撤回', 'back', () => say('back')))
  c.append(foot); return c
}
/** How much one player has sent in 30 days, and what became of it. */
const called = p => p.by || '没有名字', much = p => [`30 天发过 ${p.sent} 条`, p.reported ? `${p.reported} 条被举报` : '', p.away ? `${p.away} 条被删` : '', p.shut === 1 ? '已封' : ''].filter(Boolean).join(' · ')
/** One player. Who else came from his network, and what he has put down, is read when it is wanted. */
function person(p) {
  const c = make('article', '', 'one person'), foot = make('footer')
  const to = (text, body) => press(text, '', async () => { await ask('do', { player: p.player, ...body }); await load() })
  c.append(make('p', called(p)), make('small', [p.report && '举报了', p.down && '说没用', much(p)].filter(Boolean).join(' · ')))
  if (p.until) c.append(make('small', `网络封到 ${new Date(p.until * 1000).toLocaleString('zh-CN', { month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric' })}`))
  if (p.shut === 2) foot.append(to('全部放出来', { shut: false }))
  foot.append(p.shut === 1 ? to('解封', { shut: false }) : to('封这个人', { shut: true }))
  if (p.until) foot.append(to('网络解封', { net: false })); else if (p.again) foot.append(to('封这个网络 7 天', { net: true }))
  const all = press('展开', '', async () => {
    const v = await read(`people/${p.player}`); if (!v.all) return
    if (v.others.length) foot.before(make('small', '同一个网络的其他人'), make('div', v.others.map(o => `${called(o)} · ${much(o)}`).join('\n')))
    c.after(...v.all.map(o => card(o, o.state !== 'lit'))); all.hidden = true
  })
  foot.append(all); c.append(foot); return c
}
/** What a few have agreed on: it holds for all until he says no. They may all be one person, and how new and how busy they are tells it. */
function changed(o, people) {
  const c = make('article', '', 'one change')
  c.append(make('p', o.what === 'gone' ? '不在了' : o.what === 'kind' ? `改成 ${o.to}` : `挪到 ${Math.round(o.to.x)}, ${Math.round(o.to.y)}`), make('small', `${GAMES[o.game] || o.game} · ${o.place}`))
  const foot = make('footer'); foot.append(press('改回去', '', async () => { if ((await ask('do', { game: o.game, place: o.place, what: o.what }))?.ok) c.classList.add('gone', 'done'); else await load() }))
  const by = press('谁改的', 'all', async () => { c.after(...o.who.map(id => person(people[id]))); by.hidden = true }); foot.append(by); c.append(foot); return c
}
/** Moments in which players were lost: how many of each game there are, and some of them. A touch takes one away. */
function moment(o) {
  const b = make('button', '', 'moment'); b.title = '删除'
  for (let k = 0; k < o.pictures; k++) b.append(image(`/look/lost/${o.id}/${k}.jpg`))
  b.append(make('small', GAMES[o.game] || o.game)); b.onclick = async () => { if ((await ask('do', { lost: o.id }))?.ok) b.remove() }; return b
}
function part(name, all, end) {
  if (!all.length) return []
  const s = make('section'), wall = make('div', '', 'wall'); wall.append(...all); s.append(make('h2', name), wall); if (end) s.append(end(wall)); return [s]
}
/** A game that is off: nobody sees anything of others in it, and nothing more comes in. */
function games(names, off) {
  $('games').replaceChildren(...names.map(g => {
    const name = GAMES[g] || g, out = off.includes(g)
    // Its name alone looks as if it only showed that game.
    const b = press(out ? `重新打开${name}` : name, '', async () => { if (!out && !confirm(`停掉${name}的联网？玩家互相看不到标记、路线和地图，也不能再分享。`)) return; await ask('do', { game: g, on: out }); await load() })
    b.setAttribute('aria-pressed', !out); return b
  }))
}
async function load() {
  const r = await ask('all')
  door.hidden = r?.status !== 401; none.hidden = true
  if (!r?.ok) { $('all').replaceChildren(); $('games').replaceChildren(); if (!door.hidden) return $('word').focus(); none.textContent = '连不上，刷新再试'; none.hidden = false; return }
  const v = await r.json(), [rest, lost, people] = await Promise.all(['rest', 'lost', 'people'].map(read))
  const older = (path, key, more, draw) => wall => { const b = press('更早的', 'more', async () => { const n = await read(`${path}/${more}`); if (!n[key]) return; wall.append(...n[key].map(draw)); more = n.more; b.hidden = !more }); b.hidden = !more; return b }
  const them = (name, which) => { const l = people[which] || { people: [] }; return part(name, l.people.map(person), older(`people/${which}`, 'people', l.more, person)) }
  const n = Object.entries(lost.games || {})
  $('all').replaceChildren(...them('好几条被举报，其余的也先收起来了', 'waits'), ...part('被举报、已经藏起来的', v.hidden.map(o => card(o, true))),
    ...part('有人举报，但觉得有用的人更多', v.useful.map(o => card(o, true))), ...part('新放的', v.all.map(o => card(o)), older('all', 'all', v.more, o => card(o))), ...part('大家改了地图的', (rest.changed || []).map(o => changed(o, rest.people))),
    ...them('封了的人和网络', 'shut'), ...them('被举报过、删过的人', 'bad'), ...part('今天收进离线地图的', (rest.edition || []).map(o => card(o, false, true))), ...part(`丢位置的例子：${n.map(([g, k]) => `${GAMES[g] || g} ${k}`).join('，')}，${lost.mb} MB`, (lost.all || []).map(moment)))
  games(v.games, v.off); none.textContent = '还没有人放东西'; none.hidden = $('all').children.length > 0
}
door.onsubmit = async e => {
  e.preventDefault()
  const r = await ask('in', { password: $('word').value })
  $('word').value = ''; door.classList.toggle('no', !r?.ok)
  if (r?.status === 429) $('word').placeholder = '错太多次，过一小时'
  if (r?.ok) load()
}
load()

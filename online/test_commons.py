"""What commons.py promises. py -3 online/test_commons.py; nothing leaves this PC."""
import base64, gzip, hashlib, hmac, http.client, io, json, math, os, pathlib, random, re, shutil, struct, subprocess, sys, tarfile, tempfile, threading, time, unittest
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import commons as C
from test_walked import walk, DOOR

SIGNS = open(os.path.join(HERE, '../host/ui/signs.js'), encoding='utf-8').read()
NUMBERS = json.load(open(os.path.join(HERE, 'numbers.json')))
READY, READY2, OWN = '留意这里', '小心脚下', '这面墙后面有个箱子'
PLACE = {'game': 'silver', 'place': 'p1', 'chart': 'g', 'grid': 1, 'x': 5, 'y': 6}
def me(n): return f'{n:064x}'
def tag(n): return f'{n:016x}'
def net(n): return f'{n:032x}'

def jpeg(n=1, wide=640, high=360, more=b'', end=b''):
    """What a picture looks like to somebody who does not draw it."""
    part = lambda k, b: b'\xff' + bytes([k]) + struct.pack('>H', len(b) + 2) + b
    return b'\xff\xd8' + part(0xe0, b'JFIF\0\1\1\0\0\1\0\1\0\0') + more + part(0xdb, bytes(65)) + part(0xc0, struct.pack('>BHHB', 8, high, wide, 3) + bytes(9)) + part(0xc4, bytes(20)) + part(0xda, bytes(10)) + hashlib.sha256(bytes([n % 256, n // 256])).digest().replace(b'\xff', b'') + b'\xff\0\xff\xd0' + end + b'\xff\xd9'
def webp(wide=640, high=360, flags=0x10, more=b'', inner=None):
    """The same for one that lies on the ground, with nothing in its corners."""
    part = lambda k, b: k + struct.pack('<I', len(b)) + b + bytes(len(b) % 2)
    b = b'WEBP' + part(b'VP8X', bytes([flags, 0, 0, 0]) + (wide - 1).to_bytes(3, 'little') + (high - 1).to_bytes(3, 'little')) + part(b'ALPH', bytes(9)) + more + part(b'VP8 ', b'\0\0\0\x9d\1\x2a' + struct.pack('<HH', *(inner or (wide, high))) + bytes(30))
    return b'RIFF' + struct.pack('<I', len(b)) + b
def b64(b): return base64.b64encode(b).decode()

def told(n, id, line=DOOR, place='p1', what='took', led='', seed=0, **o):
    """What a PC sends of one way: nobody learns from it who walked."""
    secret = f'secret {n}'.encode()
    l = walk(line, noise=.4, seed=seed or id) if line else []
    return {'id': tag(id), 'game': 'silver', 'what': what, 'chart': 'g', 'grid': 1, 'plugin': 'test', 'place': place, 'led': led, 'voice': hmac.new(secret, ('silver|' + str(place)).encode(), hashlib.sha256).hexdigest()[:32], 'gone': C.sha(word(n, id)),
            'map': '1', 'acts': ['run'], 'floors': [''], 'spots': [[p[0], round(p[1], 1), round(p[2], 1)] for p in l]} | o
def word(n, id): return hmac.new(f'secret {n}'.encode(), tag(id).encode(), hashlib.sha256).hexdigest()


class Base(unittest.TestCase):
    more = {}
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix='commons-')
        self.t = 1_800_000_000
        self.numbers = json.loads(json.dumps(NUMBERS)) | {'spare_mb': 100} | self.more
        self.open()
    def open(self): self.c = C.Commons(os.path.join(self.dir, 'kept'), os.path.join(self.dir, 'public'), self.numbers, C.signs(SIGNS), lambda: self.t, key=b'k' * 40)
    def tearDown(self): self.c.db.close(); shutil.rmtree(self.dir)
    def many(self, n, *o, who=None, key=True):
        """Each of them has registered, unless the test says otherwise."""
        if key is True:
            key, p = C.sha(f'key {n}'), C.player(me(n))
            self.c.db.execute("INSERT OR IGNORE INTO accounts VALUES(?,'','','','','',0)", (p,)); self.c.db.execute('INSERT OR IGNORE INTO keys VALUES(?,?,0)', (C.sha(key), p))
        # As over the network: what is sent belongs to the service, which takes it apart.
        return self.c.orders(who or net(n), who or net(n), json.loads(json.dumps({'me': me(n), 'key': key, 'do': o})))['did']
    def do(self, n, do, who=None, **o): return self.many(n, {'do': do, **o}, who=who)[0]
    def mark(self, n, id, words=READY, who=None, **o): return self.do(n, 'mark', who, **({'id': tag(id), 'game': 'silver', 'chart': 'g', 'grid': 1, 'x': 100 * id, 'y': 0, 'kind': 'sign.eye', 'words': words} | o))
    def walk(self, n, id, *a, who=None, **o): return self.c.walked(who or net(n), who or net(n), {'walks': [told(n, id, *a, **o)]})['did'][0]
    def back(self, n, id): return self.c.walked(net(n), net(n), {'back': [{'id': tag(id), 'word': word(n, id)}]})['back'][0]
    def days(self, d): self.t += int(d * C.DAY)
    def at(self, *p): return pathlib.Path(self.dir, 'public', *p)
    def list(self): return json.loads(self.at('list.json').read_bytes().split(b'\n', 1)[1])
    def files(self, game='silver'):
        """As a program reads them; every name has to be there and to fit what is in it."""
        self.c.sweep(); self.c.build()
        def read(n): b = self.at(game, n).read_bytes(); self.assertEqual(n.split('.')[0], C.sha(b)[:32]); return json.loads(b) if n.endswith('.json') else b
        i = read(self.list()['games'][game])
        for k in ('marks', 'says', 'ground'): i[k + '_in'], i[k] = i[k], [l for b in i[k] for l in read(b['file'])]
        for k in ('routes', 'maps', 'changed'): i[k] = read(i[k]) if k in i else []
        for o in i['marks'] + i['says'] + i['routes'] + i['maps']:
            for s in [o] + o.get('says', []):
                if 'photo' in s: read(s['photo'])
        i['read'] = read
        return i
    def marks(self): return {int(l['id'], 16): l for l in self.files()['marks']}
    def on(self, p='p1'): return next((g for g in self.files()['says'] if g['place'] == p), {})
    def photos(self): return os.listdir(os.path.join(self.dir, 'kept/photos'))
    def place(self, p='p1'): return next((g for g in self.files()['ground'] if g['place'] == p), {})
    def ways(self, p='p1'): return {w['id']: w for w in self.place(p).get('ways', [])}
    def his(self, n, id): return next((t for t in self.do(n, 'mine')['mine'] if t['id'] == tag(id)), {})
    def look(self, id, do): self.c.decide(tag(id), do, self.c.mark(self.c.thing(tag(id))))
    def person(self, n): return self.c.cards([C.player(me(n))])[0]
    def people(self, which):
        """All that the owner gets when he presses 更早的 to the end."""
        v = self.c.people(which); l = v['people']
        while v['more']: at, id = v['more'].split('-'); v = self.c.people(which, (int(at), id)); l += v['people']
        return l
    def old(self, *n):
        for i in n: self.c.db.execute('INSERT OR IGNORE INTO players(id,since) VALUES(?,?)', (C.player(me(i)), self.t - 5 * C.DAY))


class Town(Base):
    # ---- marks

    def test_a_mark_is_seen_at_once_whatever_it_says(self):
        self.assertEqual(self.mark(1, 1), {'ok': 1, 'state': 'lit'}); self.assertEqual(self.mark(1, 2, OWN)['state'], 'lit'); self.assertEqual(self.mark(1, 3, '', kind='chest', z=4)['state'], 'lit')
        l = self.marks(); self.assertEqual(set(l), {1, 2, 3}); self.assertEqual((l[2]['words'], l[3]['kind'], l[3]['z']), (OWN, 'chest', 4))
        for bad in ('sign.bomb', '', None, 'x' * 81): self.assertEqual(self.mark(1, 4, kind=bad)['ok'], 0, bad)
        all = b''.join(f.read_bytes() for f in self.at().rglob('*') if f.is_file()).decode('utf-8', 'replace')
        for t in (me(1), C.player(me(1)), str(self.t), str(self.t // C.DAY)): self.assertNotIn(t, all)

    def test_nobody_is_reached_by_what_is_written(self):
        for w in ('加我微信', '看 www.abc.com', 'https://x.y', 'abc.com 有图', 'QQ 群 5', '１３８ ００１３ ８０００', '一三八零零一三八', '138-0013-8000', '扣扣找我', 'a@b.cc', 'V 信', '来 discord 说'):
            self.assertEqual(self.mark(1, 1, w)['why'], 'contact', w); self.assertEqual(self.do(hash(w) % 10 ** 6 + 10, 'name', name=w[:20])['why'], 'contact', w)
        for w in ('密码 204817，从左边进', '要 3 个人，等 15 秒', '第 2 层，三号门，一共五个', '电梯在 B1.5 层', '1000 块换一个', '箱子在瀑布后面.跳下去'): self.assertEqual(self.mark(1, 1, w)['ok'], 1, w)
        self.mark(1, 1); self.assertEqual(self.do(2, 'say', id=tag(2), of=tag(1), words='加群 123')['why'], 'contact')
        self.assertEqual(self.do(1, 'map', id=tag(3), game='silver', map=self.a_map(kinds={'m/k': {'name': '看 abc.com'}}))['why'], 'contact')

    def test_its_picture_is_there_at_once_and_goes_with_it(self):
        self.mark(1, 1, photo=b64(jpeg())); n = self.marks()[1]['photo']; self.assertEqual(self.files()['read'](n), jpeg())
        self.mark(1, 1, READY2, photo=True); self.assertEqual(self.marks()[1]['photo'], n); self.mark(1, 1, READY2, photo=b64(jpeg(2))); self.assertNotEqual(self.marks()[1]['photo'], n); self.assertFalse(self.at('silver', n).exists())
        # Words with a picture under somebody else's mark, and on a place of the map.
        self.do(2, 'say', id=tag(5), of=tag(1), photo=b64(jpeg(3))); self.do(2, 'say', id=tag(6), **PLACE, words='在下面', photo=b64(jpeg(4)))
        self.assertEqual(self.files()['read'](self.marks()[1]['says'][0]['photo']), jpeg(3)); self.assertEqual(self.files()['read'](self.on()['says'][0]['photo']), jpeg(4))
        self.do(1, 'out', id=tag(1)); self.do(2, 'out', id=tag(6)); self.files(); self.assertEqual([list(self.at('silver').glob('*.jpg')), self.photos(), self.c.told('photos', 0)], [[], [], 0], 'taken back it is nowhere')

    def test_words_have_three_pictures_at_most_and_all_go_with_them(self):
        self.mark(1, 1)
        self.assertEqual(self.do(2, 'say', id=tag(5), of=tag(1), words='看这三张', photo=b64(jpeg(3)), more=[b64(jpeg(4)), b64(jpeg(5))])['ok'], 1)
        s = self.marks()[1]['says'][0]; self.assertEqual([self.files()['read'](n) for n in [s['photo']] + s['more']], [jpeg(3), jpeg(4), jpeg(5)])
        # One of them is also under other words: it stays when these go.
        self.do(3, 'say', id=tag(6), of=tag(1), photo=b64(jpeg(4))); self.assertEqual(len(self.photos()), 3)
        self.assertEqual(self.do(2, 'say', id=tag(7), of=tag(1), photo=b64(jpeg(6)), more=[b64(jpeg(7))] * 3)['ok'], 0, 'four are too many')
        self.assertEqual(self.do(2, 'say', id=tag(8), of=tag(1), words='没有第一张', more=[b64(jpeg(7))])['ok'], 0)
        self.do(2, 'out', id=tag(5)); self.files(); self.assertEqual(len(self.photos()), 1); self.assertEqual(self.files()['read'](self.marks()[1]['says'][0]['photo']), jpeg(4))
        self.do(3, 'out', id=tag(6)); self.files(); self.assertEqual([list(self.at('silver').glob('*.jpg')), self.photos(), self.c.told('photos', 0)], [[], [], 0])

    def test_where_there_is_no_room_for_a_picture_he_hears_that_it_is_the_picture(self):
        self.c.n = {**self.c.n, 'photos_mb': 0}
        self.assertEqual(self.mark(1, 1, photo=b64(jpeg()))['why'], 'picture'); self.assertEqual(self.mark(1, 1)['state'], 'lit'); self.assertEqual(self.photos(), [])

    def test_one_press_takes_it_away_and_one_brings_it_back(self):
        self.mark(1, 1, photo=b64(jpeg())); self.mark(1, 2, x=900); self.mark(2, 3, x=1900); self.do(1, 'name', name='阿德')
        self.assertEqual([(o['id'], o['by']) for o in self.c.all_there()['all']], [(tag(1), '阿德'), (tag(2), '阿德'), (tag(3), '')])
        self.look(1, 'go'); self.assertEqual((set(self.marks()), self.his(1, 1)['state']), ({2, 3}, 'gone')); self.assertEqual(list(self.at('silver').glob('*.jpg')), [])
        self.c.decide(tag(1), 'back'); self.assertIn('photo', self.marks()[1])
        self.look(1, 'go'); self.assertEqual(self.mark(1, 1, READY2)['state'], 'gone', 'another word does not bring it back'); self.t += 3601; self.c.sweep(); self.assertEqual((self.photos(), self.c.told('photos', 0), self.c.thing(tag(1))['words']), ([], 0, ''))
        with self.assertRaises(C.No): self.c.decide(tag(2), 'go', 'of another')
        # All of one player, and nothing more by him.
        self.look(2, 'all'); self.assertEqual(set(self.marks()), {3}); self.assertEqual(self.mark(1, 9, x=5000)['why'], 'shut'); self.assertEqual(self.do(1, 'out', id=tag(1))['ok'], 1)
        self.c.decide(tag(2), 'back'); self.assertEqual((set(self.marks()), self.mark(1, 9, x=5000)['ok'], self.marks()[2]['by']), ({2, 3}, 1, '阿德'))

    def test_what_was_taken_away_does_not_come_back_by_itself(self):
        """A program sends again what it no longer finds there."""
        self.old(1, 2, 3); way = [{'chart': 'g', 'grid': 1, 'x': 1, 'y': 2}, {'chart': 'g', 'grid': 1, 'x': 5, 'y': 2}]
        again = {1: lambda: self.mark(1, 1, photo=b64(jpeg())), 2: lambda: self.do(1, 'say', id=tag(2), **PLACE, words='在下面'), 3: lambda: self.do(1, 'route', id=tag(3), game='silver', stops=way), 4: lambda: self.change(1, 4, {'gone': True}, place='p7')}
        for f in again.values(): self.assertEqual(f()['state'], 'lit')
        self.do(2, 'say', id=tag(5), of=tag(1), words='好'); self.do(3, 'judge', id=tag(1), up=True); self.assertEqual(self.change(2, 10, {'kind': 'big'}, place=tag(1))['state'], 'lit')
        for i in again: self.look(i, 'go')
        self.days(31); self.files()
        self.assertEqual([f()['state'] for f in again.values()], ['gone'] * 4); self.assertEqual({i: self.his(1, i).get('state') for i in again}, dict.fromkeys(again, 'gone')); f = self.files(); self.assertEqual((f['marks'], f['says'], f['routes'], self.photos()), ([], [], [], []))
        # Of what others said nothing is left, and he may say something there again.
        self.assertEqual((self.c.thing(tag(5)), self.c.thing(tag(10)), self.c.value('SELECT count(*) FROM voices')), (None, None, 0))
        self.assertEqual(self.change(2, 10, {'kind': 'big'}, place=tag(1))['why'], 'id', 'or his program would send it each time that it was swept away')
        for i in range(6, 9): self.assertEqual(self.do(1, 'say', id=tag(i), **PLACE, words=f'在下面 {i}')['ok'], 1)
        # Taken back by himself it may be put there again.
        for i in again: self.do(1, 'out', id=tag(i)); self.assertIsNone(self.c.thing(tag(i)))
        for i in (1, 3, 4): self.assertEqual(again[i]()['state'], 'lit', i)

    def test_the_newest_first_and_the_older_after(self):
        for i in range(1, 151): self.mark(1 + i // 100, i, x=i * 20); self.t += 60
        a = self.c.all_there(); b = self.c.all_there(a['more']); c = self.c.all_there(b['more']); self.assertEqual([int(o['id'], 16) for p in (a, b, c) for o in p['all']], list(range(150, 0, -1))); self.assertIsNone(c['more'])

    # ---- who cannot find something

    def lost(self, n, on=True, who=None, **o): return self.do(n, 'lost', who, **(o or PLACE), lost=on)
    def test_who_cannot_find_it_is_seen_until_somebody_answers(self):
        self.lost(1); self.lost(1); self.lost(2); self.do(1, 'say', id=tag(1), **PLACE, words='塔顶没有啊', asks=True)
        o = self.on(); self.assertEqual((o['lost'], [(s['words'], s.get('asks')) for s in o['says']]), (2, [('塔顶没有啊', 1)]))
        self.t += 100; self.do(2, 'say', id=tag(2), **PLACE, words='我也没有', asks=True); self.assertEqual(self.on()['lost'], 2, 'who asks too answers nothing')
        self.do(3, 'say', id=tag(3), **PLACE, words='在下面'); o = self.on(); self.assertNotIn('lost', o); self.assertEqual(o['says'][0]['words'], '在下面', 'the answer first')
        # Still not found: he asks again. Found: what he asked goes, what others answered stays for who comes later.
        self.t += 100; self.lost(1); self.assertEqual(self.on()['lost'], 2); self.lost(1, False); self.lost(2, False)
        self.assertEqual([s['words'] for s in self.on()['says']], ['在下面']); self.assertEqual(self.do(1, 'mine')['lost'], [])

    def test_one_network_is_a_few_and_after_two_weeks_it_ends(self):
        for n in range(1, 31): self.lost(n, who=net(7))
        self.assertEqual(self.on()['lost'], 4); self.assertEqual(self.do(5, 'mine')['lost'], [{'game': 'silver', 'place': 'p1'}])
        self.do(1, 'say', id=tag(1), **PLACE, words='哪里', asks=True); self.days(14.1); self.assertEqual(self.on(), {}); self.assertEqual(self.c.value('SELECT count(*) FROM things'), 0)

    def test_a_mark_of_a_player_can_be_looked_for_too(self):
        self.mark(1, 1, '', kind='chest'); self.assertEqual(self.lost(1, of=tag(1))['why'], 'own'); self.lost(2, of=tag(1)); self.assertEqual(self.marks()[1]['lost'], 1)
        self.t += 9; self.do(1, 'say', id=tag(2), of=tag(1), words='在里面'); self.assertNotIn('lost', self.marks()[1]); self.do(2, 'forget'); self.do(1, 'out', id=tag(1)); self.assertEqual([self.c.value(f'SELECT count(*) FROM {t}') for t in ('things', 'seeks')], [0, 0])
        for bad in (None, 1, 'yes'): self.assertEqual(self.lost(2, bad)['ok'], 0)

    # ---- what they change

    def change(self, n, id, to, who=None, **o): return self.do(n, 'change', who, **(PLACE | {'id': tag(id), 'to': to} | o))
    def spot(self, x, y=6, **o): return {'at': {'chart': 'g', 'grid': 1, 'x': x, 'y': y} | o}
    def test_the_owner_sees_who_moved_it_and_nobody_moves_a_whole_map_in_a_day(self):
        self.old(1, 2, 3, 4); [self.change(n, n, self.spot(50)) for n in (1, 2, 3)]; self.change(4, 4, self.spot(400)); r = self.c.rest(); who = [C.player(me(n)) for n in (1, 2, 3)]
        self.assertEqual((sorted(r['changed'][0]['who']), sorted(r['people'])), (sorted(who),) * 2); self.assertEqual({p['sent'] for p in r['people'].values()}, {1})
        self.numbers['changes_net_day'] = 5; to = lambda n, i, w: self.change(n, i, {'gone': True}, who=net(w), place=f'q{i}').get('why')
        self.assertEqual([to(1 + i % 2, 50 + i, 7) for i in range(6)] + [to(1, 50, 7), to(3, 60, 8)], [None] * 5 + ['often', None, None])

    def test_one_moves_nothing_and_three_do(self):
        self.old(*range(1, 40)); self.change(1, 1, self.spot(50)); self.change(2, 2, self.spot(52)); self.assertEqual(self.files()['changed'], [])
        for n in range(20, 40): self.change(n, n, self.spot(51), who=net(1))
        self.assertEqual(self.files()['changed'], [], 'twenty from one network are one'); self.change(4, 4, self.spot(300)); self.assertEqual(self.files()['changed'], [], 'another spot is another word')
        self.change(3, 3, self.spot(54, z=2)); self.assertEqual(self.files()['changed'], [{'place': 'p1', 'at': {'chart': 'g', 'grid': 1, 'x': 52.0, 'y': 6.0, 'z': 2.0}}])
        # He has one word: who thinks again takes it from where it was.
        self.change(3, 5, self.spot(400)); self.assertEqual(self.files()['changed'], []); self.assertEqual(self.c.value("SELECT count(*) FROM things WHERE owner=?", C.player(me(3))), 1)

    def test_as_many_again_undo_it(self):
        self.old(*range(1, 7))
        for n in (1, 2, 3): self.change(n, n, {'gone': True})
        self.assertEqual(self.files()['changed'], [{'place': 'p1', 'gone': 1}])
        for n in (4, 5): self.change(n, n, {'was': 'gone'})
        self.assertEqual(len(self.files()['changed']), 1); self.change(6, 6, {'was': 'gone'}); self.assertEqual(self.files()['changed'], []); self.do(6, 'out', id=tag(6)); self.assertEqual(len(self.files()['changed']), 1)

    def test_what_holds_for_a_mark_of_a_player_is_worked_in(self):
        self.old(1, 2, 3); self.mark(9, 90, '', kind='chest', x=5, y=5); o = PLACE | {'place': tag(90)}
        self.assertEqual(self.change(9, 1, {'gone': True}, place=tag(90))['why'], 'own')
        for n in (1, 2, 3): self.change(n, n, self.spot(70), **o); self.change(n, 10 + n, {'kind': 'big'}, **o)
        f = self.files(); self.assertEqual((f['changed'], f['marks'][0]['x'], f['marks'][0]['kind']), ([], 70.0, 'big'))
        for n in (1, 2, 3): self.change(n, 20 + n, {'gone': True}, **o)
        self.assertEqual((self.marks(), self.his(9, 90)['state']), ({}, 'lit')); self.do(9, 'out', id=tag(90)); self.assertEqual(self.c.value('SELECT count(*) FROM things'), 0, 'what was said of it goes with it')

    def test_the_owner_puts_it_back_with_one_press(self):
        self.old(*range(1, 10))
        for n in (1, 2, 3): self.change(n, n, {'kind': 'big'})
        self.assertEqual(self.c.rest()['changed'], [{'game': 'silver', 'place': 'p1', 'what': 'kind', 'to': 'big', 'who': [C.player(me(n)) for n in (1, 2, 3)]}]); self.c.as_before('silver', 'p1', 'kind'); self.assertEqual((self.files()['changed'], self.c.rest()['changed']), ([], []))
        # The same three have no word on it for as long as that is known, whatever they send; on all else they have, and others on this too.
        for n in (1, 2, 3): self.assertEqual([self.change(n, 10 + n, {'kind': 'big'}), self.change(n, 20 + n, {'was': 'kind'}), self.do(n, 'out', id=tag(n)), self.change(n, 30 + n, {'kind': 'huge'})], [{'ok': 1, 'state': 'gone'}] * 2 + [{'ok': 1}] + [{'ok': 1, 'state': 'gone'}]); self.change(n, 40 + n, {'gone': True})
        self.assertEqual(self.files()['changed'], [{'place': 'p1', 'gone': 1}]); self.assertEqual([t['id'] for t in self.do(1, 'mine')['mine']], [tag(41)], 'what he has taken back does not come back to him')
        for n in (4, 5, 6): self.change(n, n, {'kind': 'big'})
        self.assertEqual(self.files()['changed'], [{'place': 'p1', 'gone': 1, 'kind': 'big'}])
        self.c.as_before('silver', 'p1', 'gone'); self.days(31); self.c.sweep()
        # Later they have a word again, but the one that was put back does not come back.
        for n in (1, 2, 3): self.assertEqual(self.change(n, 40 + n, {'gone': True})['state'], 'gone')
        self.assertEqual(self.c.value("SELECT count(*) FROM things WHERE state='gone' AND net<>''"), 0, 'and of their networks nothing is kept')
        for n in (1, 2, 3): self.assertEqual(self.change(n, 50 + n, {'gone': True})['state'], 'lit')
        for bad in ({}, None, {'gone': False}, {'was': 'x'}, {'kind': 5}, {'kind': 'sign.x'}, {'at': {'x': 1}}, {'kind': 'a', 'gone': True}, {'name': 'x'}): self.assertEqual(self.change(1, 50, bad)['ok'], 0, bad)

    def test_what_the_owner_has_put_back_does_not_hold_again_by_the_same_networks(self):
        self.old(*range(1, 40)); self.mark(9, 90, '', kind='chest', x=5, y=5); o = PLACE | {'place': tag(90)}
        for n in (1, 2, 3): self.change(n, n, {'gone': True}, **o)
        self.assertEqual(self.marks(), {}); self.c.as_before('silver', tag(90), 'gone'); self.assertEqual(set(self.marks()), {90})
        # Neither by other numbers of theirs, nor when all is deleted first, nor when the one that lies there is sent for another place.
        for n in (1, 2, 3): self.assertEqual(self.change(10 + n, 10 + n, {'gone': True}, who=net(n), **o)['state'], 'lit')
        self.assertEqual(set(self.marks()), {90}); [self.change(n, n, {'gone': True}, place='p9') for n in (1, 2, 3)]; self.assertEqual(set(self.marks()), {90}); [self.do(n, 'forget') for n in (1, 2, 3)]
        self.assertEqual([self.change(n, 20 + n, {'gone': True}, **o)['state'] for n in (1, 2, 3)], ['gone'] * 3); self.days(1.1); self.assertEqual(set(self.marks()), {90})
        self.assertEqual({(r['x'], r['y'], r['body']) for r in self.c.all("SELECT * FROM things WHERE state='gone'")}, {(None,) * 3}); self.assertEqual(self.do(1, 'mine')['mine'], [])
        for n in (4, 5, 6): self.change(n, n, {'gone': True}, **o)
        self.assertEqual(self.marks(), {}, 'three others do'); self.assertRaises(C.No, self.c.as_before, 'silver', tag(90), 'kind')

    def test_who_said_something_else_still_has_a_word_when_it_is_put_back(self):
        self.old(*range(1, 10)); [self.change(n, n, self.spot(50)) for n in (1, 2)]; [self.change(n, n, self.spot(900 + n)) for n in (3, 4, 5)]; self.change(100, 100, self.spot(901)); self.assertEqual(self.files()['changed'][0]['at']['x'], 904)
        self.c.as_before('silver', 'p1', 'at'); self.assertEqual([self.change(n, 10 + n, self.spot(50))['state'] for n in (1, 2, 3)], ['lit', 'lit', 'gone']); self.assertEqual(self.change(100, 101, self.spot(901))['state'], 'gone', 'also one that did not count yet')
        self.assertEqual(self.files()['changed'], []); self.change(6, 6, self.spot(50)); self.assertEqual(self.files()['changed'][0]['at']['x'], 50)

    def test_a_change_that_he_has_taken_back_does_not_come_back(self):
        self.old(1); there = lambda: [(t['id'], t['state']) for t in self.do(1, 'mine')['mine']]
        self.change(1, 1, {'gone': True}); self.look(1, 'go'); self.c.decide(tag(1), 'back'); self.assertEqual(there(), [(tag(1), 'lit')])
        for do, on in (('go', 1), ('all', 2)):
            self.change(1, 1, self.spot(77)); self.mark(1, 2); self.look(on, do); self.do(1, 'out', id=tag(1)); self.assertNotIn('77', str(self.c.undo)); self.c.decide(tag(on), 'back')
            self.assertEqual((there(), self.c.thing(tag(1))), ([(tag(2), 'lit')], None), do); self.assertEqual(self.change(1, 3, {'gone': True})['state'], 'lit', 'and he has a word again'); self.do(1, 'out', id=tag(3))

    def test_numbers_made_a_moment_ago_change_nothing_nor_does_who_is_shut_out(self):
        for n in (1, 2, 3): self.change(n, n, {'gone': True})
        self.assertEqual(self.files()['changed'], []); self.days(.99); self.assertEqual(self.files()['changed'], []); self.t += 900; self.assertEqual(self.files()['changed'], [{'place': 'p1', 'gone': 1}], 'on the same day, as soon as they count')
        self.c.let(C.player(me(3)), True); self.assertEqual(self.files()['changed'], []); self.c.let(C.player(me(3)), False); self.assertEqual(len(self.files()['changed']), 1)
        # Nor may they hold back what others say.
        for n in (5, 6, 7): self.change(n, n, {'was': 'gone'})
        self.assertEqual(len(self.files()['changed']), 1); self.days(1.1); self.assertEqual(self.files()['changed'], [])

    def test_a_mark_that_helped_more_than_want_it_gone_stays(self):
        self.old(*range(1, 30)); self.mark(9, 90, '', kind='chest'); o = {'place': tag(90)}
        for n in (20, 21): self.do(n, 'led', id=tag(90))
        self.do(21, 'judge', id=tag(90), up=True); self.do(22, 'judge', id=tag(90), up=True); [self.do(n, 'led', who=net(20), id=tag(90)) for n in (23, 24)]; self.do(60, 'led', id=tag(90))
        for n in (1, 2, 3): self.change(n, n, {'gone': True}, **o); self.change(n, 10 + n, {'kind': 'big'}, **o); self.change(n, 20 + n, self.spot(70), **o)
        m = self.marks()[90]; self.assertEqual((m['x'], m['kind']), (9000, 'chest'), 'three against three'); self.change(4, 4, {'gone': True}, **o); self.assertEqual(self.marks(), {}, 'four against three')
        self.days(1.1); self.assertIn(90, self.marks(), 'one more that helped counts by now')

    # ---- how many like a map, and have fetched it

    def like(self, n, map='ours', up=True, who=None, game='silver'): return self.do(n, 'like', who, game=game, map=map, up=up)
    def test_what_is_said_of_a_map_is_told_once_a_day(self):
        self.files(); day = self.list()['number']; now = lambda: (i := self.files(), i['liked'], i['taken'], {int(m['id'], 16): (m.get('liked'), m.get('taken')) for m in i['maps']})[1:]
        self.assertEqual(self.do(1, 'map', id=tag(3), game='silver', map=self.a_map())['ok'], 1); self.assertEqual(now(), ({}, {}, {3: (None, None)})); before = self.list()['games']['silver']
        for n in (2, 3): self.assertEqual(self.like(n)['ok'], 1); self.do(n, 'took', game='silver', map='ours'); self.do(n, 'took', game='silver', map='ours')
        self.like(2); self.like(2, 'game'); self.assertEqual((self.do(2, 'took', game='silver', map=tag(3)), self.do(2, 'like', game='wuwa', map='ours', up=True)['ok']), ({'ok': 1}, 1))
        self.files(); self.assertEqual(self.list()['games']['silver'], before, 'no voice changes a file'); said = self.like(3, 'game')['day']; self.assertEqual(self.files()['counted'], said)
        self.days(1); self.assertEqual(now(), ({'ours': 2, 'game': 2}, {'ours': 2}, {3: (None, 1)})); self.assertEqual(self.files()['counted'], said + 1)
        # Taken back, and by who deletes all of his or is shut out.
        self.like(3, 'game', False); self.do(2, 'forget'); self.assertEqual(now()[0], {'ours': 2, 'game': 2}); self.days(1); self.assertEqual(now(), ({'ours': 1}, {'ours': 1}, {3: (None, None)}))
        self.c.let(C.player(me(3)), True); self.days(1); self.assertEqual(now()[:2], ({}, {})); self.c.let(C.player(me(3)), False); self.days(1); self.assertEqual(now()[:2], ({'ours': 1}, {'ours': 1}))

    def test_one_network_with_many_players_likes_a_map_a_few_times(self):
        self.do(1, 'map', id=tag(3), game='silver', map=self.a_map())
        for n in range(10, 30):
            for m in ('ours', tag(3)): self.like(n, m, who=net(9)); self.do(n, 'took', net(9), game='silver', map=m)
        self.like(40); self.days(1); i = self.files(); self.assertEqual((i['liked'], i['taken'], i['maps'][0]['liked'], i['maps'][0]['taken']), ({'ours': 5}, {'ours': 4}, 4, 4))

    def test_a_like_is_the_voice_that_a_map_was_of_use_and_stays_when_it_grows(self):
        put = lambda name: self.do(1, 'map', id=tag(3), game='silver', map=self.a_map(map={'name': name})); there = lambda: (self.days(1), (m := self.files()['maps'][0]).get('liked'), m['up'], m.get('taken'))[1:]
        put('一'); self.do(2, 'judge', id=tag(3), up=True); self.like(2, tag(3)); self.like(3, tag(3)); self.do(3, 'took', game='silver', map=tag(3)); self.assertEqual(there(), (2, 2, 1))
        self.assertEqual(put('二')['state'], 'lit'); self.assertEqual(there(), (2, 0, 1)); self.like(2, tag(3)); self.assertEqual(there(), (2, 1, 1), 'he is one'); self.do(2, 'judge', id=tag(3), up=None); self.like(3, tag(3), False); self.assertEqual(there(), (None, 0, 1))
        self.do(1, 'out', id=tag(3)); self.assertEqual(self.c.value('SELECT count(*) FROM voices'), 0)

    def test_only_maps_that_others_can_have_are_liked(self):
        self.mark(1, 1); self.do(1, 'map', id=tag(3), game='silver', map=self.a_map())
        for o, why in (({'game': 'chess', 'map': 'ours'}, 'game'), ({'map': 'ours'}, 'game'), ({'game': 'silver', 'map': 'mine'}, 'id'), ({'game': 'silver', 'map': None}, 'id'), ({'game': 'silver', 'map': ['ours']}, 'id'), ({'game': 'silver', 'map': tag(1)}, 'id'), ({'game': 'silver', 'map': tag(9)}, 'id'), ({'game': 'wuwa', 'map': tag(3)}, 'id')):
            for do in ('like', 'took'): self.assertEqual(self.do(2, do, up=True, **o), {'ok': 0, 'why': why}, o)
        self.assertEqual((self.like(2, up=None)['why'], self.like(1, tag(3))['why'], self.do(1, 'took', game='silver', map=tag(3))['why']), ('up', 'own', 'own'))
        self.c.switch('silver', False); self.assertEqual(self.like(2)['why'], 'off'); self.assertEqual(self.c.value('SELECT count(*) FROM voices'), 0)

    # ---- the daily edition

    def edition(self, game='silver'):
        self.files(); n = self.list()['editions'].get(game)
        if not n: return None
        b = self.at(game, n).read_bytes(); self.assertEqual(n, C.sha(b)[:32] + '.json'); return json.loads(b.split(b'\n', 1)[1])
    def useful(self, *ids):
        for id in ids: [self.do(n, 'judge', id=tag(id), up=True) for n in (20, 21, 22)]
    def test_what_helped_players_of_three_networks_is_in_the_next_edition(self):
        self.old(*range(20, 30), 1, 2, 3); self.assertIsNone(self.edition())
        for i in range(1, 6): self.mark(1, i, photo=b64(jpeg(i)))
        self.do(2, 'say', id=tag(60), **PLACE, words='在下面'); self.do(2, 'say', id=tag(61), **PLACE, words='不知道'); self.useful(1, 2, 3, 60); [self.do(n, 'judge', who=net(9), id=tag(4), up=True) for n in (23, 24, 25, 26)]
        [self.do(n, 'report', id=tag(3)) for n in (27, 28, 29)]; self.do(27, 'report', id=tag(1)); [self.change(n, 70 + n, {'gone': True}, place='p7') for n in (1, 2, 3)]
        self.assertIsNone(self.edition(), 'not of today'); self.days(1.1); e = self.edition()
        self.assertEqual(([int(m['id'], 16) for m in e['marks']], [s['words'] for o in e['says'] for s in o['says']], e['changed'], e['form']), ([1, 2], ['在下面'], [{'place': 'p7', 'gone': 1}], 1)); self.assertFalse({'up', 'down', 'more', 'lost'} & set(e['marks'][0])); self.assertTrue(self.at('silver', e['marks'][0]['photo']).exists())
        self.assertEqual([int(o['id'], 16) for o in self.c.rest()['edition']], [1, 2, 60])
        # It is one a day, and what was taken back or taken away is in the next no more.
        n = self.list()['editions']['silver']; self.useful(5); self.do(1, 'out', id=tag(1)); self.t += 600; self.edition(); self.assertEqual(self.list()['editions']['silver'], n)
        self.look(2, 'barred'); self.days(1); e2 = self.edition(); self.assertEqual([int(m['id'], 16) for m in e2['marks']], [5]); self.assertGreater(e2['number'], e['number']); self.assertIn(2, self.marks(), 'online it stays')
        self.do(1, 'forget'); self.do(2, 'forget'); self.do(3, 'forget'); self.days(1); self.assertEqual(self.edition()['marks'], [], 'an empty one, or the old one would stay for ever')

    def test_reports_of_one_network_or_what_the_owner_has_answered_keep_nothing_out_of_it(self):
        self.old(*range(20, 30)); [self.mark(1, i) for i in (1, 2)]; self.useful(1, 2); there = lambda: {int(m['id'], 16) for m in self.edition()['marks']}
        for n in range(100, 150): [self.do(n, 'report', who=net(9), id=tag(i)) for i in (1, 2)]
        self.days(1.1); self.assertEqual(there(), {1, 2}, 'fifty numbers of one network')
        # As many thanks as reports: online it stays, and offline it is for the owner to say.
        self.reported(1, 70, 71); self.days(1); self.assertEqual((there(), set(self.marks())), ({2}, {1, 2})); self.look(1, 'stay'); self.reported(1); self.days(1); self.assertEqual(there(), {1, 2})
        # Thanks of who is shut out do not bring anything in.
        self.c.let(C.player(me(20)), True); self.days(1); self.assertEqual(there(), set())

    def test_a_find_that_is_sure_is_in_the_edition(self):
        for n in range(1, 8): self.found(n, n)
        self.days(1.1); f = self.edition()['finds']; self.assertEqual((len(f), f[0]['kind'], f[0]['chart']), (1, 'chest', 'g'))

    def test_a_picture_is_a_picture_and_nothing_else(self):
        part = lambda k, b: b'\xff' + bytes([k]) + struct.pack('>H', len(b) + 2) + b
        good = jpeg()
        for b in (b'', b'x', good + b'x', good[:-2], jpeg(more=part(0xe1, b'Exif\0\0' + bytes(20))), jpeg(more=part(0xfe, b'hello')), jpeg(more=part(0xe2, bytes(9))), jpeg(end=part(0xe1, b'Exif')), good + good, jpeg(wide=961), jpeg(high=20),
                  b'\x89PNG\r\n\x1a\n' + bytes(500), b'RIFF\0\0\0\0WEBP' + bytes(99), b'<svg onload=alert(1)>', good[:30], jpeg() + bytes(200 << 10), good.replace(b'JFIF', b'JFXX')): self.assertEqual(self.mark(1, 1, photo=b64(b))['ok'], 0, b[:40])
        for b in (5, 'no', False, [], b64(good)[:-3]): self.assertEqual(self.mark(1, 1, photo=b)['ok'], 0, b)
        r = random.Random(3)
        for _ in range(5000):
            b = bytearray(good)
            for _ in range(r.randint(1, 5)): b[r.randrange(len(b))] = r.randrange(256)
            try: C.picture(bytes(b[:r.randrange(1, len(b) + 1)] if r.random() < .3 else b), 960)
            except C.No: pass
        self.assertEqual(self.mark(1, 1, photo=b64(good))['ok'], 1); self.assertEqual(len(os.listdir(os.path.join(self.dir, 'kept/photos'))), 1)

    def test_no_more_than_three_at_one_spot(self):
        for i in range(1, 41): self.assertEqual(self.mark(i, i, READY if i % 2 else '', x=5 + i % 4, y=5)['ok'], 1); self.t += 60
        self.old(*range(50, 60))
        for n in range(50, 53): self.do(n, 'led', id=tag(6))
        l = self.marks(); self.assertEqual(len(l), 3); self.assertIn(6, l, 'the one that helped'); self.assertIn(40, l, 'the newest')
        self.assertEqual([v.get('more') for v in l.values() if v['words']], [20] if any(v['words'] for v in l.values()) else [], 'what says the same is one')
        some = set(l)
        for _ in range(9): self.days(1); some |= set(self.marks())
        self.assertGreater(len(some), 5, 'the third is another each day')
        self.mark(60, 90, x=500, y=5, z=0); self.mark(60, 91, x=500, y=5, z=30); self.mark(60, 92, x=40, y=5); self.assertTrue({90, 91, 92} <= set(self.marks()), 'another floor, another spot')

    def test_one_network_that_praises_its_own_takes_no_spot_from_others(self):
        self.old(*range(20, 30)); [self.mark(i, i, '', x=5, y=5) for i in (1, 2, 3)]; [self.do(n, 'led', id=tag(i)) for n in (20, 21, 22) for i in (1, 2, 3)]
        for i in range(10, 16): self.mark(i, i, '', x=5, y=5, who=net(9))
        for n in range(100, 104): [self.do(n, do, who=net(9), id=tag(i), up=True) for do in ('led', 'judge') for i in range(10, 16)]
        self.files(); self.c.db.close(); self.t += int(1.1 * C.DAY); self.open()
        for _ in range(9): self.assertTrue({1, 2, 3} & set(self.marks())); self.days(1)
        self.assertEqual((self.c.thing(tag(10))['up'], self.c.thing(tag(10))['thanks'], self.c.thing(tag(1))['thanks']), (4, 0, 3))
        # What was said a moment ago counts by itself a day later, also when the service was away meanwhile.
        for n in range(110, 113): self.do(n, 'led', id=tag(12))
        self.c.sweep(); self.assertEqual(self.c.thing(tag(12))['thanks'], 0); self.c.db.close(); self.t += int(1.1 * C.DAY); self.open(); self.c.sweep(); self.assertEqual(self.c.thing(tag(12))['thanks'], 3)

    def test_the_same_sentence_is_one_with_how_many_say_it(self):
        for i in (1, 2, 3): self.mark(i, i, x=5 + i, y=5)
        self.mark(3, 4, x=6, y=5); self.mark(4, 5, READY2, x=6, y=5); self.mark(5, 6, x=300, y=5)
        l = self.marks(); self.assertEqual({v['words']: v.get('more') for v in l.values() if v['x'] < 100}, {READY: 3, READY2: None}, 'three people, though one says it twice'); self.assertIn(6, l)
        self.do(1, 'out', id=tag(1)); self.do(2, 'out', id=tag(2)); self.assertEqual([v.get('more') for v in self.marks().values()], [None] * 3)

    def test_only_what_happens_makes_a_sign_weaker(self):
        self.old(*range(20, 30)); [self.mark(i, i, '', x=5, y=5) for i in range(1, 7)]
        self.do(20, 'led', id=tag(1)); [self.do(n, 'judge', who=net(9), id=tag(1), up=False) for n in range(100, 104)]; self.days(400); self.assertIn(1, self.marks(), 'a year is nothing')
        for i in (2, 3): [self.do(n, 'judge', id=tag(i), up=False) for n in (21, 22)]
        for _ in range(12): self.days(1); self.assertFalse({2, 3} & set(self.marks()), 'what is no use has no turn while there is better')
        for i in (1, 4, 5, 6): self.do(i, 'out', id=tag(i))
        l = self.marks(); self.assertEqual((set(l), l[2]['down']), ({2, 3}, 2), 'and is there where nothing else is')

    def test_thanks_count_themselves_once_for_each(self):
        self.mark(1, 1)
        for _ in range(3): self.do(2, 'led', id=tag(1)); self.do(3, 'led', id=tag(1))
        self.assertEqual((self.do(1, 'mine')['led'], self.his(1, 1)['led'], self.do(1, 'led', id=tag(1))['why']), (2, 2, 'own'))
        # A hundred from one network are four.
        for n in range(100, 200): self.do(n, 'led', who=net(9), id=tag(1)); self.do(n, 'judge', who=net(9), id=tag(1), up=True)
        self.assertEqual((self.do(1, 'mine')['led'], self.marks()[1]['up']), (6, 4)); self.assertNotIn('led', self.marks()[1], 'it is his alone')
        self.do(100, 'judge', who=net(9), id=tag(1), up=None); self.assertEqual([self.do(3, 'judge', id=tag(1), up=u)['ok'] for u in (0, 1, 'no', [])], [0] * 4)

    def test_what_gives_something_away_says_so_and_keeps_its_thanks(self):
        self.mark(1, 1, spoils=True); self.assertEqual(self.marks()[1]['spoils'], 1)
        self.do(2, 'led', id=tag(1)); self.do(2, 'judge', id=tag(1), up=True)
        self.mark(1, 1); l = self.marks()[1]; self.assertEqual((l.get('spoils'), l['up'], self.his(1, 1)['led']), (None, 1, 1))
        self.mark(1, 1, READY2, spoils=True); l = self.marks()[1]; self.assertEqual((l['spoils'], l['up'], self.his(1, 1)['led']), (1, 0, 0), 'another sentence has no thanks yet')

    def test_what_is_of_no_use_to_most_is_hidden(self):
        self.old(*range(20, 60)); [self.mark(1, i) for i in (1, 2, 3)]
        for n in range(20, 24): self.do(n, 'judge', id=tag(3), up=False)
        self.assertIn(3, self.marks(), 'four are too few')
        for n in reversed(range(20, 28)): self.do(n, 'judge', id=tag(1), up=n > 23)
        self.assertEqual(self.marks()[1]['up'], 4, 'half is not more than half'); self.do(24, 'judge', id=tag(1), up=False)
        self.assertEqual((set(self.marks()), self.his(1, 1)['state']), ({2, 3}, 'hidden'), 'who changes his mind has one voice still')
        w = self.c.all_there()['hidden'][0]; self.assertEqual((w['up'], w['down']), (3, 5)); self.assertNotIn('down', self.his(1, 1), 'he hears no number')
        self.look(1, 'stay'); self.days(1); self.assertIn(1, self.marks(), 'the owner has looked')
        # Twenty of one network are one, and who is new does not count yet.
        for n in range(30, 50): self.do(n, 'judge', who=net(9), id=tag(2), up=False)
        for n in range(70, 80): self.do(n, 'judge', id=tag(2), up=False)
        self.assertIn(2, self.marks()); self.days(1.1); self.assertNotIn(2, self.marks())
        self.do(30, 'forget'); self.assertEqual(self.c.value('SELECT count(*) FROM voices WHERE player=?', C.player(me(30))), 0)

    def test_no_use_is_said_by_networks_and_weighed_against_all_thanks(self):
        self.old(*range(20, 60)); [self.mark(1, i, '', x=5, y=5) for i in (1, 2, 3)]; [self.do(n, 'led', id=tag(i)) for n in (20, 21, 22) for i in (1, 2, 3)]
        # One network puts three beside them and calls the others useless, with as many numbers as it likes.
        for i in (4, 5, 6): self.mark(i, i, '', x=5, y=5, who=net(9))
        for n in range(100, 110): [self.do(n, 'judge', who=net(9), id=tag(i), up=False) for i in (1, 2, 3)]
        self.assertEqual(self.c.thing(tag(1))['down'], 0, 'made a moment ago'); self.days(1.1); l = self.marks(); self.assertTrue(set(l) & {1, 2, 3}, l.keys()); self.assertEqual([self.c.thing(tag(i))['down'] for i in (1, 2, 3)], [1] * 3, 'and is one network when they count')
        for n in (110, 111, 112): self.do(n, 'led', who=net(9), id=tag(4)); self.do(n, 'judge', id=tag(4), up=False)
        self.days(1.1); self.files(); some = set()
        for _ in range(20): self.days(1); some |= set(self.marks())
        self.assertTrue({1, 2, 3} <= some, 'they have their turn'); self.assertEqual(self.c.told('edition silver', None)['day'], (self.t - C.EDITION) // C.DAY); self.assertEqual({int(m['id'], 16) for m in self.edition()['marks']}, {1, 2, 3}, 'and go into the edition')
        # Five that it did not help hide nothing that led three and was called useful by two others.
        self.do(23, 'judge', id=tag(1), up=True); self.do(24, 'judge', id=tag(1), up=True); [self.do(n, 'judge', id=tag(1), up=False) for n in range(30, 34)]
        self.c.sweep(); self.assertEqual(self.his(1, 1)['state'], 'lit', 'five against five'); self.do(35, 'judge', id=tag(1), up=False); self.assertEqual(self.his(1, 1)['state'], 'hidden')
        self.look(1, 'stay'); self.assertEqual(self.c.thing(tag(1))['down'], 0); [self.do(n, 'judge', id=tag(1), up=False) for n in range(40, 46)]; self.assertEqual((self.his(1, 1)['state'], self.c.thing(tag(1))['down']), ('lit', 6), 'the owner has said that it stays')
        self.mark(1, 1, READY2, x=5, y=5); [self.do(n, 'judge', id=tag(1), up=False) for n in range(40, 46)]; self.assertEqual(self.his(1, 1)['state'], 'hidden', 'as it stood then')

    def test_three_networks_hide_it_until_the_owner_has_looked(self):
        self.mark(1, 1)
        for n in range(20, 60): self.do(n, 'report', id=tag(1))
        self.assertEqual(set(self.marks()), {1}, 'numbers made a moment ago')
        self.days(1.1); self.assertEqual((self.marks(), self.his(1, 1)['state']), ({}, 'hidden')); self.assertEqual(self.c.all_there()['hidden'][0]['reports'], 40)
        self.assertEqual(self.mark(1, 1, READY2)['state'], 'hidden', 'another word does not bring it back')
        self.look(1, 'stay'); self.assertIn(1, self.marks())
        self.old(*range(70, 90)); self.reported(1); self.assertIn(1, self.marks(), 'the owner has seen it as it stands'); self.assertEqual((self.c.all_there()['useful'], self.c.person(C.player(me(1)))['reported']), ([], 0)); self.mark(1, 1, READY2, spoils=True); self.assertEqual(self.c.thing(tag(1))['kept'], 1)
        for new in ({'words': READY}, {'x': 7}, {'kind': 'sign.warn'}, {'photo': b64(jpeg())}): self.c.set(tag(1), kept=1); self.reported(1); self.mark(1, 1, **{'words': READY2, 'spoils': True} | new); self.assertEqual((self.c.thing(tag(1))['kept'], self.c.voices(tag(1), 'report')), (0, 0), new)
        self.assertIn(1, self.marks(), 'another now, and reported by nobody yet')
        for n in range(70, 90): self.do(n, 'report', who=net(7), id=tag(1))
        self.assertIn(1, self.marks(), 'twenty from one network are one'); self.do(71, 'report', who=net(8), id=tag(1)); self.do(72, 'report', who=net(8), id=tag(1)); self.assertIn(1, self.marks())
        for n in (73, 74, 75): self.old(n + 100); self.do(n + 100, 'report', id=tag(1))
        self.assertNotIn(1, self.marks()); self.look(1, 'go'); self.assertEqual(self.his(1, 1)['state'], 'gone')

    # ---- against harm

    def test_nobody_has_to_read_insults_and_ordinary_words_of_these_games_pass(self):
        for w in ('傻逼', '你是傻 逼吧', '傻.逼', '傻、逼', '傻\u3164逼', '傻Ｂ', '傻b玩意', 'ＳＢ', '你个 s.b', 'sb250', '草 泥 马', '你妈*死了', '操 你 妈', '傻🅱', '你🐴死了', 'CNM', '脑-残', '去死吧你', 'Fuck you', '智障啊', '草泥马在山坡上',
                  'fuckyou', 'fuckers', 'bitches', 'niggers', 'sbsb', 'cnmd', 'cnmb', 'c-n-m', '腦殘', '賤人', '神經病', '雜種', '強姦', '滾蛋', '你媽死了', '殺你全家', '去你媽的', '你妈逼我', '快去死', '给我滚', '操你，体操你'):
            self.assertEqual(self.mark(1, 1, w), {'ok': 0, 'why': 'rude'}, w)
        self.t += C.HOUR
        for w in ('草药', '操作台在左边', '傻瓜式操作', '采完草你就往左走', '体操垫后面', '电脑残骸里', '电脑瘫痪了，重启就好', '理智障碍', '智障厅东边', '低能量时别进', '滚石会砸人，滚动着躲', '生日你也能领', '今日你再来', '大妈的摊子', '你妈妈的信在这', '这有点傻比较难找', '流沙比较深', '这里有几把剑',
                  '左边分支那里', '口交叉处', '路口交给左边的人', '跳下去死不了', '给我滚石的那个人', '牲畜生病的任务', '复杂种类', '混杂种子', '神经病毒', '机器人渣滓', 'USB 接口', 'this best spot', 'B1.S 层', '垃圾桶里', '废物回收站', '白痴级教程', 'Scunthorpe', 'classbook',
                  '风沙逼近时躲进屋', '小丑逼近就跑', '第二逼近点', '我妈逼我下线了', '妈逼你写作业', '妈逼着写', '找到他妈的项链', '他妈的信在桌上', '快去死域', '你去死域里找', '你去死亡谷', '快去死亡谷', '漆黑鬼影后面', '托尼哥哥在这', '曹操你先打', '节操你有吗', '给我滚回起点',
                  '别犯傻，比如先跳', '别傻，B点在左边', '他很傻！逼近再打', '真傻？逼近', '真傻；逼近', '真傻：逼近', '真傻。逼近', '路线 A-S-B', 'S B 两个箱子', '从 S B 两点走', '天黑鬼火才会出现', '暗黑鬼怪在里面', '石狗东西各有一个箱子', '天狗东西两侧都有', '昨日你妈妈说的地方', '去你妈妈的家', '你妈的信在桌上', '头脑残缺', '大脑残响', '从 S-B 走', '从 S·B 走', '電腦殘骸', '敵人渣滓', '複雜種類', '智障礙', '風沙逼近，給我滾回來'): self.assertEqual(self.mark(1, 1, w)['ok'], 1, w)
        # Wherever others read it.
        way = [{'chart': 'g', 'grid': 1, 'x': i, 'y': 2} for i in (1, 2)]
        self.assertEqual([self.do(2, 'name', name='傻逼')['why'], self.do(2, 'say', id=tag(9), of=tag(1), words='傻 逼')['why'], self.do(2, 'route', id=tag(8), game='silver', stops=way, name='傻逼路')['why'],
                          self.do(2, 'map', id=tag(7), game='silver', map=self.a_map(kinds={'m/k': {'name': '傻逼'}}))['why'], self.do(2, 'map', id=tag(7), game='silver', map=self.a_map(map={'name': '傻逼图'}))['why']], ['rude'] * 5)
        # Two names side by side on one map are not one word.
        self.assertEqual(self.do(2, 'map', id=tag(7), game='silver', map=self.a_map(kinds={'m/k': {'name': '装傻'}, 'm/l': {'name': '逼近'}}))['ok'], 1)

    def test_the_list_is_read_again_when_it_changes(self):
        f = pathlib.Path(self.dir, 'kept', 'words.txt'); self.assertEqual(self.mark(1, 1, '土豆')['ok'], 1); old = f.read_text('utf-8'); f.write_text(old + '土 豆\n+小土豆\n', 'utf-8')
        self.assertEqual([self.mark(1, 2, '土豆').get('why'), self.mark(1, 2, '小土豆').get('why'), self.mark(1, 2, '小土豆，土豆').get('why')], ['rude', None, 'rude'])
        self.look(1, 'go'); self.c.decide(tag(1), 'back'); self.assertEqual(self.marks()[1]['words'], '土豆', 'what stands there already is for the owner')
        # Broken or away it leaves the last one in force; one of his own is not written over.
        f.write_bytes(b'\xff\xfe'); self.assertEqual(self.mark(1, 3, '土豆')['why'], 'rude'); f.unlink(); self.assertEqual(self.mark(1, 3, '傻逼')['why'], 'rude')
        f.write_text('# mine\n甲\n', 'utf-8'); self.c.db.close(); self.open(); self.assertEqual([self.mark(1, 4, '傻逼')['ok'], self.mark(1, 5, '甲')['ok']], [1, 0])

    def reported(self, id, *by):
        for n in by or (70, 71, 72): self.do(n, 'report', id=tag(id))
    def test_what_more_find_useful_than_report_it_stays(self):
        self.old(*range(60, 90)); [self.mark(1, i) for i in (1, 2)]
        for n in (60, 61): self.do(n, 'judge', id=tag(1), up=True)
        self.do(61, 'led', id=tag(1)); self.do(62, 'led', id=tag(1))
        self.reported(1); self.assertIn(1, self.marks(), 'three against three'); self.assertEqual([o['id'] for o in self.c.all_there()['useful']], [tag(1)], 'the owner sees it all the same')
        self.reported(1, 73); self.assertNotIn(1, self.marks(), 'four against three')
        # Thanks of one network, or of numbers made a moment ago, hold nothing.
        for n in range(80, 90): self.do(n, 'judge', who=net(5), id=tag(2), up=True)
        for n in range(100, 110): self.do(n, 'judge', id=tag(2), up=True)
        self.reported(2); self.assertNotIn(2, self.marks())

    def test_what_nobody_thanked_for_is_not_among_what_more_found_useful(self):
        self.old(60, 61, 62); [self.mark(1, i) for i in (1, 2)]; useful = lambda: [o['id'] for o in self.c.all_there()['useful']]
        # Three made a moment ago hide nothing yet, but that is no thanks.
        self.reported(1); self.reported(2); [self.do(n, 'led', id=tag(2)) for n in (60, 61, 62)]; self.assertEqual((set(self.marks()), useful()), ({1, 2}, []), 'nor do they count here')
        self.days(1.1); self.assertEqual((set(self.marks()), useful()), ({2}, [tag(2)]))
        self.do(62, 'forget'); self.assertEqual(useful(), [], 'three against two, though it is not hidden before the next sweep')

    def test_what_stays_and_is_taken_back_is_as_it_was_with_who_reported_it(self):
        self.old(1, *range(70, 80)); self.mark(1, 1); self.do(74, 'judge', id=tag(1), up=True); [self.do(n, 'judge', id=tag(1), up=False) for n in (73, 75, 76)]; self.reported(1)
        stood = lambda: (dict(self.c.thing(tag(1))), {(p['player'], p.get('report'), p.get('down')) for p in self.c.reporters(tag(1))['people']}, self.c.all_there()['hidden'], self.c.person(C.player(me(1))))
        was = stood(); self.assertEqual((was[0]['state'], was[0]['down'], was[2][0]['reports'], was[3]['reported']), ('hidden', 3, 3, 1))
        self.look(1, 'stay'); self.assertEqual((self.c.reporters(tag(1))['people'], self.c.person(C.player(me(1)))['reported']), ([], 0)); self.c.decide(tag(1), 'back'); self.assertEqual(stood(), was)
        # Who has said another thing meanwhile, or has deleted all of his, has not said it any more; who reports it again has done so once, and a new one is one more.
        self.look(1, 'stay'); self.do(73, 'judge', id=tag(1), up=True); self.do(75, 'judge', id=tag(1)); self.do(70, 'forget'); self.assertNotIn(C.player(me(70)), str(self.c.undo)); self.reported(1, 71, 77); self.c.decide(tag(1), 'back')
        self.assertEqual({(p['player'], p.get('report'), p.get('down')) for p in self.c.reporters(tag(1))['people']}, {(C.player(me(n)), a, b) for n, a, b in ((71, 1, None), (72, 1, None), (77, 1, None), (76, None, 1))}); self.assertEqual((self.his(1, 1)['state'], self.c.thing(tag(1))['down']), ('hidden', 1))
        # One that came from the network of its maker is known for that also when it comes back.
        self.look(1, 'stay'); self.mark(1, 2, who=net(72)); self.do(78, 'led', who=net(72), id=tag(1)); self.c.decide(tag(1), 'back'); self.assertEqual(self.c.value("SELECT net FROM voices WHERE thing=? AND what='report' AND player=?", tag(1), C.player(me(72))), 'own')
        # And what goes for good takes it along.
        self.look(1, 'stay'); self.look(1, 'go'); self.t += 3601; self.c.sweep(); self.assertEqual(self.c.undo, {})

    def test_who_has_back_what_was_taken_from_him_is_none_of_whom_something_was_taken(self):
        [self.mark(1, i, '') for i in (1, 2)]; self.days(31); self.c.sweep(); self.mark(1, 3); was = self.c.person(C.player(me(1))); self.assertEqual((was['sent'], was['away']), (1, 0))
        for do, away in (('go', 1), ('all', 3)):
            self.look(1, do); self.assertEqual(self.c.person(C.player(me(1)))['away'], away); self.c.decide(tag(1), 'back'); self.assertEqual((self.c.person(C.player(me(1))), self.people('bad'), set(self.marks())), (was, [], {1, 2, 3}), do)
        # Also of what he has taken back himself in between.
        self.look(1, 'all'); self.do(1, 'out', id=tag(2)); self.c.decide(tag(1), 'back'); self.assertEqual((self.c.person(C.player(me(1))), set(self.marks())), (was, {1, 3}))

    def test_the_owner_sees_who_reported_it(self):
        self.old(*range(70, 76)); self.mark(1, 1); self.mark(1, 2); self.do(70, 'name', name='小明'); self.mark(70, 60, x=9000); self.reported(1); a = self.c.reporters(tag(1))['people']
        self.assertEqual({p['player'] for p in a}, {C.player(me(n)) for n in (70, 71, 72)}); self.assertEqual({(p['by'], p['sent']) for p in a}, {('小明', 1), ('', 0)}); self.assertEqual(self.c.reporters(tag(2))['people'], [])
        self.mark(3, 5); self.do(74, 'judge', id=tag(5), up=True); [self.do(n, 'judge', id=tag(5), up=False) for n in (70, 73)]; self.reported(5); self.assertEqual({(p['player'], p.get('report'), p.get('down')) for p in self.c.reporters(tag(5))['people']}, {(C.player(me(n)), a, b) for n, a, b in ((70, 1, 1), (71, 1, None), (72, 1, None), (73, None, 1))}, 'and who called it useless')
        # What one says who is shut out is not held against anybody.
        self.c.let(C.player(me(70)), True); self.reported(2, 70); self.assertEqual(self.c.person(C.player(me(1)))['reported'], 1); self.reported(2, 71); self.assertEqual(self.c.person(C.player(me(1)))['reported'], 2)

    def test_when_three_are_hidden_the_rest_waits_for_the_owner(self):
        self.old(1, 2, *range(70, 75)); [self.mark(1, i) for i in range(1, 7)]; self.mark(2, 9); self.do(1, 'say', id=tag(20), of=tag(9), words='对')
        self.reported(1); self.reported(2); self.assertEqual(set(self.marks()), {3, 4, 5, 6, 9}); self.do(1, 'out', id=tag(1)); self.reported(3)
        l = self.marks(); self.assertEqual((set(l), 'says' in l[9]), ({9}, False), 'one taken back in between counts'); self.assertEqual({t['state'] for t in self.do(1, 'mine')['mine']}, {'hidden'})
        self.assertEqual((self.mark(1, 7), self.do(1, 'say', id=tag(21), of=tag(9), words='好')), ({'ok': 1, 'state': 'hidden'},) * 2); self.assertEqual(self.mark(1, 6, READY2)['state'], 'hidden'); self.assertEqual(set(self.marks()), {9})
        p, = self.people('waits'); self.assertEqual({k: p[k] for k in ('sent', 'reported', 'away', 'shut')}, {'sent': 9, 'reported': 3, 'away': 0, 'shut': 2})
        self.assertEqual(len(self.c.one_person(p['player'])['all']), 8)
        # One press for all of it, and it does not begin again by itself.
        self.c.let(p['player'], False); self.assertEqual(set(self.marks()), {2, 3, 4, 5, 6, 7, 9}); self.assertEqual(self.mark(1, 8)['state'], 'lit'); [self.reported(i) for i in range(2, 8)]; self.assertEqual(set(self.marks()), set(range(2, 10)), 'nor by the same reports')
        # Not by those who only find it of no use, which hides what the owner has not seen.
        for i in (7, 8): [self.do(n, 'judge', id=tag(i), up=False) for n in range(70, 75)]
        self.assertEqual(set(self.marks()), {2, 3, 4, 5, 6, 7, 9})
        # By three new ones it does, and what the owner has let out stays.
        [self.mark(1, i) for i in range(10, 14)]; [self.reported(i) for i in (10, 11, 12)]; self.assertEqual((set(self.marks()), self.c.person(p['player'])['shut']), ({2, 3, 4, 5, 6, 7, 9}, 2))

    def test_what_was_of_use_to_others_does_not_wait(self):
        self.old(1, *range(60, 80)); [self.mark(1, i, who=net(5)) for i in range(1, 9)]
        self.do(60, 'led', id=tag(4)); self.do(61, 'judge', id=tag(5), up=True); self.do(62, 'judge', id=tag(6), up=False)
        # Not by the thanks of another number in his own network, nor by one made a moment ago.
        self.do(63, 'led', who=net(5), id=tag(7)); self.do(100, 'led', id=tag(8))
        # Nor by one that came from there before he did, once it is known for his.
        self.do(64, 'led', who=net(6), id=tag(8)); self.mark(1, 20, who=net(6)); self.do(65, 'led', who=net(6), id=tag(8)); self.assertEqual(self.c.nets_of(tag(8), 'led'), 1)
        [self.reported(i) for i in (1, 2, 3)]; self.assertEqual((set(self.marks()), self.his(1, 4)['state'], self.his(1, 7)['state'], self.c.person(C.player(me(1)))['shut']), ({4, 5}, 'lit', 'hidden', 2)); self.assertEqual(self.mark(1, 9)['state'], 'hidden', 'what he puts down later waits')
        self.assertEqual(self.mark(1, 4, READY2)['state'], 'hidden', 'and what he makes something else of')

    def test_who_only_waited_and_has_deleted_all_is_nobody_after_thirty_days(self):
        self.old(1, 2, 70, 71, 72); [self.mark(n, 10 * n + i) for n in (1, 2) for i in range(3)]; [self.reported(10 * n + i) for n in (1, 2) for i in range(3)]; self.do(1, 'forget'); self.c.let(C.player(me(3)), True) if self.mark(3, 50)['ok'] else None; self.do(3, 'forget')
        there = lambda: {n for n in (1, 2, 3) if self.c.one('SELECT 1 FROM players WHERE id=?', C.player(me(n)))}
        self.days(29); self.c.sweep(); self.assertEqual(there(), {1, 2, 3}); self.days(1.1); self.c.sweep(); self.assertEqual(there(), {2, 3}, 'not who has something here still, nor who was shut out')

    def test_who_waited_and_has_taken_back_his_own_still_has_his_votes(self):
        self.old(1, 60, 61, 70, 71, 72); [self.mark(1, i) for i in (1, 2, 3)]; self.mark(2, 9); [self.do(n, 'judge', id=tag(9), up=True) for n in (1, 60, 61)]; [self.reported(i) for i in (1, 2, 3)]; [self.do(1, 'out', id=tag(i)) for i in (1, 2, 3)]
        self.days(31); self.c.sweep(); self.assertEqual(self.c.nets_of(tag(9), 'up'), 3); self.do(1, 'judge', id=tag(9)); self.c.sweep(); self.assertEqual(self.c.value('SELECT shut FROM players WHERE id=?', C.player(me(1))), 0)

    def test_nobody_who_is_shut_out_drops_off_the_owners_page(self):
        self.old(70, 71, 72); self.mark(1, 1, who=net(5)); self.mark(2, 2, who=net(5)); a, b = C.player(me(1)), C.player(me(2)); self.c.let(a, True); self.c.let_net(b, True); self.mark(3, 3, x=9000); [self.mark(n, n, x=1000 * n) for n in range(100, 170)]
        listed = lambda: [p['player'] for k in ('waits', 'shut', 'bad') for p in self.people(k)]
        # Reported by one it was not hidden: nothing to look at yet.
        self.reported(3, 70); self.assertEqual(listed(), [a]); self.t += 60; [self.look(n, 'go') for n in range(100, 170)]; self.reported(3)
        l = listed(); self.assertEqual((l[0], len(l), len(set(l)), C.player(me(3)) in l), (a, 72, 72, True)); self.assertEqual([len(self.c.people(k)['people']) for k in ('shut', 'bad')], [1, C.AT_A_LOOK])
        # As many as there are, he comes to all of them.
        [self.c.let(C.player(me(n)), True) for n in range(100, 170)]; self.assertEqual({p['player'] for p in self.people('shut')}, {a} | {C.player(me(n)) for n in range(100, 170)}); self.assertEqual(len(self.people('bad')), 1)
        # A network that is shut has one there who opens it, also when the one it was shut for has been let in, and has deleted all.
        self.c.let(a, False); self.do(1, 'forget'); self.do(2, 'forget'); p, = [p for p in self.people('shut') if p['until']]; self.assertIn(p['player'], (a, b)); self.assertEqual({o['player'] for o in self.c.one_person(p['player'])['others']} | {p['player']}, {a, b}); self.c.let_net(p['player'], False); self.assertEqual(len(self.people('shut')), 70)

    def test_a_network_with_very_many_numbers_is_one_line_on_the_owners_page(self):
        there = self.c.of_net(net(5)); self.c.db.execute('BEGIN'); self.c.db.executemany('INSERT INTO players(id,since) VALUES(?,?)', [(net(i), self.t) for i in range(5000)]); self.c.db.executemany('INSERT INTO sent(id,player,net,at) VALUES(?,?,?,?)', [(tag(i * 10 + k), net(i), there, self.t + i) for i in range(5000) for k in range(3)]); self.c.db.execute('COMMIT')
        self.c.let(net(1), True); self.c.let_net(net(2), True); begun = time.monotonic(); l = [self.people(k) for k in ('waits', 'shut', 'bad')]; self.assertEqual([[p['player'] for p in v] for v in l], [[], [net(1)], []]); self.assertEqual(len(self.c.one_person(net(1))['others']), C.AT_A_LOOK); self.assertLess(time.monotonic() - begun, 1)

    def test_what_the_owner_knows_of_who_comes_back(self):
        self.old(70, 71, 72); self.mark(1, 1, who=net(5)); self.mark(1, 2, who=net(5)); self.mark(1, 1, READY2, who=net(6)); self.mark(3, 3, who=net(5)); self.do(6, 'lost', who=net(5), **PLACE, lost=True); self.do(4, 'judge', who=net(5), id=tag(1), up=True); self.walk(5, 50, who=net(5)); self.reported(2); self.look(1, 'go')
        a, b = C.player(me(1)), C.player(me(3)); p, = self.people('bad'); self.assertEqual(p['player'], a)
        self.assertEqual({k: p[k] for k in ('sent', 'reported', 'away', 'shut', 'again', 'until')}, {'sent': 2, 'reported': 1, 'away': 1, 'shut': 0, 'again': False, 'until': None}); self.assertEqual([o['player'] for o in self.c.one_person(a)['others']], [b], 'who only judges, walks or looks for something is not written down')
        self.c.decide(tag(1), 'back'); self.assertEqual(self.c.person(a)['away'], 0)
        # Nothing of what is kept or given out is what came in, and after 30 days it is gone.
        kept = str([tuple(r) for r in self.c.all('SELECT * FROM sent')]); self.assertNotIn(net(5), kept)
        self.change(1, 8, {'gone': True}, who=net(5)); self.do(1, 'say', who=net(5), id=tag(9), **PLACE, words='好'); self.assertEqual([r[0] for r in self.c.all("SELECT what FROM things WHERE net<>''")], ['change'], 'where it is needed to count, and nowhere else')
        for q in ('SELECT net FROM things', 'SELECT net FROM walks', 'SELECT net FROM voices', 'SELECT net FROM seeks', 'SELECT net FROM trails'): self.assertFalse({r[0] for r in self.c.all(q)} & {self.c.of_net(net(5))}, q)
        self.do(1, 'forget'); self.assertEqual(self.c.person(a)['sent'], 4, 'one press does not do away with it'); self.days(30.1); self.c.sweep(); self.assertEqual(self.c.value("SELECT count(*) FROM sent WHERE at<=?", self.t - 30 * C.DAY), 0); self.assertEqual(self.c.person(a)['sent'], 0)

    def test_a_network_is_gone_from_the_disk_and_from_what_can_be_taken_back(self):
        self.mark(1, 1); self.mark(2, 2); self.look(2, 'barred'); here = [self.c.of_net(net(n)) for n in (1, 2)]; self.do(1, 'forget')
        disk = lambda: b''.join(p.read_bytes() for p in pathlib.Path(self.dir, 'kept').glob('commons.db*')); self.assertIn(here[0].encode(), disk())
        for _ in range(32): self.days(1); self.mark(5, 50, str(self.t % 97)); self.c.sweep()
        for h in here: self.assertNotIn(h.encode(), disk()); self.assertNotIn(h, str(self.c.undo))
        self.c.decide(tag(2), 'back'); self.assertEqual(self.c.thing(tag(2))['barred'], 0, 'the rest can still be')

    def test_who_is_shut_out_and_then_his_network(self):
        self.mark(9, 90, x=5000); self.mark(1, 1, who=net(5)); a, b = C.player(me(1)), C.player(me(2)); self.c.let(a, True); self.assertIn(1, self.marks(), 'what he has put down is another question')
        way = [{'chart': 'g', 'grid': 1, 'x': i, 'y': 2} for i in (1, 2)]
        def all(n, i, who): return [self.mark(n, i, who=who), self.do(n, 'say', who, id=tag(i + 1), of=tag(90), words='好'), self.do(n, 'route', who, id=tag(i + 2), game='silver', stops=way), self.do(n, 'map', who, id=tag(i + 3), game='silver', map=self.a_map()), self.do(n, 'name', who, name='我'), self.change(n, i + 4, {'gone': True}, who)]
        self.assertEqual({r.get('why') for r in all(1, 10, net(5))}, {'shut'})
        # All else goes on.
        self.assertEqual([self.do(1, 'lost', net(5), **PLACE, lost=True)['ok'], self.do(1, 'judge', net(5), id=tag(90), up=True)['ok'], self.do(1, 'led', net(5), id=tag(90))['ok'], self.do(1, 'mine', net(5))['ok'], self.do(1, 'out', net(5), id=tag(1))['ok'], self.walk(1, 60, who=net(5))['ok']], [1] * 6)
        self.assertRaises(C.No, self.c.let_net, a, True)
        # From elsewhere, or before anybody was shut out there, no network can be shut.
        self.mark(3, 30, who=net(6)); self.assertRaises(C.No, self.c.let_net, C.player(me(3)), True)
        self.assertEqual(self.mark(2, 2, who=net(5))['ok'], 1); self.assertTrue(self.person(2)['again']); self.c.let_net(b, True); self.assertEqual(self.person(2)['until'], self.t + 7 * C.DAY)
        self.assertEqual({r.get('why') for n in (2, 4) for r in all(n, 20 + 10 * n, net(5))}, {'net'}); self.assertEqual(self.mark(4, 31, who=net(7))['ok'], 1); self.assertEqual(self.do(4, 'judge', net(5), id=tag(90), up=True)['ok'], 1)
        self.days(6.9); self.assertEqual(self.mark(5, 32, who=net(5))['why'], 'net'); self.days(.2); self.assertEqual(self.mark(5, 32, who=net(5))['ok'], 1, 'it opens by itself'); self.assertEqual(self.mark(1, 33, who=net(5))['why'], 'shut')
        self.c.let_net(b, True); self.c.let_net(b, False); self.assertEqual(self.mark(2, 34, who=net(5))['ok'], 1); self.do(1, 'forget'); self.assertEqual(self.mark(1, 33)['why'], 'shut', 'nor does that let him in'); self.c.let(a, False); self.assertEqual(self.mark(1, 33)['ok'], 1)

    def test_who_deleted_all_of_his_can_still_be_shut_out(self):
        self.mark(1, 1, who=net(5)); self.do(1, 'forget'); self.mark(2, 2, who=net(5)); self.c.let(C.player(me(1)), True); self.assertTrue(self.person(2)['again']); self.assertRaises(C.No, self.c.let, 'f' * 32, True)

    def test_reports_of_who_is_shut_out_hide_nothing(self):
        self.old(70, 71, 72); self.mark(1, 1); self.c.let(C.player(me(70)), True); self.reported(1); self.assertIn(1, self.marks())

    def test_all_of_one_player_in_one_game_has_the_same_mark(self):
        self.mark(1, 1); self.do(1, 'name', name='阿德'); self.mark(2, 2); self.do(1, 'say', id=tag(3), of=tag(2), words='对'); self.do(1, 'say', id=tag(4), **PLACE, words='在下面'); self.do(1, 'map', id=tag(5), game='silver', map=self.a_map()); self.do(1, 'route', id=tag(6), game='genshin', stops=[{'chart': 'g', 'grid': 1, 'x': i, 'y': 2} for i in (1, 2)])
        f = self.files(); m = {o['id']: o for o in f['marks']}; his = m[tag(1)]['who']; self.assertRegex(his, '^[0-9a-f]{16}$')
        self.assertEqual({his}, {m[tag(2)]['says'][0]['who'], f['says'][0]['says'][0]['who'], f['maps'][0]['who']}); self.assertNotEqual(self.files('genshin')['routes'][0]['who'], his, 'in another game another'); self.assertNotEqual(m[tag(2)]['who'], his); self.assertNotIn(his, C.player(me(1)))
        self.useful(1); self.do(1, 'name', name=''); self.days(1.1); self.assertEqual(self.edition()['marks'][0]['who'], his)

    def test_only_he_can_change_it(self):
        self.mark(1, 1); self.assertEqual(self.mark(2, 1, READY2)['why'], 'id'); self.assertEqual(self.do(2, 'out', id=tag(1))['ok'], 0)
        self.assertEqual(self.do(2, 'route', id=tag(1), game='silver', stops=[{'chart': 'g', 'grid': 1, 'x': 0, 'y': 0}] * 2)['why'], 'id'); self.assertEqual(self.marks()[1]['words'], READY); self.assertEqual(self.do(2, 'mine')['mine'], [])

    def test_the_same_twice_is_once(self):
        o = {'do': 'mark', 'id': tag(1), 'game': 'silver', 'chart': 'g', 'grid': 1, 'x': 1, 'y': 2, 'kind': 'sign.eye', 'words': READY}
        self.assertEqual(self.many(1, o, o), [{'ok': 1, 'state': 'lit'}] * 2); self.do(2, 'judge', id=tag(1), up=True); self.many(1, o); self.assertEqual(self.marks()[1]['up'], 1, 'and keeps its voices')
        self.many(1, o | {'words': READY2}); self.assertEqual(self.marks()[1]['up'], 0, 'voices were for other words')

    def test_grid_is_required_and_bounded_everywhere_it_is_read(self):
        mark = {'id': tag(1), 'game': 'silver', 'chart': 'g', 'x': 0, 'y': 0, 'kind': 'sign.eye', 'words': READY}
        self.assertEqual(self.do(1, 'mark', **mark)['why'], 'grid')
        self.assertEqual(self.do(1, 'route', id=tag(2), game='silver', stops=[{'chart': 'g', 'x': 0, 'y': 0}] * 2)['why'], 'grid')
        walk = told(1, 3); walk.pop('grid')
        self.assertEqual(self.c.walked(net(1), net(1), {'walks': [walk]})['did'][0]['why'], 'grid')
        for i, bad in enumerate((0, -1, 1.5, True, '1', 1000001), 4):
            self.assertEqual(self.mark(1, i, grid=bad)['why'], 'grid')
            self.assertEqual(self.do(1, 'route', id=tag(100 + i), game='silver', stops=[{'chart': 'g', 'grid': bad, 'x': 0, 'y': 0}] * 2)['why'], 'grid')
            self.assertEqual(self.walk(1, 1000 + i, grid=bad)['why'], 'grid')

    def test_marks_in_different_grids_are_different_spots_and_blocks(self):
        self.mark(1, 1, x=5, y=5, grid=1); self.mark(2, 2, x=5, y=5, grid=2)
        f = self.files(); self.assertEqual(set(self.marks()), {1, 2}); self.assertEqual({(b['chart'], b['grid']) for b in f['marks_in']}, {('g', 1), ('g', 2)})

    def test_bad_plugins_are_refused_and_swept_without_touching_other_ways(self):
        other = [(0, 0), (0, 60), (20, 60), (20, 20)]
        self.walk(1, 1, plugin='bad'); self.walk(2, 2, other, plugin='good')
        self.numbers['bad_plugins'] = {'silver': ['bad']}
        self.assertEqual(self.walk(3, 3, plugin='bad')['why'], 'plugin')
        self.c.sweep(); self.assertEqual(self.c.value('SELECT count(*) FROM walks'), 1); self.assertEqual(self.c.told('walks', 0), self.c.value('SELECT coalesce(sum(length(body)),0) FROM walks'))
        f = self.files(); self.assertNotIn(tag(1), self.ways()); self.assertIn(tag(2), self.ways())
        public = ''.join(p.read_text(errors='ignore') for p in self.at('silver').glob('*.json')); self.assertNotIn('bad', public)

    def test_trails_and_joined_ways_never_cross_grids(self):
        line = [(0, 0), (0, 60), (20, 60), (20, 20)]
        self.walk(1, 1, line, grid=1); self.walk(2, 2, line, grid=2)
        self.assertEqual(self.c.value('SELECT count(*) FROM trails'), 2); self.assertEqual({r['grid'] for r in self.c.all('SELECT * FROM trails')}, {1, 2})
        self.walk(3, 3, line, grid=2); w = self.ways(); self.assertTrue(all(len(k) == 16 for k in w)); self.assertEqual(set(w), {tag(1), tag(2)})
        # Most stood on the second grid: the way on the first says where it lies, and all shares are of one whole.
        self.assertEqual([(b['chart'], b['grid']) for b in self.files()['ground_in']], [('g', 2)]); self.assertEqual((w[tag(1)]['chart'], w[tag(1)]['grid']), ('g', 1)); self.assertNotIn('grid', w[tag(2)]); self.assertNotIn('chart', w[tag(2)])
        self.assertLessEqual(sum(v['share'] for v in w.values()), 1.0001)
        # Another place beside, reached in the second grid, may be gone to over ways of that grid alone.
        self.walk(4, 4, [(0, 5), (0, 60), (20, 60), (40, 60), (40, 30)], place='p2', grid=2)
        t = {r['id']: r['grid'] for r in self.c.all('SELECT id, grid FROM trails')}
        for g in self.files()['ground']:
            for k in g.get('ways', []): self.assertEqual(len({t[i] for i in C.re.split('[+-]', k['id'])}), 1)
        for r in self.c.all('SELECT * FROM trails'):
            for k, _ in self.c.guesses('silver', r, 1000): self.assertEqual(len({t[i] for i in C.re.split('[+-]', k)}), 1)

    def test_a_place_that_no_map_had_is_another_in_another_grid(self):
        for n, g in ((1, 1), (2, 1), (3, 2)): self.assertEqual(self.walk(n, n, place=None, kind='箱子', grid=g)['ok'], 1)
        self.assertEqual(sorted(r[0] for r in self.c.all('SELECT grid FROM found')), [1, 2]); self.assertEqual({(b['grid'], b['number']) for b in self.files()['ground_in']}, {(1, 1), (2, 1)})

    def test_where_one_stands_is_told_only_when_they_agree(self):
        for n, d in enumerate((0, 6, -6, 6, -6), 1): self.walk(n, n, [(x + d, y) for x, y in DOOR])
        self.assertNotIn('stand', self.place())

    def test_led_way_from_another_grid_does_not_count(self):
        line = [(0, 0), (0, 60), (20, 60), (20, 20)]
        self.walk(1, 1, line, grid=1); self.assertEqual(self.walk(2, 2, line, grid=2, led=tag(1))['ok'], 1)
        self.assertEqual(self.c.one('SELECT led FROM walks WHERE id=?', tag(2))['led'], '')
        self.assertEqual(self.walk(3, 3, None, grid=2, what='later', led=tag(1))['why'], 'grid')

    def test_he_hears_of_what_he_put_down_on_another_pc(self):
        self.mark(1, 1); self.do(1, 'say', id=tag(2), of=tag(1), words='对')
        there = {t['id']: t for t in self.do(1, 'mine')['mine']}
        self.assertEqual((there[tag(1)]['what'], there[tag(1)]['game'], 'words' in there[tag(1)]), ('mark', 'silver', False))
        self.assertEqual([there[tag(2)][k] for k in ('what', 'game', 'of', 'words')], ['say', 'silver', tag(1), '对'])

    def test_it_burns_as_long_as_nobody_puts_it_out(self):
        self.mark(1, 1); self.days(1000); self.assertIn(1, self.marks()); self.do(1, 'out', id=tag(1)); self.assertEqual(self.marks(), {}); self.assertEqual(self.mark(1, 1)['state'], 'lit')

    def test_he_takes_all_of_it_back(self):
        self.mark(1, 1, photo=b64(jpeg())); self.mark(2, 3); self.do(1, 'name', name='阿德'); self.do(1, 'judge', id=tag(3), up=True); self.do(1, 'led', id=tag(3)); self.do(1, 'say', id=tag(50), of=tag(3), words=OWN); self.do(2, 'say', id=tag(51), of=tag(1), words=READY); self.do(1, 'report', id=tag(3))
        self.assertEqual(self.do(1, 'forget')['ok'], 1); l = self.marks(); self.assertEqual((set(l), l[3]['up'], 'says' in l[3], self.do(2, 'mine')['led']), ({3}, 0, False, 0))
        for t in ('players', 'things', 'voices'):
            all = str([tuple(r) for r in self.c.all(f'SELECT * FROM {t}')]); self.assertNotIn(C.player(me(1)), all, t); self.assertNotIn(tag(1), all, t)
        self.c.db.execute('PRAGMA wal_checkpoint(TRUNCATE)'); self.assertNotIn(OWN.encode(), pathlib.Path(self.dir, 'kept/commons.db').read_bytes(), 'nor on the disk'); self.assertEqual(os.listdir(os.path.join(self.dir, 'kept/photos')), [])

    # ---- words, routes, maps

    def test_a_name_is_his_own_words(self):
        self.mark(1, 1); self.assertEqual(self.do(1, 'name', name=' 阿\u202e德\u200b ')['state'], 'lit'); self.assertEqual(self.marks()[1]['by'], '阿德')

    LOCKS = {'salt': '1' * 32, 'proof': '2' * 64, 'box': '3' * C.BOX, 'spare': '4' * 64, 'spare_box': '5' * C.BOX}
    def as_(self, n, key, do, **o): return self.many(n, {'do': do, **o}, key=key)[0]

    def test_an_account_is_his_by_password_alone(self):
        join = lambda n, user, name='', **o: self.as_(n, None, 'join', user=user, name=name, **self.LOCKS | o); enter = lambda user='ade2027', **o: self.as_(99, None, 'enter', user=user, **o)
        self.assertEqual([self.as_(1, None, *o)['why'] for o in (('judge',), ('kept',), ('name',))], ['join'] * 3, 'without one he shares nothing')
        self.assertEqual([join(1, u)['why'] for u in ('', 'abc', 'a' * 17, '阿德阿德', 'Ade2027', 'a de2', 'ade\n1', 7, None)], ['user'] * 9)
        self.t += 3600; self.assertEqual((join(1, 'ade2027', '傻逼')['why'], join(1, 'ade2027', proof='x')['why']), ('rude', 'proof')); a = join(1, 'ade2027', '阿德')['key']
        self.assertEqual((join(2, 'ade2027')['why'], self.as_(1, a, 'join', user='another', **self.LOCKS)['why']), ('taken', 'has'))
        # His number alone opens nothing, and neither does a wrong word.
        self.assertEqual([self.as_(1, k, 'mine').get('why') for k in (None, 'x', a)], ['key', 'key', None])
        self.assertEqual((enter(), enter(proof='0' * 64)['why'], enter(spare='2' * 64)['why']), ({'ok': 1, 'salt': '1' * 32}, 'word', 'word'))
        b, c = enter(proof='2' * 64), enter(spare='4' * 64); self.assertEqual((b['box'], b['name'], c['box']), ('3' * C.BOX, '阿德', '5' * C.BOX)); self.assertEqual(len({a, b['key'], c['key']}), 3)
        # Whoever asks for somebody who is not there cannot tell: a salt that stays the same, and then the wrong word.
        x = enter('nobody'); self.assertEqual((sorted(x), len(x['salt']), x, enter('nobody2') == x, enter('nobody', proof='2' * 64)['why'], enter('no body', proof='2' * 64)['why']), (['ok', 'salt'], 32, enter('nobody'), False, 'word', 'word'))
        self.many(1, {'do': 'leave', 'key': c['key']}, key=a); self.assertEqual([self.as_(1, k, 'mine')['ok'] for k in (a, b['key'], c['key'])], [1, 1, 0])
        # Another password: all others have to sign in again, and the old one opens nothing.
        d = self.as_(1, a, 'lock', **self.LOCKS | {'proof': '6' * 64})['key']; self.assertEqual([self.as_(1, k, 'mine')['ok'] for k in (a, b['key'], d)], [0, 0, 1]); self.assertEqual((enter(proof='2' * 64)['why'], enter(proof='6' * 64)['ok']), ('word', 1))
        self.assertEqual(self.as_(1, d, 'forget')['ok'], 1); self.assertEqual((enter(proof='6' * 64)['why'], self.c.value('SELECT count(*) FROM keys'), join(2, 'ade2027')['ok']), ('word', 0, 1))

    def test_nobody_tries_all_passwords(self):
        self.as_(1, None, 'join', user='ade2027', **self.LOCKS); tried = lambda n: self.as_(n, None, 'enter', user='ade2027', proof='0' * 64)['why']
        self.assertEqual([tried(n) for n in range(100, 161)], ['word'] * 60 + ['often'], 'from many addresses'); self.t += 3600
        self.assertEqual([self.c.orders(net(n), net(7), {'me': me(200 + i), 'do': [{'do': 'enter', 'user': 'x'}]})['did'][0]['why'] for n, i in ((7, i) for i in range(31))], ['word'] * 30 + ['often'], 'from one, each time as another')

    def test_who_tries_names_learns_nothing(self):
        self.as_(1, None, 'join', user='ade2027', **self.LOCKS); ask = lambda user, **o: self.as_(99, None, 'enter', user=user, **o)
        for o in ({'proof': None}, {'proof': 5}, {'spare': None}, {'spare': []}, {'proof': '0' * 64}, {'spare': '\ud800'}, {}): a, b = ask('ade2027', **o), ask('nobody', **o); self.assertEqual((sorted(a), a.get('why')), (sorted(b), b.get('why')), o)
        self.t += 3600; tried = lambda user: [self.as_(n, None, 'enter', user=user, proof='0' * 64)['why'] for n in range(100, 161)]; self.assertEqual(tried('ade2027'), tried('nobody'), 'also how often')
        # Whoever may not take another name does not hear which are taken.
        self.as_(2, None, 'join', user='ming', **self.LOCKS); self.assertEqual([self.do(2, 'name', user=u)['why'] for u in ('ade2027', 'nobody')], ['early'] * 2)

    def test_wrong_passwords_keep_nobody_from_his_words(self):
        self.as_(1, None, 'join', user='ade2027', **self.LOCKS)
        for n in range(100, 200): self.as_(n, None, 'enter', user='ade2027', **{('proof', 'spare')[n % 2]: '0' * 64})
        for n in range(200, 240): self.as_(n, None, 'enter', user='ade2027', proof='0' * 64)
        self.assertEqual((self.as_(99, None, 'enter', user='ade2027', proof='2' * 64)['why'], self.as_(99, None, 'enter', user='ade2027', spare='4' * 64)['ok']), ('often', 1))

    def test_a_device_that_is_not_used_any_more_is_signed_out(self):
        a = self.as_(1, None, 'join', user='ade2027', **self.LOCKS)['key']; b = self.as_(1, None, 'enter', user='ade2027', proof='2' * 64)['key']
        for _ in range(4): self.days(50); self.assertEqual(self.as_(1, a, 'mine')['ok'], 1); self.c.sweep()
        self.assertEqual([self.as_(1, k, 'mine').get('why') for k in (a, b)], [None, 'key'])

    def test_one_request_has_one_large_answer(self):
        self.do(1, 'keep', game='silver', was=0, body=b64(b'a')); self.assertEqual([r.get('why') for r in self.many(1, *[{'do': 'kept', 'have': {}}] * 50)], [None] + ['again'] * 49)
        self.assertEqual([r.get('why') for r in self.many(1, {'do': 'like', 'game': 'silver', 'map': 'ours', 'up': True}, {'do': 'mine'}, {'do': 'mine'})], [None, None, 'again'])

    def test_one_network_fills_nothing(self):
        big = b64(bytes(700 << 10)); keep = lambda n, was=0, who=net(7), **o: self.do(n, 'keep', who, **{'game': 'silver', 'was': was, 'body': big} | o).get('why'); self.numbers |= {'net_mb_day': 2}
        self.assertEqual([keep(n) for n in (1, 2, 3)] + [keep(1, 1), keep(4, who=net(8))], [None, None, 'room', None, None], 'the same again takes no more')
        m = self.a_map(places={f'm/{i}': {'kind': 'm/k', 'x': 1, 'y': 2, 'tip': 'x' * 1000} for i in range(900)}); self.assertEqual([self.do(n, 'map', net(w), id=tag(n), game='silver', map=m).get('why') for n, w in ((5, 7), (6, 9))], ['room', None])
        # All records together have an end too, and who is shut out gets no more and leaves room.
        self.numbers |= {'records_mb': 2, 'net_mb_day': 60}; self.assertEqual(keep(2, 1, body=b64(bytes(740 << 10))), 'room'); self.look(6, 'all'); self.assertEqual(keep(6), 'shut')
        self.mark(1, 20); self.look(20, 'all'); self.assertEqual((keep(2, 1, body=b64(bytes(740 << 10))), self.do(1, 'kept', have={'silver': 2})['kept']), (None, {'silver': {'number': 3, 'body': ''}}))
        self.assertEqual(self.c.told('records', 0), self.c.value('SELECT sum(length(body)) FROM records')); self.do(2, 'forget'); self.do(4, 'forget'); self.assertEqual(self.c.told('records', 0), 0)
        self.numbers |= {'joins_net_day': 3, 'things_net_day': 3, 'address_new_day': 99}; join = lambda n, w: self.c.orders(net(n), net(w), {'me': me(n), 'do': [{'do': 'join', 'user': f'user{n}', **self.LOCKS}]})['did'][0].get('why')
        self.assertEqual([join(n, 30) for n in range(300, 304)] + [join(305, 31)], [None] * 3 + ['often', None])
        put = lambda n, w, id: self.c.orders(net(n), net(w), {'me': me(n), 'key': C.sha(f'key {n}'), 'do': [{'do': 'mark', 'id': tag(id), 'game': 'silver', 'chart': 'g', 'grid': 1, 'x': id * 50, 'y': 0, 'kind': 'sign.eye', 'words': READY}]})['did'][0].get('why')
        for n in (50, 51): self.do(n, 'mine')
        self.assertEqual([put(50 + i % 2, 32, 400 + i) for i in range(4)] + [put(50, 33, 410)], [None] * 3 + ['often', None])

    def test_records_are_kept_for_all_his_devices(self):
        keep = lambda was, t, n=1, game='silver': (r := self.do(n, 'keep', game=game, was=was, body=b64(t))).get('number') or r['why']; kept = lambda n=1, **o: self.do(n, 'kept', **{'have': {}} | o)
        self.assertEqual((keep(0, b'a'), keep(0, b'b'), keep(1, b'b'), keep(5, b'c'), keep(0, b'x', game='nothing')), (1, 'old', 2, 'old', 'game'))
        self.assertEqual((kept()['kept'], kept(2)['kept'], kept(have={'silver': 2})['kept']), ({'silver': {'number': 2, 'body': b64(b'b')}}, {}, {}))
        keep(0, b'g', game='genshin'); r = kept(first='silver'); self.assertEqual((list(r['kept']), r['more'], r['now']), (['silver'], 1, self.t)); self.assertEqual(list(kept(have={'silver': 2})['kept']), ['genshin'])
        self.assertEqual((keep(2, bytes(self.numbers['record_kb'] << 10)), self.do(1, 'keep', game='silver', was=2, body='?')['why']), ('large', 'body')); self.do(1, 'forget'); self.assertEqual(kept()['kept'], {})

    def test_what_he_signs_in_with_is_his_alone_and_told_to_nobody(self):
        self.mark(1, 1); self.mark(2, 2)
        def name(n, **o): self.t += 1800; r = self.do(n, 'name', **o); return r.get('why') or r['state']
        first = self.t; self.assertEqual(self.do(1, 'name', user='ade2027')['until'], first + 7 * C.DAY); m = self.do(1, 'mine'); self.assertEqual((m['until'], m['user'], m['name']), (first + 7 * C.DAY, 'ade2027', ''))
        self.assertEqual((name(2, user='ade2027'), name(2, user='ming'), name(2, user='hong'), name(1, user='ade2028'), name(1, user='ade2027')), ('taken', 'lit', 'early', 'early', 'lit'))
        # What the others see is free, also twice the same, and may change; only ours are ours.
        self.assertEqual([name(n, name=t) for n, t in ((1, '阿德'), (2, '阿德'), (1, '阿德 Kilo'), (1, ''), (1, '阿德'), (2, 'Buoy'), (2, '官 方'))], ['lit'] * 5 + ['kept'] * 2)
        self.useful(1); self.days(1.1); self.assertEqual(self.marks()[1]['by'], '阿德')
        for root, _, all in os.walk(self.c.public):
            for f in all: self.assertNotIn(b'ade2027', pathlib.Path(root, f).read_bytes(), f)
        self.days(7); self.assertEqual((name(1, user='ade2028'), name(2, user='ade2027')), ('lit', 'lit'), 'and the old one is free')
        self.do(1, 'forget'); self.mark(3, 3); self.assertEqual(name(3, user='ade2028'), 'lit')

    def test_comments(self):
        self.old(4); self.mark(1, 1); self.assertEqual(self.do(2, 'say', id=tag(10), of=tag(1), words=READY)['state'], 'lit'); self.assertEqual(self.do(3, 'say', id=tag(11), of=tag(1), words=OWN)['state'], 'lit'); self.do(4, 'judge', id=tag(11), up=True)
        self.assertEqual([(s['words'], s['up']) for s in self.marks()[1]['says']], [(OWN, 1), (READY, 0)], 'the most liked first'); self.assertEqual(self.do(4, 'say', id=tag(12), of=tag(10), words=READY)['why'], 'id', 'one level')
        self.assertEqual((self.do(2, 'say', id=tag(10), of=tag(1), words=READY)['ok'], self.do(2, 'say', id=tag(10), of=tag(1), words=OWN)['why'], self.do(2, 'say', id=tag(13), of=tag(1))['why']), (1, 'said', 'words'))
        for i in range(2): self.do(2, 'say', id=tag(20 + i), of=tag(1), words=READY2)
        self.assertEqual(self.do(2, 'say', id=tag(30), of=tag(1), words=READY2)['why'], 'full'); self.do(1, 'out', id=tag(1)); self.assertEqual(self.c.value('SELECT count(*) FROM things'), 0, 'with the mark its comments go')

    def test_the_first_to_come_do_not_have_the_last_word(self):
        self.c.n = {**self.c.n, 'says_most': 4}; self.old(9, 10, 11)
        for i in range(1, 5): self.do(i, 'say', id=tag(i), **PLACE, words=f'第 {i} 句'); self.t += 60
        self.do(9, 'judge', id=tag(1), up=True); self.assertEqual(self.do(5, 'say', id=tag(5), **PLACE, words='在上面')['ok'], 1); self.assertEqual([int(s['id'], 16) for s in self.on()['says']], [1, 5, 4, 3])
        for i in (3, 4, 5): self.do(9, 'judge', id=tag(i), up=True)
        self.assertEqual(self.do(6, 'say', id=tag(6), **PLACE, words='在里面')['why'], 'full')
        # Many numbers of one network, new ones or old, push nothing out that others found useful, and another network's word makes room.
        self.old(*range(20, 30)); [self.do(10, 'judge', id=tag(i), up=True) for i in (1, 3, 4, 5)]
        for n in [*range(20, 30), *range(100, 110)]: self.do(n, 'judge', who=net(7), id=tag(1), up=False)
        self.assertEqual(self.do(6, 'say', id=tag(6), **PLACE, words='在里面')['why'], 'full'); self.do(11, 'judge', id=tag(1), up=False); self.assertEqual(self.do(6, 'say', id=tag(6), **PLACE, words='在里面')['ok'], 1); self.assertEqual({int(s['id'], 16) for s in self.on()['says']}, {3, 4, 5, 6})

    def test_one_network_that_praises_its_own_closes_no_place(self):
        self.old(1, 2, 3, *range(100, 200)); [self.do(n, 'say', id=tag(n), **PLACE, words=f'第 {n} 句') for n in (1, 2, 3)]; self.t += 60
        for d in range(12):
            for n in range(100 + 6 * d, 106 + 6 * d): self.do(n, 'say', net(9), id=tag(n), **PLACE, words=f'第 {n} 句'); self.do(200 - n % 6 - 1, 'judge', net(9), id=tag(n), up=True); [self.do(100, 'judge', net(9), id=tag(i), up=False) for i in (1, 2, 3)]
            self.days(1)
        self.assertEqual(self.do(4, 'say', id=tag(4), **PLACE, words='在上面')['ok'], 1); l = [int(s['id'], 16) for s in self.on()['says']]; self.assertEqual((len(l), {1, 2, 3, 4} <= set(l)), (NUMBERS['says_most'], True))

    def test_one_network_says_only_so_much_about_one_place(self):
        got = [self.do(n, 'say', net(7), id=tag(n), **PLACE, words=f'第 {n} 句').get('why') for n in range(1, 10)]; self.assertEqual(got, [None] * NUMBERS['says_net_day'] + ['often'] * (9 - NUMBERS['says_net_day']))
        self.assertEqual([self.do(20, 'say', net(7), id=tag(20), **PLACE | {'place': 'p2'}, words='好')['ok'], self.do(21, 'say', id=tag(21), **PLACE, words='好')['ok']], [1, 1]); self.days(1); self.assertEqual(self.do(9, 'say', net(7), id=tag(9), **PLACE, words='好')['ok'], 1)

    def test_routes_and_their_codes(self):
        way = [{'chart': 'g', 'grid': 1, 'x': 1, 'y': 2, 'id': 'p/1', 'junk': 'x' * 99}, {'chart': 'g', 'grid': 1, 'x': 3, 'y': 4, 'z': 5, 'how': 'up'}]
        a, b = self.do(1, 'route', id=tag(1), game='silver', stops=way, loop=True), self.do(1, 'route', id=tag(2), game='silver', stops=way, name='我的路'); self.assertEqual((a['state'], b['state']), ('lit', 'lit')); self.assertRegex(a['code'], '^[2-9A-HJ-NP-Z]{8}$')
        f = self.files(); codes = lambda: json.loads(self.at('codes', self.list()['codes']).read_bytes()); self.assertEqual(codes(), {a['code']: ['silver', 'route', tag(1)], b['code']: ['silver', 'route', tag(2)]})
        self.assertEqual(f['read'](f['routes'][0]['file']), {'loop': True, 'stops': [{'chart': 'g', 'grid': 1, 'x': 1.0, 'y': 2.0, 'id': 'p/1'}, {'chart': 'g', 'grid': 1, 'x': 3.0, 'y': 4.0, 'z': 5.0, 'how': 'up'}]})
        self.assertEqual(self.do(1, 'route', id=tag(2), game='silver', stops=way[::-1], name='我的路'), {'ok': 1, 'state': 'lit', 'code': b['code']}, 'the code stays')
        for bad in ([], way[:1], way * NUMBERS['stops'], [{'chart': 'g'}] * 2, [way[0] | {'how': 'fly'}] * 2, 'x', [1, 2]): self.assertEqual(self.do(1, 'route', id=tag(3), game='silver', stops=bad)['ok'], 0)

    def test_as_large_as_it_says_and_no_larger(self):
        stop = {'chart': 'g', 'grid': 1, 'x': 1234.5, 'y': 2345.5}; route = lambda n: self.do(1, 'route', id=tag(1), game='silver', stops=[stop] * n)
        said = self.files()['numbers']; self.assertEqual((said['stops'], said['map_kb']), (NUMBERS['stops'], NUMBERS['map_kb']))
        self.assertEqual(route(said['stops'])['state'], 'lit'); self.assertEqual(route(said['stops'] + 1)['why'], 'large'); f = self.files(); self.assertEqual(len(f['read'](f['routes'][0]['file'])['stops']), said['stops'])
        places = lambda n: self.a_map(places={f'm/{i}': {'kind': 'm/k', 'x': 1, 'y': 2, 'tip': 'x' * 1000} for i in range(n)})
        self.assertEqual(self.do(1, 'map', id=tag(2), game='silver', map=places(1900))['state'], 'lit'); self.assertEqual(self.do(1, 'map', id=tag(3), game='silver', map=places(2100))['why'], 'large')

    GROUND = {'chart': 'm', 'grid': 1, 'file': 'g1.webp', 'x': 0, 'y': 0, 'w': 9, 'h': 9}
    def a_map(self, **more): return {'buoy': 'map@1', 'map': {'name': '我的图', 'by': '骗子'}, 'places': {'p1': False, 'm/1': {'kind': 'm/k', 'x': 1, 'y': 2, 'tip': '自己写的', 'evil': 1}}, 'kinds': {'m/k': {'name': '蘑菇'}}} | more
    def test_the_picture_of_a_map_goes_along(self):
        with_it = self.a_map(grounds={'g': self.GROUND}, pictures={'g1.webp': b64(webp()), 'other.webp': 'nobody asked'})
        self.assertEqual(self.do(1, 'map', id=tag(1), game='silver', map=with_it)['state'], 'lit')
        w = self.c.all_there()['all'][0]; self.assertEqual((w['said'], w['pictures']), (['自己写的', '蘑菇'], [f'{tag(1)}/g1.webp'])); self.assertEqual(self.c.picture('g1.webp', tag(1)), webp())
        for of, n in ((tag(1), 'other.webp'), (tag(2), 'g1.webp')): self.assertRaises(C.No, self.c.picture, n, of)
        f = self.files(); o = f['maps'][0]; m = f['read'](o['file'])
        self.assertEqual((m['map'], 'evil' in m['places']['m/1'], m['grounds']['g'], list(m['pictures']), 'bare' in o), ({'name': '我的图'}, False, self.GROUND, ['g1.webp'], False))
        self.do(1, 'map', id=tag(1), game='silver', map=self.a_map(bare=True, kinds={'m/k': {'name': '"bare":true'}})); self.assertEqual(self.files()['maps'][0]['bare'], 1, 'it says that the ground did not go along')
        self.do(1, 'map', id=tag(1), game='silver', map=self.a_map(kinds={'m/k': {'name': '"bare":true'}})); self.assertNotIn('bare', self.files()['maps'][0], 'and nobody can write that')
        # The picture of a mark on it goes along too; a name of one that is not there goes nowhere.
        self.do(4, 'map', id=tag(4), game='silver', map=self.a_map(places={'m/1': {'kind': 'sign.eye', 'x': 1, 'y': 2, 'photo': 'a1.jpg', 'spoils': True}, 'm/2': {'kind': 'k', 'photo': 'C:/me.jpg'}}, pictures={'a1.jpg': b64(jpeg())}))
        m = f['read'](next(o for o in self.files()['maps'] if o['id'] == tag(4))['file']); self.assertEqual((m['places']['m/1']['photo'], m['places']['m/1']['spoils'], 'photo' in m['places']['m/2'], m['pictures']), ('a1.jpg', True, False, {'a1.jpg': b64(jpeg())}))
        self.assertEqual(self.c.picture('a1.jpg', tag(4)), jpeg()); self.do(4, 'out', id=tag(4))
        self.assertEqual(self.do(3, 'map', id=tag(3), game='silver', map={**with_it, 'places': {}})['state'], 'lit', 'the ground alone is a map')

    def test_a_map_is_read_only_for_who_may_send_it_and_nobody_waits_meanwhile(self):
        real, free = C.whole_map, []
        def slow(*a):
            def other():
                if got := self.c.lock.acquire(timeout=5): self.c.lock.release()
                free.append(got)
            t = threading.Thread(target=other); t.start(); t.join(); return real(*a)
        C.whole_map = slow
        try:
            send = lambda n, **o: self.many(n, {'do': 'map', 'id': tag(n), 'game': 'silver', 'map': self.a_map()}, **o)[0].get('why'); self.mark(3, 9); self.look(9, 'all')
            self.assertEqual((send(1, key=None), send(3), free), ('join', 'shut', [])); self.assertEqual((send(2), free), (None, [True]))
            self.numbers['each_hour']['map'] = 1; self.assertEqual((send(2), free), ('often', [True]))
        finally: C.whole_map = real

    def test_the_owners_page_takes_no_map_apart(self):
        m = self.a_map(places={f'm/{i}': {'kind': 'm/k', 'x': 1, 'y': 2, 'tip': chr(97 + i) * 800} for i in range(9)}, pictures={'g1.webp': b64(webp())}, grounds={'g': self.GROUND}); self.do(1, 'map', id=tag(1), game='silver', map=m)
        o = self.c.all_there()['all'][0]; all = self.c.all_of(tag(1)); self.assertEqual((o['rest'], o['said'], len(all['said']), all['pictures']), (1, all['said'][:2], 10, o['pictures']))
        body = self.c.value('SELECT body FROM things WHERE id=?', tag(1)); self.c.db.execute("UPDATE things SET body=x'00' WHERE id=?", (tag(1),)); self.c.all_there(); self.c.one_person(C.player(me(1))); self.c.rest()
        self.c.set(tag(1), body=body); self.look(1, 'all'); self.assertNotIn('body', str(self.c.undo)); self.c.decide(tag(1), 'back'); self.assertEqual(self.files()['maps'][0]['name'], '我的图')
        # Nor does it read through a large one, whether it lies before what is asked for or on the way to another id.
        big = bytes(20 << 20); self.c.set(tag(1), body=big); [self.mark(2, n, x=n * 50) for n in range(20, 50)]; began = time.process_time()
        for _ in range(20): self.c.all_there(); self.c.thing(tag(30))
        self.assertLess(time.process_time() - began, .5)

    def test_a_database_of_an_older_service_goes_on(self):
        self.do(1, 'map', id=tag(1), game='silver', map=self.a_map()); self.mark(2, 2); t, p = (self.c.db.execute(f"SELECT sql FROM sqlite_master WHERE name='{n}'").fetchone()[0] for n in ('things', 'players')); was = dict(self.c.thing(tag(1)))
        for name, sql in (('things', t.replace(", sum TEXT NOT NULL DEFAULT '', glance TEXT NOT NULL DEFAULT '', body BLOB", '').replace('  number INTEGER', '  body BLOB, number INTEGER')), ('players', p.replace(", known TEXT NOT NULL DEFAULT '', named INTEGER NOT NULL DEFAULT 0", ''))):
            self.c.db.execute(f'ALTER TABLE {name} RENAME TO x'); self.c.db.execute(sql); all = ','.join(c[1] for c in self.c.db.execute(f'PRAGMA table_info({name})')); self.c.db.execute(f'INSERT INTO {name} SELECT {all} FROM x'); self.c.db.execute('DROP TABLE x')
        for n in ('accounts', 'keys', 'records'): self.c.db.execute(f'DROP TABLE {n}')
        self.c.db.close(); self.open(); self.assertEqual((dict(self.c.thing(tag(1))), set(self.marks()), self.c.value("SELECT count(*) FROM sqlite_master WHERE name IN ('known','of_owner','of_size')")), (was, {2}, 3))
        self.assertEqual((self.do(1, 'name', user='ade2027')['ok'], self.c.all_there()['all'][0]['said']), (1, ['自己写的', '蘑菇']))

    def test_the_code_of_a_place_is_a_code_and_no_way_to_reach_somebody(self):
        send = lambda *code: self.do(1, 'map', id=tag(1), game='silver', map=self.a_map(places={'m/1': {'kind': 'm/k', 'x': 1, 'y': 2, 'code': list(code)}}))
        for c in ('加QQ群 123456789', 'www.abc.com', '微信 abc'): self.assertEqual(send(c).get('why'), 'contact', c)
        self.assertEqual((send('傻逼')['why'], send('x' * 161)['why']), ('rude', 'words')); long = '13800138000 ' * 13; self.assertEqual(send(long.strip(), '二三三一二三一一')['ok'], 1); f = self.files(); self.assertEqual(f['read'](f['maps'][0]['file'])['places']['m/1']['code'][0], long.strip())

    def test_only_good_maps(self):
        chunk = b'EXIF\4\0\0\0home'
        bad = [{'buoy': 'x'}, {'map': {}}, {'places': [1]}, {'places': {'a': {'x': 'no'}}}, {'places': {'a': True}}, {'grounds': {'g': self.GROUND}}, {'grounds': {'g': self.GROUND}, 'pictures': [1]},
               *({'grounds': {'g': self.GROUND | {'file': n}}, 'pictures': {n: b64(webp())}} for n in ('../g.webp', 'g1.svg', 'x' * 40 + '.webp', '')),
               *({'grounds': {'g': self.GROUND}, 'pictures': {'g1.webp': p}} for p in (5, '', 'no', b64(jpeg()), *map(b64, (webp()[:-2], webp() + b'xx', webp(more=chunk), webp(flags=0x18), webp(flags=2), webp(wide=5000), webp(inner=(9, 9)), b'RIFF\4\0\0\0WEBP'))))]
        for b in bad: self.assertEqual(self.do(2, 'map', id=tag(2), game='silver', map=self.a_map(**b))['ok'], 0, str(b)[:200])
        r = random.Random(5)
        for _ in range(5000):
            b = bytearray(webp())
            for _ in range(r.randint(1, 5)): b[r.randrange(len(b))] = r.randrange(256)
            try: C.drawn(bytes(b[:r.randrange(1, len(b) + 1)] if r.random() < .3 else b))
            except C.No: pass

    def test_what_the_program_writes_is_taken_whole(self):
        """The two in samples/ were written by the program itself."""
        read = lambda n: json.load(open(os.path.join(HERE, 'samples', n), encoding='utf-8'))
        m, (id, r) = read('map.json'), *read('routes.json')['routes'].items(),
        self.assertEqual(self.do(1, 'map', id=tag(1), game='silver', map=m)['state'], 'lit')
        self.assertEqual(self.do(1, 'route', id=id, game='silver', name=r['name'], loop=r['loop'], stops=r['stops'])['ok'], 1)
        f = self.files(); got = f['read'](f['maps'][0]['file'])
        self.assertEqual({k: got[k] for k in ('places', 'kinds', 'areas')}, {k: m[k] for k in ('places', 'kinds', 'areas')})
        self.assertEqual(f['read'](f['routes'][0]['file']), {'loop': r['loop'], 'stops': r['stops']})
        # Metres of nobody knows which grid are no place.
        del m['places'][next(k for k, p in m['places'].items() if p and 'chart' in p)]['grid']
        self.assertEqual(self.do(1, 'map', id=tag(2), game='silver', map=m)['why'], 'grid')

    # ---- ways walked

    def test_one_walk_is_a_way_to_that_one_place(self):
        self.assertEqual(self.walk(1, 1), {'ok': 1}); w = self.ways(); self.assertEqual(list(w), [tag(1)]); self.assertLessEqual(w[tag(1)]['share'], .1); self.assertLess(len(w[tag(1)]['spots']), 25)
        self.walk(1, 2, [(0, 0), (100, 0)], place='p2'); self.assertEqual(self.ways('p2'), {}, 'where the arrow does'); self.assertEqual(self.walk(1, 1), {'ok': 1}, 'the same again'); self.assertEqual(self.c.value('SELECT count(*) FROM walks'), 2)
        # Whole, and each by itself: a second one like it is no other way, a different one is.
        self.walk(2, 3); self.assertEqual(self.c.value('SELECT count(*) FROM trails'), 1); self.walk(3, 4, [(0, 0), (0, 60), (20, 60), (20, 20)]); self.assertEqual(self.c.value('SELECT count(*) FROM trails'), 2)

    def test_who_was_led_and_got_there_counts_and_who_only_says_so_does_not(self):
        self.walk(1, 1)
        for n in range(10, 30): self.walk(n, n, led=tag(1)); self.walk(n + 50, n + 50, None, what='later', led='straight')
        w = self.ways(); self.assertGreater(w[tag(1)]['share'], .9)
        self.walk(1, 1, place='q1'); self.walk(2, 200, place='q1')
        for n in range(10, 30): self.walk(n, 300 + n, [(0, 0), (0, 60), (20, 60), (20, 20)], place='q1', led=tag(200))
        self.assertEqual({r[0] for r in self.c.all("SELECT led FROM walks WHERE place='q1'")}, {''}, 'he walked elsewhere')
        self.assertEqual(self.walk(9, 400, None, what='later')['ok'], 0, 'led by nothing nothing has failed')
        for n in range(10, 40): self.walk(n, 500 + n, None, what='later', led=tag(1))
        self.assertLess(self.ways().get(tag(1), {'share': 0})['share'], .5)

    def test_how_many_a_way_has_led(self):
        led = lambda: (lambda f: f['read'](f['led']) if 'led' in f else {})(self.files())
        self.walk(1, 1); self.assertEqual(led(), {})
        for n in range(10, 15): self.walk(n, n, led=tag(1)); self.walk(n, n + 100, led=tag(1))
        self.walk(1, 50, led=tag(1)); self.walk(20, 60, None, what='later', led=tag(1)); self.assertEqual(led(), {tag(1): 5}, 'each once, not himself, nor who did not get there')
        for n in range(30, 40): self.walk(n, n + 200, who=net(9), led=tag(1))
        self.assertEqual(led(), {tag(1): 9}, 'of one network a few'); self.days(self.numbers['walk_days'] + 1); self.assertEqual(led(), {tag(1): 9}, 'it stays when the walks are forgotten')
        self.assertEqual(self.c.value('SELECT count(*) FROM trails'), 0, 'its line is not'); self.back(1, 1); self.assertEqual(led(), {})

    def test_a_route_that_led_somebody_is_thanked(self):
        way = [{'chart': 'g', 'grid': 1, 'x': i, 'y': 2} for i in (1, 2)]; self.do(1, 'route', id=tag(1), game='silver', stops=way, loop=False)
        for _ in range(2): self.assertEqual(self.do(2, 'led', id=tag(1))['ok'], 1)
        self.assertEqual((self.his(1, 1)['led'], self.do(1, 'mine')['led']), (1, 1))

    def test_it_is_all_reckoned_from_what_was_seen(self):
        for n in range(1, 30): self.walk(n, n, DOOR if n % 3 else [(0, 0), (0, 60), (20, 60), (20, 20)], led='straight' if n % 2 else tag(1))
        a = self.place(); self.c.db.close(); self.open(); self.c.db.execute('DELETE FROM ground'); self.assertEqual(self.place(), a)

    def test_changing_ways(self):
        self.walk(1, 1, [(0, 0), (50, 0), (50, 60), (30, 60)], place='p1'); self.walk(2, 2, [(100, 0), (50, 0), (50, -60), (30, -60)], place='p2')
        w = self.ways('p2'); joined = {k for k in w if len(k) > 16}; self.assertTrue(joined <= {f'{tag(1)}+{tag(2)}', f'{tag(1)}-{tag(2)}'} and joined, w.keys())
        k = f'{tag(1)}-{tag(2)}'; line = [(30, 60), (50, 60), (50, -60), (30, -60)]
        for n in range(10, 40): self.assertEqual(self.walk(n, n, line, place='p2', led=k)['ok'], 1); self.walk(n + 50, n + 50, None, place='p2', what='later', led='straight')
        w = self.ways('p2'); self.assertGreater(w[k]['share'], .5); t = [s[0] for s in w[k]['spots']]; self.assertEqual(t, sorted(t))
        self.back(1, 1); self.assertNotIn(k, self.ways('p2'), 'one half was taken back')

    def test_each_way_can_be_taken_back_by_him_alone(self):
        self.walk(1, 1); self.walk(1, 2, [(0, 0), (0, 60), (20, 60), (20, 20)]); self.assertEqual(len(self.ways()), 2)
        self.c.walked(net(2), net(2), {'back': [{'id': tag(1), 'word': word(2, 1)}]}); self.assertEqual(len(self.ways()), 2)
        self.back(1, 1); self.assertEqual(list(self.ways()), [tag(2)]); self.back(1, 2); self.assertEqual(self.place(), {})

    def test_after_ninety_days_only_numbers_are_left(self):
        self.walk(1, 1)
        for n in range(10, 30): self.walk(n, n, led=tag(1)); self.walk(n + 50, n + 50, None, what='later', led='straight')
        self.days(89); self.files(); self.assertEqual(self.c.value('SELECT count(*) FROM walks'), 41); self.days(2); self.files(); self.assertEqual((self.c.value('SELECT count(*) FROM walks'), self.c.told('walks', 0)), (0, 0))
        # Of nobody the line is left either, here or with the others.
        self.assertEqual((self.c.value('SELECT count(*) FROM trails'), self.place()), (0, {}))
        self.assertEqual([tuple(r) for r in self.c.all('SELECT arm, round(took), round(later) FROM totals ORDER BY arm')], [(tag(1), 20, 0), ('straight', 0, 20)])
        self.days(91); self.files(); self.assertEqual(self.c.value('SELECT round(sum(took)) FROM totals'), 10, 'and fade')

    def test_a_way_that_is_still_walked_stays_by_the_line_of_a_later_walker(self):
        first = [(0, 0), (50, 0), (50, 60), (30, 60)]; over = f'{tag(1)}-{tag(2)}'
        self.walk(1, 1, first); self.walk(2, 2, [(100, 0), (50, 0), (50, -60), (30, -60)], place='p2')
        # Many are led along it, and some go over it to the place beside.
        for n in range(10, 30): self.walk(n, n, first, led=tag(1)); self.walk(n + 50, n + 50, None, what='later', led='straight'); self.walk(n, 100 + n, [(30, 60), (50, 60), (50, -60), (30, -60)], place='p2', led=over)
        self.days(80); self.walk(40, 40, first, led=tag(1)); self.walk(42, 42, [(100, 0), (50, 0), (50, -60), (30, -60)], place='p2', led=tag(2))
        self.days(11); f = self.files(); w = self.ways(); self.assertNotIn(tag(1), w); self.assertIn(tag(40), w)
        # What is known of the way goes on.
        self.assertEqual({tuple(r) for r in self.c.all('SELECT arm, round(took + later) FROM totals')}, {(tag(40), 20), ('straight', 20), (f'{tag(40)}-{tag(42)}', 20)})
        self.assertIn(f'{tag(40)}-{tag(42)}', self.ways('p2')); self.assertNotIn(tag(1), json.dumps(f['ground'])); self.assertEqual(self.c.value('SELECT count(*) FROM trails WHERE id IN (?,?)', tag(1), tag(2)), 0)
        # It is the later one's to take back.
        self.back(1, 1); self.assertIn(tag(40), self.ways()); self.back(40, 40); self.assertNotIn(tag(40), self.ways()); self.assertFalse([k for k in self.ways('p2') if tag(40) in k])

    def test_what_is_known_of_him(self):
        self.walk(1, 1); self.walk(1, 2, place='p2'); r = [dict(r) for r in self.c.all('SELECT * FROM walks')]
        self.assertNotEqual(r[0]['voice'], r[1]['voice']); self.assertNotEqual(r[0]['net'], r[1]['net'], 'two places, nothing in common'); self.assertNotIn(net(1), str(r)); self.assertEqual(r[0]['day'], self.t // C.DAY)

    def test_no_ways_where_metres_are_guessed(self):
        for g in ('starrail', 'yysls'): self.assertEqual(self.walk(1, 1, game=g)['why'], 'game'); self.assertEqual(self.files(g)['walks'], 0)
        self.assertEqual(self.files()['walks'], 1)

    def test_a_place_that_no_map_has(self):
        self.assertEqual(self.walk(1, 1, place='', kind='chest')['ok'], 1); f = self.files()['ground'][0]; self.assertEqual((f['kind'], f['sure'], f['place'][:2]), ('chest', 0, 'b.')); id = f['place']
        self.walk(1, 2, place='', kind='chest'); self.assertEqual(self.place(id)['sure'], 0, 'the same one again')
        self.walk(2, 3, place='', kind='chest'); f = self.place(id); self.assertEqual((f['sure'], len(self.files()['ground'])), (1, 1)); self.assertLess(math.dist(f['at'][:2], DOOR[-1]), 1.5)
        self.walk(3, 4, place='', kind='herb'); self.assertEqual(len(self.files()['ground']), 2); self.walk(4, 5, place=id); self.days(100); self.assertEqual([(g['place'], g['sure']) for g in self.files()['ground'] if 'kind' in g], [(id, 1)], 'seen by one alone it goes with his walk'); self.assertEqual(self.walk(4, 9, place='b.' + '0' * 16)['ok'], 0)

    def found(self, n, s, **k): return self.walk(n, s, place='', kind='chest', **k)
    def test_a_find_becomes_real_by_what_becomes_of_it(self):
        self.found(1, 1); id = self.files()['ground'][0]['place']; at = lambda: self.place(id).get('sure')
        # Nobody makes his own find a real one, however often he sends it.
        for i in range(2, 6): self.found(1, i)
        self.assertEqual(at(), 0)
        # Somebody was led there and did not take it: one more who did is not enough then.
        self.assertEqual(self.walk(2, 20, None, place=id, what='later', led='straight')['ok'], 1); self.assertEqual(at(), 0)
        self.walk(3, 21, place=id); self.assertEqual(at(), 0)
        for n in (4, 5): self.walk(n, 20 + n, place=id)
        self.assertEqual(at(), 1)
        # Who put it off and took it later is one who took it.
        self.walk(2, 30, place=id); self.assertEqual(self.c.chance('silver', id, 0, {r[0] for r in self.c.all("SELECT net FROM walks WHERE place=? AND what='took'", id)}), (4 + self.c.files['finds', 'silver'][1]) / 5)
        self.days(100); self.assertEqual(at(), 1, 'also when the walks are forgotten')
    def test_a_find_that_nobody_finds_again_goes(self):
        self.found(1, 1); id = self.files()['ground'][0]['place']
        for n in range(2, 12): self.walk(n, n, None, place=id, what='later', led='straight')
        self.assertEqual(self.place(id), {})
    def test_a_find_is_taken_back(self):
        self.found(1, 1); self.found(2, 2); id = self.files()['ground'][0]['place']; self.assertEqual(self.place(id)['sure'], 1)
        self.back(1, 1); self.assertEqual(self.place(id)['sure'], 0, 'the other one is the only one now'); self.back(2, 2); self.assertEqual(self.place(id), {})

    def test_where_one_stands(self):
        for n in range(1, 6): self.walk(n, n)
        s = self.place()['stand']; self.assertLess(math.dist(s, DOOR[-1]), 1); self.assertNotIn('stand', self.place('p9'))

    # ---- bad content and floods

    def test_of_his_own_map_a_walk_tells_nothing(self):
        """The version that a program lays has the id of his own map before the game's: whoever sends that tells that all his walks are his."""
        for v in ('5f5c9871d034bbab', '3.2', ''): self.assertEqual(self.walk(1, len(v) + 1, map=v), {'ok': 1}, v)
        for v in ('0a1b2c3d4e5f6071 5f5c9871d034bbab 17', ' 5f5c9871d034bbab 3', '5f5c9871d034bbab\n', '我的图', 7, 'x' * 21): self.assertEqual(self.walk(2, 50, map=v), {'ok': 0, 'why': 'map'}, v)
        self.assertEqual({r[0] for r in self.c.all('SELECT map FROM walks')}, {'5f5c9871d034bbab', '3.2', ''})

    def test_what_is_kept_does_not_tell_which_walks_came_together(self):
        """Counted one after the other, the numbers in the book would say what went into one request, and in which order he went."""
        for i in range(12): self.walk(i % 2 + 1, i + 1, place=f'p{i}', who=net(i + 100))
        self.walk(3, 30, place='p3'); self.walk(4, 31, place='p3')
        rows = self.c.all('SELECT place, id FROM walks ORDER BY number')
        self.assertEqual(len(rows), 14); self.assertNotEqual([r[0] for r in rows if r[0] != 'p3'], [f'p{i}' for i in range(12) if i != 3])
        self.assertEqual([r[1] for r in rows if r[0] == 'p3'], [tag(4), tag(30), tag(31)], 'at one place the later word still counts')
        n = [r[0] for r in self.c.all('SELECT number FROM walks ORDER BY number')]; self.assertGreater(min(b - a for a, b in zip(n, n[1:]) if b - a > 1), 1000)

    def test_walks_that_nobody_walked(self):
        ok = told(1, 1)
        send = lambda o: self.c.walked(net(1), net(1), {'walks': [o]})['did'][0]
        for bad in ({'spots': []}, {'spots': [[0, 1, 1]]}, {'spots': [[5, 1, 1], [4, 1, 1]]}, {'spots': [[0, 0, 0], [5, 900, 0]]}, {'spots': [[0, 0, 0]] * 601}, {'spots': [[True, 0, 0]] * 2}, {'spots': [[0, 0, 0, None, 3, 0]] * 2}, {'spots': [[0, 0, float('nan')]] * 2}, {'acts': [5]}, {'floors': 'x'}, {'game': 'x'}, {'game': ['silver']}, {'what': 'been'},
                    {'id': '../x'}, {'gone': 'x'}, {'voice': None}, {'place': None}, {'place': 'a\nb'}, {'chart': ''}, {'led': 5}, {'map': 'x' * 99}, {'spots': [[i, i / 100, 1000000 + i, 1.1, 0, 0] for i in range(600)], 'place': 'x' * 160}): self.assertEqual(send(ok | bad)['ok'], 0, str(bad)[:80])
        for o in (None, 5, [], 'x'): self.assertEqual(send(o)['ok'], 0)
        for v in ({}, {'walks': []}, {'walks': 'x'}, {'walks': [ok] * 21}, {'back': 5}):
            with self.assertRaises(C.No): self.c.walked(net(1), net(1), v)
        for b in ({}, {'id': tag(1)}, {'id': tag(1), 'word': 'x'}, 5): self.assertEqual(self.c.walked(net(1), net(1), {'back': [b]})['back'][0]['ok'], 0)
        r = random.Random(1); junk = [None, True, -1, 1.5, '', 'x', tag(1), 'a' * 64, [], {}, [[]], [[0, 0, 0]] * 3, 'later', 'straight', 'silver']
        for _ in range(3000): send(ok | {k: r.choice(junk) for k in r.sample(list(ok), r.randint(1, 5))})
        self.files()

    def test_whatever_has_no_form_is_refused_and_nothing_falls_over(self):
        good = {'id': tag(1), 'game': 'silver', 'chart': 'g', 'grid': 1, 'x': 1, 'y': 1, 'kind': 'sign.eye', 'words': READY}
        for bad in ({'id': 5}, {'id': 'A' * 16}, {'id': "' OR 1=1"}, {'game': '../x'}, {'game': ['silver']}, {'game': 'nowhere'}, {'chart': ''}, {'chart': 'x' * 65}, {'chart': 'a\nb'}, {'x': '1'}, {'x': None}, {'x': 1e300}, {'x': 10 ** 400}, {'x': True}, {'x': float('nan')}, {'z': 'x'}, {'kind': 'sign.skull'}, {'words': 'x' * 41}, {'words': ['x']}): self.assertEqual(self.many(1, {'do': 'mark'} | good | bad)[0]['ok'], 0, bad)
        for o in (None, 5, [], {}, {'do': 5}, {'do': 'setUp'}, {'do': '__init__'}, {'do': 'sweep'}, {'do': ['mark']}, {'do': 'judge', 'id': tag(1), 'up': 1}): self.assertEqual(self.many(1, o)[0]['ok'], 0, o)
        for v in ({}, {'do': []}, {'do': [{}] * 51}, {'do': 'x'}, {'me': 'short', 'do': [{}]}, {'me': 5, 'do': [{}]}):
            with self.assertRaises(C.No): self.c.orders(net(1), net(1), v)
        r = random.Random(1); keys = [*good, 'do', 'of', 'up', 'stops', 'map', 'name', 'photo', 'place', 'to', 'lost', 'asks']; junk = [None, True, -1, 1.5, '', 'x', READY, tag(1), [], {}, [[]], {'a': []}, 'mark', 'route', 'map', 'say', 'judge', 'lost', 'change', 'name', 'silver', {'gone': True}, {'was': 'at'}, b64(jpeg())]
        self.numbers |= {'each_hour': {k: 10 ** 9 for k in NUMBERS['each_hour']}, 'spot_net_day': 10 ** 9}
        for _ in range(4000): self.many(1, {k: r.choice(junk) for k in r.sample(keys, r.randint(1, 9))} | {'do': r.choice(list(NUMBERS['each_hour']))})
        self.files()

    def test_text_that_plays_tricks(self):
        for t, want in (('a\u202eb\u200b\ufeff\x07c', 'abc'), ('  a \n\t b ', 'a b'), ('Q' + '\u0301' * 30, 'Q\u0301'), ('<img src=x>', '<img src=x>'), ('e\u0301', 'é'), ('\ud800x', 'x'), ('a\u115f\u1160\u3164\uffa0b 한글', 'ab 한글')): self.assertEqual(C.clean(t, 40), want)

    def test_floods_of_marks(self):
        for i in range(NUMBERS['each_hour']['mark']): self.mark(1, i % 20)
        self.assertEqual(self.mark(1, 1), {'ok': 0, 'why': 'often'}); self.t += 3600; self.assertEqual(self.mark(1, 1)['ok'], 1)
        # New numbers from one address; one spot from one network.
        self.assertEqual(sum(self.mark(1000 + i, 1000 + i, who=net(77))['ok'] for i in range(70)), NUMBERS['address_new_day'])
        self.assertEqual(sum(self.mark(2000 + i, 5000 + i, who=net(78), x=7, y=7)['ok'] for i in range(50)), NUMBERS['spot_net_day'])
        self.numbers['things_most'] = 1; self.assertEqual(self.mark(5, 6600)['why'], 'room'); self.assertEqual(self.do(5, 'mine')['ok'], 1)

    def test_one_who_sends_without_end_shuts_out_nobody(self):
        for at in ('', 'walks_'):
            for _ in range(NUMBERS[at + 'all_hour'] + 10):
                try: self.c.come(net(1), net(1), 1, at)
                except C.No: pass
            self.c.come(net(2), net(2), 1, at)
        # Nor does one with many addresses: ten thousand of them in ten networks.
        got = 0
        for i in range(60000):
            try: self.c.come(net(100 + i % 10000), net(i % 10), 1); got += 1
            except C.No: pass
        self.assertLessEqual(got, 10 * NUMBERS['net_hour']); self.c.come(net(999), net(999), 1)

    def test_floods_of_walks(self):
        """One network with a thousand names wants everybody to walk its way."""
        self.walk(1, 1)
        for n in range(10, 20): self.walk(n, n, led=tag(1)); self.walk(n + 50, n + 50, None, what='later', led='straight')
        good = self.ways()[tag(1)]['share']; false = [(0, 0), (-60, 0), (-60, 60), (20, 60), (20, 20)]
        for i in range(1000): self.walk(10000 + i, 10000 + i, false, who=net(66)); self.walk(20000 + i, 20000 + i, false, who=net(66), led=tag(10000)); self.walk(30000 + i, 30000 + i, None, who=net(66), what='later', led=tag(1))
        w = self.ways(); self.assertLessEqual(sum(1 for k in w if k != tag(1)), 2); self.assertGreater(w[tag(1)]['share'], good - .35); self.assertGreater(w[tag(1)]['share'], .5)
        self.assertEqual(sum(self.walk(40000 + i, 40000 + i, [(1000 * i, 0), (1000 * i + 9, 0)], who=net(67), place='', kind='chest')['ok'] for i in range(40)), NUMBERS['finds_net_day'], 'places that are none')
        self.assertEqual(self.walk(41000, 41000, [(90000, 0), (90009, 0)], who=net(67), place='', kind='chest')['why'], 'near')

    def test_places_that_somebody_made_up(self):
        self.numbers['places_net_day'] = 200
        for n in (1, 2): self.walk(n, n)
        # Refused with a word that a program does not wait for: it holds all day, and what he walked later would never go.
        def refused(got): self.assertEqual({g['why'] for g in got if not g['ok']}, {'near'}); return sum(not g['ok'] for g in got)
        self.assertEqual(refused([self.walk(9, 1000 + i, place=f'made up {i}') for i in range(50)]), 50 - NUMBERS['places_net_near'])
        self.assertEqual(refused([self.walk(9, 2000 + i, [(x + 200 * i, y) for x, y in DOOR], place=f'far {i}') for i in range(1, 400)]), 399 - 150)
        # Many networks at one spot: the place where more than one has been is there all the same.
        for i in range(100): self.walk(100 + i, 5000 + i, place=f'again {i}')
        f = self.files(); self.assertIn('p1', {g['place'] for g in f['ground']}); self.assertLess(sum(b['number'] for b in f['ground_in'] if b['at'][2] <= 32), 60)
        self.numbers['trails_most'] = 50; self.files(); self.assertEqual(self.c.value('SELECT count(*) FROM trails'), 50); self.assertEqual(len(self.ways()), 1)

    def test_when_there_is_no_room_the_oldest_go(self):
        for d in range(6):
            for n in range(20): self.walk(n, 100 * d + n + 1, place=f'p{d}')
            self.days(1)
        self.numbers['walks_mb'] = 0; self.c.sweep(); self.assertEqual(self.c.value('SELECT count(*) FROM walks'), 0); self.assertEqual(self.walk(1, 9000)['ok'], 1); self.assertEqual(len(self.ways('p0')), 1, 'what others are led along stays')
        self.numbers['spare_mb'] = 1 << 40; self.assertEqual((self.walk(1, 9001)['why'], self.mark(1, 3)['ok']), ('room', 1))

    # ---- the files

    def test_the_list(self):
        self.mark(1, 1); f = self.files(); a = self.list(); self.assertEqual(set(a['games']), set(NUMBERS['games'])); self.assertTrue(6.9 * C.DAY < a['until'] - self.t < 7.1 * C.DAY); self.assertEqual(a['until'] % 3600, 0)
        self.c.build(); self.assertEqual(self.list(), a); self.days(1); self.c.build(); self.assertGreater(self.list()['number'], a['number'], 'told anew each day'); self.assertGreater(self.list()['until'], a['until'])
        # One switch for each game.
        self.c.switch('silver', False); self.files('genshin'); self.assertNotIn('silver', self.list()['games']); self.assertEqual((self.mark(1, 2)['why'], self.walk(1, 1)['why'], self.do(1, 'out', id=tag(1))['ok']), ('off', 'off', 1)); self.c.switch('silver', True); self.assertEqual(self.marks(), {})
        # A copy of yesterday put back does not hand out smaller numbers.
        n = self.list()['number']; self.c.tell('number', 3); self.days(1); self.c.build(); self.assertGreater(self.list()['number'], n)

    def test_the_seal(self):
        self.old(1, 2, 3); pem = os.path.join(self.dir, 'seal.pem'); subprocess.run([sys.executable, os.path.join(HERE, 'commons.py'), 'seal', pem], check=True, capture_output=True); self.c.pem = pem; [self.change(n, n, {'gone': True}) for n in (1, 2, 3)]; self.files()
        for f in (self.at('list.json'), self.at('silver', self.list()['editions']['silver'])): self.sealed(pem, f)
    def sealed(self, pem, f):
        s, b = f.read_bytes().split(b'\n', 1); s = bytes.fromhex(s.decode()); self.assertEqual(len(s), 64); num = lambda b: (lambda b: b'\2' + bytes([len(b)]) + b)((lambda b: b'\0' + b if b[0] > 127 else b)(b.lstrip(b'\0'))); d = num(s[:32]) + num(s[32:]); der = os.path.join(self.dir, 'x'); pub = os.path.join(self.dir, 'p'); pathlib.Path(der).write_bytes(b'0' + bytes([len(d)]) + d)
        subprocess.run(['openssl', 'pkey', '-in', pem, '-pubout', '-out', pub], check=True); ok = lambda b: subprocess.run(['openssl', 'dgst', '-sha256', '-verify', pub, '-signature', der], input=b, capture_output=True).returncode == 0
        self.assertTrue(ok(b)); self.assertFalse(ok(b.replace(b'"form":', b'"form":1'))); self.assertEqual(len(bytes.fromhex(C.public_of(pem))), 64)

    def test_many_marks_lie_in_blocks_that_stay_when_nothing_changes(self):
        r = random.Random(2); rows = [(tag(i), 'mark', 'silver', 'p', 'g' if i % 5 else 'b', r.gauss(0, 1800), r.gauss(0, 1800), 'sign.eye', '', 'lit', 0, 0) for i in range(6000)]
        self.c.db.execute('BEGIN'); self.c.db.executemany('INSERT INTO things(id,what,game,owner,chart,x,y,kind,words,state,at,changed) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)', rows); self.c.db.execute('COMMIT')
        f = self.files(); self.assertGreater(len(f['marks']), 5500); self.assertGreater(len(f['marks_in']), 15)
        for b in f['marks_in']:
            x, y, h = b['at']; self.assertLessEqual(b['number'], 400)
            for l in f['read'](b['file']): self.assertTrue(x - h <= l['x'] < x + h and y - h <= l['y'] < y + h)
        self.mark(1, 9001, x=9000, y=5); self.mark(1, 9002, x=5, y=9000); g = self.files(); self.assertLessEqual(len({b['file'] for b in g['marks_in']} - {b['file'] for b in f['marks_in']}), 2)
        old = f['marks_in'][0]['file']; self.c.db.execute('UPDATE things SET x=7, y=7'); self.c.dirty.add('silver'); f = self.files(); self.assertEqual(len(f['marks']), 6, 'three on each chart'); self.assertTrue(self.at('silver', old).exists(), 'who has the old list may still ask'); os.utime(self.at('silver', old), (0, 0)); self.mark(1, 9003); self.files(); self.assertFalse(self.at('silver', old).exists())

    def test_it_is_there_again_after_a_fall(self):
        self.mark(1, 1); self.walk(1, 1); self.c.db.close(); self.open(); self.assertEqual(set(self.marks()), {1}); self.assertEqual(len(self.ways()), 1)


A = 'a' * 32

class Net(unittest.TestCase):
    """Over the network: the key, sizes, who drips, many at once, and the owner's page."""
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.mkdtemp(prefix='commons-')
        n = json.loads(json.dumps(NUMBERS)) | {'spare_mb': 100, 'address_hour': 10 ** 6, 'address_new_day': 10 ** 6}
        n |= {'net_hour': 10 ** 6, 'walks_address_hour': 10 ** 6, 'walks_net_hour': 10 ** 6}
        cls.c = C.Commons(os.path.join(cls.dir, 'kept'), os.path.join(cls.dir, 'public'), n, C.signs(SIGNS), key=b'k' * 40)
        cls.password = os.path.join(cls.dir, 'password'); salt = bytes(16); pathlib.Path(cls.password).write_text(f'{salt.hex()} {C.scramble("a long password", salt).hex()}\n')
        cls.a, cls.b = C.servers(cls.c, b'k' * 40, cls.password, SIGNS.encode(), 0, 0)
        for s in (cls.a, cls.b): threading.Thread(target=s.serve_forever, daemon=True).start()
    @classmethod
    def tearDownClass(cls):
        for s in (cls.a, cls.b): s.shutdown(); s.server_close()
        cls.c.db.close(); shutil.rmtree(cls.dir)
    def key(self, n):
        key, p = C.sha(f'key {n}'), C.player(me(n))
        with self.c.lock: self.c.db.execute("INSERT OR IGNORE INTO accounts VALUES(?,'','','','','',0)", (p,)); self.c.db.execute('INSERT OR IGNORE INTO keys VALUES(?,?,0)', (C.sha(key), p))
        return {'me': me(n), 'key': key}
    def ask(self, server, how, path='/', body=None, head={}, timeout=20):
        h = http.client.HTTPConnection('127.0.0.1', server.server_port, timeout=timeout)
        try: h.request(how, path, body, head); r = h.getresponse(); return r.status, r.read(), r
        finally: h.close()
    def send(self, v, path='/write', **head): return self.ask(self.a, 'POST', path, v if isinstance(v, bytes) else json.dumps(v).encode(), {'X-Key': 'k' * 40, 'X-Who': A, 'X-Net': A} | head)
    MARK = {'do': 'mark', 'id': tag(1), 'game': 'silver', 'chart': 'g', 'grid': 1, 'x': 1, 'y': 2, 'kind': 'sign.eye', 'words': READY}

    def test_the_door(self):
        v = self.key(1) | {'do': [self.MARK]}
        self.assertEqual(json.loads(self.send(v)[1])['did'], [{'ok': 1, 'state': 'lit'}])
        self.assertEqual([self.send(v, **{'X-Key': k})[0] for k in ('', 'x' * 40)], [404, 404]); self.assertEqual(self.send(v, **{'X-Who': '1.2.3.4'})[0], 400)
        self.assertEqual(self.ask(self.a, 'GET')[0], 404)
        for b in (b'x', b'{', b'[]', b'5', b'{"do":[NaN]}', b'[' * 200000, b'{"a":' * 50000, b'\xff\xfe', json.dumps({'do': [{'do': 'mark', 'x': 10 ** 5000}]}, default=str).encode() if hasattr(sys, 'set_int_max_str_digits') and not sys.set_int_max_str_digits(0) else b'x'): self.assertIn(self.send(b)[0], (200, 400), b[:20])
        begun = time.monotonic(); self.assertEqual(self.send(b' ' * (self.a.most + 1))[0], 413); self.assertEqual(self.ask(self.a, 'POST', '/write', None, {'X-Key': 'k' * 40, 'X-Who': A, 'X-Net': A})[0], 411)
        self.assertLess(time.monotonic() - begun, 5)

    def test_many_at_once(self):
        got = []
        def one(i): got.append(self.send(self.key(100 + i) | {'do': [self.MARK | {'id': tag(100 + i), 'x': 100 * i}, {'do': 'judge', 'id': tag(1), 'up': True if i % 2 else None}]}, **{'X-Who': f'{i:032x}'})[0])
        all = [threading.Thread(target=one, args=(i,)) for i in range(120)]
        for t in all: t.start()
        for t in all: t.join()
        self.assertEqual(set(got) - {200, 503}, set()); self.assertEqual(self.c.value("SELECT count(*) FROM things WHERE x>=0 AND id>=? AND id<?", tag(100), tag(220)), got.count(200))

    def test_who_drips_holds_no_place_for_ever(self):
        import socket
        head = f'POST /write HTTP/1.1\r\nX-Key: {"k" * 40}\r\nX-Who: {A}\r\nX-Net: {A}\r\nContent-Length: 1000\r\n\r\n{{'.encode()
        all = [socket.create_connection(('127.0.0.1', self.a.server_port)) for _ in range(C.AT_ONCE)]
        for s in all: s.sendall(head)
        time.sleep(.3); self.assertEqual(self.send({'me': me(1), 'do': [{}]})[0], 503)
        for s in all: s.close()
        time.sleep(.5); self.assertEqual(self.send({'me': me(1), 'do': [{}]})[0], 200)

    def test_ways_have_an_entrance_of_their_own(self):
        r = self.send({'walks': [told(1, 1)]}, '/walk'); self.assertEqual((r[0], json.loads(r[1])['did']), (200, [{'ok': 1}])); self.assertEqual(self.send({'walks': [told(1, 1)]})[0], 400); self.assertEqual(self.send(b' ' * (C.WALKS + 1), '/walk')[0], 413); self.assertEqual(self.send({'walks': []}, '/walk')[0], 400); self.assertEqual(self.send({}, '/x')[0], 404)

    def test_from_an_address_only_a_hash_is_left(self):
        class H: pass
        h = H(); h.server = self.a; h.path = '/write'; who = lambda a: (setattr(h, 'headers', {'X-Key': 'k' * 40, 'X-From': a}), C.Ask.who(h))[1]
        a, b, c, d = who('203.0.113.9'), who('203.0.113.77'), who('2001:db8:1:2::5'), who('2001:db8:1:3::9'); self.assertNotEqual(a[0], b[0]); self.assertEqual(a[1], b[1]); self.assertNotEqual(c[0], d[0]); self.assertEqual(c[1], d[1]); self.assertEqual(who('::ffff:203.0.113.9'), a); self.assertEqual(who('x'), ('', ''))
        # Else one number and the ways walked from one address on one day would be one player's.
        h.path = '/walk'; e = who('203.0.113.9'); self.assertNotIn(e[0], a); self.assertNotIn(e[1], a); self.assertEqual(e[1], who('203.0.113.77')[1])
        self.assertEqual(self.send({'me': me(1), 'do': [self.MARK]}, **{'X-From': '203.0.113.9'})[0], 200); self.assertEqual(self.send({'me': me(1), 'do': [self.MARK]}, **{'X-From': 'no'})[0], 400)

    def test_nobody_keeps_the_owner_out(self):
        enter = lambda p, who, **h: self.ask(self.b, 'POST', '/look/in', json.dumps({'password': p}).encode(), {'X-Look': '1', 'X-Real-IP': who} | h); was = self.b.tries; self.b.tries = []
        try:
            r = enter('a long password', '1.1.1.1')[2]; device = next(c.split(';')[0] for c in r.headers.get_all('Set-Cookie') if c.startswith('device=')); self.assertEqual(self.ask(self.b, 'GET', '/look/all', head={'Cookie': device})[0], 401, 'by itself it opens nothing')
            self.assertEqual([enter('wrong', f'2001:db8:1:2::{i:x}')[0] for i in range(9)], [401] * 8 + [429], 'all of one IPv6 net are one')
            self.b.tries = [(time.time(), str(i)) for i in range(200)]; self.assertEqual([enter('a long password', '3.3.3.3', **h)[0] for h in ({}, {'Cookie': 'device=x'}, {'Cookie': device})], [429, 429, 200])
            self.assertEqual([enter('wrong', '3.3.3.3', Cookie=device)[0] for _ in range(9)], [401] * 8 + [429], 'nor is it a way to try without end')
        finally: self.b.tries = was

    def test_who_calls_cannot_say_who_he_is(self):
        """Where nginx itself sends the key, it has to take away what the forwarder would send."""
        l = [l for l in pathlib.Path(HERE, 'nginx.conf').read_text('utf-8').splitlines() if l.startswith('location = /commons/') and 'buoy-commons/nginx.conf' in l]; self.assertEqual(len(l), 4)
        for x in l:
            for h in ('X-Who', 'X-Net'): self.assertIn(f'proxy_set_header {h} "";', x)

    def test_a_small_request_does_not_fill_the_memory(self): self.assertEqual(self.send(b'{"x":[' + b'[],' * 900000 + b'0]}')[0], 413)

    def test_the_owners_page(self):
        L = {'X-Look': '1'}
        self.assertEqual(self.ask(self.b, 'GET', '/look/')[0], 200); self.assertIn("default-src 'none'", self.ask(self.b, 'GET', '/look/')[2].getheader('Content-Security-Policy'))
        self.assertEqual([self.ask(self.b, 'GET', p)[0] for p in ('/look/all', '/look/picture/' + 'a' * 32 + '.jpg', '/look/../commons.py', '/look/commons.py', '/')], [401, 401, 401, 401, 401])
        enter = lambda p, who='1', **h: self.ask(self.b, 'POST', '/look/in', json.dumps({'password': p}).encode(), L | {'X-Real-IP': who} | h)
        self.assertEqual(self.ask(self.b, 'POST', '/look/in', b'{"password":"a long password"}')[0], 403, 'a page of somebody else')
        self.assertEqual([enter('wrong')[0], enter('')[0], enter(None)[0]], [401] * 3)
        s, _, r = enter('a long password'); cookie = r.getheader('Set-Cookie'); self.assertEqual(s, 200)
        for w in ('HttpOnly', 'SameSite=Strict', 'Secure', 'Path=/look/'): self.assertIn(w, cookie)
        C1 = {'Cookie': cookie.split(';')[0]}
        self.send(self.key(7) | {'do': [self.MARK | {'id': tag(70), 'x': 700, 'photo': b64(jpeg())}, {'do': 'route', 'id': tag(71), 'game': 'silver', 'stops': [{'chart': 'g', 'grid': 1, 'x': 0, 'y': 0}] * 2, 'name': '<b>自己的</b>'}]})
        all = json.loads(self.ask(self.b, 'GET', '/look/all', head=C1)[1]); self.assertEqual(all['off'], []); w = next(w for w in all['all'] if w['id'] == tag(70)); self.assertEqual(next(w for w in all['all'] if w['id'] == tag(71))['words'], '<b>自己的</b>')
        s, b, r = self.ask(self.b, 'GET', f"/look/picture/{w['photo']}", head=C1); self.assertEqual((s, r.getheader('Content-Type'), r.getheader('X-Content-Type-Options'), b), (200, 'image/jpeg', 'nosniff', jpeg()))
        do = lambda v, h: self.ask(self.b, 'POST', '/look/do', json.dumps(v).encode(), h)[0]
        v = {'id': tag(70), 'do': 'go', 'mark': w['mark']}
        self.assertEqual([do(v, L), do(v, C1), do(v | {'mark': 'x'}, L | C1), do(v | {'do': 5}, L | C1), do(v, L | C1), do(v, L | C1), do({'id': tag(70), 'do': 'back'}, L | C1)], [401, 403, 409, 400, 200, 409, 200])
        self.assertEqual((json.loads(self.ask(self.b, 'GET', '/look/rest', head=C1)[1]), self.ask(self.b, 'GET', '/look/rest')[0], json.loads(self.ask(self.b, 'GET', '/look/all/5', head=C1)[1])['all']), ({'changed': [], 'people': {}, 'edition': []}, 401, []))
        none = {'people': [], 'more': None}; hers = {'player': C.player(me(7))}; self.assertEqual((w['player'], json.loads(self.ask(self.b, 'GET', '/look/people', head=C1)[1]), self.ask(self.b, 'GET', '/look/people')[0]), (hers['player'], dict.fromkeys(('waits', 'shut', 'bad'), none), 401))
        self.assertEqual([do(hers | {'shut': True}, L), do(hers | {'shut': True}, L | C1), do(hers | {'net': True}, L | C1), do(hers | {'shut': 'no'}, L | C1), do({'player': 'x', 'shut': True}, L | C1)], [401, 200, 409, 404, 404])
        self.assertEqual([p['shut'] for p in json.loads(self.ask(self.b, 'GET', '/look/people', head=C1)[1])['shut']['people']], [1]); self.assertEqual([json.loads(self.ask(self.b, 'GET', f'/look/people/shut/{at}-' + '0' * 32, head=C1)[1])['more'] for at in (0, 999999999999)], [None] * 2); self.assertEqual([len(json.loads(self.ask(self.b, 'GET', f'/look/people/shut/{at}-' + '0' * 32, head=C1)[1])['people']) for at in (0, 999999999999)], [0, 1]); self.assertEqual({o['id'] for o in json.loads(self.ask(self.b, 'GET', '/look/people/' + hers['player'], head=C1)[1])['all']}, {tag(70), tag(71)}); self.assertEqual(do(hers | {'shut': False}, L | C1), 200)
        self.send(self.key(9) | {'do': [{'do': 'report', 'id': tag(71)}]}); self.assertEqual(([p['player'] for p in json.loads(self.ask(self.b, 'GET', '/look/reports/' + tag(71), head=C1)[1])['people']], self.ask(self.b, 'GET', '/look/reports/' + tag(71))[0]), ([C.player(me(9))], 401))
        self.assertEqual([do({'game': 'silver', 'on': False}, L), do({'game': 'x', 'on': False}, L | C1), do({'game': 'silver', 'on': False}, L | C1)], [401, 404, 200]); self.assertEqual(json.loads(self.send(self.key(8) | {'do': [self.MARK | {'id': tag(72)}]})[1])['did'][0]['why'], 'off'); do({'game': 'silver', 'on': True}, L | C1)
        self.assertEqual([enter('wrong', '9.9.9.9')[0] for _ in range(10)], [401] * 8 + [429] * 2); self.assertEqual(enter('a long password', '9.9.9.9')[0], 429); self.assertEqual(enter('a long password', '8.8.8.8')[0], 200)
        os.rename(self.password, self.password + 'x'); self.assertEqual(enter('a long password', '7.7.7.7')[0], 401); os.rename(self.password + 'x', self.password)


class Lost(Base):
    """Moments in which somebody was lost."""
    more = {'samples_enough': 3}
    def one(self, n, id, x=100, **o):
        shots = [{'t': 1000 * k, 'jpg': b64(jpeg(k, 200, 200))} | ({'at': ['g', x + k, 0, .5]} if k in (0, 4) else {}) for k in range(5)]
        return {'id': tag(id), 'gone': hashlib.sha256(word(n, id).encode()).hexdigest(), 'game': 'silver', 'plugin': '1.2.3', 'map': '5f5c', 'by': '0.4.0', 'why': 'lost', 'found': True, 'drift': 3.5, 'phone': False, 'size': [2560, 1440], 'shots': shots} | o
    def send(self, n, id, *a, who=None, **o): return self.c.lost(who or net(n), who or net(n), {'lost': [self.one(n, id, *a, **o)]})['did'][0]
    def there(self): return sorted(f.name for f in pathlib.Path(self.dir, 'kept', 'lost').glob('*.json'))
    def index(self): self.c.sweep(); self.c.build(); return json.loads(self.at('silver', self.list()['games']['silver']).read_bytes())

    def test_only_what_is_asked_for_is_kept(self):
        self.assertEqual(self.send(1, 1, secret='x', name='me'), {'ok': 1})
        v = json.loads(pathlib.Path(self.dir, 'kept', 'lost', tag(1) + '.json').read_bytes())
        self.assertEqual(set(v), {'game', 'plugin', 'map', 'by', 'why', 'found', 'phone', 'size', 'drift', 'shots'}); self.assertEqual(v['shots'][0]['at'], ['g', 100.0, 0.0, .5])
        shots = self.one(1, 2)['shots']
        for bad in ({'shots': shots[:2]}, {'shots': [s | {'t': k} for k, s in enumerate(shots * 13)]}, {'shots': [s | {'jpg': b64(jpeg(1, 640, 360))} for s in shots]}, {'shots': [s | {'jpg': b64(jpeg(1, 200, 200, end=b'more'))} for s in shots]}, {'why': 'fun'}, {'game': 'x'}, {'gone': 'x'}, {'shots': shots[::-1]}):
            self.assertEqual(self.send(1, 2, **bad)['ok'], 0, list(bad))
        self.assertEqual(self.there(), [tag(1) + '.json'])
        self.assertEqual(self.send(2, 3, 900, shots=[s | {'t': k} for k, s in enumerate(shots * 13)][:C.SHOTS])['ok'], 1, 'a minute of it, a second apart')

    def test_where_he_was_never_found_no_square_is_known_and_more_are_wanted(self):
        bare = lambda n: self.send(n, n, why='never', found=False, shots=[{k: s[k] for k in ('t', 'jpg')} for s in self.one(n, n)['shots']])
        self.assertEqual([bare(n)['ok'] for n in range(1, 6)], [1] * 5); self.assertNotIn('full', self.index())
        self.assertEqual(json.loads(pathlib.Path(self.dir, 'kept', 'lost', tag(1) + '.json').read_bytes())['why'], 'never')

    def test_of_one_place_a_few_from_different_nets_are_enough(self):
        self.assertEqual([self.send(1, 1)['ok'], self.send(1, 2)['ok'], self.send(1, 3, 400)['ok'], self.send(2, 4)['ok']], [1, 0, 1, 1])
        self.assertNotIn('full', self.index())
        self.assertEqual(self.send(3, 5)['ok'], 1)
        i = self.index()
        self.assertEqual(json.loads(self.at('silver', i['full']).read_bytes()), ['1.2.3|g|2|0']); self.assertEqual(i['lost'], 1)
        self.assertEqual(self.send(4, 6)['why'], 'enough')
        self.assertEqual(self.send(4, 7, plugin='1.2.4')['ok'], 1, 'a new version is lost there anew')
        # Fetched ones still count, and give their room back.
        for f in self.there(): pathlib.Path(self.dir, 'kept', 'lost', f).unlink()
        self.index(); self.assertEqual(self.send(5, 8)['why'], 'enough'); self.assertEqual(self.c.lost_look()['mb'], 0)

    def test_what_is_taken_back_is_gone_from_the_disk(self):
        self.send(1, 1); self.send(2, 2)
        back = lambda n, id: self.c.lost(net(n), net(n), {'back': [{'id': tag(id), 'word': word(n, id)}]})['back'][0]
        self.assertEqual(back(1, 2), {'ok': 1}); self.assertEqual(len(self.there()), 2, 'not that of somebody else')
        back(1, 1); self.assertEqual(self.there(), [tag(2) + '.json'])
        self.assertIn(tag(1), pathlib.Path(self.dir, 'kept', 'lost', 'back.txt').read_text())
        self.days(181); self.c.sweep(); self.assertEqual(self.there(), [])

    def test_when_it_is_full_nothing_is_taken_and_every_program_hears_so(self):
        self.send(1, 1); self.numbers['samples_mb'] = 0
        self.assertEqual(self.send(2, 2)['why'], 'room'); self.assertEqual(self.index()['lost'], 0)
        self.numbers['samples_mb'] = 9; self.assertEqual(self.index()['lost'], 1)
        self.c.switch('silver', False); self.assertEqual(self.send(2, 3)['why'], 'off')

    def test_they_are_fetched_and_what_is_taken_back_goes_there_too(self):
        import fetch
        self.send(1, 1); self.send(2, 2, 900, why='jump')
        lost, to = pathlib.Path(self.dir, 'kept', 'lost'), pathlib.Path(self.dir, 'pc')
        class Here:
            """The four things that are asked there."""
            def ask(_, line):
                if line.startswith('find'): return ''.join(f'{C.sha(f.read_bytes())}  ./{f.name}\n' for f in lost.glob('*.json')).encode()
                named = [lost / n for n in re.findall(r'\./(\w+\.json)', line)]
                if line.startswith('rm'): [f.unlink() for f in named]; return b''
                if line.startswith('tar'):
                    b = io.BytesIO()
                    with tarfile.open(fileobj=b, mode='w') as t: [t.add(f, './' + f.name) for f in named]
                    return b.getvalue()
                return (lost / 'back.txt').read_bytes() if (lost / 'back.txt').exists() else b''
        self.assertEqual(fetch.fetch(Here(), to), (2, 0)); self.assertEqual(self.there(), [])
        self.assertEqual(sorted(p.name for p in (to / 'silver/jump' / tag(2)).iterdir()), ['0.jpg', '1.jpg', '2.jpg', '3.jpg', '4.jpg', 'about.json'])
        self.c.sweep(); self.assertEqual(self.c.lost(net(1), net(1), {'back': [{'id': tag(1), 'word': word(1, 1)}]})['back'][0], {'ok': 1})
        self.assertEqual(fetch.fetch(Here(), to), (0, 1)); self.assertFalse((to / 'silver/lost' / tag(1)).exists())

    def test_the_owner_sees_some_and_deletes_one(self):
        self.send(1, 1); v = self.c.lost_look()
        self.assertEqual((v['games'], v['all'][0]['pictures'], self.c.lost_picture(tag(1), 0)[:2]), ({'silver': 1}, 5, b'\xff\xd8'))
        with self.c.whole(): self.c.drop_lost(tag(1))
        self.assertEqual((self.there(), self.c.lost_look()['all']), ([], []))


class Logs(Base):
    """What runs of the program have written down."""
    more = {'logs_each_day': 4}
    LOG = 'buoy 0.4.4 interface 0.3 me plugins \nwindows 25H2\n01-02 12:00:00.000 buoy     began in 20 ms\n'
    def send(self, n, run='20270102-120000', who=None, raw=None, **files):
        text = raw if raw is not None else gzip.compress(json.dumps({'log.txt': self.LOG} | {k.replace('_', '-') + '.txt': t for k, t in files.items()}).encode())
        return self.c.logged(who or net(n), who or net(n), {'log': [{'of': net(n), 'run': run, 'text': b64(text)}]})['did'][0]
    def at_(self): return pathlib.Path(self.dir, 'kept', 'logs')
    def there(self): return sorted(f.name for f in self.at_().iterdir())
    def hours(self, h): self.t += h * C.HOUR; self.c.sweep()

    def test_only_what_a_program_of_ours_writes_is_taken_and_nobody_is_named(self):
        self.assertEqual(self.send(1, log_kept=self.LOG, route='buoy route 1\nbegun 1 2\n', who='ab' * 16), {'ok': 1}); self.assertEqual(self.send(1), {'ok': 1}, 'the answer was lost')
        name = net(1) + '.20270102-120000.json.gz'
        self.assertEqual(self.there(), [name]); self.assertEqual(set(json.loads(gzip.decompress((self.at_() / name).read_bytes()))), {'log.txt', 'log-kept.txt', 'route.txt'})
        self.assertNotIn('ab' * 16, json.dumps([tuple(r) for r in self.c.all('SELECT * FROM logs')]))
        bad = [b'x', gzip.compress(b'[]'), gzip.compress(b'{}'), gzip.compress(json.dumps({'log.txt': 'hello'}).encode()), gzip.compress(json.dumps({'log.txt': self.LOG, '../x': 'y'}).encode()), gzip.compress(json.dumps({'log.txt': self.LOG, 'route.txt': 'x'}).encode()), gzip.compress(json.dumps({'log.txt': self.LOG}).encode()) + b'more']
        self.assertEqual([self.send(10 + i, raw=b)['ok'] for i, b in enumerate(bad)], [0] * len(bad))
        self.assertEqual([self.send(30, run='../20270102-120000')['why'], self.send(31, raw=gzip.compress(json.dumps({'log.txt': self.LOG + ' ' * C.TEXT}).encode()))['why']], ['run', 'large'], 'small as it comes, and large')
        self.assertEqual(len(self.there()), 1)

    def test_one_installation_cannot_fill_the_disk_and_a_full_one_takes_none(self):
        self.assertEqual([self.send(1, f'20270102-12000{i}')['ok'] for i in range(5)], [1, 1, 1, 1, 0])
        self.numbers['logs_mb'] = 0; self.assertEqual(self.send(2)['why'], 'room')

    def test_they_go_after_30_days_and_what_was_fetched_goes_here_too(self):
        import fetch
        self.send(1, route='buoy route 1\n\x1b[2J'); self.send(2); to = pathlib.Path(self.dir, 'pc')
        class Here:
            def ask(_, line):
                if line.startswith('find'): return ''.join(f'{C.sha(f.read_bytes())}  ./{f.name}\n' for f in self.at_().iterdir()).encode()
                named = [self.at_() / n for n in re.findall(r'\./(\S+\.json\.gz)', line)]
                if line.startswith('rm'): [f.unlink() for f in named]; return b''
                b = io.BytesIO()
                with tarfile.open(fileobj=b, mode='w') as t: [t.add(f, './' + f.name) for f in named]
                return b.getvalue()
        self.assertEqual(fetch.fetch_logs(Here(), to), (2, 0)); self.assertEqual(self.there(), [])
        self.assertEqual([(to / net(1) / '20270102-120000' / n).read_text() for n in ('log.txt', 'route.txt')], [self.LOG, 'buoy route 1\n?[2J'])
        self.hours(2); self.assertEqual(self.send(1), {'ok': 1}); self.assertEqual(self.there(), [], 'it is known still'); self.assertEqual(self.c.value('SELECT sum(size) FROM logs'), 0)
        self.assertEqual(fetch.fetch_logs(Here(), to, lambda: time.time() + 31 * C.DAY), (0, 2)); self.assertEqual(list(to.iterdir()), [])
        self.send(3); self.hours(24 * 31); self.assertEqual((self.there(), self.c.value('SELECT count(*) FROM logs')), ([], 0))


if __name__ == '__main__': unittest.main()

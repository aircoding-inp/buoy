#!/usr/bin/python3
"""What players put down for one another: marks, comments, routes, maps, and ways walked. Beside the inbox for feedback and apart from it. protocol.md
says what goes in and what comes out.

Only what is written reaches this program, and only through who knows the key. There are two entrances: `/write` for what carries a player's name,
`/walk` for ways walked, which carry none. What is read are plain files, laid anew every few moments in <public>: `list.json`, sealed, says
which files belong to it; all others are named by the hash of what is in them.

A player is the hash of a secret made on his PC. Nothing he sends is believed: every field has a form, every text is cleaned, everything
is counted. What passes is seen by all at once and waits for nobody; three who report it hide it, and the owner takes it away with one press.
What walks become is in walked.py.

`X-Who` and `X-Net` are hashes that stand for an address for one day and for its network, others at each entrance. They are kept in memory alone, to count. What is written
down of the network is a hash made anew for every place, so that one network has few voices there and nobody can tell by it what else came from it. Only of what
others see of a player one hash is kept for 30 days that is the same for all of it (`sent`), to know again who comes back to do harm.

commons.py serve <folder> <public> <numbers.json> <signs.js> <credentials> [port] [port of the owner's page]
    in <credentials>: key, password, seal.pem
commons.py password <file>    asks for the owner's password and keeps a hash of it
commons.py seal <file>        makes the key that seals the list, and tells its public half"""
import base64, binascii, collections, gzip, hashlib, hmac, http.cookies, http.server, ipaddress, json, math, os, pathlib, re, secrets, shutil, sqlite3, struct, subprocess, sys, threading, time, unicodedata, zlib

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))   # python -I leaves it out
import walked

HOUR, DAY = 3600, 86400
HERE = pathlib.Path(__file__).resolve().parent
SMALL, WALKS = 256 << 10, 64 << 10         # a request, one with ways walked; one with a map is as much larger as `map_kb` says
BOX = 224                                  # letters of what a password opens
SAMPLE = 4 << 20                           # one example of a moment in which a player was lost: program/commons.rs has the same
SHOTS = 64                                 # its pictures at most: two before, a minute of it a second apart, one after (lost.rs)
WALK = 8 << 10                             # one way
LOG = 384 << 10                            # a request with the text of one run, and that text unpacked: program/usage.rs sends less
TEXT = 3 << 20
TEXTS = {'log.txt': r'buoy [0-9]+\.[0-9]+\.[0-9]+ interface ', 'log-before.txt': r'buoy [0-9]+\.[0-9]+\.[0-9]+ interface ', 'log-kept.txt': 'buoy ', 'route.txt': r'buoy route 1\n'}   # how each of them begins
RUN = re.compile(r'20[0-9]{6}-[0-9]{6}(-[0-9]{1,2})?')
AT_ONCE = 12
ORDERS = 50                                # in one request
VALUES = 250_000                           # in one request: each becomes an object, and two letters can make one
HEAVY = ('keep', 'kept', 'mine')           # what may have a large answer or body: one of them in a request, or a small one would fill the memory
READS = ('mark', 'say', 'route', 'map', 'keep')   # what is taken apart before the lock
HOWS = ('up', 'down', 'jump', 'hook', 'door', 'teleport')
TAG = re.compile(r'[0-9a-f]{16,32}')
USER = re.compile(r'[a-z0-9]{4,16}')
PLUGIN = re.compile(r'[0-9A-Za-z.+-]{1,20}')
VERSION = re.compile(r'[0-9A-Za-z.]{0,20}')
AT_A_LOOK = 60
SAID, SHOWN = 2000, 12                     # letters and pictures of a map that the owner sees at once; the rest he asks for
EDITION = 20 * HOUR                        # of the day, UTC, from when on there is a new one
MORE = 2                               # so many pictures words may have beside the first
FORGET_GONE = 30 * DAY                 # so long nobody of the same network has a word on what the owner has put back
MAPS = ('ours', 'game')                     # of a game that are nobody's: the one that all share, and the game's own
SHARES = ('mark', 'say', 'change', 'route', 'map', 'name')   # what others see of him: who is shut out does none of it
JOINED = ('mark', 'say', 'change', 'route', 'map', 'judge', 'like', 'name', 'lock', 'keep', 'kept')   # only for who has registered
LETTERS = '23456789ABCDEFGHJKMNPQRSTUVWXYZ'  # of a short code: none that is easily taken for another


class No(Exception):
    """Refused, with a word for the program."""
    def __init__(self, status, why): self.status, self.why = status, why


# ---------------------------------------------------------------------------------------- what may be said

def clean(t, most):
    """One line of plain text, without anything that cannot be seen (also four letters of Korean that show nothing), turns letters around or piles them up."""
    if t is None: return ''
    if not isinstance(t, str) or len(t) > 4 * most + 100: raise No(400, 'words')
    out, marks = [], 0
    for c in unicodedata.normalize('NFC', t):
        kind = unicodedata.category(c)
        if kind[0] == 'C' and c not in '\n\t' or c in '\u115f\u1160\u3164\uffa0': continue
        marks = marks + 1 if kind[0] == 'M' else 0
        if marks <= 1: out.append(c)
    t = ' '.join(''.join(out).split())
    if len(t) > most: raise No(400, 'words')
    return t

LINK = re.compile(r'://|www\.|(?<![a-z0-9])[a-z0-9-]+\.(?:com|cn|net|org|cc|xyz|top|io|gg|me|tv|vip|club|shop|app|link|site|info|ru|tk|ly|be)(?![a-z0-9])|@[a-z0-9]')
REACH = re.compile(r'(?<![a-z])(?:qq|vx|wx|wechat|weixin|telegram|discord|whatsapp)(?![a-z])|[qv扣]\s*[群信]|扣扣|微信|薇信|加我|加群|群号|二维码|公众号')
DIGITS = str.maketrans('〇零一二三四五六七八九', '00123456789')
def alike(name):
    """What two names have in common that one takes for the same: without signs between, and in one way of writing."""
    t = unicodedata.normalize('NFKC', name).casefold()
    return ''.join(c for c in t if c.isalnum()) or t

def said(t, most, long=False):
    """Words of a player that others see: without a link, and without anything by which one could be reached. What one tells of a door has six digits
    at most; `long`: the code of a puzzle may have any number of them."""
    t = clean(t, most)
    low = unicodedata.normalize('NFKC', t).lower()
    if LINK.search(low) or REACH.search(low) or not long and re.search(r'(?:\d[\s\-_.,，。、·*/|]*){7}', low.translate(DIGITS)): raise No(400, 'contact')
    return t

class Words:
    """What nobody has to read: the list in the folder, read again when it has changed. words.txt says how it is written."""
    def __init__(self, file):
        self.file, self.was, self.broken, self.all = file, None, False, None
        if not os.path.exists(file): put(file, HERE.joinpath('words.txt').read_bytes())
        self.read()

    @staticmethod
    def low(t): return unicodedata.normalize('NFKC', t).lower()
    # Where a sentence or a part of it ends no word goes on.
    @staticmethod
    def bare(t, signs): return ''.join('\n' if c in '\n。,!?;:' else c for c in t if c.isalnum() or c in '\n。,!?;:' or c in signs)

    def read(self):
        now = os.stat(self.file)
        if (now := (now.st_mtime_ns, now.st_size)) == self.was: return
        lines = [l for l in map(str.strip, self.low(pathlib.Path(self.file).read_text('utf-8-sig')).splitlines()) if l and l[0] != '#']
        latin = [l for l in lines if re.fullmatch('[a-z]+', l)]
        # A sign that stands in a word of the list is no punctuation.
        signs = {c for l in lines for c in l.lstrip('+') if unicodedata.category(c) == 'So'}
        bad, fine = ([w for l in lines if l not in latin and (l[0] == '+') == plus and (w := self.bare(l, signs))] for plus in (False, True))
        fine = {w: [(e, m.start()) for e in fine for m in re.finditer(re.escape(w), e)] for w in bad}
        # Two letters with a space, a line or a dot between them are more often two spots, or the way from one to the other.
        latin = re.compile('(?<![a-z])(?:' + '|'.join(('[ .*·_-]*' if len(w) > 2 else '[.*_]*').join(w) for w in latin) + ')(?![a-z])') if latin else None
        # All of it at once, for several ask at the same time.
        self.all, self.was = (signs, bad, fine, latin), now

    def has(self, *texts):
        # One that is being written just now, or is broken, leaves the last one in force.
        try: self.read(); self.broken = False
        except (OSError, ValueError) as e:
            if not self.broken: print(f'words.txt: {type(e).__name__}', file=sys.stderr, flush=True)
            self.broken = True
        t, (signs, bad, fine, latin) = self.low('\n'.join(texts)), self.all
        if latin and latin.search(t): return True
        t = self.bare(t, signs)
        return any(not any(i >= k and t.startswith(e, i - k) for e, k in fine[w]) for w in bad if w in t for i in (m.start() for m in re.finditer(re.escape(w), t)))

def number(v, most=1e7):
    if isinstance(v, bool) or not isinstance(v, (int, float)): raise No(400, 'number')
    try: v = float(v)
    except OverflowError: raise No(400, 'number')
    if not math.isfinite(v) or abs(v) > most: raise No(400, 'number')
    return round(v, 1)

def word(v, most=64):
    """The name of a chart or a place, as the game's map has it."""
    if not isinstance(v, str) or not 0 < len(v) <= most or any(unicodedata.category(c)[0] == 'C' for c in v): raise No(400, 'id')
    return v

def tag(v):
    if not isinstance(v, str) or not TAG.fullmatch(v): raise No(400, 'id')
    return v

def grid(v):
    if isinstance(v, bool) or not isinstance(v, int) or not 1 <= v <= 1000000: raise No(400, 'grid')
    return v

def plugin(v):
    if not isinstance(v, str) or not PLUGIN.fullmatch(v): raise No(400, 'plugin')
    return v

def version(v):
    """Of the game's own map, which many have. What a program calls the map of a player has the id of that map in it, and would join all his walks."""
    if v is not None and (not isinstance(v, str) or not VERSION.fullmatch(v)): raise No(400, 'map')
    return v or ''

def items(v, most, least=0):
    if not isinstance(v, list) or not least <= len(v) <= most: raise No(400, 'list')
    return v

def spot(o):
    at = {'chart': word(o.get('chart'))}
    at['grid'] = grid(o.get('grid'))
    at |= {'x': number(o.get('x')), 'y': number(o.get('y'))}
    if o.get('z') is not None: at['z'] = number(o['z'])
    return at


def signs(text):
    """The names of the signs, out of the page's own file."""
    all = {m[1] for line in text.splitlines() if (m := re.match(r"\s*(\w+): \{ d: '", line))}
    if not all: raise ValueError('no signs')
    return all


# What an entry of a map may say, as host/src/maps.rs has it: text, number, boolean, list; `!` it must.
PARTS = {
    'places': 'kind:t grid:n x:n y:n z:n chart:t or:l area:t name:t at:t way:t tip:t code:l count:n within:n photo:t was:o spoils:b',
    'kinds': 'name:t! group:t image:t again:b aside:b',
    'areas': 'name:t! chart:t! grid:n shape:l! in:t',
    'grounds': 'chart:t! grid:n file:t! x:n! y:n! w:n! h:n!',
}
WRITTEN = ('name', 'group', 'at', 'way', 'tip')   # of an entry: what a player may have written himself
FILE, SHOT = re.compile(r'[0-9a-zA-Z]{1,39}\.webp'), re.compile(r'[0-9a-zA-Z]{1,39}\.jpg')
SIDE = 4096                                      # so wide or high the page makes a picture that lies on the ground

def stops(v, most, least=0):
    out = []
    for s in items(v, most, least):
        if not isinstance(s, dict): raise No(400, 'stop')
        o = spot(s)
        if s.get('id') is not None: o['id'] = word(s['id'], 160)
        if s.get('kind') is not None: o['kind'] = word(s['kind'], 80)
        if s.get('how') is not None:
            if s['how'] not in HOWS: raise No(400, 'how')
            o['how'] = s['how']
        out.append(o)
    return out

def entry(part, e):
    if e is False and part == 'places': return False
    if not isinstance(e, dict): raise No(400, 'map')
    out = {}
    for f in PARTS[part].split():
        n, kind = f.split(':')
        v, must = e.get(n), kind.endswith('!')
        if v is None:
            if must: raise No(400, 'map')
            if n in e: out[n] = None
            continue
        if n == 'grid': out[n] = grid(v)
        elif kind[0] == 't': out[n] = (said if n in WRITTEN else clean)(v, 40 if n in ('name', 'group') else 1000)
        elif kind[0] == 'n': out[n] = number(v)
        elif kind[0] == 'b':
            if not isinstance(v, bool): raise No(400, 'map')
            out[n] = v
        elif n == 'shape':
            out[n] = [[number(a), number(b)] for a, b in (items(p, 2, 2) for p in items(v, 2000, 3))]
        elif n == 'was':
            if not isinstance(v, dict): raise No(400, 'map')
            out[n] = {k: number(v[k]) if k in 'xyz' else clean(v[k], 160) for k in ('kind', 'chart', 'area', 'x', 'y', 'z') if v.get(k) is not None}
        else: out[n] = [said(t, 160, long=True) for t in items(v, 20)]
    if out.get('chart') and 'grid' not in out: raise No(400, 'grid')
    return out

def picture(b, wide, square=False):
    """A plain JPEG and nothing beside it: no notes of the camera or of a program, no second picture, nothing behind its end."""
    def no(): raise No(400, 'picture')
    if b[:2] != b'\xff\xd8' or b[-2:] != b'\xff\xd9': no()
    i, size = 2, None
    while True:
        if i + 4 > len(b) or b[i] != 0xff: no()
        kind, long = b[i + 1], struct.unpack('>H', b[i + 2:i + 4])[0]
        part = b[i + 4:i + 2 + long]
        if long < 2 or i + 2 + long > len(b): no()
        if kind == 0xe0:
            if long != 16 or part[:5] != b'JFIF\0' or part[12:14] != b'\0\0': no()
        elif kind in (0xc0, 0xc1, 0xc2):
            if size or long < 11: no()
            size = struct.unpack('>HH', part[1:5])
        elif kind not in (0xdb, 0xc4, 0xdd, 0xda): no()
        i += 2 + long
        if kind == 0xda:
            # Within what is drawn an FF is followed by a zero or a mark to begin again; anything else is the next piece.
            while (i := b.find(b'\xff', i)) >= 0 and i + 1 < len(b) and (b[i + 1] == 0 or 0xd0 <= b[i + 1] <= 0xd7): i += 2
            if i < 0 or i + 1 >= len(b): no()
            if b[i + 1] == 0xd9: break
    if i + 2 != len(b) or not size or not (64 <= size[0] <= wide and 64 <= size[1] <= wide) or square and abs(size[0] - size[1]) > 2: no()
    return b

def drawn(b):
    """A plain WebP as the page makes it: one picture, see-through where nothing is, and no notes of any program in it."""
    def no(): raise No(400, 'picture')
    if len(b) < 12 or b[:4] != b'RIFF' or b[8:12] != b'WEBP' or int.from_bytes(b[4:8], 'little') != len(b) - 8: no()
    i, parts = 12, []
    while i < len(b):
        long = int.from_bytes(b[i + 4:i + 8], 'little')
        parts.append((b[i:i + 4], b[i + 8:i + 8 + long])); i += 8 + long
        if long % 2:
            if b[i:i + 1] != b'\0': no()
            i += 1
    if i != len(b) or [k for k, _ in parts] not in ([b'VP8 '], [b'VP8L'], [b'VP8X', b'VP8 '], [b'VP8X', b'ALPH', b'VP8 '], [b'VP8X', b'VP8L']): no()
    sizes, n = set(), lambda b: int.from_bytes(b, 'little')
    for k, p in parts:
        if k == b'VP8X':
            if len(p) != 10 or p[0] & ~0x10: no()
            sizes.add((n(p[4:7]) + 1, n(p[7:10]) + 1))
        elif k == b'VP8 ':
            if len(p) < 10 or p[3:6] != b'\x9d\x01\x2a': no()
            sizes.add((n(p[6:8]) & 0x3fff, n(p[8:10]) & 0x3fff))
        elif k == b'VP8L':
            if len(p) < 5 or p[0] != 0x2f: no()
            sizes.add(((n(p[1:5]) & 0x3fff) + 1, (n(p[1:5]) >> 14 & 0x3fff) + 1))
    if len(sizes) != 1 or not all(0 < s <= SIDE for s in next(iter(sizes))): no()
    return b

def written(m):
    """All that somebody may have written himself in a map."""
    return list(dict.fromkeys(t for part in PARTS for e in m[part].values() if e for t in [e[k] for k in WRITTEN if isinstance(e.get(k), str) and e[k]] + (e.get('code') or [])))

def glance(texts, names):
    """What the owner sees of a map at once. It is made when the map comes, so that nobody has to take a hundred of them apart to look at his page."""
    some, n = [], 0
    for t in texts:
        if (n := n + len(t)) > SAID: break
        some.append(t)
    return dump({'said': some, 'pictures': names[:SHOWN], 'rest': int(len(some) < len(texts) or len(names) > SHOWN)}).decode()

def whole_map(v, wide):
    """A map made anew from what is allowed in it: its bytes, its name, how many places, all that somebody may have written in it, and the names of its pictures."""
    if not isinstance(v, dict) or v.get('buoy') != 'map@1' or not isinstance(v.get('map'), dict): raise No(400, 'map')
    name = said(v['map'].get('name'), 40)
    if not name: raise No(400, 'name')
    out = {'buoy': 'map@1', 'map': {'name': name}, 'only': v.get('only') is True}
    for part in PARTS:
        all = v.get(part) or {}
        if not isinstance(all, dict) or len(all) > (20000 if part == 'places' else 2000): raise No(400, 'map')
        # What was sent goes as what is kept comes: both together would be twice as much.
        out[part] = {word(i, 160): entry(part, all.pop(i)) for i in list(all)}
    if not (out['places'] or out['areas'] or out['grounds']): raise No(400, 'empty')
    # What lies on the ground goes along, or the map says that it does not.
    all, names = v.get('pictures') or {}, sorted({g['file'] for g in out['grounds'].values()})
    if not isinstance(all, dict) or not all.keys() >= set(names) or any(not FILE.fullmatch(n) or not isinstance(all[n], str) for n in names): raise No(400, 'picture')
    kept = {n: base64.b64encode(drawn(base64.b64decode(all[n], validate=True))).decode() for n in names}
    # And the pictures of the marks that he has put there; any other name of one is of his PC alone.
    for e in out['places'].values():
        if not e or not (n := e.pop('photo', None)): continue
        if SHOT.fullmatch(n) and isinstance(all.get(n), str): e['photo'] = n; kept[n] = base64.b64encode(picture(base64.b64decode(all[n], validate=True), wide)).decode()
    if kept: out['pictures'] = kept
    if v.get('bare') is True: out['bare'] = True
    return dump(out), name, len(out['places']), written(out), sorted(kept)


def way(o, games):
    """One way walked, or what became of being led. When it was is not asked, nor who; the service knows him again only at this one place."""
    out = {'id': tag(o.get('id')), 'game': o.get('game'), 'what': o.get('what'), 'chart': word(o.get('chart')), 'grid': grid(o.get('grid')), 'plugin': plugin(o.get('plugin')), 'voice': tag(o.get('voice')), 'gone': o.get('gone'),
           'led': word(o['led'], 80) if o.get('led') else '', 'map': version(o.get('map')), 'place': word(o['place'], 160) if o.get('place') else '', 'kind': word(o['kind'], 80) if o.get('kind') else ''}
    if not isinstance(out['game'], str) or out['game'] not in games: raise No(404, 'game')
    if out['what'] not in ('took', 'later') or not isinstance(out['gone'], str) or not re.fullmatch('[0-9a-f]{64}', out['gone']): raise No(400, 'walk')
    if not out['place'] and (out['what'] == 'later' or not out['kind']): raise No(400, 'place')
    acts, floors = ([clean(t, 40) for t in items(o.get(k) or [''], 40, 1)] for k in ('acts', 'floors'))
    spots, before = [], -1
    def one_of(l, i):
        if not isinstance(i, int) or isinstance(i, bool) or not 0 <= i < len(l): raise No(400, 'spot')
        return l[i]
    for s in items(o.get('spots') or [], 600, 2 if out['what'] == 'took' else 0):
        s = items(s, 6, 3)
        s, t = s + [None, 0, 0][len(s) - 3:], s[0]
        if not isinstance(t, int) or isinstance(t, bool) or not before <= t <= DAY * 10: raise No(400, 'spot')
        before = t
        spots.append([t, number(s[1]), number(s[2]), None if s[3] is None else number(s[3]), one_of(floors, s[4]), one_of(acts, s[5])])
    if spots: spots = [[p[0] - spots[0][0], *p[1:]] for p in spots]
    out['spots'] = spots
    if len(dump(out)) > WALK: raise No(413, 'large')
    return out

WHYS = ('lost', 'never', 'jump', 'differs', 'noted')
SQUARE = 50                                # lost.rs has the same
def sample(o, games):
    """One moment in which somebody was lost: small square pictures of his minimap, a second apart, and where he was before and after. Nothing else is taken."""
    v = {'game': o.get('game'), 'plugin': plugin(o.get('plugin')), 'map': version(o.get('map')), 'by': plugin(o.get('by')), 'why': o.get('why'), 'found': o.get('found') is True, 'phone': o.get('phone') is True}
    if not isinstance(v['game'], str) or v['game'] not in games: raise No(404, 'game')
    if v['why'] not in WHYS or not isinstance(o.get('gone'), str) or not re.fullmatch('[0-9a-f]{64}', o['gone']): raise No(400, 'sample')
    v['size'] = [int(number(n, 1e5)) for n in items(o.get('size'), 2, 2)]
    if o.get('drift') is not None: v['drift'] = number(o['drift'])
    v['shots'], before = [], 0
    for s in items(o.get('shots'), SHOTS, 3):
        if not isinstance(s, dict) or not isinstance(t := s.get('t'), int) or isinstance(t, bool) or not before <= t <= DAY * 1000: raise No(400, 'shot')
        try: b = picture(base64.b64decode(s.get('jpg'), validate=True), 800, True)
        except (TypeError, ValueError): raise No(400, 'picture')
        before = t; v['shots'].append({'t': t, 'jpg': base64.b64encode(b).decode()})
        if s.get('at') is not None:
            c, x, y, metres = items(s['at'], 4, 4)
            number(metres); v['shots'][-1]['at'] = [word(c), number(x), number(y), round(float(metres), 3)]
    at = next((s['at'] for s in v['shots'] if 'at' in s), None)
    square = f"{v['plugin']}|" + (f'{at[0]}|{math.floor(at[1] / SQUARE)}|{math.floor(at[2] / SQUARE)}' if at else '')
    return tag(o.get('id')), o['gone'], square, v

def texts(b):
    """What one run has written down: these files, each as a program of ours begins it, and nothing else. Unpacked no further than it may be large."""
    try:
        d = zlib.decompressobj(31)
        t = d.decompress(base64.b64decode(b, validate=True), TEXT)
        if not d.eof or d.unused_data: raise No(413, 'large')
        v = json.loads(t)
    except (TypeError, ValueError, zlib.error, RecursionError): raise No(400, 'text')
    if not isinstance(v, dict) or 'log.txt' not in v or not set(v) <= set(TEXTS) or not all(isinstance(t, str) and re.match(TEXTS[n], t) for n, t in v.items()): raise No(400, 'text')
    return v

def packed(l):
    """A line as it is sent: floors and what he does only where they change."""
    out = {'spots': [[p[0], p[1], p[2]] + ([p[3]] if p[3] is not None else []) for p in l]}
    for k, n in ((4, 'floors'), (5, 'acts')):
        all = [[i, p[k]] for i, p in enumerate(l) if not i or p[k] != l[i - 1][k]]
        if all != [[0, '']]: out[n] = all
    return out

def dump(v): return json.dumps(v, ensure_ascii=False, separators=(',', ':')).encode()
def sha(b): return hashlib.sha256(b.encode() if isinstance(b, str) else b).hexdigest()
def network(a, four, six):
    """The net of an address, as large as is said for each of both kinds; nothing if it is none."""
    try: a = ipaddress.ip_address(a)
    except ValueError: return ''
    if a.version == 6 and a.ipv4_mapped: a = a.ipv4_mapped
    return str(ipaddress.ip_network((a, four if a.version == 4 else six), strict=False))
def player(secret):
    if not isinstance(secret, str) or not re.fullmatch(r'[0-9a-f]{64}', secret): raise No(400, 'me')
    return sha(secret)[:32]

def put(to, b, mode=0o600):
    part = f'{to}.{secrets.token_hex(4)}.part'
    with open(os.open(part, os.O_WRONLY | os.O_CREAT | os.O_EXCL, mode), 'wb') as f:
        f.write(b)
        f.flush()
        os.fsync(f.fileno())
    if os.name != 'nt': os.chmod(part, mode)
    os.replace(part, to)

def seal(b, pem):
    """The way host/src/seal.rs has it: ECDSA on P-256 over SHA-256, the two numbers one after the other. By openssl, which is on every server."""
    d = subprocess.run(['openssl', 'dgst', '-sha256', '-sign', pem], input=b, capture_output=True, check=True, timeout=20).stdout
    out, i = b'', 2
    for _ in range(2):
        n = d[i + 1]
        out += int.from_bytes(d[i + 2:i + 2 + n], 'big').to_bytes(32, 'big')
        i += 2 + n
    return out.hex()

def about(n):
    """Of a large number only about how many: else every voice would change a file that everybody then fetches."""
    if n < 20: return n
    step = 10 ** (len(str(n)) - 1) // 2 or 1
    return n // step * step


# ---------------------------------------------------------------------------------------- what is kept

SCHEMA = """
CREATE TABLE IF NOT EXISTS said(what TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
-- shut: 1, the owner has shut him out; 2, so much of his was hidden by reports that the rest waits for the owner.
CREATE TABLE IF NOT EXISTS players(id TEXT PRIMARY KEY, since INTEGER NOT NULL, name TEXT NOT NULL DEFAULT '', shut INTEGER NOT NULL DEFAULT 0, known TEXT NOT NULL DEFAULT '', named INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS known ON players(known) WHERE known<>'';
CREATE INDEX IF NOT EXISTS of_shut ON players(shut);
-- Who has registered. `proof` is made of his password on his PC, and here is only a hash of it; `box` holds his number and the key of his records, which only the password opens. `spare`
-- and `spare_box`: the same by the words for who has forgotten it. Nobody here can open either.
CREATE TABLE IF NOT EXISTS accounts(player TEXT PRIMARY KEY, salt TEXT NOT NULL, proof TEXT NOT NULL, box TEXT NOT NULL, spare TEXT NOT NULL, spare_box TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
-- One for each PC and phone on which he is signed in, as a hash. A new password takes them all away. at: the day on which it was used last, for one that is not used any more goes.
CREATE TABLE IF NOT EXISTS keys(id TEXT PRIMARY KEY, player TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS keys_of ON keys(player);
-- What he has collected in a game, closed by a key that is not here. number: one more each time.
CREATE TABLE IF NOT EXISTS records(player TEXT NOT NULL, game TEXT NOT NULL, number INTEGER NOT NULL, body BLOB NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(player, game));
-- what: mark, say, change, route, map. state: lit, hidden (by reports, or of no use to most), waits (with all of his, for the owner), gone (the owner has taken it away).
-- A say and a change are about the mark `of` or the place `place` of the map. Of a change `kind` is at, kind or gone, and `body` what it should be, nothing for as it was.
-- net: of a change alone, the same for all that comes from there about this one place. up, led: how many players, as others see it. down, thanks: from how many networks it was
-- called useless, and was of use to others than its maker's own, as `nets_of` counts them: by these it is weighed.
-- sum: a hash of `body`. glance: what the owner sees of a map at once, as `glance` makes it. By both his page needs no `body`, which may be large. That is the last of all, for whoever reads what comes after it reads through all of it;
-- and this table and `records` have a rowid, or whoever looks for an id reads through the bodies that lie on the way.
-- edition: the day on which it came into the daily edition; barred: the owner wants it in none; kept: he has seen it as it stands, and it stays.
CREATE TABLE IF NOT EXISTS things(id TEXT PRIMARY KEY, what TEXT NOT NULL, game TEXT NOT NULL, owner TEXT NOT NULL, net TEXT NOT NULL DEFAULT '', of TEXT NOT NULL DEFAULT '', place TEXT NOT NULL DEFAULT '',
  chart TEXT NOT NULL DEFAULT '', grid INTEGER NOT NULL DEFAULT 1, x REAL, y REAL, z REAL, kind TEXT NOT NULL DEFAULT '', words TEXT NOT NULL DEFAULT '', photo TEXT NOT NULL DEFAULT '', spoils INTEGER NOT NULL DEFAULT 0, asks INTEGER NOT NULL DEFAULT 0,
  number INTEGER NOT NULL DEFAULT 0, code TEXT, state TEXT NOT NULL DEFAULT 'lit', at INTEGER NOT NULL, changed INTEGER NOT NULL, up INTEGER NOT NULL DEFAULT 0, led INTEGER NOT NULL DEFAULT 0, down INTEGER NOT NULL DEFAULT 0, thanks INTEGER NOT NULL DEFAULT 0,
  edition INTEGER NOT NULL DEFAULT 0, barred INTEGER NOT NULL DEFAULT 0, kept INTEGER NOT NULL DEFAULT 0, sum TEXT NOT NULL DEFAULT '', glance TEXT NOT NULL DEFAULT '', body BLOB);
CREATE INDEX IF NOT EXISTS of_owner ON things(owner);
CREATE INDEX IF NOT EXISTS of_game ON things(game, state);
CREATE INDEX IF NOT EXISTS of_thing ON things(of);
CREATE INDEX IF NOT EXISTS of_place ON things(game, place);
CREATE INDEX IF NOT EXISTS of_photo ON things(photo);
CREATE INDEX IF NOT EXISTS of_time ON things(changed);
CREATE INDEX IF NOT EXISTS of_size ON things(what) WHERE what IN ('route','map');
CREATE UNIQUE INDEX IF NOT EXISTS of_code ON things(code);
-- what: up (it was of use to him), down (it was not), led (it brought him to something), report. Each once for a player. net: 'own' where its maker has sent something from the same.
-- Of a map also took (he has fetched it) and liked (what was `up` before the map was changed), and `up` is that he likes it. thing: an id, or <game>/ours and <game>/game for the two maps that are nobody's.
CREATE TABLE IF NOT EXISTS voices(thing TEXT NOT NULL, what TEXT NOT NULL, player TEXT NOT NULL, net TEXT NOT NULL, PRIMARY KEY(thing, what, player)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS voices_of ON voices(player);
-- Who cannot find a mark or a place.
CREATE TABLE IF NOT EXISTS seeks(game TEXT NOT NULL, of TEXT NOT NULL, place TEXT NOT NULL, player TEXT NOT NULL, net TEXT NOT NULL, chart TEXT NOT NULL, grid INTEGER NOT NULL, x REAL, y REAL, at INTEGER NOT NULL, PRIMARY KEY(game, of, place, player)) WITHOUT ROWID;
-- Who sent what others see, and by what network, for 30 days: `net` is the same for all that comes from there, and no address. reported: 1 by somebody, 2 so that it was hidden. away: by the owner.
CREATE TABLE IF NOT EXISTS sent(id TEXT NOT NULL, player TEXT NOT NULL, net TEXT NOT NULL, at INTEGER NOT NULL, reported INTEGER NOT NULL DEFAULT 0, away INTEGER NOT NULL DEFAULT 0, PRIMARY KEY(id, player)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS sent_by ON sent(player);
CREATE INDEX IF NOT EXISTS sent_from ON sent(net);
-- Networks that the owner has shut out, until then.
CREATE TABLE IF NOT EXISTS nets(net TEXT PRIMARY KEY, until INTEGER NOT NULL) WITHOUT ROWID;

-- What walks were sent. `day` is the only time there is; `voice`, `net` and the order of `number` mean something at this one place only.
CREATE TABLE IF NOT EXISTS walks(number INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE, game TEXT NOT NULL, place TEXT NOT NULL, chart TEXT NOT NULL, grid INTEGER NOT NULL, plugin TEXT NOT NULL, what TEXT NOT NULL, led TEXT NOT NULL, voice TEXT NOT NULL, net TEXT NOT NULL,
  gone TEXT NOT NULL, day INTEGER NOT NULL, map TEXT NOT NULL, slow REAL NOT NULL, bent INTEGER NOT NULL, x REAL, y REAL, z REAL, body BLOB NOT NULL);
CREATE INDEX IF NOT EXISTS walks_led ON walks(game, place, led);
CREATE INDEX IF NOT EXISTS walks_day ON walks(day);
-- The last piece of a walk that others may be led along; it is forgotten with the walk, or gives its place to a later one of the same way. led: how many it has brought there.
CREATE TABLE IF NOT EXISTS trails(id TEXT PRIMARY KEY, game TEXT NOT NULL, place TEXT NOT NULL, chart TEXT NOT NULL, grid INTEGER NOT NULL, plugin TEXT NOT NULL, net TEXT NOT NULL, gone TEXT NOT NULL, day INTEGER NOT NULL, slow REAL NOT NULL, x0 REAL, y0 REAL, x1 REAL, y1 REAL, line TEXT NOT NULL, led INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID;
-- Of a line that is gone only how many it has brought there, for the program of who walked it.
CREATE TABLE IF NOT EXISTS thanked(id TEXT PRIMARY KEY, game TEXT NOT NULL, gone TEXT NOT NULL, led INTEGER NOT NULL) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS trails_to ON trails(game, place);
CREATE INDEX IF NOT EXISTS trails_on ON trails(game, chart, grid, x0);
CREATE INDEX IF NOT EXISTS trails_day ON trails(day);
-- Moments in which players were lost, for whoever makes the plugins better. `here`: whether the file is still on this machine. `net` is another for each square.
CREATE TABLE IF NOT EXISTS lost(id TEXT PRIMARY KEY, game TEXT NOT NULL, square TEXT NOT NULL, net TEXT NOT NULL, why TEXT NOT NULL, gone TEXT NOT NULL, size INTEGER NOT NULL, day INTEGER NOT NULL, here INTEGER NOT NULL) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS lost_at ON lost(game, square);
-- Runs of which the text was sent. id: the random number of an installation, which stands nowhere else, and the run's beginning by its clock. Nothing here says from where it came.
CREATE TABLE IF NOT EXISTS logs(id TEXT PRIMARY KEY, size INTEGER NOT NULL, day INTEGER NOT NULL, here INTEGER NOT NULL) WITHOUT ROWID;
-- What is left of walks that were forgotten: how many, and how slow.
CREATE TABLE IF NOT EXISTS totals(game TEXT NOT NULL, place TEXT NOT NULL, arm TEXT NOT NULL, took REAL NOT NULL, later REAL NOT NULL, slow REAL NOT NULL, timed REAL NOT NULL, day INTEGER NOT NULL, PRIMARY KEY(game, place, arm)) WITHOUT ROWID;
-- Places that players found and no map had. The id stays whatever is reckoned.
CREATE TABLE IF NOT EXISTS found(id TEXT PRIMARY KEY, game TEXT NOT NULL, chart TEXT NOT NULL, grid INTEGER NOT NULL, kind TEXT NOT NULL, x REAL NOT NULL, y REAL NOT NULL, z REAL, sure INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS found_at ON found(game, chart, grid, kind, x);
-- What everybody gets to know of a place. seen: from how many networks somebody was there.
CREATE TABLE IF NOT EXISTS ground(game TEXT NOT NULL, place TEXT NOT NULL, chart TEXT NOT NULL, grid INTEGER NOT NULL, x REAL NOT NULL, y REAL NOT NULL, seen INTEGER NOT NULL, doc TEXT NOT NULL, PRIMARY KEY(game, place)) WITHOUT ROWID;
"""
COLUMNS = 'id what game owner net of place chart grid x y z kind words photo spoils asks body number code state at changed up led down thanks edition barred kept sum glance'.split()
BLANK = dict.fromkeys(COLUMNS, '') | {'grid': 1, 'state': 'lit', 'code': None, 'body': None} | dict.fromkeys(('x', 'y', 'z')) | dict.fromkeys(('spoils', 'asks', 'number', 'up', 'led', 'down', 'thanks', 'edition', 'barred', 'kept'), 0)
LIGHT = ','.join('t.' + c for c in COLUMNS if c != 'body')   # all of a thing but what may be large
STATE = 'id what game owner x state changed barred kept down'.split()   # by what it is as it was before the owner said something to it
EMPTY = dict.fromkeys(('x', 'y', 'z', 'body'))   # of a change that is put back and that he has taken back too


class Commons:
    def __init__(self, folder, public, numbers, signs, clock=time.time, key=b'', pem=None):
        self.folder, self.public, self.n, self.signs, self.clock, self.key, self.pem = folder, public, numbers, signs, clock, key, pem
        self.lock, self.counts, self.window, self.laying = threading.RLock(), {}, {}, threading.Lock()
        for f in ('photos', 'lost', 'logs'): os.makedirs(os.path.join(folder, f), exist_ok=True)
        os.makedirs(public, exist_ok=True)
        self.db = sqlite3.connect(os.path.join(folder, 'commons.db'), check_same_thread=False, isolation_level=None)
        self.db.row_factory = sqlite3.Row
        for p in ('journal_mode=WAL', 'synchronous=NORMAL', 'secure_delete=ON'): self.db.execute('PRAGMA ' + p)
        self.renew_tables()
        self.words = Words(os.path.join(folder, 'words.txt'))
        # Games whose files are not as the database has them, and places to be reckoned anew.
        self.dirty, self.places, self.undo, self.files = set(numbers['games']), {tuple(r) for r in self.all('SELECT game, place FROM walks UNION SELECT game, place FROM trails')}, {}, {}

    def renew_tables(self):
        """The tables of an older service are laid anew as they are now, with all that is in them, and what is reckoned from a body when that comes is reckoned. All of it, or nothing."""
        new = sqlite3.connect(':memory:'); new.executescript(SCHEMA)
        made = lambda db: dict(tuple(r) for r in db.execute("SELECT name, sql FROM sqlite_master WHERE type='table'"))
        columns = lambda db, table: [c[1] for c in db.execute(f'PRAGMA table_info({table})')]
        with self.whole():
            was = made(self.db)
            for table, sql in made(new).items():
                if was.get(table, sql) == sql: continue
                has, should = columns(self.db, table), columns(new, table)
                both = ','.join(c for c in should if c in has)
                self.db.execute(f'ALTER TABLE {table} RENAME TO older'); self.db.execute(sql)
                self.db.execute(f'INSERT INTO {table}({both}) SELECT {both} FROM older'); self.db.execute('DROP TABLE older')
        new.close()
        self.db.executescript(SCHEMA)
        for id, what in self.all("SELECT id, what FROM things WHERE body IS NOT NULL AND sum=''"):
            b = self.value('SELECT body FROM things WHERE id=?', id); m = json.loads(b) if what == 'map' else {}
            self.set(id, sum=sha(b)[:16], glance=glance(written(m), sorted(m.get('pictures') or {})) if m else '')
        self.tell('records', self.value('SELECT coalesce(sum(length(body)),0) FROM records'))

    def now(self): return int(self.clock())
    # One connection for all threads: whoever only asks takes the lock too.
    def all(self, q, *a):
        with self.lock: return self.db.execute(q, a).fetchall()
    def one(self, q, *a):
        with self.lock: return self.db.execute(q, a).fetchone()
    def value(self, q, *a): return self.one(q, *a)[0]
    def thing(self, id): return self.one('SELECT * FROM things WHERE id=?', id)
    def set(self, id, **f): self.db.execute(f"UPDATE things SET {','.join(k + '=?' for k in f)} WHERE id=?", (*f.values(), id))
    def told(self, what, other): r = self.one('SELECT value FROM said WHERE what=?', what); return json.loads(r[0]) if r else other
    def tell(self, what, v): self.db.execute('INSERT OR REPLACE INTO said VALUES(?,?)', (what, json.dumps(v)))
    def hashed(self, *t): return hmac.new(self.key, '|'.join(t).encode(), hashlib.sha256).hexdigest()[:16]

    def whole(self):
        """All that is done within is done, or nothing."""
        return Whole(self)

    # ---- how often

    def count(self, key, most, long=HOUR, n=1, why='often'):
        """One more of these in this hour or day, or a refusal."""
        window = self.now() // long
        if self.window.get(long) != window: self.window[long], self.counts[long] = window, collections.Counter()
        c = self.counts[long]
        # What was refused counts too, so whoever goes on and on stays out until the hour is over.
        c[key] += n
        if c[key] > most: raise No(429, why)

    def come(self, who, net, orders, at=''):
        """Before anything is looked at closer. `at`: the entrance, for each has room of its own."""
        with self.lock:
            self.count((at, 'address', who), self.n[at + 'address_hour'], n=orders)
            most = self.n[at + 'all_hour']
            # When much is coming one network gets a tenth, so that it takes very many to shut out the others.
            crowd = self.counts[HOUR][at, 'all'] > most / 2
            self.count((at, 'net', net), self.n[at + 'net_hour'] // (10 if crowd else 1), n=orders)
            # Only what has come this far counts for all: one who is refused shuts out nobody.
            self.count((at, 'all'), most, n=orders)

    # ---- what a player does

    def orders(self, who, net, v):
        """Every order gets its own answer; one that is refused does not hold up the others."""
        all, me, heavy = items(v.get('do'), ORDERS, 1), player(v.get('me')), 0
        did = []
        for o in all:
            heavy += (one := isinstance(o, dict) and o.get('do') in HEAVY)
            did.append({'ok': 0, 'why': 'again'} if one and heavy > 1 else self.tried(self.order, who, net, me, v.get('key'), o))
        return {'did': did}

    @staticmethod
    def tried(f, *a):
        try:
            if not isinstance(a[-1], dict): raise No(400, 'order')
            return {'ok': 1, **(f(*a) or {})}
        except No as e: return {'ok': 0, 'why': e.why}
        except (KeyError, TypeError, ValueError, AttributeError, RecursionError, OverflowError): return {'ok': 0, 'why': 'order'}

    def order(self, who, net, me, key, o):
        do = o.get('do')
        if not isinstance(do, str) or do not in self.n['each_hour']: raise No(400, 'order')
        with self.whole():
            self.count((do, me), self.n['each_hour'][do])
            if do in ('join', 'enter'): self.count((do, who), self.n['each_hour'][do])
            self.may(me, net, key, do)
            if do not in READS: return self.does(who, net, me, do, o)
        # A map may be large, and while it is taken apart nobody waits for it. Only who may send one comes this far, or anybody could keep us busy for nothing.
        ready = self.read(do, o)
        with self.whole():
            # He may have been signed out or shut out meanwhile.
            self.may(me, net, key, do)
            return self.does(who, net, me, do, o, ready)

    def may(self, me, net, key, do):
        # Who has registered is he by a key that he got for his password; his number alone is nobody any more.
        if do != 'enter' and self.one('SELECT 1 FROM accounts WHERE player=?', me):
            id = sha(key) if isinstance(key, str) else ''
            if not self.one('SELECT 1 FROM keys WHERE id=? AND player=?', id, me): raise No(403, 'key')
            # Once a day is enough to know which are still used.
            self.db.execute('UPDATE keys SET at=? WHERE id=? AND at<=?', (self.now(), id, self.now() - DAY))
        elif do in JOINED: raise No(403, 'join')
        # Who is shut out fills nothing any more; what he has he can still read.
        if (do in SHARES or do == 'keep') and self.one('SELECT 1 FROM players WHERE id=? AND shut=1', me): raise No(403, 'shut')
        if do in SHARES and self.one('SELECT 1 FROM nets WHERE net=? AND until>?', self.of_net(net), self.now()): raise No(403, 'net')

    def read(self, do, o):
        if do in ('mark', 'say'): return self.photo(o)
        if do == 'map':
            body, name, number, texts, names = whole_map(o.get('map'), self.n['photo_wide'])
            if self.words.has(name, *texts): raise No(400, 'rude')
            if len(body) > self.n['map_kb'] << 10: raise No(413, 'large')
            return {'words': name, 'body': body, 'number': number, 'glance': glance(texts, names)}
        if do == 'route':
            if isinstance(o.get('stops'), list) and len(o['stops']) > self.n['stops']: raise No(413, 'large')
            all = stops(o.get('stops'), self.n['stops'], 2)
            return {**{k: all[0][k] for k in ('chart', 'grid', 'x', 'y')}, 'body': dump({'loop': o.get('loop') is True, 'stops': all}), 'number': len(all)}
        t = o.get('body')
        if not isinstance(t, str): raise No(400, 'body')
        if len(t) > self.n['record_kb'] << 10: raise No(413, 'large')
        try: return base64.b64decode(t, validate=True)
        except (ValueError, binascii.Error): raise No(400, 'body')

    def does(self, who, net, me, do, o, *ready):
        if do not in ('mine', 'forget', 'out', 'enter', 'leave') and not self.one('SELECT 1 FROM players WHERE id=?', me):
            self.count(('new', who), self.n['address_new_day'], DAY)
            self.db.execute('INSERT INTO players(id, since) VALUES(?,?)', (me, self.now()))
        return getattr(self, 'do_' + do)(me, net, o, *ready)

    def game(self, o):
        if not isinstance(o.get('game'), str) or o['game'] not in self.n['games']: raise No(404, 'game')
        if o['game'] in self.told('off', []): raise No(403, 'off')
        return o['game']

    def said(self, t, most):
        """Words of a player that nobody has to be ashamed of."""
        t = said(t, most)
        if self.words.has(t): raise No(400, 'rude')
        return t

    def of_net(self, net): return self.hashed('sent', net)
    def sent(self, id, me, net): self.db.execute('INSERT INTO sent(id, player, net, at) VALUES(?,?,?,?) ON CONFLICT DO UPDATE SET net=excluded.net, at=excluded.at', (id, me, self.of_net(net), self.now()))
    def noted(self, t, what, n):
        """What became of a thing of his. One that is older than 30 days begins anew, without a network."""
        self.db.execute(f"INSERT INTO sent(id, player, net, at, {what}) VALUES(?,?,'',?,?) ON CONFLICT DO UPDATE SET {what}=excluded.{what}", (t['id'], t['owner'], self.now(), n))

    def room(self, me, id, game, what):
        """Whether he may have one more of these, and we."""
        if self.value("SELECT count(*) FROM things WHERE owner=? AND what=? AND id<>? AND state<>'gone' AND game=?", me, what, id, game) >= self.n[what + 's_each']: raise No(409, 'full')
        if self.value('SELECT count(*) FROM things') >= self.n['things_most']: raise No(507, 'room')

    def lay(self, me, net, what, id, game, new):
        """Puts down one thing, or changes one of his. The same again changes nothing, whatever has become of it."""
        old, now = self.thing(id), self.now()
        if old and (old['owner'] != me or old['what'] != what): raise No(403, 'id')
        if old and (old['state'] == 'gone' or old['game'] == game and all((old[k] or None) == (v or None) for k, v in new.items())): return self.stands(old)
        self.room(me, id, game, what)
        if not old: self.count(('things', net), self.n['things_net_day'], DAY)
        # What was hidden is not seen again because a word of it was changed.
        row = dict(old) if old else BLANK | {'at': now, 'code': self.code() if what in ('route', 'map') else None}
        if old and any((old[k] or None) != (v or None) for k, v in new.items() if k != 'spoils'):
            # Voices were for what stood there, and so was the word of the owner, with which reports are answered. That it gives something away changes nothing of it.
            # A map goes on being liked while it grows, and was fetched as often; but what it has become nobody has thanked for.
            if what == 'map': self.db.execute("UPDATE OR REPLACE voices SET what='liked' WHERE thing=? AND what='up'", (id,))
            self.db.execute("DELETE FROM voices WHERE thing=? AND what NOT IN ('liked','took') AND (what<>'report' OR ?)", (id, old['kept']))
            row |= {'up': 0, 'led': 0, 'down': 0, 'thanks': 0, 'kept': 0}
        row |= {'id': id, 'what': what, 'game': game, 'owner': me, 'changed': now, **new}
        row = self.write(row, net)
        if old and old['photo'] != row['photo']: self.drop_photo(old['photo'])
        return self.stands(row)

    def write(self, row, net):
        if row['state'] == 'lit' and self.one('SELECT 1 FROM players WHERE id=? AND shut=2', row['owner']): row = row | {'state': 'waits'}
        row = row | {'sum': sha(row['body'])[:16] if row['body'] else ''}
        self.sent(row['id'], row['owner'], net)
        self.db.execute(f"INSERT OR REPLACE INTO things({','.join(COLUMNS)}) VALUES({','.join('?' * len(COLUMNS))})", [row[c] for c in COLUMNS])
        self.undo.pop(row['id'], None)
        self.dirty.add(row['game'])
        return row

    # That all of his waits he is not told apart: for him it is hidden.
    @staticmethod
    def stands(t): return {'state': 'hidden' if t['state'] == 'waits' else t['state']} | ({'code': t['code']} if t['code'] else {})

    def code(self):
        while True:
            c = ''.join(secrets.choice(LETTERS) for _ in range(8))
            if not self.one('SELECT 1 FROM things WHERE code=?', c): return c

    # ---- pictures

    def photo_file(self, n): return os.path.join(self.folder, 'photos', n)
    def photo(self, o):
        """The picture that comes with a mark or with words: looked at before anything else is, and nothing of it kept yet."""
        if o.get('photo') is None or o['photo'] is True: return b''
        return self.shown_in(o['photo'])

    def shown_in(self, text):
        if not isinstance(text, str) or len(text) > self.n['photo_kb'] * 1400: raise No(413, 'picture')
        try: b = base64.b64decode(text, validate=True)
        except (binascii.Error, ValueError): raise No(400, 'picture')
        if len(b) > self.n['photo_kb'] << 10: raise No(413, 'picture')
        return picture(b, self.n['photo_wide'])

    def more(self, o, b):
        """The pictures that go with words beside the first: two at most, and none without a first."""
        l = o.get('more') or []
        if not isinstance(l, list) or len(l) > MORE or l and not b: raise No(400, 'picture')
        return [self.shown_in(t) for t in l]

    def keep_photos(self, all, net):
        """Their names in one line. If there is no room for one of them, none of them stays."""
        kept = []
        try:
            for b in all: kept.append(self.keep_photo(b, net))
        except No:
            for n in kept: self.drop_photo(n)
            raise
        return ' '.join(n for n in kept if n)

    def keep_photo(self, b, net):
        """Its name, under which it lies from now on. Where there is no room the program is told so, and sends the rest without it."""
        if not b: return ''
        n = sha(b)[:32] + '.jpg'
        if not os.path.exists(self.photo_file(n)):
            if self.told('photos', 0) + len(b) > self.n['photos_mb'] << 20 or not self.spares(len(b)): raise No(507, 'picture')
            self.weigh(net, len(b))
            put(self.photo_file(n), b)
            self.tell('photos', self.told('photos', 0) + len(b))
        return n

    def drop_photo(self, names):
        """Words may have several, in one line."""
        for n in names.split(): self.drop_one(n)

    def drop_one(self, n):
        if not self.one("SELECT 1 FROM things WHERE photo=? OR photo LIKE ? OR photo LIKE ? OR photo LIKE ?", n, n + ' %', '% ' + n, '% ' + n + ' %'):
            self.db.execute("UPDATE said SET value=max(0, value-?) WHERE what='photos'", (os.path.getsize(self.photo_file(n)) if os.path.exists(self.photo_file(n)) else 0,))
            for f in [self.photo_file(n)] + [os.path.join(self.public, g, n) for g in self.n['games']]:
                try: os.remove(f)
                except FileNotFoundError: pass

    def spares(self, n): return shutil.disk_usage(self.folder).free - n >= self.n['spare_mb'] << 20
    def spare(self, n):
        if not self.spares(n): raise No(507, 'room')
    def weigh(self, net, n):
        """So many bytes more than there were. One network has only so many in a day, or one person would soon leave no room for all the others."""
        if n > 0: self.count(('bytes', net), self.n['net_mb_day'] << 20, DAY, n, 'room')
    def weigh_body(self, net, id, n):
        more = n - self.value('SELECT coalesce(sum(length(body)),0) FROM things WHERE id=?', id)
        if more > 0 and self.value("SELECT coalesce(sum(length(body)),0) FROM things WHERE what IN ('route','map')") + more > self.n['maps_mb'] << 20: raise No(507, 'room')
        self.spare(n); self.weigh(net, more)

    # ---- marks, routes, maps

    def do_mark(self, me, net, o, b):
        game, id, at, kind = self.game(o), tag(o.get('id')), spot(o), word(o.get('kind'), 80)
        if kind.startswith('sign.') and kind[5:] not in self.signs: raise No(400, 'kind')
        words, old = self.said(o.get('words'), self.n['words']), self.thing(id)
        if not old:
            near = self.n['spot']
            self.count(('spot', net, game, at['chart'], at['grid'], int(at['x'] // near), int(at['y'] // near)), self.n['spot_net_day'], DAY)
        # `true`: the one that it has. For one that is gone none is kept.
        photo = old['photo'] if old and (old['state'] == 'gone' or o.get('photo') is True and old['owner'] == me) else self.keep_photo(b, net)
        try: return self.lay(me, net, 'mark', id, game, at | {'z': at.get('z'), 'kind': kind, 'words': words, 'photo': photo, 'spoils': int(o.get('spoils') is True)})
        except No: self.drop_photo(photo); raise

    def do_route(self, me, net, o, ready):
        game, id, name = self.game(o), tag(o.get('id')), self.said(o.get('name'), 40)
        self.weigh_body(net, id, len(ready['body']))
        return self.lay(me, net, 'route', id, game, ready | {'words': name})

    def do_map(self, me, net, o, ready):
        game, id = self.game(o), tag(o.get('id'))
        self.weigh_body(net, id, len(ready['body']))
        return self.lay(me, net, 'map', id, game, ready)

    def do_out(self, me, net, o):
        """He takes it back: with others it is gone."""
        t = self.thing(tag(o.get('id')))
        # One that is not there is as he wants it.
        if not t: return
        if t['owner'] != me: raise No(404, 'id')
        self.out(t)

    def out(self, t):
        if t['what'] != 'change' or t['state'] != 'gone' or t['changed'] <= self.now() - FORGET_GONE: return self.remove(t['id'], t['game'])
        # Of a change that the owner has put back it stays that he and his network had a word on this place, which is what `do_change` and `agreed` go by; he hears no more of it.
        self.set(t['id'], **EMPTY)
        for table, row in (r for rows in self.undo.values() for r in rows):
            if table == 'things' and row['id'] == t['id']: row.update(EMPTY)

    def remove(self, id, game):
        for c in self.all("SELECT id, photo FROM things WHERE id=? OR of=? OR what='change' AND game=? AND place=?", id, id, game, id):
            for q in ('DELETE FROM voices WHERE thing=?', 'DELETE FROM things WHERE id=?'): self.db.execute(q, (c['id'],))
            self.undo.pop(c['id'], None)
            self.drop_photo(c['photo'])
        self.db.execute('DELETE FROM seeks WHERE of=?', (id,))
        self.dirty.add(game)

    # ---- what others say of it

    def seen_by(self, me, id):
        """Something that others can see now, and that is not his own."""
        t = self.thing(tag(id))
        if not t or t['state'] != 'lit' or t['what'] == 'change': raise No(404, 'id')
        if t['owner'] == me: raise No(403, 'own')
        return t

    def about(self, o):
        """What an order is about, a mark or a place of the map: as the columns have it."""
        if o.get('of') is None: return {'game': self.game(o), 'of': '', 'place': word(o.get('place'), 160)} | {k: v for k, v in spot(o).items() if k != 'z'}
        t = self.thing(tag(o['of']))
        if not t or t['state'] != 'lit' or t['what'] in ('say', 'change'): raise No(404, 'id')
        self.game({'game': t['game']})
        return {k: t[k] for k in ('game', 'chart', 'grid', 'x', 'y')} | {'of': t['id'], 'place': ''}

    def voice(self, t, what, me, net, on=True):
        if on:
            here = self.hashed(net, t['id'])
            if self.one('SELECT 1 FROM sent WHERE player=? AND net=?', t['owner'], self.of_net(net)):
                # Also those that came from there before he did.
                self.db.execute("UPDATE voices SET net='own' WHERE thing=? AND net=?", (t['id'], here))
                for table, row in self.undo.get(t['id'], ()):
                    if table == 'voices' and row['net'] == here: row['net'] = 'own'
                here = 'own'
            self.db.execute('INSERT OR IGNORE INTO voices VALUES(?,?,?,?)', (t['id'], what, me, here))
        else:
            self.db.execute('DELETE FROM voices WHERE thing=? AND what=? AND player=?', (t['id'], what, me))
            self.unsaid(me, {t['id']}, what)

    def unsaid(self, me, ids, *what):
        """What he has taken back of his voices on these does not come back with the owner's word either."""
        for id in self.undo.keys() & ids: self.undo[id] = [(table, r) for table, r in self.undo[id] if table != 'voices' or r['player'] != me or r['what'] not in what]

    def voices(self, id, what):
        """How many, of one network no more than a few."""
        return self.value('SELECT coalesce(sum(min(n,?)),0) FROM (SELECT count(*) n FROM voices WHERE thing=? AND what=? GROUP BY net)', self.n['net_each'], id, what)

    def do_judge(self, me, net, o):
        t, up = self.seen_by(me, o.get('id')), o.get('up')
        if up is not None and not isinstance(up, bool): raise No(400, 'up')
        # One voice: whoever says the one takes back the other.
        self.voice(t, 'up', me, net, up is True)
        if t['what'] == 'map' and up is not True: self.voice(t, 'liked', me, net, False)
        self.voice(t, 'down', me, net, up is False)
        self.counted(t['id'])
        self.dirty.add(t['game'])
        self.hide(t['id'])

    def map_of(self, me, o):
        """A map that others can have, and that is not his own."""
        game, map = self.game(o), o.get('map')
        if isinstance(map, str) and map in MAPS: return {'id': f'{game}/{map}', 'what': 'map', 'game': game, 'owner': ''}
        t = self.seen_by(me, map)
        if t['what'] != 'map' or t['game'] != game: raise No(404, 'id')
        return t

    def do_like(self, me, net, o):
        """The same voice as that a map is of use. `day`: of the last numbers, in which this is not yet."""
        t, up = self.map_of(me, o), o.get('up')
        if not isinstance(up, bool): raise No(400, 'up')
        if t['owner']: self.do_judge(me, net, {'id': t['id'], 'up': up or None})
        else: self.voice(t, 'up', me, net, up)
        return {'day': self.told('maps ' + t['game'], {}).get('day', 0)}

    def do_took(self, me, net, o): self.voice(self.map_of(me, o), 'took', me, net)

    def do_led(self, me, net, o):
        """The mark or the route brought him to something: the thanks that count themselves, one for each player."""
        t = self.seen_by(me, o.get('id'))
        if t['what'] not in ('mark', 'route'): raise No(404, 'id')
        self.voice(t, 'led', me, net)
        self.counted(t['id'])
        self.dirty.add(t['game'])

    def do_report(self, me, net, o):
        t = self.seen_by(me, o.get('id'))
        self.voice(t, 'report', me, net)
        self.counted(t['id'])
        # Nothing is held against him by who is shut out, nor of what the owner has seen.
        if not t['kept'] and not self.one('SELECT 1 FROM players WHERE id=? AND shut=1', me): self.noted(t, 'reported', 1)
        self.hide(t['id'])

    def settled(self): return self.now() - self.n['settled_hours'] * HOUR
    def nets_of(self, id, *what, own=True):
        """From how many networks this was said of it. Who came a moment ago does not count yet, and a network counts once: numbers are made in no time. Nor
        does who is shut out. `own`: also from that of who made it."""
        return self.value(f"SELECT count(DISTINCT v.net) FROM voices v JOIN players p ON p.id=v.player WHERE v.thing=? AND v.what IN ({','.join('?' * len(what))}) AND p.since<=? AND p.shut<>1 AND (? OR v.net<>'own')", id, *what, self.settled(), own)

    def counted(self, id): self.set(id, up=self.voices(id, 'up'), led=self.voices(id, 'led'), down=self.nets_of(id, 'down'), thanks=self.nets_of(id, 'up', 'led', own=False))

    def hide(self, id):
        """Reported by a few, and by more than it was of use to; or of no use to more than half of those who said so, once enough have: only he who made it
        sees it then, until the owner brings it back. What the owner has said stays is hidden by neither."""
        t = self.thing(id)
        if t['state'] != 'lit' or t['kept']: return
        good, down, bad = self.nets_of(id, 'up', 'led'), self.nets_of(id, 'down'), self.nets_of(id, 'report')
        bad = bad >= self.n['hide_reports'] and bad > good
        if not bad and not (good + down >= self.n['hide_votes'] and down > good): return
        self.set(id, state='hidden', changed=self.now())
        self.dirty.add(t['game'])
        if not bad: return
        self.noted(t, 'reported', 2)
        # So much of one player: the rest waits until the owner has looked, but for what he has seen and what was of use to others.
        if self.value('SELECT count(*) FROM sent WHERE player=? AND reported=2', t['owner']) >= self.n['wait_hidden']:
            self.db.execute('UPDATE players SET shut=2 WHERE id=? AND shut=0', (t['owner'],))
            self.touch(t['owner'])
            for r in self.all("SELECT id FROM things WHERE owner=? AND state='lit' AND NOT kept", t['owner']):
                if not self.nets_of(r[0], 'up', 'led', own=False): self.set(r[0], state='waits')

    def do_say(self, me, net, o, b):
        id, on, words, asks = tag(o.get('id')), self.about(o), self.said(o.get('words'), self.n['say']), int(o.get('asks') is True)
        old = self.thing(id)
        if old and (old['owner'] != me or old['what'] != 'say'): raise No(403, 'id')
        more = self.more(o, b); all = [b] + more if b else []
        photo = ' '.join(sha(x)[:32] + '.jpg' for x in all)
        if not words and not b: raise No(400, 'words')
        if old and (old['state'] == 'gone' or [old[k] for k in ('of', 'place', 'words', 'photo')] == [on['of'], on['place'], words, photo]): return self.stands(old)
        if old: raise No(409, 'said')
        there = self.all("SELECT t.id, t.owner, t.at, coalesce(s.net,'') AS net FROM things t LEFT JOIN sent s ON s.id=t.id AND s.player=t.owner WHERE t.what='say' AND t.game=? AND t.of=? AND t.place=? AND (t.state<>'gone' OR t.changed>?)", on['game'], on['of'], on['place'], self.now() - FORGET_GONE)
        if sum(t['owner'] == me for t in there) >= self.n['says_each']: raise No(409, 'full')
        if self.value('SELECT count(*) FROM things') >= self.n['things_most']: raise No(507, 'room')
        self.count(('says', net, on['game'], on['of'], on['place']), self.n['says_net_day'], DAY)
        self.count(('things', net), self.n['things_net_day'], DAY)
        if len(there) >= self.n['says_most']:
            # One that was of no more use than not makes room, or the first to come would have the last word: of the network that has said most here, there the one of least use, and of
            # these the oldest. So one network that goes on and on pushes out its own.
            nets = collections.Counter(t['net'] for t in there if t['net'])
            def worth(t): up = self.nets_of(t['id'], 'up', own=False); return up - self.nets_of(t['id'], 'down'), up
            bad = min(((-max(1, nets[t['net']]), w, t['at'], t['id']) for t in there if (w := worth(t))[0] <= 0), default=None)
            if not bad: raise No(409, 'full')
            self.remove(bad[-1], on['game'])
        now = self.now()
        return self.stands(self.write(BLANK | on | {'id': id, 'what': 'say', 'owner': me, 'words': words, 'photo': self.keep_photos(all, net), 'asks': asks, 'at': now, 'changed': now}, net))

    def do_lost(self, me, net, o):
        """He cannot find it, or does not look for it any more; what he asked goes with that."""
        on = self.about(o)
        if not isinstance(o.get('lost'), bool): raise No(400, 'order')
        if not o['lost']: return self.sought(on['game'], on['of'], on['place'], me)
        if on['of'] and self.thing(on['of'])['owner'] == me: raise No(403, 'own')
        self.db.execute('INSERT OR REPLACE INTO seeks VALUES(?,?,?,?,?,?,?,?,?,?)', (on['game'], on['of'], on['place'], me, self.hashed(net, on['game'], on['of'], on['place']), on['chart'], on['grid'], on['x'], on['y'], self.now()))
        self.dirty.add(on['game'])

    def sought(self, game, of, place, me):
        self.db.execute('DELETE FROM seeks WHERE game=? AND of=? AND place=? AND player=?', (game, of, place, me))
        for r in self.all("SELECT id FROM things WHERE what='say' AND asks AND game=? AND of=? AND place=? AND owner=?", game, of, place, me): self.remove(r[0], game)
        self.dirty.add(game)

    def lost_at(self, game):
        """How many look for each mark and place in vain, as (of, place): those that nobody has answered since the last of them asked."""
        out, all, says = {}, collections.defaultdict(list), collections.defaultdict(list)
        for r in self.all('SELECT * FROM seeks WHERE game=?', game): all[r['of'], r['place']].append(r)
        for r in self.all("SELECT of, place, owner, at FROM things WHERE game=? AND what='say' AND state='lit' AND NOT asks", game): says[r['of'], r['place']].append(r)
        for on, l in all.items():
            last = max(l, key=lambda r: r['at'])
            if any(s['at'] >= last['at'] and s['owner'] != last['player'] for s in says[on]): continue
            out[on] = (sum(min(n, self.n['net_each']) for n in collections.Counter(r['net'] for r in l).values()), last)
        return out

    # ---- what others change on it

    def do_change(self, me, net, o):
        game, id, place, at, to = self.game(o), tag(o.get('id')), word(o.get('place'), 160), spot(o), o.get('to')
        if not isinstance(to, dict) or len(to) != 1: raise No(400, 'to')
        (what, v), = to.items()
        if what == 'at': v = spot(v)
        elif what == 'kind': v = word(v, 80)
        elif what == 'gone' and v is True: pass
        elif what == 'was' and v in ('at', 'kind', 'gone'): what, v = v, None
        else: raise No(400, 'to')
        if what == 'kind' and v and v.startswith('sign.') and v[5:] not in self.signs: raise No(400, 'kind')
        t = self.thing(place)
        if t and t['what'] == 'mark' and t['owner'] == me: raise No(403, 'own')
        # He has one word on each matter, and none for 30 days where the owner has put it back; the one that was put back is not taken again later either.
        his = self.all("SELECT * FROM things WHERE what='change' AND game=? AND place=? AND kind=? AND owner=?", game, place, what, me)
        for r in his:
            if r['state'] == 'gone' and (r['id'] == id or r['changed'] > self.now() - FORGET_GONE): return self.stands(r)
        # As with words: on a mark that we have taken away nothing is to be changed, and the sweep would only take it out again each time.
        if t and t['state'] == 'gone': raise No(404, 'id')
        for r in his:
            if r['id'] != id: self.remove(r['id'], game)
        # Three networks move something for all, and one person may have three: he does not get through a whole map before somebody sees it.
        if not self.thing(id): self.count(('changes', net), self.n['changes_net_day'], DAY)
        r = self.lay(me, net, 'change', id, game, at | {'z': at.get('z'), 'place': place, 'kind': what, 'body': None if v is None else dump(v)})
        # Every network has one voice on it, whatever the id is. One that is gone was about some other place, and stays as it was.
        if r['state'] != 'gone': self.set(id, net=self.hashed(net, game, place))
        return r

    def alike(self, what, a, b): return a == b if what != 'at' else (a['chart'], a['grid']) == (b['chart'], b['grid']) and math.hypot(a['x'] - b['x'], a['y'] - b['y']) <= self.n['same_kind']

    def agreed(self, game):
        """What holds for all, as (place, matter, what it is now, the word that all who agree on it are `alike` to, and who they are): as soon as enough networks say the same and more than say that it
        was right before; for a mark of a player also more than it was of use to. As with voices, who came a moment ago or is shut out does not count, nor does a network from which
        came what the owner has put back there: another number is made in no time."""
        all = collections.defaultdict(list)
        for r in self.all("SELECT t.place, t.kind, t.body, t.net, t.owner FROM things t JOIN players p ON p.id=t.owner WHERE t.game=? AND t.what='change' AND t.state='lit' AND p.since<=? AND p.shut<>1 AND NOT EXISTS (SELECT 1 FROM things g WHERE g.game=t.game AND g.place=t.place AND g.what='change' AND g.kind=t.kind AND g.net=t.net AND g.state='gone') ORDER BY t.changed, t.id", game, self.settled()): all[r['place'], r['kind']].append((r['net'], json.loads(r['body']) if r['body'] else None, r['owner']))
        for (place, what), l in all.items():
            was, new = {n for n, v, _ in l if v is None}, [o for o in l if o[1] is not None]
            if len({o[0] for o in new}) < self.n['change_nets']: continue
            # Of each network one word, the last.
            best, near = max((({n: v for n, v, _ in new if self.alike(what, v, w)}, w) for _, w, _ in new), key=lambda b: len(b[0]))
            if len(best) < self.n['change_nets'] or len(best) <= max(len(was), self.nets_of(place, 'up', 'led')): continue
            v = next(iter(best.values()))
            if what == 'at':
                mid = lambda k: (lambda s: s[len(s) // 2] if s else None)(sorted(v[k] for v in best.values() if v.get(k) is not None))
                v = {'chart': v['chart'], 'grid': v['grid'], 'x': mid('x'), 'y': mid('y')} | ({'z': mid('z')} if mid('z') is not None else {})
            yield place, what, v if what != 'gone' else 1, near, [by for _, v, by in new if self.alike(what, v, near)]

    def held(self, game):
        out = collections.defaultdict(dict)
        for place, what, v, *_ in self.agreed(game): out[place][what] = v
        return out

    # ---- he himself

    def do_name(self, me, net, o):
        """`user` is what he signs in with: his alone, seen by nobody else, and not changed every day. `name` is what the others see, and may be anything."""
        p = self.one('SELECT * FROM players WHERE id=?', me)
        user, name = o.get('user', p['known']), self.said(o.get('name', p['name']), self.n['name'])
        if user != p['known']:
            if not isinstance(user, str) or not USER.fullmatch(user): raise No(400, 'user')
            # First of all, or he could ask for one name after another whether it is there.
            if self.named(p) > self.now(): raise No(400, 'early')
            if self.one('SELECT 1 FROM players WHERE known=? AND id<>?', user, me): raise No(400, 'taken')
            self.db.execute('UPDATE players SET known=?, named=? WHERE id=?', (user, self.now(), me))
        if name != p['name']:
            if any(w in alike(name) for w in self.n['names_kept']): raise No(400, 'kept')
            self.db.execute('UPDATE players SET name=? WHERE id=?', (name, me)); self.touch(me)
        return {'state': 'lit', 'until': self.named(self.one('SELECT * FROM players WHERE id=?', me))}

    # ---- his account

    def locks(self, o):
        """What his PC has made of a password, and of the words for who forgets it."""
        def hexed(k, n):
            if not isinstance(o.get(k), str) or not re.fullmatch(r'[0-9a-f]{%d}' % n, o[k]): raise No(400, k)
            return o[k]
        return hexed('salt', 32), sha(hexed('proof', 64)), hexed('box', BOX), sha(hexed('spare', 64)), hexed('spare_box', BOX)

    def opens(self, me):
        """One more PC or phone is his."""
        key = secrets.token_hex(32)
        self.db.execute('INSERT INTO keys(id, player, at) VALUES(?,?,?)', (sha(key), me, self.now()))
        self.db.execute('DELETE FROM keys WHERE player=? AND id NOT IN (SELECT id FROM keys WHERE player=? ORDER BY at DESC, id=? DESC LIMIT ?)', (me, me, sha(key), self.n['keys_each']))
        return key

    def do_join(self, me, net, o):
        """He registers. What he has put down under this number stays his."""
        if self.one('SELECT 1 FROM accounts WHERE player=?', me): raise No(409, 'has')
        if not isinstance(o.get('user'), str) or not USER.fullmatch(o['user']): raise No(400, 'user')
        locks, r = self.locks(o), self.do_name(me, net, o)
        self.count(('joins', net), self.n['joins_net_day'], DAY)
        self.db.execute('INSERT INTO accounts(player, salt, proof, box, spare, spare_box, at) VALUES(?,?,?,?,?,?,?)', (me, *locks, self.now()))
        return r | {'key': self.opens(me)}

    def do_enter(self, me, net, o):
        """Who knows the password, or the words for who forgot it, gets what it opens. First he asks for the salt alone."""
        user = o.get('user')
        if not isinstance(user, str) or not USER.fullmatch(user): raise No(403, 'word')
        a = self.one('SELECT a.*, p.name, p.known, p.named FROM players p JOIN accounts a ON a.player=p.id WHERE p.known=?', user)
        # Whether there is such a one is not told: for nobody everything looks the same, also how often one may try.
        what = next((k for k in ('proof', 'spare') if o.get(k) is not None), None)
        if not what: return {'salt': a['salt'] if a else hmac.new(self.key, b'nobody|' + user.encode(), hashlib.sha256).hexdigest()[:32]}
        # Also by many addresses together nobody tries all passwords. The words for who forgot his are too long to be guessed and are not counted: so nobody keeps him out by wrong ones.
        if what == 'proof': self.count(('tries', user), self.n['tries_hour'])
        if not hmac.compare_digest(sha(o[what]) if isinstance(o[what], str) else '', a[what] if a else sha('')) or not a: raise No(403, 'word')
        return {'box': a['box' if what == 'proof' else 'spare_box'], 'name': a['name'], 'until': self.named(a), 'key': self.opens(a['player'])}

    def do_lock(self, me, net, o):
        """Another password. Whoever was signed in by the old one is not any more."""
        self.db.execute('UPDATE accounts SET salt=?, proof=?, box=?, spare=?, spare_box=? WHERE player=?', (*self.locks(o), me))
        self.db.execute('DELETE FROM keys WHERE player=?', (me,))
        return {'key': self.opens(me)}

    def do_leave(self, me, net, o):
        """This PC is not his any more."""
        if isinstance(o.get('key'), str): self.db.execute('DELETE FROM keys WHERE id=? AND player=?', (sha(o['key']), me))

    def do_keep(self, me, net, o, b):
        """What he has collected, as one PC has it. `was`: the one that it has read; if another has written since, it reads that first."""
        game = o.get('game')
        if game not in self.n['games']: raise No(404, 'game')
        number, long = self.one('SELECT number, length(body) FROM records WHERE player=? AND game=?', me, game) or (0, 0)
        if o.get('was') != number: raise No(409, 'old')
        more, all = len(b) - long, self.told('records', 0)
        if more > 0 and all + more > self.n['records_mb'] << 20: raise No(507, 'room')
        self.spare(len(b)); self.weigh(net, more)
        self.db.execute('INSERT OR REPLACE INTO records(player, game, number, body, at) VALUES(?,?,?,?,?)', (me, game, number + 1, b, self.now()))
        self.tell('records', all + more)
        return {'number': number + 1}

    def unkeep(self, me):
        """Nothing is in his records any more. They are there, one later than before: so his PCs, if he is let in again, find them empty and write what they have."""
        self.tell('records', self.told('records', 0) - self.value('SELECT coalesce(sum(length(body)),0) FROM records WHERE player=?', me))
        self.db.execute("UPDATE records SET body=x'', number=number+1 WHERE player=?", (me,))

    def do_kept(self, me, net, o):
        """What has come since: `have` says what this PC has read of each game. One record at a time, that of the game `first` before the others."""
        have = o.get('have')
        if not isinstance(have, dict) or len(have) > 100: raise No(400, 'have')
        new = [r for r in self.all('SELECT game, number FROM records WHERE player=? ORDER BY game', me) if have.get(r['game']) != r['number']]
        first = [r for r in new if r['game'] == o.get('first')] or new
        out = {r['game']: {'number': r['number'], 'body': base64.b64encode(self.value('SELECT body FROM records WHERE player=? AND game=?', me, r['game'])).decode()} for r in first[:1]}
        return {'kept': out, 'more': len(new) - len(out), 'now': self.now()}

    def named(self, p):
        """From when on he may take another name; 0: he has none."""
        return p['named'] + self.n['name_days'] * DAY if p and p['known'] else 0

    def heard(self, who, *a):
        """What these have said of things of others counts from now on, or no longer."""
        self.dirty |= {r[0] for r in self.all(f"SELECT DISTINCT game FROM things WHERE what='change' AND owner IN ({who})", *a)}
        for r in self.all(f'SELECT DISTINCT t.id, t.game FROM voices v JOIN things t ON t.id=v.thing WHERE v.player IN ({who})', *a): self.counted(r['id']); self.dirty.add(r['game'])

    def touch(self, me): self.dirty |= {g[0] for g in self.all('SELECT DISTINCT game FROM things WHERE owner=?', me)}

    def do_mine(self, me, net, o):
        """How it stands with what he has put down, and how many his marks have brought somewhere."""
        p, all = self.one('SELECT * FROM players WHERE id=?', me), self.all("SELECT id, what, game, of, place, kind, words, asks, state, code, up, led, CASE what WHEN 'change' THEN body END AS body FROM things WHERE owner=? AND NOT (what='change' AND x IS NULL) LIMIT 5000", me)
        def one(t):
            v = {'id': t['id'], 'what': t['what'], 'game': t['game'], **self.stands(t)}
            if t['what'] in ('say', 'change'): v |= {k: t[k] for k in ('of', 'place') if t[k]}
            if t['what'] == 'say': return v | {'words': t['words'], 'up': t['up']} | ({'asks': 1} if t['asks'] else {})
            if t['what'] == 'change': return v | {'to': {t['kind']: json.loads(t['body'])} if t['body'] else {'was': t['kind']}}
            return v | {'up': t['up'], 'led': t['led']}
        return {'mine': [one(t) for t in all], 'lost': [{k: r[k] for k in ('game', 'of', 'place') if r[k]} for r in self.all('SELECT * FROM seeks WHERE player=?', me)], 'led': sum(t['led'] for t in all), 'name': p['name'] if p else '', 'user': p['known'] if p else '', 'until': self.named(p), 'in': bool(self.one('SELECT 1 FROM accounts WHERE player=?', me))}

    def do_forget(self, me, net, o):
        """All that there is of him. What stays is that this number is shut out, if it is, and for the rest of its 30 days `sent` and that a change of his was put back:
        else one press would do away with the trace of who does harm. Ways walked are not among it: nobody knows here that they are his, so his PC takes them back."""
        for t in self.all('SELECT id, game, what, state, changed FROM things WHERE owner=?', me): self.out(t)
        judged = self.all('SELECT DISTINCT v.thing, t.game FROM voices v JOIN things t ON t.id=v.thing WHERE v.player=?', me)
        self.dirty |= {r[0] for r in self.all('SELECT DISTINCT game FROM seeks WHERE player=?', me)}
        self.unkeep(me)
        for q in ('DELETE FROM accounts WHERE player=?', 'DELETE FROM keys WHERE player=?', 'DELETE FROM records WHERE player=?', 'DELETE FROM voices WHERE player=?', 'DELETE FROM seeks WHERE player=?', 'DELETE FROM players WHERE id=? AND shut=0', "UPDATE players SET name='', known='', named=0 WHERE id=?"): self.db.execute(q, (me,))
        self.unsaid(me, self.undo.keys(), 'report', 'down')
        for id, game in judged:
            self.counted(id)
            self.dirty.add(game)

    # ---- ways walked

    def walked(self, who, net, v):
        """`walks`: what was walked. `back`: what somebody takes back, each with the word that only he knows."""
        w, b = items(v.get('walks') or [], 20), items(v.get('back') or [], 500)
        if not w and not b: raise No(400, 'list')
        return {'did': [self.tried(self.walk, net, o) for o in w], 'back': [self.tried(self.take_back, o) for o in b]}

    # ---- what a run has written down

    def log_file(self, id): return os.path.join(self.folder, 'logs', id + '.json.gz')
    def logs_full(self): return self.value('SELECT coalesce(sum(size),0) FROM logs WHERE here=1') >= self.n['logs_mb'] << 20 or shutil.disk_usage(self.folder).free < (self.n['spare_mb'] << 20) + LOG

    def logged(self, who, net, v):
        """`log`: one run. Who and from where is counted at the door and goes no further."""
        return {'did': [self.tried(self.keep_log, o) for o in items(v.get('log'), 1, 1)]}

    def keep_log(self, o):
        of, run = o.get('of'), o.get('run')
        if not isinstance(of, str) or not re.fullmatch('[0-9a-f]{32}', of) or not isinstance(run, str) or not RUN.fullmatch(run): raise No(400, 'run')
        with self.lock: self.count(('logs_', 'of', of), self.n['logs_each_day'], DAY)
        id, b = f'{of}.{run}', gzip.compress(dump(texts(o.get('text'))), mtime=0)
        with self.whole():
            # An answer that was lost: it is here already.
            if self.one('SELECT 1 FROM logs WHERE id=?', id): return
            if self.logs_full(): raise No(507, 'room')
            put(self.log_file(id), b)
            self.db.execute('INSERT INTO logs VALUES(?,?,?,1)', (id, len(b), self.now() // DAY))

    def sweep_logs(self):
        """Some have been fetched, and others are old. There may be very many, so they are looked through once an hour."""
        if self.files.get('logs') == (hour := self.now() // HOUR): return
        self.files['logs'], there = hour, set(os.listdir(os.path.join(self.folder, 'logs')))
        for r in self.all('SELECT id FROM logs WHERE here=1'):
            if r[0] + '.json.gz' not in there: self.db.execute('UPDATE logs SET here=0, size=0 WHERE id=?', (r[0],))
        for r in self.all('SELECT id FROM logs WHERE day<=?', self.now() // DAY - self.n['logs_days']):
            self.db.execute('DELETE FROM logs WHERE id=?', (r[0],)); pathlib.Path(self.log_file(r[0])).unlink(missing_ok=True)

    # ---- moments in which he was lost

    def lost_file(self, id): return os.path.join(self.folder, 'lost', id + '.json')
    def lost_full(self): return self.value('SELECT coalesce(sum(size),0) FROM lost WHERE here=1') >= self.n['samples_mb'] << 20 or shutil.disk_usage(self.folder).free < (self.n['spare_mb'] << 20) + SAMPLE

    def lost(self, who, net, v):
        """`lost`: an example. `back`: what somebody takes back, each with the word that only he knows."""
        l, b = items(v.get('lost') or [], 1), items(v.get('back') or [], 500)
        if not l and not b: raise No(400, 'list')
        return {'did': [self.tried(self.keep_lost, net, o) for o in l], 'back': [self.tried(self.take_back, o) for o in b]}

    def enough(self, square):
        """Of one square. Where no picture of an example has a place all of a plugin's version count as one, and of those more are wanted."""
        return self.n['samples_nowhere' if square.endswith('|') else 'samples_enough']
    def keep_lost(self, net, o):
        id, gone, square, v = sample(o, self.n['samples'])
        game = v['game']
        if game in self.told('off', []): raise No(403, 'off')
        if v['plugin'] in self.n.get('bad_plugins', {}).get(game, []): raise No(403, 'plugin')
        net, b = self.hashed('lost', game, square, net), dump(v)
        with self.whole():
            if self.one('SELECT 1 FROM lost WHERE id=?', id): return
            had = self.one('SELECT count(*), coalesce(max(net=?),0) FROM lost WHERE game=? AND square=?', net, game, square)
            if had[0] >= self.enough(square) or had[1]: raise No(409, 'enough')
            if self.lost_full(): raise No(507, 'room')
            put(self.lost_file(id), b)
            self.db.execute('INSERT INTO lost VALUES(?,?,?,?,?,?,?,?,1)', (id, game, square, net, v['why'], gone, len(b), self.now() // DAY))
            if had[0] + 1 == self.enough(square): self.dirty.add(game)

    def drop_lost(self, id):
        """Gone from the disk too, and written down: a copy on the PC of whoever fetches them goes with the next fetching."""
        r = self.one('SELECT game FROM lost WHERE id=?', id)
        if not r: return
        self.db.execute('DELETE FROM lost WHERE id=?', (id,)); self.dirty.add(r[0])
        pathlib.Path(self.lost_file(id)).unlink(missing_ok=True)
        with open(os.path.join(self.folder, 'lost', 'back.txt'), 'a') as f: f.write(f'{id} {self.now() // DAY}\n')

    def sweep_lost(self):
        """Some have been fetched, and others are old."""
        for r in self.all('SELECT id FROM lost WHERE here=1'):
            if not os.path.exists(self.lost_file(r[0])): self.db.execute('UPDATE lost SET here=0, size=0 WHERE id=?', (r[0],))
        today, back = self.now() // DAY, pathlib.Path(self.folder, 'lost', 'back.txt')
        for r in self.all('SELECT id, game FROM lost WHERE day<=?', today - self.n['samples_days']):
            self.db.execute('DELETE FROM lost WHERE id=?', (r[0],)); self.dirty.add(r[1]); pathlib.Path(self.lost_file(r[0])).unlink(missing_ok=True)
        if back.exists():
            l = back.read_text().splitlines(); new = [t for t in l if int(t.split()[1]) > today - 2 * self.n['samples_days']]
            if new != l: put(str(back), ''.join(t + '\n' for t in new).encode())
        # Every program hears that nothing more is wanted.
        if (full := self.lost_full()) != self.told('lost_full', False): self.tell('lost_full', full); self.dirty |= set(self.n['samples'])

    def lost_look(self, most=12):
        """For the owner: how many there are of each game, and some of them."""
        with self.lock:
            all = self.all('SELECT id, game, why, day FROM lost WHERE here=1 ORDER BY random() LIMIT ?', most)
            return {'all': [{'id': r['id'], 'game': r['game'], 'why': r['why'], 'pictures': len(json.loads(pathlib.Path(self.lost_file(r['id'])).read_bytes())['shots'])} for r in all if os.path.exists(self.lost_file(r['id']))],
                    'games': {r[0]: r[1] for r in self.all('SELECT game, count(*) FROM lost GROUP BY game ORDER BY game')}, 'mb': round(self.value('SELECT coalesce(sum(size),0) FROM lost WHERE here=1') / (1 << 20), 1)}
    def lost_picture(self, id, n):
        try: return base64.b64decode(json.loads(pathlib.Path(self.lost_file(id)).read_bytes())['shots'][n]['jpg'])
        except (FileNotFoundError, IndexError): raise No(404, 'picture')

    def multiple(self, game, what): return self.n[what] * self.n['walks'][game]

    def walk(self, net, o):
        o, n = way(o, self.n['walks']), self.n
        if o['game'] in self.told('off', []): raise No(403, 'off')
        if o['plugin'] in self.n.get('bad_plugins', {}).get(o['game'], []): raise No(403, 'plugin')
        game, l, took = o['game'], o['spots'], o['what'] == 'took'
        near = self.multiple(game, 'near')
        if l and walked.fast(l, n['speed']): raise No(400, 'fast')
        with self.lock:
            if self.one('SELECT 1 FROM walks WHERE id=?', o['id']) or self.one('SELECT 1 FROM trails WHERE id=?', o['id']): return
            if o['place'].startswith('b.') and not self.one('SELECT 1 FROM found WHERE id=? AND game=?', o['place'], game): raise No(404, 'place')
            line = self.line_of(game, o['place'], o['led'], o['chart'], o['grid']) if o['led'] not in ('', walked.STRAIGHT) else None
            other_grid = self.other_grid(game, o['place'], o['led'], o['chart'], o['grid'])
        end = l[-1] if l else None
        # Who says that he was led along a way has to have walked it.
        if other_grid and not took: raise No(400, 'grid')
        if o['led'] not in ('', walked.STRAIGHT) and (not line or took and not (walked.far(end, line[-1]) <= self.multiple(game, 'end') and walked.along(walked.last(l), line, near))): o['led'] = ''
        if not took and not o['led']: raise No(400, 'led')
        piece = walked.last(l) if took else []
        bent, slow = took and walked.length(piece) >= 10 and walked.bent(piece, n), walked.slow(piece) if took else 0
        body = gzip.compress(dump({'spots': l, 'kind': o['kind']}), 6, mtime=0)
        with self.whole():
            if not o['place']: o['place'] = self.find(net, game, o, end)
            here = self.hashed(net, game, o['place'])
            if took and not self.one('SELECT 1 FROM ground WHERE game=? AND place=?', game, o['place']) and not self.one('SELECT 1 FROM walks WHERE game=? AND place=?', game, o['place']):
                # Names cost nothing: whoever makes up places gets only so many of them, and not all close together. That holds until the day is over, so
                # it has a word of its own: after `often` a program would keep back all that he walked later.
                self.count(('places', net), n['places_net_day'], DAY, why='near')
                self.count(('places', net, game, o['chart'], o['grid'], int(end[1] // 64), int(end[2] // 64)), n['places_net_near'], DAY, why='near')
            self.spare(len(body))
            if took and o['led'] not in ('', walked.STRAIGHT): self.thank(game, o, here)
            self.db.execute('INSERT INTO walks(number,id,game,place,chart,grid,plugin,what,led,voice,net,gone,day,map,slow,bent,x,y,z,body) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)',
                (self.number(game, o['place']), o['id'], game, o['place'], o['chart'], o['grid'], o['plugin'], o['what'], o['led'], o['voice'], here, o['gone'], self.now() // DAY, o['map'], slow, int(bent), *(end[1:4] if end else (None,) * 3), body))
            self.tell('walks', self.told('walks', 0) + len(body))
            self.places.add((game, o['place']))
            if bent and o['led'] in ('', walked.STRAIGHT): self.trail(o, here, piece, slow, near)

    def thank(self, game, o, net):
        """One more whom this way has brought there: each player once, of one network a few, and not who walked it himself."""
        ids = re.findall('[0-9a-f]{16,32}', o['led'])
        these = f"id IN ({','.join('?' * len(ids))})"
        if self.one(f"SELECT 1 FROM walks WHERE game=? AND place=? AND voice=? AND ({these} OR what='took' AND led=?)", game, o['place'], o['voice'], *ids, o['led']): return
        if self.value("SELECT count(DISTINCT voice) FROM walks WHERE game=? AND place=? AND net=? AND what='took' AND led=?", game, o['place'], net, o['led']) >= self.n['net_each']: return
        self.db.execute(f'UPDATE trails SET led=led+1 WHERE game=? AND {these}', (game, *ids))
        self.dirty.add(game)

    def number(self, game, place):
        """Goes on from the last one to this place, and begins anywhere: counted for all together it would tell which walks came in one request."""
        n = self.value('SELECT max(number) FROM walks WHERE game=? AND place=?', game, place)
        n = int(self.hashed('number', game, place)[:10], 16) << 20 if n is None else n + 1
        while self.one('SELECT 1 FROM walks WHERE number=?', n): n += 1
        return n

    def trail(self, o, net, piece, slow, near):
        """Another way that somebody may be led along, unless there is one like it."""
        line = self.drawn(o['game'], piece)
        there = self.all('SELECT id, net, line FROM trails WHERE game=? AND place=? AND chart=? AND grid=?', o['game'], o['place'], o['chart'], o['grid'])
        if sum(t['net'] == net for t in there) >= self.n['trails_net']: return
        for t in there:
            other = json.loads(t['line'])
            if walked.along(line, other, near) and walked.along(other, line, near) and walked.far(line[0], other[0]) <= 2 * near: return
        if len(there) >= self.n['trails_each']:
            # The one that did worst makes room, so that false ones do not keep out the others for ever.
            t = {r['arm']: r for r in self.tallies(o['game'], o['place'], rows=True)}
            bad = min(there, key=lambda r: ((t[r['id']]['took'] + 1) / (t[r['id']]['took'] + t[r['id']]['later'] + 2) if r['id'] in t else .5, r['id']))
            self.leave([bad['id']])
        self.lead(o, net, self.now() // DAY, slow, line)

    def leave(self, ids):
        """These lines are forgotten; how many each has led is not."""
        for id in ids:
            self.db.execute('INSERT OR REPLACE INTO thanked SELECT id, game, gone, led FROM trails WHERE id=? AND led>0', (id,))
            self.db.execute('DELETE FROM trails WHERE id=?', (id,))

    def drawn(self, game, piece):
        line = walked.thin(piece, max(self.n['bend'], self.n['walks'][game] / 2))
        return [[p[0] - line[0][0], *p[1:]] for p in line]

    def lead(self, o, net, day, slow, line):
        xs, ys = [p[1] for p in line], [p[2] for p in line]
        box = (min(xs), min(ys), max(xs), max(ys))
        self.db.execute('INSERT INTO trails VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,0)', (o['id'], o['game'], o['place'], o['chart'], o['grid'], o['plugin'], net, o['gone'], day, slow, *box, dump(line).decode()))
        # Whoever goes to a place beside may now begin on this one.
        self.places |= {(o['game'], t['place']) for t in self.beside(o['game'], o['chart'], o['grid'], box, 20)}

    def beside(self, game, chart, grid, box, most, place=None):
        return self.all('SELECT * FROM trails WHERE game=? AND chart=? AND grid=? AND x0<=? AND x1>=? AND y0<=? AND y1>=? AND place<>? ORDER BY id LIMIT ?', game, chart, grid, box[2], box[0], box[3], box[1], place or '', most)

    def line_of(self, game, place, arm, chart, grid):
        """The spots of a way that somebody was led along, as they are there now."""
        m = re.fullmatch(r'([0-9a-f]{16,32})(?:([+-])([0-9a-f]{16,32}))?', arm)
        if not m: return None
        t = self.one('SELECT * FROM trails WHERE id=? AND game=? AND place=? AND chart=? AND grid=?', m[3] or m[1], game, place, chart, grid)
        if not t: return None
        if not m[2]: return json.loads(t['line'])
        return dict(self.guesses(game, t, 1000)).get(arm)

    def other_grid(self, game, place, arm, chart, grid):
        m = re.fullmatch(r'([0-9a-f]{16,32})(?:([+-])([0-9a-f]{16,32}))?', arm)
        if not m: return False
        ids = [m[1]] + ([m[3]] if m[3] else [])
        return bool(self.one(f"SELECT 1 FROM trails WHERE game=? AND place=? AND chart=? AND grid<>? AND id IN ({','.join('?' * len(ids))})", game, place, chart, grid, *ids))

    def guesses(self, game, t, most):
        near = self.multiple(game, 'meet')
        all = {r['id']: {'place': r['place'], 'line': json.loads(r['line'])} for r in [t] + self.beside(game, t['chart'], t['grid'], (t['x0'], t['y0'], t['x1'], t['y1']), 200, t['place'])}
        return walked.Ground(all, near).joined(t['id'], most)

    def find(self, net, game, o, end):
        """The id of a place that no map had: the one like it close by, or a new one, which then stays."""
        r = self.n['same_kind']
        for f in sorted(self.all('SELECT * FROM found WHERE game=? AND chart=? AND grid=? AND kind=? AND x BETWEEN ? AND ?', game, o['chart'], o['grid'], o['kind'], end[1] - r, end[1] + r), key=lambda f: math.hypot(f['x'] - end[1], f['y'] - end[2])):
            if math.hypot(f['x'] - end[1], f['y'] - end[2]) <= r and (f['z'] is None or end[3] is None or abs(f['z'] - end[3]) <= r): return f['id']
        self.count(('finds', net), self.n['finds_net_day'], DAY, why='near')
        id = 'b.' + secrets.token_hex(8)
        self.db.execute('INSERT INTO found(id,game,chart,grid,kind,x,y,z) VALUES(?,?,?,?,?,?,?,?)', (id, game, o['chart'], o['grid'], o['kind'], *end[1:4]))
        return id

    def take_back(self, o):
        id, w = tag(o.get('id')), o.get('word')
        if not isinstance(w, str) or not 16 <= len(w) <= 128: raise No(400, 'word')
        with self.whole():
            # Whether there was one is not told.
            for r in self.all('SELECT game FROM thanked WHERE id=? AND gone=?', id, sha(w)):
                self.db.execute('DELETE FROM thanked WHERE id=?', (id,)); self.dirty.add(r[0])
            for r in self.all('SELECT id FROM lost WHERE id=? AND gone=?', id, sha(w)): self.drop_lost(r[0])
            for t in ('walks', 'trails'):
                for r in self.all(f'SELECT game, place, {"length(body)" if t == "walks" else 0} FROM {t} WHERE id=? AND gone=?', id, sha(w)):
                    before = self.been(r[0], r[1])
                    self.db.execute(f'DELETE FROM {t} WHERE id=?', (id,))
                    # Of a place that no map had he is no longer one of those who have been there.
                    if r[1].startswith('b.') and (less := before - self.been(r[0], r[1])): self.db.execute('UPDATE found SET sure=max(0, sure-?) WHERE id=?', (less, r[1]))
                    if r[2]: self.tell('walks', max(0, self.told('walks', 0) - r[2]))
                    self.places.add((r[0], r[1]))
                    if t == 'trails':
                        # Ways that went over it begin nowhere now.
                        self.places |= {(g[0], g[1]) for g in self.all("SELECT game, place FROM ground WHERE game=? AND instr(doc, ?)>0", r[0], id)}

    def been(self, game, place): return self.value("SELECT count(DISTINCT net) FROM walks WHERE game=? AND place=? AND what='took'", game, place)

    # ---- what walks become

    def tallies(self, game, place, rows=False, only=None):
        """For each way what became of those who were led along it, from the walks that are still there and what is left of others."""
        seen = [dict(r) | {'arm': r['led']} for r in self.all('SELECT * FROM walks WHERE game=? AND place=? ORDER BY number', game, place) if only is None or only(r)]
        new = self.newest(game)
        # What was so before the ground changed counts half.
        for o in seen: o['weight'] = .5 if new and o['map'] and o['map'] != new else 1
        t = walked.tally(seen, self.n, self.usual(game))
        if only is None:
            for r in self.all('SELECT * FROM totals WHERE game=? AND place=?', game, place):
                for i, k in enumerate(('took', 'later', 'slow', 'timed')): t[r['arm']][i] += r[k]
        return [{'arm': k, 'took': v[0], 'later': v[1]} for k, v in t.items()] if rows else t

    def newest(self, game):
        """The game's map that most have now: from many places, so that one network does not say it alone."""
        r = self.all("SELECT map, count(DISTINCT net) n FROM walks WHERE game=? AND day>? AND map<>'' GROUP BY map ORDER BY n DESC, map LIMIT 1", game, self.now() // DAY - 14)
        return r[0][0] if r and r[0][1] >= 3 else None

    def usual(self, game):
        """The plain arrow where it deceives: how often it gets there, how slow."""
        now = self.now() // HOUR
        if self.files.get(('usual', game), (None,))[0] != now:
            r = self.one("SELECT coalesce(sum(what='took' AND bent),0), coalesce(sum(what='later'),0), coalesce(sum(CASE WHEN what='took' AND bent THEN min(5, max(.05, slow)) END),0) FROM walks WHERE game=? AND led=?", game, walked.STRAIGHT)
            self.files['usual', game] = (now, ((r[0] + 14) / (r[0] + r[1] + 20), (r[2] + .3 * 20) / (r[0] + 20)))
        return self.files['usual', game][1]

    def chance(self, game, place, had, took):
        """How likely the next one finds what somebody has found where the map has nothing: from those who came after him and took it, those who were
        led there and put it off, and how it mostly goes with finds of this game. Its finder says nothing for himself. Who puts one off may
        only have no wish to go there now, so that counts half."""
        later = {r[0] for r in self.all("SELECT DISTINCT net FROM walks WHERE game=? AND place=? AND what='later'", game, place)} - took
        others, not_ = max(had, len(took) - 1, 0), len(later) + self.value('SELECT coalesce(sum(later),0) FROM totals WHERE game=? AND place=?', game, place)
        now = self.now() // HOUR
        if self.files.get(('finds', game), (None,))[0] != now:
            got = self.value('SELECT coalesce(sum(sure),0) FROM found WHERE game=?', game)
            off = self.value("SELECT count(*) FROM walks WHERE game=? AND place>='b.' AND place<'b/' AND what='later'", game)
            self.files['finds', game] = (now, min(.7, max(.2, (got + 2) / (got + off / 2 + 4))))
        return (others + self.files['finds', game][1]) / (others + not_ / 2 + 1)

    def reckon(self, game, place):
        """What everybody gets to know of one place, from nothing but what was observed."""
        with self.whole():
            walks = self.all("SELECT voice, net, chart, grid, x, y, z FROM walks WHERE game=? AND place=? AND what='took' ORDER BY number", game, place)
            trails = self.all('SELECT * FROM trails WHERE game=? AND place=? ORDER BY id', game, place)
            f = self.one('SELECT * FROM found WHERE id=?', place) if place.startswith('b.') else None
            doc = {'place': place}
            # Where one stands to take it: one voice each, and of a network a few.
            ends, nets = {w['voice']: w for w in walks}, collections.Counter()
            ends = [w for w in ends.values() if not (nets.update([w['net']]) or nets[w['net']] > self.n['net_each'])]
            mid = None
            if ends:
                chart, grid = collections.Counter((w['chart'], w['grid']) for w in ends).most_common(1)[0][0]
                on = [w for w in ends if (w['chart'], w['grid']) == (chart, grid)]
                m = lambda k: (lambda l: l[len(l) // 2] if l else None)(sorted(w[k] for w in on if w[k] is not None))
                mid = (chart, grid, m('x'), m('y'), m('z'))
                apart = sorted(math.hypot(w['x'] - mid[2], w['y'] - mid[3]) for w in on)
                if len({w['net'] for w in on}) >= 3 and apart[len(apart) // 2] <= 3 + self.n['walks'][game]: doc['stand'] = [v for v in mid[2:] if v is not None]
            if f:
                others, chance = max(f['sure'], len(nets) - 1), self.chance(game, place, f['sure'], set(nets))
                # Walks are forgotten after a while: how many have been there and where that is stays.
                if others > f['sure']: self.db.execute('UPDATE found SET sure=?, x=?, y=?, z=? WHERE id=?', (others, *mid[2:], place))
                # Who found it alone is believed as long as his walk is there, and nobody else has looked for it in vain again and again.
                if (others or walks) and chance >= self.n['find_gone']: doc |= {'kind': f['kind'], 'sure': int(chance >= self.n['find_sure']), 'at': [v for v in (mid[2:] if mid else (f['x'], f['y'], f['z'])) if v is not None]}
            reach = self.multiple(game, 'end')
            if mid and len(nets) >= 3: trails = [t for t in trails if (t['chart'], t['grid']) != mid[:2] or math.hypot((e := json.loads(t['line'])[-1])[1] - mid[2], e[2] - mid[3]) <= reach]
            if trails:
                lines, pace = {t['id']: json.loads(t['line']) for t in trails}, {t['id']: t['slow'] for t in trails}
                sheets = {t['id']: (t['chart'], t['grid']) for t in trails}
                for t in trails:
                    for id, l in self.guesses(game, t, self.n['joined']): lines[id], pace[id], sheets[id] = l, None, (t['chart'], t['grid'])
                if mid is None:
                    t = trails[0]; e = json.loads(t['line'])[-1]; mid = (t['chart'], t['grid'], e[1], e[2], None)
                # One choice among all of them: how it went is counted the same in every grid.
                share = walked.choose(self.tallies(game, place), pace, self.usual(game), self.n, f'{game} {place}')
                if share: doc['ways'] = [{'id': k, 'share': v, **packed(self.timed(lines[k]))} | ({'chart': sheets[k][0], 'grid': sheets[k][1]} if sheets[k] != mid[:2] else {}) for k, v in share.items()]
            if f and mid is None: mid = (f['chart'], f['grid'], f['x'], f['y'], f['z'])
            old = self.one('SELECT doc, seen FROM ground WHERE game=? AND place=?', game, place)
            seen = max(len(nets), len({t['net'] for t in trails}), old[1] if old else 0)
            new = dump(doc).decode() if len(doc) > 1 and not (f and 'kind' not in doc) else None
            if (new, seen) == (tuple(old) if old else (None, seen)): return
            if new: self.db.execute('INSERT OR REPLACE INTO ground VALUES(?,?,?,?,?,?,?,?)', (game, place, mid[0], mid[1], mid[2], mid[3], seen, new))
            else: self.db.execute('DELETE FROM ground WHERE game=? AND place=?', (game, place))
            self.dirty.add(game)

    @staticmethod
    def timed(l):
        """With times that go on where one walk changes to another, or is walked back."""
        out, t = [], 0
        for a, b in zip([l[0]] + l, l):
            d = abs(b[0] - a[0])
            t += d if d <= 600 else 10 * walked.far(a, b) / 5
            out.append([int(t), *b[1:]])
        return out

    # ---- time goes by

    def sweep(self):
        with self.whole():
            now, today, settled, old = self.now(), self.now() // DAY, self.settled(), self.now() - self.n['sent_days'] * DAY
            # Whoever has been here for long enough since the last time counts now, also when that was before a new start.
            new = (self.told('settled', 0), settled)
            if self.one('SELECT 1 FROM players WHERE since>? AND since<=?', *new): self.heard('SELECT id FROM players WHERE since>? AND since<=?', *new); self.tell('settled', settled)
            for t in self.all("SELECT DISTINCT t.id FROM voices v JOIN things t ON t.id=v.thing WHERE v.what IN ('report','down') AND t.state='lit' AND NOT t.kept"): self.hide(t['id'])
            self.db.execute('DELETE FROM sent WHERE at<=?', (old,))
            self.undo = {k: [(table, r) for table, r in rows if table != 'sent' or r['at'] > old] for k, rows in self.undo.items()}
            # Who only waited for the owner and has nothing here any more is nobody.
            # With an account he begins again instead.
            none = ''.join(f' AND NOT EXISTS (SELECT 1 FROM {t} WHERE {k}=players.id)' for t, k in (('sent', 'player'), ('things', 'owner'), ('voices', 'player'), ('seeks', 'player')))
            self.db.execute('UPDATE players SET shut=0 WHERE shut=2 AND id IN (SELECT player FROM accounts)' + none)
            self.db.execute('DELETE FROM players WHERE shut=2' + none)
            self.db.execute('DELETE FROM nets WHERE until<=?', (now,))
            self.db.execute('DELETE FROM keys WHERE at<=?', (now - self.n['key_days'] * DAY,))
            for r in self.all('SELECT game, of, place, player FROM seeks WHERE at<=?', now - self.n['lost_days'] * DAY): self.sought(*r)
            # For an hour it can be given back; then nothing is left of it but that it is gone.
            for t in self.all("SELECT id, photo FROM things WHERE state='gone' AND changed<=? AND (words<>'' OR photo<>'' OR body IS NOT NULL)", now - HOUR):
                self.set(t['id'], words='', photo='', body=None); self.drop_photo(t['photo'])
                for k in [k for k, rows in self.undo.items() if any(table == 'things' and r['id'] == t['id'] for table, r in rows)]: del self.undo[k]
            # It stays known until he takes it back: his program would put it there again by itself. What others said of it goes, and which network a change came from.
            long = "SELECT id FROM things WHERE state='gone' AND changed<=?"
            for t in self.all(f"SELECT id, game FROM things WHERE state<>'gone' AND (what='say' AND of IN ({long}) OR what='change' AND place IN ({long}))", *[now - FORGET_GONE] * 2): self.remove(*t)
            self.db.execute(f'DELETE FROM voices WHERE thing IN ({long})', (now - FORGET_GONE,))
            for t in self.all(f"SELECT id, game, x FROM things WHERE what='change' AND net<>'' AND id IN ({long})", now - FORGET_GONE):
                # One that he has taken back too is needed no longer.
                if t['x'] is None: self.remove(t['id'], t['game'])
                else: self.set(t['id'], net=''); self.dirty.add(t['game'])
            self.renew(today - self.n['walk_days'])
            self.fold(today - self.n['walk_days'])
            self.sweep_lost(); self.sweep_logs()
            bad = [(game, v) for game, versions in self.n.get('bad_plugins', {}).items() for v in versions]
            for game, version in bad:
                walks = self.all('SELECT id, place, length(body) FROM walks WHERE game=? AND plugin=?', game, version)
                trails = self.all('SELECT id, place FROM trails WHERE game=? AND plugin=?', game, version)
                if walks or trails:
                    self.db.executemany('DELETE FROM walks WHERE id=?', [(r['id'],) for r in walks])
                    self.db.executemany('DELETE FROM trails WHERE id=?', [(r['id'],) for r in trails])
                    self.tell('walks', max(0, self.told('walks', 0) - sum(r['length(body)'] for r in walks)))
                    self.places |= {(game, r['place']) for r in walks} | {(game, r['place']) for r in trails}
                    self.places |= {(g[0], g[1]) for r in trails for g in self.all('SELECT game, place FROM ground WHERE game=? AND instr(doc, ?)>0', game, r['id'])}
            # When there is no room the oldest go first; nobody is kept out because somebody else has sent much.
            # Of ways the oldest that nobody else has been to.
            if (n := self.value('SELECT count(*) FROM trails') - self.n['trails_most']) > 0:
                gone = self.all('SELECT t.id, t.game, t.place FROM trails t LEFT JOIN ground g ON g.game=t.game AND g.place=t.place ORDER BY coalesce(g.seen,0)>1, t.day, t.id LIMIT ?', n)
                self.leave([t[0] for t in gone]); self.places |= {(t[1], t[2]) for t in gone}
            while self.told('walks', 0) > self.n['walks_mb'] << 20 and (d := self.value('SELECT min(day) FROM walks')) is not None: self.fold(d)
        # What was deleted can still be read in the file beside the database until that is emptied.
        if self.files.get('emptied') != today and not self.one('PRAGMA wal_checkpoint(TRUNCATE)')[0]: self.files['emptied'] = today

    def renew(self, day):
        """The line of one player is not kept longer than his walk. Where somebody has walked the same way since, his takes its place, with all
        that is known of it; where nobody has, the arrow leads there again."""
        # A few at a time, for nobody else gets in meanwhile; there is another sweep in a moment.
        old = self.all('SELECT * FROM trails WHERE day<=? ORDER BY day, id LIMIT 50', day)
        if not old: return
        # Ways to other places may begin on it.
        over = collections.defaultdict(set)
        for t in old: over[t['id']].add((t['game'], t['place']))
        for g in self.all('SELECT game, place, doc AS says FROM ground UNION SELECT game, place, led FROM walks UNION SELECT game, place, arm FROM totals'):
            for id in over.keys() & set(TAG.findall(g['says'])): over[id].add((g['game'], g['place']))
        for t in old:
            line, near, best = json.loads(t['line']), self.multiple(t['game'], 'near'), None
            for w in self.all("SELECT * FROM walks WHERE game=? AND place=? AND chart=? AND grid=? AND what='took' AND bent AND day>? AND id NOT IN (SELECT id FROM trails) ORDER BY number DESC LIMIT 20", t['game'], t['place'], t['chart'], t['grid'], day):
                new = self.drawn(t['game'], walked.last(json.loads(gzip.decompress(w['body']))['spots']))
                if walked.along(new, line, near) and (best is None or walked.length(new) > walked.length(best[1])): best = (w, new)
            self.leave([t['id']])
            self.places |= over[t['id']]
            if best is None: continue
            w, new = best
            self.lead(w, w['net'], w['day'], w['slow'], new)
            for at in over[t['id']]:
                for table, arm in (('walks', 'led'), ('totals', 'arm')): self.db.execute(f'UPDATE {table} SET {arm}=replace({arm},?,?) WHERE game=? AND place=? AND instr({arm},?)>0', (t['id'], w['id'], *at, t['id']))

    def fold(self, day):
        """Walks up to this day are forgotten. How many got there and how many did not is what stays, and it fades."""
        for game, place in self.all('SELECT DISTINCT game, place FROM walks WHERE day<=?', day):
            for arm, t in self.tallies(game, place, only=lambda r: r['day'] <= day).items():
                self.db.execute('INSERT INTO totals VALUES(?,?,?,?,?,?,?,?) ON CONFLICT DO UPDATE SET took=took+excluded.took, later=later+excluded.later, slow=slow+excluded.slow, timed=timed+excluded.timed', (game, place, arm, *t, self.now() // DAY))
            self.places.add((game, place))
        if (n := self.value('SELECT coalesce(sum(length(body)),0) FROM walks WHERE day<=?', day)):
            self.db.execute('DELETE FROM walks WHERE day<=?', (day,))
            self.tell('walks', max(0, self.told('walks', 0) - n))
        old = self.now() // DAY - self.n['walk_days']
        for r in self.all('SELECT game, place FROM totals WHERE day<=?', old): self.places.add(tuple(r))
        self.db.execute('UPDATE totals SET took=took/2, later=later/2, slow=slow/2, timed=timed/2, day=? WHERE day<=?', (self.now() // DAY, old))
        self.db.execute('DELETE FROM totals WHERE took+later<.1')

    # ---- what everybody reads

    def build(self, most=60):
        """Reckons what has changed and lays the files of every game in which something is different. Written first, then named: who reads never finds a hole."""
        with self.laying:
            until = time.monotonic() + most
            while self.places and time.monotonic() < until:
                with self.lock: p = self.places.pop()
                try: self.reckon(*p)
                except BaseException:
                    with self.lock: self.places.add(p)
                    raise
            now = self.now()
            # On another day another mark has its turn, and the list a later end.
            if now // DAY != self.files.get('day'): self.dirty |= set(self.n['games'])
            for g in self.n['games']: self.edit(g, (now - EDITION) // DAY); self.tally(g, (now - EDITION) // DAY)
            with self.lock: games, self.dirty = self.dirty, set()
            for g in games:
                try: self.files[g] = self.build_game(g)
                except BaseException:
                    with self.lock: self.dirty.add(g)
                    raise
            if games: self.name(now)

    def name(self, now):
        """The list that says what belongs together. It is sealed and has a number that only grows, and an end, so that nobody can hand out old ones for ever."""
        with self.lock: off, codes = self.told('off', []), self.all("SELECT code, game, what, id FROM things WHERE state='lit' AND code IS NOT NULL ORDER BY code")
        all = dump({c['code']: [c['game'], c['what'], c['id']] for c in codes if c['game'] not in off})
        name = sha(all)[:32] + '.json'
        os.makedirs(os.path.join(self.public, 'codes'), exist_ok=True)
        if os.name != 'nt': os.chmod(os.path.join(self.public, 'codes'), 0o755)
        put(os.path.join(self.public, 'codes', name), all, 0o644)
        with self.whole():
            n = max(self.told('number', 0) + 1, now // 60)
            self.tell('number', n)
        # Not a word of how it was before: a game that is off is not there.
        b = dump({'form': 3, 'number': n, 'until': (now // HOUR + 1) * HOUR + self.n['list_days'] * DAY, 'ask_every': self.n['ask_every'], 'games': {g: self.files[g] for g in self.n['games'] if g not in off}, 'codes': name, 'editions': {g: e['file'] for g in self.n['games'] if g not in off and (e := self.told('edition ' + g, None))}})
        put(os.path.join(self.public, 'list.json'), (seal(b, self.pem) if self.pem else '').encode() + b'\n' + b, 0o644)
        self.files['day'] = now // DAY
        self.tidy(os.path.join(self.public, 'codes'), {name})

    @staticmethod
    def tidy(folder, kept):
        for f in os.scandir(folder):
            # What was named a moment ago may still be asked for. A picture that was taken back may not.
            if f.name not in kept and (f.name.endswith('.jpg') or f.stat().st_mtime < time.time() - 2 * HOUR): os.remove(f.path)

    @staticmethod
    def line(b, most=48):
        """What a small picture of a route needs: no more than `most` of its places on the ground where it starts, those that one jumps to marked."""
        b = json.loads(b); all, jump = [], 0
        on = [s for s in b['stops'] if (s['chart'], s.get('grid')) == (b['stops'][0]['chart'], b['stops'][0].get('grid'))]
        every = max(1, math.ceil(len(on) / most))
        for i, s in enumerate(on):
            jump |= s.get('how') == 'teleport'
            if i % every: continue
            all.append([round(s['x'], 1), round(s['y'], 1)] + ([1] if jump and i else [])); jump = 0
        return {'line': all} | ({'loop': 1} if b['loop'] else {})

    def few(self, rows):
        """What stands at one spot. Of signs no more than three: the one that has helped in most networks, the newest, and one by chance, another each day; what says the
        same is one, with how many people say it. Of what is to be collected those of one kind so close together are one. Only what happens to a mark
        makes it weaker, never its age: one that was of no use to more than it was of use to comes last, and has a place only where nothing better is."""
        cells, spots = collections.defaultdict(list), []
        for r in sorted(rows, key=lambda r: (r['down'] > r['thanks'], r['down'] - r['thanks'], r['at'], r['id'])):
            sign = r['kind'].startswith('sign.')
            near, group = (self.n['spot'], '') if sign else (self.n['same_kind'], r['kind'])
            x, y = int(r['x'] // near), int(r['y'] // near)
            s = next((s for u in (-1, 0, 1) for v in (-1, 0, 1) for s in cells.get((r['chart'], r['grid'], group, x + u, y + v), ())
                      if math.hypot(s[0]['x'] - r['x'], s[0]['y'] - r['y']) <= near and (r['z'] is None or s[0]['z'] is None or abs(s[0]['z'] - r['z']) <= 5)), None)
            if s is None:
                s = [r]
                cells[r['chart'], r['grid'], group, x, y].append(s); spots.append(s)
            else: s.append(r)
        out, today = [], self.now() // DAY
        for s in spots:
            one, more = {}, collections.defaultdict(set)
            for r in s:
                k = r['kind'] if not r['kind'].startswith('sign.') else (r['kind'], r['words']) if r['words'] else r['id']
                more[k].add(r['owner'])
                one.setdefault(k, r)
            l = [(r, len(more[k])) for k, r in one.items()]
            if len(l) > 3:
                rest = [r for r in l[1:] if r[0]['down'] <= r[0]['thanks']]
                if len(rest) < 2: rest = l[1:]
                new = max(rest, key=lambda r: (r[0]['at'], r[0]['id']))
                l = [l[0], new, min((r for r in rest if r is not new), key=lambda r: sha(f"{r[0]['id']} {today}"))]
            out += l
        return out

    def seen(self, game):
        """All that others can see on the map of this game, with what holds worked into the marks of players; and what holds for its own places."""
        with self.lock:
            rows = [dict(r) for r in self.all("SELECT t.*, p.name FROM things t LEFT JOIN players p ON p.id=t.owner WHERE t.game=? AND t.state='lit' AND t.what IN ('mark','say') ORDER BY t.id", game)]
            held = self.held(game)
        marks = []
        for r in rows:
            h = held.pop(r['id'], {})
            if r['what'] == 'mark' and 'gone' not in h: marks.append(r | h.get('at', {}) | ({'kind': h['kind']} if 'kind' in h else {}))
        says = collections.defaultdict(list)
        for r in rows:
            if r['what'] == 'say': says[r['of'], r['place']].append(r)
        for l in says.values(): l.sort(key=lambda s: (s['asks'], s['down'] - s['thanks'], -s['thanks'], -s['at'], s['id']))
        return marks, says, [{'place': k, **v} for k, v in sorted(held.items()) if not self.thing(k)]

    def folder_of(self, game):
        folder = os.path.join(self.public, game)
        os.makedirs(folder, exist_ok=True)
        if os.name != 'nt': os.chmod(folder, 0o755)
        return folder

    def lay_photo(self, game, r):
        """The name of its picture beside the others of the game, if it has one."""
        there = []
        for n in r['photo'].split():
            to = os.path.join(self.folder_of(game), n)
            try:
                if not os.path.exists(to): put(to, pathlib.Path(self.photo_file(n)).read_bytes(), 0o644)
            except FileNotFoundError: continue
            there.append(n)
        return ({'photo': there[0]} if there else {}) | ({'more': there[1:]} if there[1:] else {})

    def author(self, r):
        """The same on all that one player has put down in one game, so that a program can leave out what is his. Nobody can go back from it to his number."""
        return {'who': self.hashed('who', r['game'], r['owner'])}

    def said_there(self, game, l, plain=False):
        """`plain`: as the edition has it, without what changes from day to day."""
        return [{'id': s['id'], **self.author(s), 'words': s['words'], **self.lay_photo(game, s)} | ({'asks': 1} if s['asks'] else {}) | ({} if plain else {'up': about(s['up'])}) | ({'by': s['name']} if s['name'] else {}) for s in l]

    def mark_there(self, r): return {'id': r['id'], **self.author(r), 'kind': r['kind'], 'words': r['words'], 'x': r['x'], 'y': r['y']} | ({'z': r['z']} if r['z'] is not None else {}) | ({'spoils': 1} if r['spoils'] else {}) | ({'by': r['name']} if r['name'] else {})

    def good(self, r):
        """Whether it goes into the edition: of use to enough networks, to more than it was not, and not of today. One that was reported by as many as hide a thing, though
        more thanked it, goes in when the owner has said that it stays."""
        if r['barred'] or r['asks'] or r['at'] > self.now() - DAY: return False
        good = self.nets_of(r['id'], 'up', 'led')
        return good >= self.n['edition_nets'] and good > r['down'] and (r['kept'] or self.nets_of(r['id'], 'report') < self.n['hide_reports'])

    def edit(self, game, day):
        """What is good of today's map, in one file with a seal of its own: it stays good without a network for as long as he has no newer one."""
        old = self.told('edition ' + game, None)
        if self.files.get(('edition', game)) == day or old and old['day'] >= day: return
        with self.lock:
            marks, says, changed = self.seen(game)
            marks, says = [r for r in marks if self.good(r)], {k: l for k, v in says.items() if (l := [s for s in v if self.good(s)])}
            on = [json.loads(g['doc']) | {'chart': g['chart'], 'grid': g['grid']} for g in self.all('SELECT chart, grid, doc FROM ground WHERE game=? ORDER BY place', game)]
        v = {'marks': [self.mark_there(r) | {'chart': r['chart'], 'grid': r['grid']} | self.lay_photo(game, r) | ({'says': self.said_there(game, says[r['id'], ''], True)} if (r['id'], '') in says else {}) for r, _ in sorted(self.few(marks), key=lambda r: r[0]['id'])],
             'says': [{'place': k[1], 'says': self.said_there(game, l, True)} for k, l in sorted(says.items()) if k[1]], 'changed': changed,
             'finds': [{'place': d['place'], 'kind': d['kind'], 'chart': d['chart'], 'grid': d['grid'], **dict(zip('xyz', d['at']))} for d in on if d.get('sure') and 'at' in d]}
        # What was in the last one and is gone has to be gone from his too, so there is one also when nothing is left.
        self.files['edition', game] = day
        if not old and not any(v.values()): return
        b = dump({'form': 1, 'game': game, 'number': day, **v})
        b = (seal(b, self.pem) if self.pem else '').encode() + b'\n' + b
        name = sha(b)[:32] + '.json'
        put(os.path.join(self.folder_of(game), name), b, 0o644)
        with self.whole():
            for id in [m['id'] for m in v['marks']] + [s['id'] for o in v['marks'] + v['says'] for s in o.get('says', [])]: self.db.execute('UPDATE things SET edition=? WHERE id=? AND edition=0', (day, id))
            self.tell('edition ' + game, {'day': day, 'file': name})
            self.dirty.add(game)

    def tally(self, game, day):
        """How many like each map and how many have fetched it, once a day: of one network no more than a few, and none who is shut out."""
        old = self.told('maps ' + game, None)
        if old and old['day'] >= day: return
        def of(*what):
            return dict(map(tuple, self.all(f"SELECT thing, sum(min(n,?)) FROM (SELECT thing, net, count(DISTINCT player) n FROM voices WHERE what IN ({','.join('?' * len(what))}) AND player NOT IN (SELECT id FROM players WHERE shut=1)"
                " AND (thing IN (?,?) OR thing IN (SELECT id FROM things WHERE game=? AND what='map')) GROUP BY thing, net) GROUP BY thing ORDER BY thing", self.n['net_each'], *what, *(f'{game}/{m}' for m in MAPS), game)))
        with self.whole():
            self.tell('maps ' + game, {'day': day, 'liked': of('up', 'liked'), 'taken': of('took')})
            self.dirty.add(game)

    def build_game(self, game):
        with self.lock:
            marks, says, changed = self.seen(game)
            lost = self.lost_at(game)
            # The body of a route or a map is large and is read when it is its turn.
            rows = self.all(f"SELECT {LIGHT}, p.name FROM things t LEFT JOIN players p ON p.id=t.owner WHERE t.game=? AND t.state='lit' AND t.what='route' ORDER BY t.id", game)
            maps_there = self.all("SELECT t.id, t.game, t.owner, t.words, t.number, t.code, t.up, p.name FROM things t LEFT JOIN players p ON p.id=t.owner WHERE t.game=? AND t.state='lit' AND t.what='map' ORDER BY t.id", game)
            ground = self.all('SELECT chart, grid, x, y, seen, doc FROM ground WHERE game=? ORDER BY place', game)
            led = {t['id']: about(t['led']) for t in self.all('SELECT id, led FROM trails WHERE game=? AND led>0 UNION SELECT id, led FROM thanked WHERE game=? ORDER BY id', game, game)}
            # Its pictures lie there as long as it does, also those of a mark that has no turn today.
            kept = {(self.told('edition ' + game, None) or {}).get('file')} | {n for r in self.all("SELECT photo FROM things WHERE game=? AND state='lit' AND edition>0 AND photo<>''", game) for n in r[0].split()}
            counts = self.told('maps ' + game, {})
        folder = self.folder_of(game)
        def lay(b):
            n = sha(b)[:32] + '.json'
            kept.add(n)
            if not os.path.exists(os.path.join(folder, n)): put(os.path.join(folder, n), b, 0o644)
            return n
        def common(r, of, place=''):
            l, o = says.get((of, place)), {}
            if l: o['says'] = self.said_there(game, l)
            if (of, place) in lost: o['lost'] = about(lost[of, place][0])
            return o
        def named(r): return {'id': r['id'], **self.author(r), 'up': about(r['up'])} | ({'by': r['name']} if r['name'] else {}) | common(r, r['id'])
        on_marks, on_places, routes, maps = [], [], [], []
        for r, more in self.few(marks):
            o = self.mark_there(r) | {'up': about(r['up'])} | self.lay_photo(game, r) | common(r, r['id'])
            if more > 1: o['more'] = about(more)
            if r['down']: o['down'] = about(r['down'])
            on_marks.append((r['chart'], r['grid'], r['x'], r['y'], r['id'], o, 2))
        for of, place in sorted({k for k in [*says, *lost] if k[1]}):
            at = says[of, place][0] if (of, place) in says else lost[of, place][1]
            on_places.append((at['chart'], at['grid'], at['x'], at['y'], place, {'place': place} | common(None, of, place), 2))
        for r in rows:
            with self.lock: b = self.one('SELECT body FROM things WHERE id=?', r['id'])
            if b: routes.append(named(r) | {'code': r['code'], 'name': r['words'], 'chart': r['chart'], 'grid': r['grid'], 'x': r['x'], 'y': r['y'], 'number': r['number'], 'file': lay(b[0])} | self.line(b[0]))
        for r in maps_there:
            with self.lock: b = self.one('SELECT body FROM things WHERE id=?', r['id'])
            if b: maps.append(named(r) | {'code': r['code'], 'name': r['words'], 'number': r['number'], 'size': len(b[0]), 'file': lay(b[0])} | {k: counts[k][r['id']] for k in ('liked', 'taken') if r['id'] in counts.get(k, {})} | ({'bare': 1} if b'"bare":true' in b[0] else {}))
        def blocks(all, most):
            out, charts = [], collections.defaultdict(list)
            def split(sheet, all, x, y, half):
                """A square, or four of half its size where many are close together."""
                if not all: return
                if len(all) > most and half > 32:
                    for i in (0, 1):
                        for j in (0, 1): split(sheet, [o for o in all if (o[2] >= x) == bool(i) and (o[3] >= y) == bool(j)], x + half * (i - .5), y + half * (j - .5), half / 2)
                    return
                # Of what lies closer nobody can use more than this: first where more than one has been.
                if len(all) > most: all = sorted((o for o in all if o[6] > 1), key=lambda o: sha(o[4]))[:most] + sorted((o for o in all if o[6] < 2), key=lambda o: sha(o[4]))[:self.n['alone_in_a_block']]
                out.append({'chart': sheet[0], 'grid': sheet[1], 'at': [x, y, half], 'number': len(all), 'file': lay(dump([o[5] for o in sorted(all, key=lambda o: o[4])]))})
            for o in all: charts[o[0], o[1]].append(o)
            for sheet, l in sorted(charts.items()): split(sheet, l, 0, 0, 2.0 ** math.ceil(math.log2(max(max(abs(o[2]), abs(o[3])) for o in l) + 1)))
            kept.update(p for o in all for p in [o[5].get('photo')] + [n for s in o[5].get('says', []) for n in [s.get('photo')] + s.get('more', [])] if p)
            return out
        index = {'numbers': {k: self.n[k] for k in ('marks_each', 'words', 'say', 'name', 'photo_kb', 'photo_wide', 'map_kb', 'stops')}, 'walks': int(game in self.n['walks']),
                 'marks': blocks(on_marks, self.n['in_a_block']), 'says': blocks(on_places, self.n['in_a_block']),
                 'ground': blocks([(g['chart'], g['grid'], g['x'], g['y'], (d := json.loads(g['doc']))['place'], d, g['seen']) for g in ground], self.n['ways_in_a_block'])}
        # Those of the maps of players stand with them.
        index |= {k: {m: n for m in MAPS if (n := counts.get(k, {}).get(f'{game}/{m}'))} for k in ('liked', 'taken')} | {'counted': counts.get('day', 0)}
        for name, l in (('routes', routes), ('maps', maps), ('changed', changed)):
            if l: index[name] = lay(dump(l))
        kept.update(n for l in (routes, maps) for o in l for s in o.get('says', []) if 'photo' in s for n in [s['photo']] + s.get('more', []))
        # Whether examples of moments in which somebody was lost are wanted, and of which squares there are enough.
        with self.lock: full = [r[0] for r in self.all('SELECT square, count(*) FROM lost WHERE game=? GROUP BY square ORDER BY square', game) if r[1] >= self.enough(r[0])]
        index['lost'] = int(game in self.n['samples'] and not self.told('lost_full', False))
        if full: index['full'] = lay(dump(full))
        # Whoever walked one knows its id, and finds here how many it has led: he need not ask, and nobody learns which are his.
        if led: index['led'] = lay(dump(led))
        name = lay(dump(index))
        self.tidy(folder, kept)
        return name

    # ---- who looks at it

    def all_there(self, before=None):
        """For the owner, as much as one looks through at once: what is hidden, and then the newest. `before`: older than that."""
        with self.lock:
            hidden = [] if before else self.all(f"SELECT {LIGHT}, p.name FROM things t LEFT JOIN players p ON p.id=t.owner WHERE t.state='hidden' ORDER BY t.changed DESC LIMIT ?", AT_A_LOOK)
            lit = self.all(f"SELECT {LIGHT}, p.name FROM things t LEFT JOIN players p ON p.id=t.owner WHERE t.state='lit' AND t.what<>'change' AND t.changed<? ORDER BY t.changed DESC, t.id LIMIT ?", before or self.now() + 1, AT_A_LOOK)
            # Reported by as many as hide it, but no fewer found it useful, both as `hide` counts them. What the owner has seen he need not see again.
            useful = [] if before else [r[0] for r in self.all("SELECT id FROM things WHERE state='lit' AND NOT kept AND id IN (SELECT thing FROM voices WHERE what='report' GROUP BY thing HAVING count(DISTINCT net)>=?) ORDER BY changed DESC", self.n['hide_reports']) if self.n['hide_reports'] <= self.nets_of(r[0], 'report') <= self.nets_of(r[0], 'up', 'led')][:AT_A_LOOK]
            useful = [self.one(f'SELECT {LIGHT}, p.name FROM things t LEFT JOIN players p ON p.id=t.owner WHERE t.id=?', id) for id in useful]
            return {'hidden': [self.shown(t) for t in hidden], 'useful': [self.shown(t) for t in useful], 'all': [self.shown(t) for t in lit], 'more': lit[-1]['changed'] if len(lit) == AT_A_LOOK else None}

    def shown(self, t):
        o = {k: t[k] for k in ('id', 'what', 'game', 'state', 'chart', 'x', 'y', 'kind', 'words', 'photo', 'number', 'up', 'down', 'led', 'place') if t[k]} | {'by': t['name'] or '', 'player': t['owner'], 'at': t['changed'], 'mark': self.mark(t), 'reports': self.voices(t['id'], 'report')}
        if t['what'] == 'say' and t['of'] and (of := self.one('SELECT words FROM things WHERE id=?', t['of'])): o['of'] = of[0]
        if t['glance']: o |= (g := json.loads(t['glance'])) | {'pictures': [f"{t['id']}/{n}" for n in g['pictures']]}
        return o

    def body(self, map):
        with self.lock: t = self.one("SELECT body FROM things WHERE id=? AND what='map' AND body IS NOT NULL", map)
        if not t: raise No(404, 'id')
        return t[0]
    def all_of(self, map):
        """For the owner: all that is written and to be seen in one map."""
        m = json.loads(self.body(map))
        return {'said': written(m), 'pictures': [f'{map}/{n}' for n in sorted(m.get('pictures') or {})]}

    # ---- who does harm

    def person(self, id):
        """One player in the last 30 days: how much he has sent, how much of it was reported and taken away."""
        p, n = self.one('SELECT * FROM players WHERE id=?', id), self.one('SELECT count(*), coalesce(sum(reported>0),0), coalesce(sum(away),0) FROM sent WHERE player=?', id)
        return {'player': id, 'by': p['name'] if p else '', 'sent': n[0], 'reported': n[1], 'away': n[2], 'shut': p['shut'] if p else 0}

    def nets(self, id): return [r[0] for r in self.all("SELECT DISTINCT net FROM sent WHERE player=? AND net<>''", id)]
    def harm(self):
        """Networks from which somebody came whom the owner has shut out, each with who that was."""
        out = collections.defaultdict(set)
        for r in self.all("SELECT DISTINCT s.net, s.player FROM players p JOIN sent s ON s.player=p.id WHERE p.shut=1 AND s.net<>''"): out[r['net']].add(r['player'])
        return out

    def cards(self, ids):
        """The same of each of these, and whether his networks may be shut out, since harm came from there by another number too (`again`), or are, until when."""
        harm, shut = self.harm(), dict(map(tuple, self.all('SELECT net, until FROM nets WHERE until>?', self.now())))
        def one(id): nets = self.nets(id); return self.person(id) | {'again': any(harm[n] - {id} for n in nets), 'until': max((shut[n] for n in nets if n in shut), default=None)}
        return [one(id) for id in ids]

    def people(self, which, before=(1 << 62, '')):
        """For the owner, as many as one looks through at once, who came last first. `waits`: whose things wait for him. `shut`: whom he has shut out, and of each network
        that is shut out one, or nobody could open it again. `bad`: of whom something was hidden by reports or taken away. `before`: where the last look ended."""
        with self.lock:
            # Of a network the one who is shut out, if he is still there, and never one who stands under `waits`.
            of = [self.one('SELECT s.player, coalesce(p.shut,0) AS shut FROM sent s LEFT JOIN players p ON p.id=s.player WHERE s.net=? ORDER BY coalesce(p.shut,0)=1 DESC, coalesce(p.shut,0), s.at DESC, s.player LIMIT 1', r[0]) for r in self.all('SELECT net FROM nets WHERE until>?', self.now())] if which != 'waits' else []
            of = [r['player'] for r in of if r and r['shut'] != 2]; these = f"({','.join('?' * len(of))})"
            last = 'SELECT id, coalesce((SELECT max(at) FROM sent WHERE player=players.id),0) AS at FROM players WHERE shut='
            q = {'waits': last + '2', 'shut': f'{last}1 UNION SELECT player, max(at) FROM sent WHERE player IN {these} GROUP BY player',
                 'bad': f'SELECT player AS id, max(at) AS at FROM sent WHERE (reported=2 OR away) AND player NOT IN (SELECT id FROM players WHERE shut) AND player NOT IN {these} GROUP BY player'}[which]
            l = self.all(f'SELECT id, at FROM ({q}) WHERE at<? OR at=? AND id>? ORDER BY at DESC, id LIMIT ?', *of, before[0], *before, AT_A_LOOK)
            return {'people': self.cards([r['id'] for r in l]), 'more': f"{l[-1]['at']}-{l[-1]['id']}" if len(l) == AT_A_LOOK else None}

    def reporters(self, id):
        """For the owner: who reported this (`report`) or called it useless (`down`), for harm is done by that too."""
        with self.lock:
            l = self.all("SELECT player, max(what='report') AS report, max(what='down') AS down FROM voices WHERE thing=? AND what IN ('report','down') GROUP BY player ORDER BY report DESC, player LIMIT ?", id, AT_A_LOOK)
            return {'people': [p | {k: 1 for k in ('report', 'down') if r[k]} for p, r in zip(self.cards([r['player'] for r in l]), l)]}

    def one_person(self, id):
        """With the other numbers from his networks, and what is there of him."""
        with self.lock:
            others = self.all("SELECT player FROM sent WHERE player<>? AND net<>'' AND net IN (SELECT net FROM sent WHERE player=?) GROUP BY player ORDER BY max(reported) DESC, max(at) DESC, player LIMIT ?", id, id, AT_A_LOOK)
            return self.cards([id])[0] | {'others': [self.person(r[0]) for r in others], 'all': [self.shown(t) for t in self.all(f"SELECT {LIGHT}, p.name FROM things t LEFT JOIN players p ON p.id=t.owner WHERE t.owner=? AND t.state<>'gone' ORDER BY t.changed DESC, t.id LIMIT ?", id, AT_A_LOOK)]}

    def let(self, id, shut):
        """The owner shuts a number out, or lets it in; then all is seen again that waited, and that was hidden by reports."""
        with self.whole():
            p = self.one('SELECT shut FROM players WHERE id=?', id)
            if not p and not self.one('SELECT 1 FROM sent WHERE player=?', id): raise No(404, 'id')
            # Also one who has deleted all of his: only so is his network known when he comes back.
            self.db.execute('INSERT INTO players(id, since, shut) VALUES(?,?,?) ON CONFLICT DO UPDATE SET shut=excluded.shut', (id, self.now(), int(shut)))
            self.heard('?', id)
            if shut: return
            for r in self.all("SELECT id FROM things WHERE owner=? AND (state='waits' OR state='hidden' AND ?)", id, bool(p) and p[0] == 2): self.stay(r[0])
            self.db.execute('UPDATE sent SET reported=0 WHERE player=? AND reported=2', (id,))
            self.touch(id)

    def let_net(self, id, shut):
        """Shuts out for some days the networks from which harm came again, or opens them. One number alone shuts out no network, for many others live in it."""
        with self.whole():
            if not shut: self.db.execute('DELETE FROM nets WHERE net IN (SELECT net FROM sent WHERE player=?)', (id,)); return
            harm = self.harm()
            if not (nets := [n for n in self.nets(id) if harm[n] - {id}]): raise No(409, 'first')
            self.db.executemany('INSERT OR REPLACE INTO nets VALUES(?,?)', [(n, self.now() + self.n['net_shut_days'] * DAY) for n in nets])

    def stay(self, id):
        """Seen again. What it was hidden for is answered, and nothing that others say hides it as long as it stands as it does now."""
        self.db.execute("DELETE FROM voices WHERE thing=? AND what IN ('report','down')", (id,))
        self.db.execute('UPDATE sent SET reported=0 WHERE id=?', (id,))
        self.set(id, down=0, state='lit', kept=1)

    def rest(self):
        """What holds for all by the word of a few, and who they are; and what came into the last edition."""
        with self.lock:
            changed = [{'game': g, 'place': place, 'what': what, 'to': v, 'who': who[:AT_A_LOOK]} for g in self.n['games'] for place, what, v, _, who in self.agreed(g)]
            new = [self.shown(t) for g in self.n['games'] if (e := self.told('edition ' + g, None)) for t in self.all(f"SELECT {LIGHT}, p.name FROM things t LEFT JOIN players p ON p.id=t.owner WHERE t.game=? AND t.edition=? AND NOT t.barred AND t.state='lit' ORDER BY t.id", g, e['day'])]
            return {'changed': changed, 'people': {p['player']: p for p in self.cards(sorted({id for c in changed for id in c['who']}))}, 'edition': new}

    def mark(self, t): return sha(dump([t[k] for k in ('state', 'kind', 'words', 'photo', 'sum')]))[:16]

    def switch(self, game, on):
        with self.whole():
            if game not in self.n['games']: raise No(404, 'game')
            self.tell('off', sorted((set(self.told('off', [])) - {game}) | (set() if on else {game})))
            self.dirty.add(game)

    def decide(self, id, do, mark=None):
        """What the owner says to one thing. `go`: away with it. `stay`: seen again. `all`: away with all of this player, and he puts down nothing more.
        `barred`: in no edition. `back`: his last word on it is taken back. `mark`: of what he saw, for it may be another by now."""
        with self.whole():
            if do == 'back':
                if not (old := self.undo.pop(id, None)): raise No(404, 'id')
                for table, row in old:
                    # Of one older than 30 days there was nothing but this; of the others what there was comes after.
                    if table == 'things': self.db.execute('DELETE FROM sent WHERE id=? AND away', (row['id'],))
                    # What he has taken back himself meanwhile stays gone.
                    if table in ('things', 'players') and not self.one(f'SELECT 1 FROM {table} WHERE id=?', row['id']): continue
                    if table == 'things':
                        if row['what'] == 'change' and row['x'] is None: self.remove(row['id'], row['game']); continue
                        self.set(row['id'], **{k: v for k, v in row.items() if k != 'id'}); self.counted(row['id']); self.dirty.add(row['game']); continue
                    self.db.execute(f"INSERT OR REPLACE INTO {table}({','.join(row)}) VALUES({','.join('?' * len(row))})", list(row.values()))
                    if table == 'players': self.heard('?', row['id'])
                return
            t, now = self.thing(id), self.now()
            if not t: raise No(404, 'id')
            if mark != self.mark(t): raise No(409, 'other')
            these = self.all(f"SELECT {','.join(STATE)} FROM things WHERE owner=? AND state<>'gone'", t['owner']) if do == 'all' else [t]
            # Voices first: by them the thing is counted when it comes back.
            undo = [('voices', dict(v)) for v in self.all("SELECT * FROM voices WHERE thing=? AND what IN ('report','down')", id) if do == 'stay']
            # What he has put down stays in the database for an hour; here is only how it stood.
            undo += [('things', {k: r[k] for k in STATE}) for r in these] + [('sent', dict(s)) for r in these for s in self.all('SELECT * FROM sent WHERE id=?', r['id'])]
            if do == 'all':
                undo += [('players', dict(p)) for p in self.all('SELECT * FROM players WHERE id=?', t['owner'])]
                self.db.execute("UPDATE players SET shut=1, name='' WHERE id=?", (t['owner'],))
                self.heard('?', t['owner']); self.unkeep(t['owner'])
            for r in these:
                if do in ('go', 'all'): self.set(r['id'], state='gone', changed=now); self.noted(r, 'away', 1)
                elif do == 'barred': self.set(r['id'], barred=1)
                elif do == 'stay': self.stay(r['id'])
                else: raise No(400, 'do')
                self.dirty.add(r['game'])
            self.undo[id] = undo

    def as_before(self, game, place, what):
        """A change that a few have agreed on, and the owner has not. Theirs lie there as gone, and so long they and their networks have no word on it. Who said something else still has."""
        with self.whole():
            near = next((near for p, w, _, near, _ in self.agreed(game) if (p, w) == (place, what)), None)
            if near is None: raise No(409, 'other')
            for r in self.all("SELECT id, owner, body FROM things WHERE what='change' AND game=? AND place=? AND kind=? AND state<>'gone' AND body IS NOT NULL", game, place, what):
                if self.alike(what, json.loads(r['body']), near): self.set(r['id'], state='gone', changed=self.now()); self.noted(r, 'away', 1)
            self.dirty.add(game)

    def picture(self, name, of=None):
        """For the owner: that of a mark, or one that lies on the ground of the map `of`."""
        try:
            if of is None: return pathlib.Path(self.photo_file(name)).read_bytes()
        except FileNotFoundError: raise No(404, 'picture')
        # Only its own letters are read: a sign of quotation in what somebody wrote has another before it, so nothing else looks like this.
        b, name = self.body(of), f'"{name}":"'.encode()
        if (i := b.find(name) + len(name)) < len(name): raise No(404, 'picture')
        return base64.b64decode(b[i:b.index(b'"', i)])


class Whole:
    """The lock, and one transaction in it."""
    def __init__(self, c): self.c = c
    def __enter__(self):
        self.c.lock.acquire()
        self.outer = self.c.db.in_transaction
        if not self.outer: self.c.db.execute('BEGIN IMMEDIATE')
    def __exit__(self, wrong, *_):
        try:
            if not self.outer: self.c.db.execute('ROLLBACK' if wrong else 'COMMIT')
        finally: self.c.lock.release()


# ---------------------------------------------------------------------------------------- over the network

class Ask(http.server.BaseHTTPRequestHandler):
    timeout = 30
    protocol_version = 'HTTP/1.1'
    server_version, sys_version = 'x', ''

    def log_message(self, *_): pass
    def say(self, status, body=b'{}', kind='application/json', more=()):
        self.send_response(status)
        for k, v in (('Content-Type', kind), ('Content-Length', str(len(body))), ('Cache-Control', 'no-store'), ('X-Content-Type-Options', 'nosniff'), ('Connection', 'close'), *more): self.send_header(k, v)
        self.end_headers()
        if self.command != 'HEAD': self.wfile.write(body)
        self.close_connection = True

    def length(self):
        size = self.headers.get('Content-Length', '')
        self.left = int(size) if re.fullmatch(r'[0-9]{1,12}', size) else 0
        return self.left

    def read(self, most):
        b = self.rfile.read1(min(self.left, most))
        self.left -= len(b)
        return b

    def body(self, most):
        if not self.left: raise No(411, 'length')
        if self.left > most: raise No(413, 'large')
        b, until = bytearray(), time.monotonic() + 60
        while self.left:
            # One that drips would hold a place for ever.
            if not (part := self.read(65536)) or time.monotonic() > until: raise No(400, 'short')
            b += part
        if b.count(b',') + b.count(b'[') + b.count(b'{') > VALUES: raise No(413, 'large')
        def none(_): raise ValueError
        try: v = json.loads(bytes(b), parse_constant=none)
        except (ValueError, RecursionError): raise No(400, 'json')
        if not isinstance(v, dict): raise No(400, 'json')
        return v

    def swallow(self):
        """Who is still sending would not hear the answer."""
        until, self.left = time.monotonic() + 5, min(self.left, self.server.most)
        try:
            self.connection.settimeout(3)
            while self.left and time.monotonic() < until and self.read(65536): pass
        except OSError: pass

    def do_GET(self): self.say(404)
    def who(self):
        """The hashes of the forwarder, which makes the same ones (forward.js); or the address itself, from an nginx that has it of Cloudflare, and then it is hashed here and forgotten.
        Each entrance has its own, or what carries a player's number would be joined with the ways that carry none."""
        s, h = self.server, self.headers
        if not hmac.compare_digest(h.get('X-Key', '').encode('utf-8', 'replace'), s.key): return None
        if (a := h.get('X-From')) is None: return h.get('X-Who', ''), h.get('X-Net', '')
        if not network(a, 32, 64): return '', ''
        day = str(s.commons.now() // DAY)
        return tuple(hmac.new(s.key, f'{self.path} {k} {t}'.encode(), hashlib.sha256).hexdigest()[:32] for k, t in ((day, network(a, 32, 64)), ('net', network(a, 24, 48))))

    def do_POST(self):
        s, long, walks, lost, log = self.server, self.length(), self.path == '/walk', self.path == '/lost', self.path == '/log'
        if (who := self.who()) is None or self.path not in ('/write', '/walk', '/lost', '/log'): self.swallow(); return self.say(404)
        if not all(re.fullmatch(r'[0-9a-f]{32}', w) for w in who): self.swallow(); return self.say(400)
        at, places = ('walks_', s.walks) if walks else ('samples_', s.lost) if lost else ('logs_', s.logs) if log else ('', s.places)
        large = False
        # Whoever has sent too much is told so before a place is taken.
        try:
            s.commons.come(*who, 1, at)
            # Whoever only takes something back sends little.
            if lost and long > 32 << 10 and s.commons.lost_full() or log and s.commons.logs_full(): raise No(507, 'room')
        except No as e: self.swallow(); return self.say(e.status, dump({'why': e.why}))
        if not places.acquire(timeout=1): self.swallow(); return self.say(503)
        try:
            # Of large ones there is one at a time.
            if long > SMALL and not walks and not lost and not log and not (large := s.large.acquire(timeout=10)): raise No(503, 'busy')
            v = self.body(WALKS if walks else SAMPLE if lost else LOG if log else s.most if large else SMALL)
            more = len(v[k]) - 1 if isinstance(v.get(k := 'walks' if walks else 'do'), list) else 0
            if more > 0: s.commons.come(*who, more, at)
            r = dump((s.commons.walked if walks else s.commons.lost if lost else s.commons.logged if log else s.commons.orders)(*who, v))
        except No as e: status, r = e.status, dump({'why': e.why})
        except (ValueError, KeyError, sqlite3.Error) as e:
            print(f'{type(e).__name__}: {e}', file=sys.stderr)
            status, r = 500, b'{}'
        except OSError: return
        else: status = 200
        finally:
            if large: s.large.release()
            places.release()
        if status != 200: self.swallow()
        self.say(status, r)


CSP = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; form-action 'none'; base-uri 'none'; frame-ancestors 'none'"

PAGE = {'/look/': ('look.html', 'text/html'), '/look/look.js': ('look.js', 'text/javascript'), '/look/look.css': ('look.css', 'text/css'), '/look/signs.js': ('signs.js', 'text/javascript')}

class Look(Ask):
    """The owner's page. Nobody else has anything to do here."""
    def do_GET(self):
        path = self.path.split('?')[0]
        if path == '/look': return self.say(302, more=[('Location', '/look/')])
        if path in PAGE:
            name, kind = PAGE[path]
            return self.say(200, self.server.signs if name == 'signs.js' else HERE.joinpath(name).read_bytes(), kind + '; charset=utf-8', [('Content-Security-Policy', CSP), ('Referrer-Policy', 'no-referrer')])
        if not self.known(): return self.say(401)
        try:
            if m := re.fullmatch(r'/look/all(?:/([0-9]{1,12}))?', path): return self.say(200, dump(self.server.commons.all_there(int(m[1]) if m[1] else None) | {'games': self.server.commons.n['games'], 'off': self.server.commons.told('off', [])}))
            if path == '/look/people': return self.say(200, dump({k: self.server.commons.people(k) for k in ('waits', 'shut', 'bad')}))
            if m := re.fullmatch(r'/look/people/(waits|shut|bad)/([0-9]{1,12})-([0-9a-f]{32})', path): return self.say(200, dump(self.server.commons.people(m[1], (int(m[2]), m[3]))))
            if m := re.fullmatch(r'/look/people/([0-9a-f]{32})', path): return self.say(200, dump(self.server.commons.one_person(m[1])))
            if m := re.fullmatch(r'/look/reports/([0-9a-f]{16,32})', path): return self.say(200, dump(self.server.commons.reporters(m[1])))
            if path == '/look/rest': return self.say(200, dump(self.server.commons.rest()))
            if m := re.fullmatch(r'/look/map/([0-9a-f]{16,32})', path): return self.say(200, dump(self.server.commons.all_of(m[1])))
            if path == '/look/lost': return self.say(200, dump(self.server.commons.lost_look()))
            if m := re.fullmatch(r'/look/lost/([0-9a-f]{16,32})/([0-7])\.jpg', path): return self.say(200, self.server.commons.lost_picture(m[1], int(m[2])), 'image/jpeg')
            if m := re.fullmatch(r'/look/picture/([0-9a-f]{32}\.jpg)', path): return self.say(200, self.server.commons.picture(m[1]), 'image/jpeg')
            if m := re.fullmatch(r'/look/picture/([0-9a-f]{16,32})/([0-9a-zA-Z]{1,39}\.(webp|jpg))', path): return self.say(200, self.server.commons.picture(m[2], m[1]), 'image/webp' if m[3] == 'webp' else 'image/jpeg')
        except No as e: return self.say(e.status)
        self.say(404)

    def cookie(self, name):
        try: c = http.cookies.SimpleCookie(self.headers.get('Cookie', '')).get(name)
        except http.cookies.CookieError: return ''
        return c.value if c else ''
    def known(self): return self.server.sessions.get(sha(self.cookie('look')), 0) > time.time()
    def device(self):
        """Stays on a PC on which the password was right once, and opens nothing. But from there one may try it also while others do so without end, or they would keep the owner
        out just when he is needed. Another password makes another one, and without a password there is none."""
        try: b = pathlib.Path(self.server.password).read_bytes()
        except FileNotFoundError: return ''
        return hmac.new(self.server.key, b'look|' + b, hashlib.sha256).hexdigest()

    def do_POST(self):
        s = self.server
        self.length()
        try:
            # A page of somebody else cannot set this.
            if self.headers.get('X-Look') != '1': raise No(403, 'look')
            v = self.body(4096)
            if self.path == '/look/in':
                now, device = time.time(), self.device()
                his = bool(device) and hmac.compare_digest(self.cookie('device').encode('utf-8', 'replace'), device.encode())
                # Whoever has an IPv6 address has all of its net.
                who = 'his' if his else network(self.headers.get('X-Real-IP', ''), 32, 64)
                with s.door:
                    s.tries = [t for t in s.tries if t[0] > now - HOUR]
                    if sum(t[1] == who for t in s.tries) >= 8 or not his and len(s.tries) >= 200: raise No(429, 'often')
                    s.tries.append((now, who))
                    if not right(s.password, v.get('password')): raise No(401, 'password')
                    s.tries = [t for t in s.tries if t[1] != who]
                    new = secrets.token_urlsafe(32)
                    s.sessions = {k: t for k, t in s.sessions.items() if t > now} | {sha(new): now + 30 * DAY}
                secure = '' if s.plain else '; Secure'
                return self.say(200, more=[('Set-Cookie', f'{k}={v}; Path=/look/; Max-Age={days * DAY}; HttpOnly; SameSite=Strict{secure}') for k, v, days in (('look', new, 30), ('device', device, 365))])
            if not self.known(): raise No(401, 'in')
            if self.path == '/look/do' and isinstance(v.get('id'), str):
                s.commons.decide(v['id'], v.get('do'), v.get('mark'))
                return self.say(200)
            if self.path == '/look/do' and isinstance(v.get('player'), str) and (what := next((k for k in ('shut', 'net') if v.get(k) in (True, False)), None)):
                (s.commons.let if what == 'shut' else s.commons.let_net)(v['player'], v[what] is True)
                return self.say(200)
            if self.path == '/look/do' and all(isinstance(v.get(k), str) for k in ('game', 'place', 'what')):
                s.commons.as_before(v['game'], v['place'], v['what'])
                return self.say(200)
            if self.path == '/look/do' and isinstance(v.get('lost'), str):
                with s.commons.whole(): s.commons.drop_lost(tag(v['lost']))
                return self.say(200)
            if self.path == '/look/do' and isinstance(v.get('game'), str) and v.get('on') in (True, False):
                s.commons.switch(v['game'], v['on'])
                return self.say(200)
            raise No(404, 'path')
        except No as e: self.say(e.status, dump({'why': e.why}))
        except OSError: pass


def scramble(password, salt): return hashlib.scrypt(password.encode(), salt=salt, n=1 << 14, r=8, p=1, dklen=32)
def right(file, password):
    if not isinstance(password, str) or not 0 < len(password) < 200: return False
    try: salt, want = (bytes.fromhex(t) for t in pathlib.Path(file).read_text().split())
    except (OSError, ValueError): return False
    return hmac.compare_digest(scramble(password, salt), want)


class Server(http.server.ThreadingHTTPServer):
    daemon_threads = True
    request_queue_size = 64
    allow_reuse_address = os.name != 'nt'

    def handle_error(self, *_): pass


def servers(commons, key, password, signs, port, look, plain=False):
    a, b = Server(('127.0.0.1', port), Ask), Server(('127.0.0.1', look), Look)
    a.commons = b.commons = commons
    a.most = b.most = (commons.n['map_kb'] << 10) + SMALL
    b.key = key
    a.key, a.places, a.walks, a.large, a.lost, a.logs = key, threading.BoundedSemaphore(AT_ONCE), threading.BoundedSemaphore(AT_ONCE // 2), threading.BoundedSemaphore(1), threading.BoundedSemaphore(2), threading.BoundedSemaphore(2)
    b.password, b.signs, b.plain, b.tries, b.sessions, b.door = password, signs, plain, [], {}, threading.Lock()
    return a, b

def serve(folder, public, numbers, page, secret, port='17872', look='17873'):
    os.umask(0o077)
    at = pathlib.Path(secret)
    key = at.joinpath('key').read_bytes().strip()
    if len(key) < 32: sys.exit('the key is too short')
    text = pathlib.Path(page).read_text('utf-8')
    commons = Commons(folder, public, json.loads(pathlib.Path(numbers).read_bytes()), signs(text), key=key, pem=str(at / 'seal.pem'))
    if os.name != 'nt': os.chmod(public, 0o755)
    a, b = servers(commons, key, at / 'password', text.encode(), int(port), int(look), plain=bool(os.environ.get('COMMONS_PLAIN')))
    def work():
        while True:
            began = time.process_time()
            try: commons.sweep(); commons.build()
            except Exception as e: print(f'{type(e).__name__}: {e}', file=sys.stderr, flush=True)
            # A tenth of one core at the most: the machine is not ours alone, and a full map takes seconds.
            time.sleep(max(commons.n['build_every'], 9 * (time.process_time() - began)))
    for w in (work, b.serve_forever): threading.Thread(target=w, daemon=True).start()
    a.serve_forever()

def set_password(file):
    import getpass
    one = getpass.getpass('Password for the page: ')
    if len(one) < 10: sys.exit('at least 10 letters')
    if one != getpass.getpass('Once more: '): sys.exit('not the same')
    salt = secrets.token_bytes(16)
    put(file, f'{salt.hex()} {scramble(one, salt).hex()}\n'.encode(), 0o640)

def make_seal(file):
    if os.path.exists(file): sys.exit('there is one already')
    b = subprocess.run(['openssl', 'genpkey', '-algorithm', 'EC', '-pkeyopt', 'ec_paramgen_curve:P-256'], capture_output=True, check=True).stdout
    put(file, b)
    print(public_of(file))

def public_of(pem): return subprocess.run(['openssl', 'pkey', '-in', str(pem), '-pubout', '-outform', 'DER'], capture_output=True, check=True).stdout[-64:].hex()


if __name__ == '__main__':
    if sys.argv[1:2] == ['serve']: serve(*sys.argv[2:])
    elif sys.argv[1:2] == ['password'] and len(sys.argv) == 3: set_password(sys.argv[2])
    elif sys.argv[1:2] == ['seal'] and len(sys.argv) == 3: make_seal(sys.argv[2])
    else: sys.exit(__doc__)

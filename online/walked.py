"""Ways to a place, out of what players walked: which one somebody is led along next, and how often.

Every walk that reached its place is kept whole and never joined with another: joining puts the top of a cliff and its foot together, or
the two sides of a wall. A walk serves only the place its walker went to. Changing from one walk to another is a guess with numbers of
its own (`a+b`: along a, then b; `a-b`: back along a, then b). What counts is only what became of somebody who was led: `took`, or
`later`, the key 稍后再去. The plain arrow is one of the ways, and what it does is the measure for all others.

Everything here is reckoned from the observations anew each time; nothing remembers anything."""
import bisect, collections, math, random

STRAIGHT = 'straight'
REACH = 150                 # metres before the place: only this much of a way is shown to others
ONE_WAY = {'fall', 'jump', 'glide', 'hook', 'teleport'}
STILL = .3                  # metres a second; slower than this he stands


def far(a, b): return math.hypot(a[1] - b[1], a[2] - b[2])
def length(l): return sum(far(a, b) for a, b in zip(l, l[1:]))

def thin(l, bend):
    """Without the spots that lie within `bend` of the line through the others. What changes floor or what he is doing stays."""
    keep, todo = {0, len(l) - 1}, []
    marks = [0] + [i for i in range(1, len(l)) if l[i][4:] != l[i - 1][4:]] + [len(l) - 1]
    keep.update(marks)
    todo = list(zip(marks, marks[1:]))
    while todo:
        i, j = todo.pop()
        if j - i < 2: continue
        a, b = l[i], l[j]
        dx, dy = b[1] - a[1], b[2] - a[2]
        d2, worst, at = dx * dx + dy * dy, -1, 0
        for k in range(i + 1, j):
            p = l[k]
            u = min(1, max(0, ((p[1] - a[1]) * dx + (p[2] - a[2]) * dy) / d2)) if d2 else 0
            w = math.hypot(p[1] - a[1] - u * dx, p[2] - a[2] - u * dy)
            if p[3] is not None and a[3] is not None and b[3] is not None: w = max(w, abs(p[3] - a[3] - u * (b[3] - a[3])) / 2)
            if w > worst: worst, at = w, k
        if worst > bend: keep.add(at); todo += [(i, at), (at, j)]
    return [l[i] for i in sorted(keep)]

def last(l):
    """The last piece of a walk: from where he came within reach of the place for the last time."""
    i = len(l) - 1
    while i and far(l[i - 1], l[-1]) <= REACH: i -= 1
    return l[i:]

def slow(l):
    """Seconds he was moving for each metre that the arrow would have been long."""
    s = sum((b[0] - a[0]) / 10 for a, b in zip(l, l[1:]) if far(a, b) > STILL * (b[0] - a[0]) / 10)
    return s / max(20, far(l[0], l[-1]))

def bent(l, n):
    """Whether the arrow would deceive here: another floor, a place where nobody knows where he is, or much of a detour."""
    if l[0][4] != l[-1][4]: return True
    if any(b[0] - a[0] > 50 and far(a, b) > n['lost'] for a, b in zip(l, l[1:])): return True
    return length(l) >= max(n['detour'] * far(l[0], l[-1]), far(l[0], l[-1]) + 15)

def fast(l, speed):
    """Whether somebody went faster than anybody can while doing that. A step may be read late, so what counts is a piece of two seconds."""
    j, run = 0, 0.0
    steps = [far(a, b) for a, b in zip(l, l[1:])]
    for i in range(len(steps)):
        run += steps[i]
        while l[i + 1][0] - l[j + 1][0] >= 20 and j < i: run -= steps[j]; j += 1
        most = max(speed.get(p[5], speed['']) for p in l[j:i + 2])
        if run > most * max(2, (l[i + 1][0] - l[j][0]) / 10): return True
    return False

def even(l, step):
    """The same line with a spot every `step` metres."""
    out = [l[0]]
    for a, b in zip(l, l[1:]):
        k = int(far(a, b) // step)
        for i in range(1, k + 1):
            u = i / (k + 1)
            out.append([0, a[1] + u * (b[1] - a[1]), a[2] + u * (b[2] - a[2]), None, a[4]])
        out.append(b)
    return out

def along(walk, line, near):
    """Whether he kept to this line: from where he came upon it to its end, and in its order."""
    a, b = even(walk, near), even(line, near / 2)
    grid = collections.defaultdict(list)
    for i, p in enumerate(b): grid[int(p[1] // near), int(p[2] // near)].append(i)
    met, first, at = 0, None, 0
    seen = set()
    for i, p in enumerate(a):
        x, y = int(p[1] // near), int(p[2] // near)
        here = [k for u in (-1, 0, 1) for v in (-1, 0, 1) for k in grid.get((x + u, y + v), ()) if far(p, b[k]) <= near and p[4] == b[k][4]]
        if not here: continue
        if first is None: first = (i, min(here))
        # A line that crosses itself has two spots here: the next one after where he was.
        ahead = [k for k in here if k >= at - 4]
        if not ahead: continue
        at = max(at, min(ahead))
        met += 1
        seen.update(ahead)
    if first is None: return False
    i, k = first
    rest = len(b) - k
    return met >= .8 * (len(a) - i) and len(seen) >= .7 * rest and rest * near / 2 >= .3 * length(line)


# ---------------------------------------------------------------------------------------- from one way to another

class Ground:
    """The walks on one chart, so that one finds which come close to which."""
    def __init__(self, trails, near):
        self.trails, self.near, self.cells = trails, near, collections.defaultdict(list)
        for id, t in trails.items():
            for i, p in enumerate(t['line']): self.cells[int(p[1] // near), int(p[2] // near)].append((id, i))

    def joined(self, id, most):
        """Guesses for a way that begins on another walk and changes to this one. The shortest first."""
        b, out = self.trails[id]['line'], {}
        for j, p in enumerate(b):
            x, y = int(p[1] // self.near), int(p[2] // self.near)
            for u in (-1, 0, 1):
                for v in (-1, 0, 1):
                    for o, i in self.cells.get((x + u, y + v), ()):
                        t = self.trails[o]
                        if o == id or t['place'] == self.trails[id]['place']: continue
                        a = t['line']
                        q = a[i]
                        if q[4] != p[4] or far(p, q) > self.near or None not in (p[3], q[3]) and abs(p[3] - q[3]) > 2: continue
                        for way, l in (('+', a[:i + 1]), ('-', a[:i - 1 if i else None:-1])):
                            if len(l) < 2 or way == '-' and any(s[5] in ONE_WAY for s in l): continue
                            # Whoever stands where it begins could as well go to the way itself.
                            if min(far(l[0], s) for s in b[::4]) < 30: continue
                            line = l + b[j:]
                            m = length(line)
                            if m < 3 * REACH and m < out.get(o + way + id, (math.inf,))[0]: out[o + way + id] = (m, line)
        return [(k, v[1]) for k, v in sorted(out.items(), key=lambda o: (o[1][0], o[0]))[:most]]


# ---------------------------------------------------------------------------------------- which one

def bound(slow, usual): return min(4 * usual[1], max(usual[1] / 2, slow))

def tally(seen, n, usual):
    """What became of those who were led, for each way: one voice for each person, no more than a few from one network. A time that is
    told counts within bounds only, or a few made up would outweigh all who did not get there."""
    voices = {}
    for o in seen: voices[o['arm'], o['voice']] = o
    nets, out = collections.Counter(), collections.defaultdict(lambda: [0.0, 0.0, 0.0, 0.0])
    for (arm, _), o in voices.items():
        if not arm: continue
        nets[arm, o['net']] += 1
        if nets[arm, o['net']] > n['net_each']: continue
        t = out[arm]
        w = o.get('weight', 1)
        if o['what'] == 'took':
            t[0] += w
            t[2] += w * math.log(bound(o['slow'], usual)); t[3] += w
        else: t[1] += w
    return out

def choose(tallies, arms, usual, n, seed):
    """How often each way is taken, the plain arrow the rest. `arms`: how slow each first walker was, or none for a guess. `usual`: of the
    plain arrow in this game, how often it gets there and how slow. Thompson's rule: a way is taken as often as it is likely the best one.
    One that is not yet surely as good as the arrow is only tried, and by few."""
    r, draws = random.Random(seed), n['draws']
    def values(t, p, weight, pace):
        a, b, s, k = t
        mean = (math.log(pace) + s) / (1 + k)
        return [r.betavariate(p * weight + a, (1 - p) * weight + b) / math.exp(r.gauss(mean, .4 / math.sqrt(1 + k))) for _ in range(draws)]
    none = (0, 0, 0, 0)
    plain = values(tallies.get(STRAIGHT, none), usual[0], 3, usual[1])
    all = {k: values(tallies.get(k, none), .6, 2, bound(pace or usual[1], usual)) for k, pace in arms.items()}
    sure = {k for k, v in all.items() if sum(a >= (1 - n['worse']) * b for a, b in zip(v, plain)) >= .9 * draws}
    best = collections.Counter()
    for i in range(draws):
        k = max(all, key=lambda k: all[k][i], default=None)
        best[k if k is not None and all[k][i] > plain[i] else STRAIGHT] += 1
    likely = lambda k: best[k] / draws
    tried = sorted((k for k in all if k not in sure and likely(k) >= n['hopeless']), key=lambda k: (-likely(k), k))[:n['tries']]
    share = {k: likely(k) for k in sure if likely(k) >= .02}
    few = sum(likely(k) for k in tried)
    for k in tried: share[k] = likely(k) * min(1, n['try'] / few)
    # In which order for who has said 稍后再去 to the one he was led along: he has nothing to lose with another.
    return {k: round(v, 3) for k, v in sorted(share.items(), key=lambda o: (-likely(o[0]), o[0]))}

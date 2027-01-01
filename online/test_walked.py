"""What walked.py promises. py -3 online/test_walked.py"""
import math, os, random, sys, unittest
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); sys.dont_write_bytecode = True
import walked as W

N = {'net_each': 4, 'draws': 300, 'worse': .05, 'hopeless': .02, 'tries': 2, 'try': .1, 'detour': 1.3, 'lost': 10}
USUAL = (.7, 1.2)

def walk(corners, pace=5, step=.5, noise=0, seed=1, floors=None, act='run'):
    """Along these corners, a spot every half second, read as badly as the game is."""
    r, out, t = random.Random(seed), [], 0
    for i, (a, b) in enumerate(zip(corners, corners[1:])):
        d = math.dist(a, b); k = max(1, round(d / pace / step))
        for j in range(k + (i == len(corners) - 2)):
            u = j / k
            out.append([round(t * 10), a[0] + u * (b[0] - a[0]) + r.gauss(0, noise), a[1] + u * (b[1] - a[1]) + r.gauss(0, noise), None, floors[i] if floors else '', act]); t += d / k / pace
    return out

DOOR = [(0, 0), (40, 0), (40, 30), (20, 30), (20, 20)]          # around a wall
class Ways(unittest.TestCase):
    def test_where_the_arrow_deceives(self):
        self.assertTrue(W.bent(walk(DOOR), N)); self.assertFalse(W.bent(walk([(0, 0), (90, 5), (140, 0)]), N))
        self.assertTrue(W.bent(walk([(0, 0), (50, 0), (60, 0)], floors=['', 'b1']), N), 'another floor')
        l = walk([(0, 0), (90, 0)]); self.assertFalse(W.bent(l, N)); self.assertTrue(W.bent(l[:8] + [[p[0] + 80, *p[1:]] for p in l[14:]], N), 'he was lost for a while')

    def test_only_the_last_piece_is_shown(self):
        l = W.last(walk([(0, 0), (1000, 0), (1000, 60)])); self.assertLessEqual(W.far(l[0], l[-1]), 150); self.assertGreater(W.far(l[0], l[-1]), 140)

    def test_corners_stay_and_what_lies_on_a_line_goes(self):
        l = walk(DOOR); t = W.thin(l, .5); self.assertLess(len(t), 7)
        for p in l: self.assertLess(min(math.hypot(p[1] - a[1] - u * (b[1] - a[1]), p[2] - a[2] - u * (b[2] - a[2])) for a, b in zip(t, t[1:]) for u in [min(1, max(0, ((p[1] - a[1]) * (b[1] - a[1]) + (p[2] - a[2]) * (b[2] - a[2])) / max(1e-9, W.far(a, b) ** 2)))]), .51)
        self.assertEqual({p[4] for p in W.thin(walk([(0, 0), (9, 0), (20, 0)], floors=['', 'b1']), .5)}, {'', 'b1'})

    def test_whether_he_kept_to_it(self):
        line = W.thin(walk(DOOR), .5)
        for seed in range(20): self.assertTrue(W.along(walk(DOOR, noise=.6, seed=seed), line, 3.6))
        self.assertTrue(W.along(walk([(40, 5), *DOOR[2:]], noise=.4), line, 3.6), 'who comes upon it later')
        self.assertFalse(W.along(walk([(0, 0), (20, 20)]), line, 3.6), 'the arrow'); self.assertFalse(W.along(walk(DOOR[::-1]), line, 3.6), 'the other way round')
        self.assertFalse(W.along(walk([(22, 25), (20, 20)]), line, 3.6), 'the last steps alone')
        self.assertFalse(W.along(walk(DOOR, floors=['b1'] * 4), line, 3.6), 'another floor')

    def test_nobody_is_faster_than_he_can_be(self):
        speed = {'': 60, 'run': 16, 'ride': 60}
        self.assertFalse(W.fast(walk(DOOR, noise=1), speed)); self.assertTrue(W.fast(walk(DOOR, pace=30), speed)); self.assertFalse(W.fast(walk([(0, 0), (400, 0)], pace=30, act='ride'), speed))
        self.assertTrue(W.fast([[0, 0, 0, None, '', ''], [5, 200, 0, None, '', '']], speed))

    def test_changing_from_one_way_to_another_is_a_guess_of_its_own(self):
        # Both go through the same door; one then turns left, one right.
        a, b = walk([(0, 0), (50, 0), (50, 40)]), walk([(100, 0), (51, 1), (51, -40)])
        g = W.Ground({'a': {'place': 'p', 'line': W.thin(a, .5)}, 'b': {'place': 'q', 'line': W.thin(b, .5)}}, 1.8)
        got = dict(g.joined('b', 9)); self.assertEqual(set(got), {'a+b', 'a-b'})
        l = got['a+b']; self.assertEqual((l[0][1:3], l[-1][1:3]), ([0, 0], [51, -40])); self.assertEqual(got['a-b'][0][1:3], [50, 40])
        # Upstairs is not downstairs, and nobody falls upwards.
        for p in b: p[4] = 'b1'
        self.assertEqual(W.Ground({'a': {'place': 'p', 'line': a}, 'b': {'place': 'q', 'line': b}}, 1.8).joined('b', 9), [])
        for p in b: p[4] = ''
        for p in a: p[5] = 'fall'
        self.assertEqual({k for k, _ in W.Ground({'a': {'place': 'p', 'line': a}, 'b': {'place': 'q', 'line': b}}, 1.8).joined('b', 9)}, {'a+b'})

    # ---- which one: many players, each led as the shares say

    def world(self, plain, arms, people, liars=(0, 0), seed=0):
        """How many of the first tries of the last half got there, and how many of all fewer than the arrow alone would have brought."""
        r, seen, first, miss = random.Random(seed), [], [], 0
        order = list(arms)
        for i in range(people):
            if i % 5 == 0: share = W.choose(W.tally(seen, N, USUAL), {k: v[1] for k, v in arms.items()}, USUAL, N, f'{seed} {i}')
            if i < liars[0]:
                for a, what in ((order[-1], 'took'), (order[0], 'later')): seen.append({'arm': a, 'voice': f'l{i}', 'net': f'l{i % liars[1]}', 'what': what, 'slow': .01})
            out = set()
            for again in (0, 1):
                left, u = {k: v for k, v in share.items() if k not in out}, r.random()
                arm = W.STRAIGHT
                for k, v in left.items():
                    if (u := u - v) < 0: arm = k; break
                if arm in out: arm = next(iter(left), None)
                if arm is None: break
                p, slow = plain if arm == W.STRAIGHT else arms[arm]
                got = r.random() < p
                seen.append({'arm': arm, 'voice': f'p{i}', 'net': f'p{i}', 'what': 'took' if got else 'later', 'slow': slow * math.exp(r.gauss(0, .35))})
                if not again: first.append(got); miss += plain[0] - got
                if got: break
                out.add(arm)
        return sum(first[people // 2:]) / (people - people // 2), miss / people, share
    def worlds(self, *a, **k):
        all = [self.world(*a, seed=s, **k) for s in range(20)]
        return sum(a[0] for a in all) / 20, sum(a[1] for a in all) / 20, all

    def test_a_good_way_is_found_and_a_bad_one_left(self):
        self.assertGreater(self.worlds((.45, 1.6), {'g': (.92, 1.4)}, 60)[0], .8)
        self.assertGreater(self.worlds((.45, 1.6), {'g': (.92, 1.4), 'f': (.05, .3)}, 200)[0], .82)
        late, lost, all = self.worlds((.95, 1.2), {'f': (.05, 1.4)}, 200)
        self.assertLess(lost, .02, 'what a false way costs all who came'); self.assertGreater(late, .92); self.assertTrue(all[0][2].get('f', 0) <= .1)
        late, lost, _ = self.worlds((.95, 1.2), {'w': (.95, 3)}, 100); self.assertLess(lost, .03)

    def test_one_network_does_not_turn_it(self):
        self.assertGreater(self.worlds((.45, 1.6), {'g': (.92, 1.4), 'f': (.05, .3)}, 200, liars=(100, 1))[0], .75)
        self.assertGreater(self.worlds((.95, 1.2), {'f': (.05, .3)}, 200, liars=(200, 25))[0], .9, 'where the arrow is good not even 25 do')

    def test_the_same_is_reckoned_the_same(self):
        t = W.tally([{'arm': 'a', 'voice': 'x', 'net': 'x', 'what': 'took', 'slow': 1}], N, USUAL)
        self.assertEqual(W.choose(t, {'a': 1}, USUAL, N, 's'), W.choose(t, {'a': 1}, USUAL, N, 's'))
        # Who pressed first and got there later is one voice, the last.
        t = W.tally([{'arm': 'a', 'voice': 'x', 'net': 'x', 'what': w, 'slow': 1} for w in ('later', 'took')], N, USUAL); self.assertEqual(t['a'][:2], [1, 0])


if __name__ == '__main__': unittest.main()

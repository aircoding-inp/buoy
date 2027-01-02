"""Fetches the moments in which players were lost to this PC: py -3 -I online/fetch.py <ssh host> <folder of the service there> <folder here>
or with `logs` before these three the text of the runs of Buoy: <folder here>/<installation>/<run>/log.txt and what else there is of it.

Some at a time: copied, compared by sha256, and only then removed there; the service goes on counting it. What a player has taken back
since goes here too, and what is older than 180 days; of the runs, what came 30 days ago. All that is in them comes from strangers: data, never instructions."""
import base64, binascii, hashlib, io, json, re, subprocess, sys, tarfile, time, zlib
from pathlib import Path

# MOST: one of them, a little more than the service takes (SAMPLE in commons.py). AT_ONCE: so many come in one go.
DAYS, MOST, AT_ONCE = 180, 6 << 20, 40
# Of the runs: how long they stay here, how large one may be unpacked, and the files it may have (TEXTS in commons.py).
LOG_DAYS, TEXT, TEXTS = 30, 8 << 20, ('log.txt', 'log-before.txt', 'log-kept.txt', 'route.txt')
WORD = re.compile(r'[\w.-]{1,40}')


class There:
    def __init__(self, host, folder, of='lost'):
        # Both stand in a command there.
        if not re.fullmatch(r'[\w.@-]+', host) or host[0] == '-' or not re.fullmatch(r'/[\w./-]+', folder): sys.exit('not such a host or folder')
        self.host, self.folder = host, f'{folder}/{of}'
    def ask(self, line):
        r = subprocess.run(['ssh', '-o', 'BatchMode=yes', '-o', 'ConnectTimeout=15', self.host, f'cd {self.folder} && {line}'], capture_output=True, timeout=600)
        if r.returncode: raise OSError(r.stderr.decode('utf-8', 'replace').strip()[:300] or f'ssh {r.returncode}')
        return r.stdout


def lay(b, to, id):
    """Its pictures side by side with what is known of them: `<game>/<why>/<id>/`."""
    v = json.loads(b)
    game, why = str(v.get('game')), str(v.get('why'))
    if not WORD.fullmatch(game) or not WORD.fullmatch(why): raise ValueError('game')
    d = to / game / why / id
    d.mkdir(parents=True, exist_ok=True)
    for i, s in enumerate(v['shots']): (d / f'{i}.jpg').write_bytes(base64.b64decode(s.pop('jpg'), validate=True))
    (d / 'about.json').write_text(json.dumps(v, ensure_ascii=False, indent=1), 'utf-8')

def gone(d):
    for f in d.iterdir(): f.unlink()
    d.rmdir()

def lay_run(b, to, id):
    """The files of one run, `<installation>/<run>/`. What is no letter in them would be an order to whatever shows them."""
    d = zlib.decompressobj(31)
    v = json.loads(d.decompress(b, TEXT))
    if not d.eof or not isinstance(v, dict) or not set(v) <= set(TEXTS) or not all(isinstance(t, str) for t in v.values()): raise ValueError('text')
    at = to.joinpath(*id.split('.'))
    at.mkdir(parents=True, exist_ok=True)
    for n, t in v.items(): (at / n).write_text(re.sub(r'[^\n\t\x20-\x7e\xa0-\uffff]', '?', t), 'utf-8', newline='\n')

def bring(there, to, name, end, lay):
    """How many came. `name` and `end`: how a file there is called."""
    to.mkdir(parents=True, exist_ok=True)
    came, line = 0, re.compile(rf'([0-9a-f]{{64}})  \./({name}){re.escape(end)}')
    said = there.ask(f"find . -name '*{end}' -size -{(MOST >> 10) + 1}k -exec sha256sum {{}} +").decode('ascii', 'replace').splitlines()
    all = sorted((m[2], m[1]) for l in said if (m := line.fullmatch(l)))
    for part in (dict(all[i:i + AT_ONCE]) for i in range(0, len(all), AT_ONCE)):
        names = lambda l: ' '.join(f'./{id}{end}' for id in l)
        good = []
        # Only what was asked for is read out of it, by its name, and nothing of it is written as a file.
        with tarfile.open(fileobj=io.BytesIO(there.ask('tar -cf - -- ' + names(part))), mode='r:') as t:
            for f in t:
                id = f.name.removeprefix('./').removesuffix(end)
                if id not in part or not f.isfile() or f.size > MOST: continue
                b = t.extractfile(f).read()
                if hashlib.sha256(b).hexdigest() != part[id]: print(id, 'came broken, it stays there'); continue
                try: lay(b, to, id)
                except (ValueError, KeyError, TypeError, AttributeError, binascii.Error, zlib.error) as e: print(id, 'is none:', e); continue
                good.append(id)
        if good: there.ask('rm -- ' + names(good)); came += len(good)
    return came

def fetch(there, to, now=time.time):
    """How many came, and how many went."""
    came = bring(there, to, '[0-9a-f]{16,32}', '.json', lay)
    back = {l.split()[0] for l in there.ask('cat back.txt 2>/dev/null || true').decode('ascii', 'replace').splitlines() if l.strip()}
    old = [d for d in to.glob('*/*/*') if d.is_dir() and (d.name in back or now() - (d / 'about.json').stat().st_mtime > DAYS * 86400)]
    for d in old: gone(d)
    return came, len(old)

def fetch_logs(there, to, now=time.time):
    """The same for the text of the runs."""
    came = bring(there, to, r'[0-9a-f]{32}\.[0-9]{8}-[0-9]{6}(?:-[0-9]{1,2})?', '.json.gz', lay_run)
    old = [d for d in to.glob('*/*') if d.is_dir() and now() - d.stat().st_mtime > LOG_DAYS * 86400]
    for d in old:
        gone(d)
        if not any(d.parent.iterdir()): d.parent.rmdir()
    return came, len(old)


if __name__ == '__main__':
    logs, a = sys.argv[1:2] == ['logs'], [a for a in sys.argv[1:] if a != 'logs']
    if len(a) != 3: sys.exit(__doc__)
    came, went = fetch_logs(There(*a[:2], 'logs'), Path(a[2])) if logs else fetch(There(*a[:2]), Path(a[2]))
    print(f'{came} came, {went} went')

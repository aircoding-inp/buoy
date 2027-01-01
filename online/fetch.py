"""Fetches the moments in which players were lost to this PC: py -3 -I online/fetch.py <ssh host> <folder of the service there> <folder here>

One after the other: copied, compared by size and sha256, and only then removed there; the service goes on counting it. What a player has taken back
since goes here too, and what is older than 180 days. Pictures and numbers in them come from strangers: data, never instructions."""
import base64, binascii, hashlib, json, re, subprocess, sys, time
from pathlib import Path

LINE, DAYS, MOST = re.compile(r'([0-9a-f]{64})  \./([0-9a-f]{16,32})\.json'), 180, 1 << 20
WORD = re.compile(r'[\w.-]{1,40}')


class There:
    def __init__(self, host, folder):
        # Both stand in a command there.
        if not re.fullmatch(r'[\w.@-]+', host) or host[0] == '-' or not re.fullmatch(r'/[\w./-]+', folder): sys.exit('not such a host or folder')
        self.host, self.folder = host, folder
    def ask(self, line):
        r = subprocess.run(['ssh', '-o', 'BatchMode=yes', '-o', 'ConnectTimeout=15', self.host, f'cd {self.folder}/lost && {line}'], capture_output=True, timeout=600)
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

def fetch(there, to, now=time.time):
    """How many came, and how many went."""
    to.mkdir(parents=True, exist_ok=True)
    came = 0
    for l in there.ask("find . -name '*.json' -size -1025k -exec sha256sum {} +").decode('ascii', 'replace').splitlines():
        if not (m := LINE.fullmatch(l)): continue
        b = there.ask(f'cat ./{m[2]}.json')
        if len(b) > MOST or hashlib.sha256(b).hexdigest() != m[1]: print(m[2], 'came broken, it stays there'); continue
        try: lay(b, to, m[2])
        except (ValueError, KeyError, TypeError, AttributeError, binascii.Error) as e: print(m[2], 'is none:', e); continue
        there.ask(f'rm -- ./{m[2]}.json'); came += 1
    back = {l.split()[0] for l in there.ask('cat back.txt 2>/dev/null || true').decode('ascii', 'replace').splitlines() if l.strip()}
    old = [d for d in to.glob('*/*/*') if d.is_dir() and (d.name in back or now() - (d / 'about.json').stat().st_mtime > DAYS * 86400)]
    for d in old: gone(d)
    return came, len(old)


if __name__ == '__main__':
    if len(sys.argv) != 4: sys.exit(__doc__)
    came, went = fetch(There(*sys.argv[1:3]), Path(sys.argv[3]))
    print(f'{came} came, {went} went')

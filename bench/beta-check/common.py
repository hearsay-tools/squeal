"""Isolated environment, step records and redacted output."""
import contextlib, hashlib, time, traceback
from datetime import datetime
from zoneinfo import ZoneInfo
from inputs import *

# One fixture: change these together. They describe the Cezar commit, not a Squeal release.
PIN = 'a4eb4d54469b8e3676287a9e6bed5c35d603933e'       # hearsay-tools/squawk
LOCK = 'aa57a593606e204d4bb40da69db46a29405520b9188a54fa9f5d711540ebb69b'
CONFIG = 'efb02ca06bddfc341236205c9c1232bc5ac970cfa93efb0d93d5bbedbf1c4cce'
PNPM = '12.11.2'

A = R / 'a'; B = R / 'b'; G = A / '.git/squeal'; IN = W / 'input'; EV = W / 'evidence'
path = f'{opt.node_bin}:/usr/bin:/bin'
env = dict(PATH=path, GIT_NO_REPLACE_OBJECTS='1', GIT_CONFIG_NOSYSTEM='1', LANG='C.UTF-8', GIT_TERMINAL_PROMPT='0')
for k, d in dict(HOME='home', XDG_CONFIG_HOME='cfg', XDG_DATA_HOME='data', XDG_CACHE_HOME='cache',
                 XDG_STATE_HOME='state', XDG_RUNTIME_DIR='run', TMPDIR='t', npm_config_cache='npm').items():
    env[k] = str(R / d)
H = P(env['HOME']); cli = H / '.local/bin/squeal'; plugins = H / '.claude/plugins'
plugin = plugins / f'cache/hearsay/squeal/{STABLE}'; hooks = plugin / 'hooks/hooks.json'; runner = plugin / 'hooks/run'
native = P(env['XDG_DATA_HOME']) / 'squeal/native'; native_hook = native / 'hooks/claude-code'

def create():
    """The new private work directory. Fails if anything is there."""
    W.mkdir(mode=0o700)
    for d in (R, IN, EV):
        d.mkdir()
    for k in ('HOME', 'XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'XDG_CACHE_HOME', 'XDG_STATE_HOME', 'XDG_RUNTIME_DIR', 'TMPDIR', 'npm_config_cache'):
        P(env[k]).mkdir()
    # As on a user's Ubuntu: files that stable leaves may be written by their group (032-770). W stays private.
    os.umask(0o002)

now = time.monotonic; sleep = time.sleep
sha = lambda x: hashlib.sha256(P(x).read_bytes()).hexdigest()
clock = lambda: datetime.now(ZoneInfo('Europe/Warsaw')).isoformat(timespec='milliseconds')

secrets = {}                     # private value -> placeholder
def redact(s):
    s = str(s)
    for k in sorted(secrets, key=len, reverse=True):
        s = s.replace(k, secrets[k])
    s = re.sub(r'\b\d{1,3}(?:\.\d{1,3}){3}\b', '<ip>', s)
    return re.sub(r'lxc:\d+', 'lxc:<vmid>', s).replace(str(R), '<trial>')
def log(*a):
    print(clock()[11:23], redact(' '.join(map(str, a))), flush=True)
def keep(name, text):            # evidence stays in the private work directory
    with open(EV / name, 'a') as f:
        f.write(redact(text) + '\n')

class Product(Exception): "the product did something wrong"
class Stop(BaseException): "a signal"
def check(ok, why):
    if not ok:
        raise Product(why)

def oom(events=None, vmstat=P('/proc/vmstat')):
    if events is None:
        group = P('/sys/fs/cgroup')
        with contextlib.suppress(OSError):
            for line in P('/proc/self/cgroup').read_text().splitlines():
                if line.startswith('0::/'):
                    group /= line[4:]
        events = group / 'memory.events'
    for path in (events, vmstat):
        with contextlib.suppress(OSError):
            for line in path.read_text().splitlines():
                if line.startswith('oom_kill '): return int(line.split()[1])
    return 0

@contextlib.contextmanager
def no_oom(measurement=None):
    before = oom()
    try:
        yield
    finally:
        killed = oom() - before
        if killed:
            if measurement is not None: measurement['oom'] = killed
            raise RuntimeError(f'oom_kill {killed}')

RESULTS = 'results.json' if opt.command == 'run' else f'results-{opt.command}.json'
results = []
mode = dict(required=True)        # False while only measuring
def record(name, result, seconds=0, detail='', required=True):
    required = required and mode['required'] and result != 'MEASURED'
    results.append(dict(step=name, result=result, seconds=round(seconds, 3), at=clock(), detail=redact(detail), required=required))
    (EV / RESULTS).write_text(json.dumps(results, indent=1))
    log('RESULT', result if required or result in ('PASS', 'MEASURED') else result + ' (not required)', name, f'{seconds:.1f}s', detail)
@contextlib.contextmanager
def step(name, required=True, duration=lambda elapsed: elapsed, fail_required=True):
    """PASS, FAIL (product), or ERROR (driver or environment: no verdict)."""
    t = now(); notes = []
    try:
        yield notes
    except Product as e:
        record(name, 'FAIL', duration(now() - t), '; '.join([str(e)] + notes), required and fail_required)
    except Exception as e:
        where = [(P(f.filename).name, f.lineno) for f in traceback.extract_tb(e.__traceback__)]
        record(name, 'ERROR', duration(now() - t), f'{type(e).__name__}: {str(e)[:300]} {where} ' + '; '.join(notes), required)
    else:
        record(name, 'PASS', duration(now() - t), '; '.join(notes), required)
def passed(name):
    return any(r['step'] == name and r['result'] == 'PASS' for r in results)
def skip(name, why):
    record(name, 'SKIPPED', 0, why)

def run(cwd, *args, extra={}, inp='', expect=(0,), clean_env=None):
    p = sp.run([str(a) for a in args], cwd=cwd, env=clean_env or {**env, **extra}, input=inp, text=True, capture_output=True)
    if expect is not None and p.returncode not in expect:
        keep('commands.txt', f'{clock()} {args} rc {p.returncode}\n{p.stdout[-4000:]}\n{p.stderr[-4000:]}')
        raise RuntimeError(f'{P(str(args[0])).name} {" ".join(map(str, args[1:3]))} exited {p.returncode}, see commands.txt')
    return p.stdout if expect is not None else p

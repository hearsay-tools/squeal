"""The machine itself instead of a guest (`--local`): the same names as provider.py, with no profile, pool or lease.
No pools.json is written, so both versions run the tests with Squeal's own defaults."""
from common import *

LEFT_OUT = ('<scenario>: ran on the private guest', 'B waits for the only guest, then gets it', 'cleanup: the guest is removed',
            'inside other steps: the registry and the inventory are empty, no known-hosts file is left',
            'load check: boat-run.sh starts it from the host')
extra = {}
state = json.loads(STATE.read_text()) if STATE.exists() else dict(initial={}, ids={}, witness=None, release=release)
def save():
    STATE.write_text(json.dumps(state))
def sq(w, *args, **kw):
    return run(w, cli, *args, **kw)
def config(keep_guests): "no pool"
def empty(): "no registry"
def inventory():
    return []
def ours(inv):
    return set()

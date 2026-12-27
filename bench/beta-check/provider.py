"""One private Proxmox pool: configuration, inventory, registry, ownership, prune."""
import urllib.parse
from common import *

profile = P.home() / '.config/squeal/remote.json'            # access by reference, never printed
if not profile.is_file():
    die('no remote.json: this host has no Proxmox profile', NOT_STARTED)
live = json.loads(profile.read_text())
found = [x['providerConfig'] for x in live['pools'].values()
        if x['provider'] == 'proxmox' and x['providerConfig']['guestType'] == 'lxc'
        and x['providerConfig']['proxyEnv'] == 'SQUEAL_PROXY']         # a second host has its own proxy
if len(found) != 1:
    die('remote.json must hold exactly one Proxmox LXC profile behind SQUEAL_PROXY', NOT_STARTED)
c = found[0]
c['sshKeyPath'] = os.path.expanduser(c['sshKeyPath'])
url = urllib.parse.urlsplit(c['apiUrl'])
if not (P(c['sshKeyPath']).is_file() and c['proxyEnv'] == 'SQUEAL_PROXY' and os.environ.get(c['proxyEnv'])
        and os.environ.get('SSL_CERT_FILE') and url.scheme == 'https' and not (url.username or url.password or url.query)):
    die('the configured Proxmox profile or its proxy and CA environment is not usable', NOT_STARTED)
extra = {k: os.environ[k] for k in (c['proxyEnv'], 'SSL_CERT_FILE')}
for name, v in dict(node=c['pveNode'], api=url.hostname, jump=c['sshJumpHost'], proxy=extra[c['proxyEnv']],
                    template=c['template'], key=c['sshKeyPath'], hostpool=c['pool']).items():
    if v and len(str(v)) > 2 and str(v).lower() != 'squeal':     # the product name is not a secret
        secrets[str(v)] = f'<{name}>'
prefix = hashlib.sha256(str(A).encode()).hexdigest()[:8]
pool = 'bchk-' + prefix
cfg = P(env['XDG_CONFIG_HOME']) / 'squeal/pools.json'
state = json.loads(STATE.read_text()) if STATE.exists() else dict(initial={}, ids={}, witness=None, release=release)
def save():
    STATE.write_text(json.dumps(state))

def config(keep_guests):
    cfg.parent.mkdir(exist_ok=True)
    x = dict(provider='proxmox', providerConfig=c, planning='remote', environmentMode='remote-key', runners='all',
             lanes='all', maxLeases=1, whenLost='not-run', keep=keep_guests)
    y = dict(stack=[pool], start='on-demand', whenFull='wait', listWhenDormant=False)
    cfg.write_text(json.dumps(dict(pools={pool: x}, repositories={str(A): y})))
def get(p):
    for attempt in range(3):
        r = sp.run(['curl', '-q', '--proto', '=https', '--max-time', '15', '-fs', '--cacert', extra['SSL_CERT_FILE'],
                    c['apiUrl'].rstrip('/') + '/api2/json' + p],
                   cwd='/', env={**env, 'https_proxy': extra[c['proxyEnv']]}, capture_output=True)
        if not r.returncode:
            return json.loads(r.stdout)['data']
        sleep(2)
    raise RuntimeError(f'inventory read failed: curl {r.returncode}')
def inventory():
    p = get('/pools/' + urllib.parse.quote(c['pool'], safe='')); q = get('/cluster/resources?type=vm')
    if p['poolid'] != c['pool'] or not isinstance(q, list):
        raise RuntimeError('unexpected inventory shape')
    return [{int(r['vmid']): r.get('name', '') for r in rows if 'vmid' in r} for rows in (p['members'], q)]
def ours(inv):
    return {k for a in inv for k, v in a.items() if v and v.startswith(f'squeal-{prefix}-')}
def sq(w, *args, **kw):
    return run(w, cli, *args, extra=extra, **kw)
def registry():
    r = json.loads(sq(A, 'pools', 'list', '--json')); t = r['pools'][pool]
    if not (P(r['path']).resolve().is_relative_to(R) and list(r['pools']) == [pool] and t['provider'] == 'proxmox'
            and t['maxLeases'] == 1 and not t['orphaned'] and len(r['machines']) <= 1 and len(r['slots']) <= 1):
        raise RuntimeError('registry is not the private one-guest registry')
    return r['machines'], r['slots'], t['leased']
def empty():
    if registry() != ([], [], 0):
        raise RuntimeError('private registry is not empty')
def identity(m):
    """Every ownership proof for a registry machine, or an exception. Nothing is deleted without it."""
    s = m['state']; vm = int(s['vmid']); kh = P(s['knownHostsPath']); inv = inventory(); name = inv[1].get(vm, '')
    if name:
        secrets[name] = '<guest>'
    guest = get(f"/nodes/{c['pveNode']}/lxc/{vm}/config")
    proofs = dict(
        new=str(vm) not in state['initial'] or state['initial'][str(vm)] != name, kind=s['guestType'] == 'lxc' and s['node'] == c['pveNode'] and s['pool'] == c['pool'],
        id=m['id'] == f"proxmox:{c['pveNode']}:lxc:{vm}" and m['provider'] == 'proxmox' and m['pool'] == pool,
        repository=m['repositoryKey'] == str(A), root=m['worktreeRoot'] in (str(A), str(B)),
        worktree=m['worktreeId'] == state['ids'].get(m['worktreeRoot']),
        known_hosts=kh.resolve().is_relative_to(R) and kh.parent.name == 'known-hosts',
        only_one=ours(inv) == {vm} and inv[0].get(vm) == name, name=bool(re.fullmatch(f'squeal-{prefix}-[a-z0-9]{{6}}', name)),
        hostname=guest['hostname'] == name,
        marker=f"squeal-managed: id={m['id']} repo={prefix}" in guest['description'].splitlines())
    match = [vm, name, m['id'], str(kh)]
    proofs['same_guest'] = state['witness'] in (None, match)
    if not all(proofs.values()):
        raise RuntimeError('ownership not proven: ' + ', '.join(k for k, v in proofs.items() if not v))
    if not state['witness']:
        state['witness'] = match; save()
    return m['id']
def lease(w):
    machines, slots, n = registry()
    if n != 1 or len(machines) != 1:
        raise RuntimeError(f'expected one leased machine, got {n} leases and {len(machines)} machines')
    m = machines[0]; mid = identity(m)
    check(m['status'] == 'awake' and m['leaseHeld'], f"guest {m['status']}, lease held {m['leaseHeld']}")
    for x in [m] + slots:
        check(x['pool'] == pool and x['lease']['worktreeRoot'] == str(w) and x['lease']['worktreeId'] == state['ids'][str(w)],
              'the lease names another worktree')
    return mid

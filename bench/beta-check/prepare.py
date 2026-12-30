"""Fetch and verify the package, clone Cezar twice, install the stable and upgrade it."""
import shutil, tarfile
from where import *
import seed
script = IN / 'staged-install.sh'; git = IN / 'squeal.git'

def fetch():
    """Everything the check needs from GitHub, into the trial's own directories."""
    x = release; src = IN / 'package'; src.mkdir()
    if x['tag']:
        gh('release', 'download', x['tag'], '-R', REPO, '-D', str(src), *[y for n in x['digests'] for y in ('-p', n)])
    else:
        for n in ('squeal-linux-x64.tar.gz', 'squeal-linux-x64.sha256.json'):
            shutil.copyfile(P(opt.package).resolve() / n, src / n)
    wrong = [n for n, d in x['digests'].items() if sha(src / n) != d]
    if wrong:
        raise RuntimeError(f'digest differs from the expected one: {wrong}')
    # A bare repository of its own, so that no checkout on this host is read or changed.
    want = f"refs/tags/{x['tag']}" if x['tag'] else x['commit']
    run(IN, 'git', 'init', '-q', '--bare', git)
    run(git, 'git', '-c', 'gc.auto=0', 'fetch', '-q', '--depth', '1', '--filter=blob:none', '--no-tags', f'https://github.com/{REPO}.git',
        f'+{want}:refs/check/beta', f'+refs/tags/squeal--v{STABLE}:refs/check/stable')
    head = run(git, 'git', 'rev-parse', 'refs/check/beta^{commit}').strip()
    if x['commit'] not in (None, head):
        raise RuntimeError('fetched another commit')
    x['commit'] = head; save()

def package():
    fetch(); x = release; a = IN / 'package/squeal-linux-x64.tar.gz'
    d = json.loads(a.with_name('squeal-linux-x64.sha256.json').read_text()); x['version'] = x['version'] or d['version']
    want = dict(commit=x['commit'], target='x86_64-unknown-linux-musl', platform='linux-x64', version=x['version'])
    with tarfile.open(a) as t:
        m = json.load(t.extractfile('bundle.json')); files = m['files']
        ok = (d['asset'], d['sha256'], d['size']) == (a.name, sha(a), a.stat().st_size)
        ok &= all(d[k] == m[k] == v for k, v in want.items())
        ok &= [f['sha256'] for f in files if f['path'] == 'bin/squeal'] == [d['binarySha256']]
        ok &= sorted(r.name for r in t if not r.isdir()) == sorted(['bundle.json'] + [f['path'] for f in files])
        for f in files:
            i = t.getmember(f['path'])
            ok &= i.isfile() and (i.mode, i.size) == (f['mode'], f['size'])
            ok &= hashlib.sha256(t.extractfile(i).read()).hexdigest() == f['sha256']
    if not ok:
        raise RuntimeError('descriptor, manifest, archive and tag do not agree')
    show = lambda *args: sp.run(['git', '-C', git, *args], env=env, check=True, capture_output=True).stdout
    script.write_bytes(show('show', f"{x['commit']}:install.sh"))
    (IN / 'stable.tar').write_bytes(show('archive', 'refs/check/stable', 'plugins/claude-code'))
    if f"SQUEAL_VERSION={x['version']}" not in script.read_text().splitlines():
        raise RuntimeError('install.sh at the commit is for another version')
    run(IN, 'sh', '-n', script)
    x['binary'] = d['binarySha256']; x['archive'] = d['sha256']; save()
    return f"{x['version']} at {x['commit'][:10]}, {len(files)} payload files, stable {STABLE}"

def links(w):
    """boat can retire the home mount during worktree add. Only repair that exact prefix in this disposable clone."""
    g = A / '.git/worktrees' / w.name
    for p, label, target in [(w / '.git', 'gitdir: ', g), (g / 'gitdir', '', w / '.git')]:
        if p.is_symlink():
            raise RuntimeError('unexpected worktree symlink')
        if p.read_text() == f'{label}/var/lib/ascii-lazy/retired{target}\n':
            p.write_text(f'{label}{target}\n')
        if p.read_text() != f'{label}{target}\n':
            raise RuntimeError(f'{w.name}: unexpected Git worktree link')

def clones():
    slow = ['nice', '-n', '15', 'taskset', '-c', opt.prep_cpu]
    git = lambda cwd, *a: run(cwd, *slow, 'git', '-c', 'gc.auto=0', '-c', 'pack.threads=1', *a)
    git(R, 'clone', '-q', '--no-checkout', '--single-branch', '--branch', 'main', '--no-tags', '--config',
        'remote.origin.pushurl=file:///dev/null', '--config', 'push.default=nothing', 'https://github.com/hearsay-tools/squawk.git', A)
    git(A, 'checkout', '-q', '--detach', PIN)
    git(A, 'worktree', 'add', '-q', '--detach', B, PIN)
    links(B)
    for w in (A, B):
        facts = [run(w, 'git', 'rev-parse', 'HEAD').strip(), run(w, 'git', 'remote', 'get-url', '--push', 'origin').strip(),
                 run(w, 'git', 'rev-parse', '--path-format=absolute', '--git-common-dir').strip(), sha(w / 'pnpm-lock.yaml'),
                 sha(w / 'squeal.config.json'), run(w, 'node', '-v').strip(), run(w, 'pnpm', '--version').strip()]
        if facts != [PIN, 'file:///dev/null', str(A / '.git'), LOCK, CONFIG, 'v' + NODE, PNPM]:
            raise RuntimeError(f'{w.name}: clone facts differ {facts}')
        run(w, *slow, 'pnpm', 'install', '--frozen-lockfile', '--ignore-scripts', *(['--offline'] if w == B else []))
        if run(w, 'git', 'status', '--porcelain'):
            raise RuntimeError('install changed tracked files')

def private_pool():
    """Read-only: the private registry is empty and no guest has this trial's name."""
    if opt.local:
        return
    config(1); empty(); sq(A, 'pools', 'prune', '--dry-run'); inv = inventory()
    if ours(inv):
        raise RuntimeError('a guest with this trial\'s name already exists')
    # With its name: Proxmox gives an id free during the trial to the next guest, also to ours.
    state['initial'] = {str(k): v for a in inv for k, v in a.items()}; save()

def installs():
    plugin.mkdir(parents=True); cli.parent.mkdir(parents=True)
    run(plugin, 'tar', 'xf', IN / 'stable.tar', '--strip-components=2', '--no-same-owner', '--no-same-permissions', 'plugins/claude-code')
    (plugins / 'installed_plugins.json').write_text(json.dumps({'version': 2, 'plugins': {'squeal@hearsay': [
        dict(scope='user', version=STABLE, installPath=str(plugin))]}}))
    shutil.copy(plugin / 'bin/squeal-launcher', cli)
    if run(A, cli, '--version').strip() != STABLE:
        raise RuntimeError('the seeded stable does not report ' + STABLE)
    private_pool()                 # the stable reads the same private pool: cleanup after the rollback needs that
    state['stable'] = [[sha(p), p.stat().st_mode] for p in (cli, hooks, runner)]; save()
    placed = seed.place(opt.store) if opt.store else {}; state['runs'] = placed.get('runs', 0); save()
    t = now()
    upgrade()
    empty()
    return f'upgrade {now() - t:.1f}s, store {placed or "empty"}'

def upgrade():
    run(R, 'sh', script, '--prerelease', '--version', release['version'], '--release-source', IN / 'package', '--claude-code', '--yes')
    check(run(A, cli, '--version').strip() == release['version'], 'the launcher does not report the new version')
    check(sha(native / 'current/bin/squeal') == release['binary'], 'the installed binary differs from the package')

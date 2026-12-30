"""Arguments, the host lock, the prerequisites and the release a run is about. Nothing here writes to a trial."""
import argparse, fcntl, json, os, re, subprocess as sp, sys, tempfile, uuid
from pathlib import Path as P

os.umask(0o077)
os.environ['GIT_NO_REPLACE_OBJECTS'] = '1'
REPO = 'hearsay-tools/squeal'
NODE = '26.13.0'                 # the Node of the pinned Cezar commit, see PIN in common.py
OK, PRODUCT, NO_VERDICT, NOT_STARTED, DIRTY = range(5)      # exit codes, see README.md

def die(why, code=NO_VERDICT):
    print(why, file=sys.stderr, flush=True); sys.exit(code)

ap = argparse.ArgumentParser(description='Checks a built Squeal beta on a disposable clone. Read README.md first.')
ap.add_argument('command', choices=['run', 'cleanup', 'remove', 'measure-stable'])
ap.add_argument('tag', nargs='?', help='run: the published release tag, squeal--v<version>')
ap.add_argument('--work', help='private directory, short path, outside any checkout; run creates it (default: a new one in $TMPDIR)')
ap.add_argument('--package', help='run: check an unpublished package in this directory instead of a tag')
ap.add_argument('--commit', help='with --package: the commit it was built from')
ap.add_argument('--archive-sha256', help='with --package: the archive digest from the reviewed package report')
ap.add_argument('--store', help='run: directory with offline copies of a real store.sqlite, code.sqlite and lint.sqlite to start from')
ap.add_argument('--trees', type=int, default=3, choices=(3, 4, 6, 10), help='worktrees per arm with --local --store')
ap.add_argument('--local', action='store_true', help='run: no remote machine, the tests run on this one with the default settings')
ap.add_argument('--stable', help='version to upgrade from and roll back to (default: the latest stable release)')
ap.add_argument('--node-bin', default=str(P.home() / f'.nvm/versions/node/v{NODE}/bin'))
ap.add_argument('--prep-cpu', default='0', help='CPU that the clone and install are pinned to')
ap.add_argument('--setup-only', action='store_true', help='stop before the first edit: no guest is created')
ap.add_argument('--evidence', action='store_true', help='remove: delete the evidence and the whole work directory too')
ap.error = lambda why: die(f'usage: {why}', NOT_STARTED)
opt = ap.parse_args()

fresh = opt.command == 'run'
if fresh:
    unpublished = [opt.package, opt.commit, opt.archive_sha256]
    if bool(opt.tag) == any(unpublished) or any(unpublished) and not all(unpublished):
        ap.error('run needs a release tag, or all of --package, --commit and --archive-sha256')
    if opt.tag and not re.fullmatch(r'squeal--v\d+\.\d+\.\d+-beta\.\d+', opt.tag):
        ap.error('the tag must be squeal--v<x.y.z>-beta.<N>')
elif opt.tag or not opt.work:
    ap.error(f'{opt.command} needs --work and no tag')
def seal():
    """With a real store: start again in a mount namespace where the real repository, that the store came from, is read-only.
    Its own process space too: the installer reads the environment of every process it can see, and may not read the ones outside."""
    import sqlite3
    store = P(opt.store).resolve() / 'store.sqlite'
    wal = P(f'{store}-wal')
    if wal.exists() and wal.stat().st_size:
        die('--store needs an offline copy: this store has a journal in use', NOT_STARTED)
    # immutable: a plain read-only open would still create -wal and -shm files beside it
    with sqlite3.connect(f'{store.as_uri()}?mode=ro&immutable=1', uri=True) as c:
        (common,), = c.execute('select distinct common_dir from worktrees').fetchall()
        roots = [x for x, in c.execute('select root from worktrees')]
    live = {str(P(common).parent)} | {x for x in roots if P(x).is_dir()}
    if opt.local and not any(P(x).exists() for x in live):
        return                      # a machine without the real repository, such as a sandbox: nothing to protect
    if os.environ.get('BETA_CHECK_SEALED') != '1':
        os.environ['BETA_CHECK_SEALED'] = '1'
        binds = [y for x in sorted(live) for y in ('--ro-bind', x, x)]
        # Root's files belong to nobody in there, and ssh refuses such settings: give it a copy that is ours.
        import shutil
        mine = P(tempfile.mkdtemp(prefix='bc-ssh-')); ssh = P('/etc/ssh')
        for f in [*ssh.glob('ssh_config'), *ssh.glob('ssh_config.d/*'), *ssh.glob('ssh_known_hosts*')]:
            if os.access(f, os.R_OK):
                to = mine / f.relative_to(ssh); to.parent.mkdir(exist_ok=True); shutil.copyfile(f, to)
        binds += ['--ro-bind', str(mine), '/etc/ssh']
        os.execvp('bwrap', ['bwrap', '--dev-bind', '/', '/', '--unshare-pid', '--proc', '/proc', *binds, '--', sys.executable, '-u', *sys.argv])
    for x in live:
        if os.access(x, os.W_OK):
            die(f'the real repository can be written: {x}', NOT_STARTED)
if opt.store:
    if not fresh:
        ap.error('--store belongs to run')
    seal()
W = P(opt.work or P(tempfile.gettempdir()) / f'bc-{uuid.uuid4().hex[:6]}').resolve()
R = W / 'p'; STATE = W / 'state.json'
if fresh:
    if len(str(R)) > 72:
        die('--work is too long for Unix sockets', NOT_STARTED)
    if W.exists():
        die('--work already exists: never reuse a trial', NOT_STARTED)
    if any((d / '.git').exists() for d in W.parents):
        die('--work is inside a checkout', NOT_STARTED)

class Lock:
    """One trial on this host at a time. The file names a trial from its start until its cleanup is proven,
    so a crashed one blocks the next run even though the kernel released its lock."""
    def __init__(s):
        s.path = P(f'/tmp/squeal-beta-check-{os.getuid()}.lock')      # not $TMPDIR: that differs between tasks
        s.fd = os.open(s.path, os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW | os.O_CLOEXEC, 0o600)
        if os.fstat(s.fd).st_uid != os.getuid():
            die('the lock file belongs to another user', NOT_STARTED)
        try:
            fcntl.flock(s.fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            die(f'another check is running on this host: {s.owner()}', NOT_STARTED)
        if s.owner() not in ('', str(W)):
            die(f'the check in {s.owner()} did not prove its cleanup. See "After a crash" in README.md', NOT_STARTED)
    def owner(s):
        return os.pread(s.fd, 4096, 0).decode()
    def claim(s):
        s.release(); os.pwrite(s.fd, str(W).encode(), 0); os.fsync(s.fd)
    def release(s):
        os.ftruncate(s.fd, 0)
lock = Lock()
lost = not fresh and not STATE.is_file()          # a crashed trial whose directory was deleted
if lost and (opt.command != 'cleanup' or lock.owner() != str(W)):
    die(f'{W} is not a trial of this driver', NOT_STARTED)

def gh(*args):
    """GitHub's own CLI with its own sign-in: the only command that sees the caller's environment."""
    p = sp.run(['gh', *args], cwd='/', env={**os.environ, 'GH_NO_UPDATE_NOTIFIER': '1', 'GH_PROMPT_DISABLED': '1'},
               stdin=sp.DEVNULL, capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(f'gh {args[0]} failed: {p.stderr.strip()[-300:]}')
    return p.stdout

def resolve():
    """What this trial is about. Later commands read the same facts from state.json."""
    stable = opt.stable or json.loads(gh('api', f'repos/{REPO}/releases/latest'))['tag_name'].removeprefix('squeal--v')
    if not re.fullmatch(r'\d+\.\d+\.\d+', stable):
        die(f'{stable} is not a stable version', NOT_STARTED)
    if not opt.tag:
        return dict(stable=stable, tag=None, version=None, commit=opt.commit, digests={'squeal-linux-x64.tar.gz': opt.archive_sha256})
    x = json.loads(gh('api', f'repos/{REPO}/releases/tags/{opt.tag}'))
    if x['draft'] or not x['prerelease'] or x['tag_name'] != opt.tag:
        die(f'{opt.tag} is not a published prerelease', NOT_STARTED)
    names = ('squeal-linux-x64.tar.gz', 'squeal-linux-x64.sha256.json')
    digests = {a['name']: (a['digest'] or '').removeprefix('sha256:') for a in x['assets'] if a['name'] in names}
    if set(digests) != set(names) or not all(digests.values()):
        die(f'{opt.tag} has no complete Linux x64 package', NOT_STARTED)
    return dict(stable=stable, tag=opt.tag, version=opt.tag.removeprefix('squeal--v'), commit=None, digests=digests)

if not (P(opt.node_bin) / 'node').is_file():
    die(f'no Node in --node-bin: install Node {NODE}', NOT_STARTED)
try:
    release = resolve() if fresh else dict(stable='0') if lost else json.loads(STATE.read_text())['release']
except RuntimeError as e:
    die(f'not started: {e}', NOT_STARTED)
release['local'] = opt.local = opt.local or release.get('local', False)     # later commands follow the run
STABLE = release['stable']

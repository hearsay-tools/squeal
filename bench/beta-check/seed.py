"""Puts an offline copy of a real, large store under the trial, so that an empty one can no longer pass."""
import shutil, sqlite3
from common import *

LIVE = re.compile(r'^(/.*)/\.git$')
# Facts about processes, sessions and guests of the real repository. The trial must not act on them.
PROCESS = ('daemon-token', 'daemon-bootstrapped', 'daemon-exit', 'daemon-rest', 'daemon-stopped', 'daemon-used', 'harness-process',
           'command-hold', 'focused', 'notes', 'remote-pool', 'remote-summary')

def place(src):
    """A becomes the worktree with the most recorded checks. B stays unknown to the store. Returns what was placed."""
    src = P(src).resolve()
    if any((d / 'HEAD').is_file() or (d / '.git').exists() for d in (src, *src.parents)):
        raise RuntimeError('--store is inside a repository: give an offline copy')
    G.mkdir()
    for n in ('store', 'code', 'lint'):
        for x in ('-wal', '-shm'):
            if (src / f'{n}.sqlite{x}').exists() and (src / f'{n}.sqlite{x}').stat().st_size and x == '-wal':
                raise RuntimeError(f'{n}.sqlite has a write-ahead log: make the copy with SQLite\'s backup')
        run(G, 'cp', '--reflink=auto', src / f'{n}.sqlite', G / f'{n}.sqlite'); (G / f'{n}.sqlite').chmod(0o644)
    a = hashlib.sha256(str(A).encode()).hexdigest()[:16]; note = {}
    for n in ('store', 'code', 'lint'):
        c = sqlite3.connect(G / f'{n}.sqlite', isolation_level=None)
        mode_was = c.execute('pragma journal_mode').fetchone()[0]
        for x in ('foreign_keys=off', 'synchronous=off', 'journal_mode=memory', 'cache_size=-1000000'):       # a throwaway copy
            c.execute('pragma ' + x)
        c.execute('begin immediate')
        triggers = c.execute("select name,sql from sqlite_master where type='trigger'").fetchall()
        for t, _ in triggers:
            c.execute(f'drop trigger "{t}"')
        if n == 'store':
            donor, note['checks'] = c.execute('select worktree_id,count(*) from state_born group by 1 order by 2 desc limit 1').fetchone()
            (common,), = c.execute('select distinct common_dir from worktrees').fetchall()
            live = LIVE.match(common)[1]
            c.execute('delete from consumers'); c.execute('delete from consumer_views')
            c.executemany("delete from meta where key like ?||'%'", [(k + sep,) for k in PROCESS for sep in (':', '.')])
            c.execute("update runs set log_dir=?||'/runs/'||id", (str(G),))
            c.execute("update worktrees set common_dir=?, root=?||id, daemon_socket=null, daemon_heartbeat_interval_ms=null, is_main=0",
                      (str(A / '.git'), str(R / 'gone') + '/'))
            c.execute('update worktrees set root=?, is_main=1 where id=?', (str(A), donor))
            c.execute('update worktrees set id=? where id=?', (a, donor))
        elif c.execute('select 1 from meta where key like ? limit 1', ('daemon%',)).fetchone():
            raise RuntimeError(f'{n}.sqlite names a daemon')
        for (t,) in c.execute("select name from sqlite_master where type='table' and name not like 'sqlite_%'").fetchall():
            cols = [r[1] for r in c.execute(f'pragma table_info("{t}")')]
            if 'worktree_id' in cols:
                c.execute(f'update "{t}" set worktree_id=? where worktree_id=?', (a, donor))
            if n == 'store' and t != 'worktrees':
                for x in cols:                       # any column that can name a place, not failure texts
                    if x.endswith(('dir', 'root', 'cwd', 'socket')) and c.execute(f'select 1 from "{t}" where "{x}" like ? limit 1', (live + '%',)).fetchone():
                        raise RuntimeError(f'{t}.{x} still names the real repository')
        c.execute("update meta set key=replace(key,?,?) where instr(key,?)", (donor, a, donor))
        if c.execute('select 1 from meta where instr(value,?) limit 1', (live + '/',)).fetchone():
            raise RuntimeError(f'{n}.sqlite: a meta value still names the real repository')
        for _, sql in triggers:
            c.execute(sql)
        if n == 'store':
            note['runs'] = c.execute('select count(*) from runs').fetchone()[0]; note['worktrees'] = c.execute('select count(*) from worktrees').fetchone()[0]
        c.execute('commit'); c.execute('pragma journal_mode=' + mode_was); c.close()
    # A store of long use is on the disk. A copy still in memory makes the first commits of the beta wait for its gigabytes.
    for n in ('store', 'code', 'lint'):
        fd = os.open(G / f'{n}.sqlite', os.O_RDONLY); os.fsync(fd); os.close(fd)
    return note

def histories(db, trees):
    """Keep large prior result sets, not old file hashes, queued tests or sessions. Each start must really list the fixture."""
    donors = db.execute('select worktree_id from state_born group by 1 order by count(*) desc,1 limit ?', (len(trees),)).fetchall()
    for w, (donor,) in zip(trees, donors, strict=True):
        key = hashlib.sha256(str(w).encode()).hexdigest()[:16]
        db.execute('insert into worktrees(id,root,common_dir,is_main,registered_at) values(?,?,?,0,?)',
                   (key, str(w), str(A / '.git'), int(time.time()*1000)))
        db.execute("insert into known_states(worktree_id,check_id,outcome,validity,observed_at) "
                   "select ?,check_id,outcome,'stale',observed_at from known_states where worktree_id=?", (key, donor))

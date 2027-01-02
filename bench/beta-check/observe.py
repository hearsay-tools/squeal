"""Sessions, hook delivery, read-only store observation and the list of files without a saved result."""
import collections, fcntl, shlex, sqlite3, uuid
from where import *

files = {A: 'packages/web/src/lib/report-title.test.ts', B: 'packages/cezar/test/unit/planner.test.ts'}
titles = {A: 'uses the title when present', B: 'proposeWorkflowName slugs a title to the file-name form'}
projects = {A: 'web', B: 'test:unit'}
CLI_REF = 'packages/cezar/src/cli-references.test.ts'
edits = {('a', False): (".toBe('Results')", ".toBe('WrongBetaA')"),
         ('a', True): (".toBe('Results')", ".toBe('WrongStableA')"),
         ('a', 'again'): (".toBe('Results')", ".toBe('WrongAgainA')"),
         ('b', False): ("'fix-and-review'", "'wrong-beta-b'"),
         ('b', True): ("'fix-and-review'", "'wrong-stable-b'")}
ids = {}; sessions = {}; heard = collections.defaultdict(list)      # worktree -> [(seconds, event, text)]
spent = collections.defaultdict(list)                               # the same hooks' (start in epoch ms, seconds)
LIMIT = 1.8                                                          # a 2 s hook's own limit (squeal-cli hook budget)
original = {}

def sql(db, query, *args):
    f = G / (db + '.sqlite')
    if not f.exists():
        return []
    for attempt in range(5):
        try:
            with contextlib.closing(sqlite3.connect(f.as_uri() + '?mode=ro', uri=True, timeout=3)) as con:
                return con.execute(query, args).fetchall()
        except sqlite3.OperationalError as e:
            if attempt == 4 or not re.search('locked|busy|no such table|unable to open', str(e)):
                raise
            sleep(.3)
def store(query, *args):
    return sql('store', query, *args)
def meta(key):
    r = store('select value from meta where key=?', key)
    return r[0][0] if r else ''
def roots():
    return {root: i for i, root in store('select id,root from worktrees where common_dir=?', str(A / '.git'))}
def locked(i):
    p = G / 'locks' / (i + '.sqlite')
    if not p.is_file():
        return False
    try:
        with contextlib.closing(sqlite3.connect(p.as_uri() + '?mode=ro', uri=True, timeout=0)) as con:
            con.execute('select count(*) from sqlite_master').fetchall()
        return False
    except sqlite3.OperationalError as e:
        if 'locked' not in str(e):
            raise
        return True
def lifetime():
    for p in [x for d in (G, R / 't', R / 'run') for x in d.rglob('*lifetime.lock')]:
        with p.open('rb') as f:
            try:
                fcntl.flock(f, fcntl.LOCK_SH | fcntl.LOCK_NB)
            except BlockingIOError:
                return True
    return False

# ---- harness side
# Since 032-949 the command first asks whether the native program is there. Claude Code runs it in a shell, so do we.
NATIVE = re.escape(f"'{native_hook}'")
GUARDED = re.compile(rf"if \[ ! -x {NATIVE} \]; then (?:printf '%s\\n' '[^']*'; )?exit 0; fi; {NATIVE} [a-z-]+")
def event(w, kind, tool='Read', old='', new='', path=None, root=plugin, answer=False):
    """Run the installed synchronous hook command, as Claude Code does. No model, no asyncRewake waiter."""
    target = str(w / (path or files[w]))
    data = dict(cwd=str(w), session_id=sessions[w], hook_event_name=kind)
    change = dict(file_path=target, old_string=old, new_string=new)
    if kind == 'SessionStart':
        data['source'] = 'startup'
    if kind == 'PreToolUse':
        data.update(tool_name='Edit', tool_input=change)
    if kind == 'PostToolBatch':
        data.update(tool_calls=[dict(tool_name=tool, tool_use_id=str(uuid.uuid4()),
                                     tool_input=change if tool == 'Edit' else dict(file_path=target))])
    entry = json.loads((root / 'hooks/hooks.json').read_text())['hooks'][kind][0]['hooks'][0]
    if entry.get('asyncRewake'):
        raise RuntimeError('first hook entry is the waiter')
    args = [a.replace('${CLAUDE_PLUGIN_ROOT}', str(root)) for a in shlex.split(entry['command']) + entry.get('args', [])]
    if GUARDED.fullmatch(entry['command']) and not entry.get('args'):
        args = ['/bin/sh', '-c', entry['command']]
    elif P(args[0]) not in (root / 'hooks/run', native_hook):
        raise RuntimeError('unexpected hook command')
    t = now()
    p = sp.run(args, cwd=w, env={**env, **extra, 'CLAUDE_PLUGIN_ROOT': str(root), 'CLAUDE_PROJECT_DIR': str(w)},
               input=json.dumps(data), text=True, capture_output=True)
    text = (p.stdout + '\n' + p.stderr).strip().replace('\\n', '\n')
    took = now() - t; heard[w].append((now(), kind + ' ' + tool, text)); spent[w].append((time.time() * 1000 - took * 1000, took))
    keep('hooks.txt', f'--- {clock()} {w.name} {kind} {tool} rc {p.returncode} {took:.3f}s\n{text}')
    f, g = heads(text, w)
    log('hook', w.name, kind, tool if kind == 'PostToolBatch' else '', 'rc', p.returncode, f'{took:.3f}s',
        'empty' if not text else f'{len(text)} chars, own target FAIL {f} PASS {g}')
    if p.returncode:
        raise Product(f'{kind} hook exited {p.returncode}')
    return bool(p.stdout.strip()) if answer else text
def heads(text, w):
    """How many FAIL and PASS blocks name w's target test."""
    lines = [l for l in text.splitlines() if titles[w] in l and files[w] in l]
    return sum('FAIL  ' in l for l in lines), sum('PASS  ' in l for l in lines)

# ---- store side
def flags(w):
    if opt.local:
        return ['this machine']
    s = meta('remote-summary:' + ids[w])
    return [x for x in ('waiting for lease', 'connecting', 'dormant', 'awake', 'unreachable', 'refused', 'degraded', 'timeout', 'error') if x in s]
def there(remote):
    """Whether tests can run: the guest is awake, or no guest is needed."""
    return opt.local or 'awake' in remote
def listing(w):
    return dict(store('select project,count(*) from test_file_keys where worktree_id=? group by project', ids[w]))
def selected(w, since=0):
    """(project, path) -> runs that selected it, from the run journal."""
    out = collections.OrderedDict()
    for rid, rev, t0, t1, end, picked in store(
            'select id,revision,started_at,ended_at,end_state,test_files from runs where worktree_id=? and started_at>=? order by started_at', ids[w], since):
        for f in json.loads(picked):
            out.setdefault((f['project'], f['path']), []).append((rid[-8:], rev, end, round(((t1 or t0) - t0) / 1000, 1)))
    return out
def key_of(w, project, p):
    r = store('select key,pending from test_file_keys where worktree_id=? and project=? and path=?', ids[w], project, p)
    return r[0] if r else (None, 'not listed')
def saved(w, project, p):
    """The outcomes stored under the file's current key, and how many results it has under any other key."""
    key, _ = key_of(w, project, p)
    rows = store('select r.key,r.outcome,count(*) from results r join checks c on c.id=r.check_id where c.project=? and c.test_path=? group by 1,2', project, p)
    return {o: n for k, o, n in rows if k == key}, sum(n for k, o, n in rows if k != key)
def unsaved(w, since=0):
    """Point 4: every file a run selected that has no saved result for its current key."""
    picked = selected(w, since); bad = []
    log('selected by runs in', w.name, len(picked), 'files')
    for (project, p), runs in picked.items():
        key, pending = key_of(w, project, p); mine, older = saved(w, project, p)
        valid = store('select k.validity,k.outcome,count(*) from known_states k join checks c on c.id=k.check_id where k.worktree_id=? and c.project=? and c.test_path=? group by 1,2', ids[w], project, p)
        line = f"{project} {p} key {(key or 'none')[:12]} pending {pending} runs {runs} saved {mine or 'NONE'} older {older} states {valid}"
        log('  ', 'saved  ' if mine else 'UNSAVED', line)
        if not mine:
            bad.append(line)
    waiting = store("select project,path,pending from test_file_keys where worktree_id=? and pending is not null and project!='e2e'", ids[w])
    if waiting:
        log('   still pending', waiting[:20])
    keep('unsaved.txt', f'## {w.name} since {since}: {len(picked)} selected, {len(bad)} without a saved result\n' + '\n'.join(bad))
    return bad
def sample(w, since):
    i = ids[w]
    pending = store("select count(*) from test_file_keys where worktree_id=? and pending is not null and project!='e2e'", i)[0][0]
    runs = store('select end_state from runs where worktree_id=? and started_at>=?', i, since)
    return dict(remote=flags(w), rev=store('select coalesce(max(number),0) from revisions where worktree_id=?', i)[0][0], files=sum(listing(w).values()),
                pending=pending, ended=sum(r[0] is not None for r in runs), open=sum(r[0] is None for r in runs))
def running(w):
    """How many test files run now. Not from the run journal: the beta writes a run there only when it ends."""
    return store("select count(*) from test_file_keys where worktree_id=? and pending='running'", ids[w])[0][0]
def target(w, since):
    """Results of w's own test since the edit: what w's runs recorded, or else what w took over."""
    return store("select r.outcome,r.key,r.run_id,r.recorded_at,f.errors from results r join checks c on c.id=r.check_id left join failure_texts f on f.id=r.failure_id "
                 "where r.worktree_id=? and c.test_path=? and c.kind='test' and instr(c.full_name,?)>0 and r.recorded_at>=? order by r.recorded_at", ids[w], files[w], titles[w], since) or taken(w, since)
def taken(w, since):
    """A stored result at w's present key that changed w's state since the edit, with the time of that change.

    A fix gives the file the text it had before. If a run of any worktree passed exactly that, the beta takes the pass over
    and runs nothing (032-649, 032-655, 032-657). The row stays that run's. It also becomes another worktree's when that one
    runs the same text after w did: the store has one row for each test and key."""
    return store("select k.outcome,r.key,r.run_id,max(t.at),f.errors from known_states k join checks c on c.id=k.check_id "
                 "join test_file_keys n on n.worktree_id=k.worktree_id and n.project=c.project and n.path=c.test_path "
                 "join results r on r.check_id=c.id and r.key=n.key and r.outcome=k.outcome "
                 "join transitions t on t.worktree_id=k.worktree_id and t.check_id=c.id and t.to_outcome=k.outcome and t.at>=? "
                 "left join failure_texts f on f.id=r.failure_id "
                 "where k.worktree_id=? and k.validity='current' and n.pending is null and c.test_path=? and c.kind='test' and instr(c.full_name,?)>0 "
                 "group by c.id order by 4", since, ids[w], files[w], titles[w])
def source(w, since, row):
    """(whether it is right, words): which run gave this result, and how old it was when w took it."""
    outcome, key, rid, at, _ = row; me = (projects[w], files[w]); own = selected(w, since).get(me, [])
    if any(rid[-8:] == q[0] for q in own):
        return True, f"{w.name}'s own run"
    if rid.startswith('import:'):
        return outcome == 'pass', f'TAKEN OVER without a run, from results of CI ({rid})'
    run = store('select worktree_id,ended_at,end_state,test_files from runs where id=?', rid)
    if not run:
        return False, f'run {rid[-8:]} is not in the run journal'
    owner, ended, end, picked = run[0]; name = next((x.name for x, i in ids.items() if i == owner), 'another worktree')
    right = end == 'completed' and any((f['project'], f['path']) == me for f in json.loads(picked))
    if owner == ids[w] and ended >= since:
        return False, f'run {rid[-8:]} started before the edit'
    if own and ended >= since:
        return right, f"{w.name}'s own run {own[-1][0]}; its row is now of {name}'s later run {rid[-8:]}"
    age = f'{(at - ended) / 1000:.0f}s old' if ended <= at else 'which ran it again since'
    # Another worktree's failure must run here before it counts (001-170).
    return right and (outcome == 'pass' or owner == ids[w]), f'TAKEN OVER without a run, from run {rid[-8:]} of {name}, {age}'

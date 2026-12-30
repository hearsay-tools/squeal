"""One version of Squeal on the generated project: run.py <label> <package folder> <new work folder> <result.json>

<package folder> is an unpacked Linux package, or `plugins/claude-code` of a stable tag. Prints what each step
cost and writes it as JSON. It judges nothing: judge.py does."""
import threading, collections, contextlib, json, os, re, shutil, sqlite3, subprocess as sp, sys, time, traceback, uuid
from pathlib import Path
import processes, recorder, rows
from project import CHECKS, FILES, TITLE, Project

LIMIT = 640                                     # seconds for all steps, so that a job ends within 12 minutes
QUIET = 4                                       # seconds with next to no commits: the daemon has caught up
STIR = 24                                       # pages in that time. Stable's three heartbeats write about 8, one edit of a beta over 600
now, sleep = time.monotonic, time.sleep
HEAD = re.compile(r'^\s*(FAIL|PASS)\s\s+(\S.*)$', re.M)


class Check:
    def __init__(self, label, package, work):
        self.label, self.work, self.out = label, work, work / 'out'
        self.out.mkdir(parents=True)
        self.package, self.native = package, (package / 'bundle.json').exists()
        self.p = Project(work / 'p', [package / 'bin/squeal'], os.path.dirname(shutil.which('node')))
        self.state = self.p.trees[0] / '.git/squeal'
        self.sessions = {t: str(uuid.uuid4()) for t in self.p.trees}
        self.heard, self.steps, self.began, self.hooks = [], [], now(), collections.Counter()
        self.took = []

    # ---- what a session of Claude Code does
    def hook(self, tree, event, **data):
        name = {'SessionStart': 'session-start', 'PreToolUse': 'pre-tool-use', 'PostToolBatch': 'post-tool-batch', 'UserPromptSubmit': 'user-prompt-submit', 'Stop': 'stop'}[event]
        cmd = [self.package / 'bin/squeal', 'hook', 'claude-code', name] if self.native else \
            ['node', '--disable-warning=ExperimentalWarning', self.package / f'dist/{name}.mjs']
        data |= dict(cwd=str(tree), session_id=self.sessions[tree], hook_event_name=event)
        began = time.monotonic()
        try:
            p = sp.run([str(x) for x in cmd], cwd=tree, input=json.dumps(data), capture_output=True, text=True, timeout=5,
                       env=dict(self.p.env, CLAUDE_PLUGIN_ROOT=str(self.package), CLAUDE_PROJECT_DIR=str(tree)))
        except sp.TimeoutExpired:
            self.hooks['cut'] += 1              # Claude Code ends a hook after 2 s; the session goes on without it
            return
        self.hooks['run'] += 1
        self.took.append((tree.name, event, round(1000 * (time.monotonic() - began))))
        text = (p.stdout + '\n' + p.stderr).replace('\\n', '\n').replace('\\"', '"').strip()
        if text:
            with open(self.out / 'hooks.txt', 'a') as f:
                f.write(f'--- {now() - self.began:.1f} {tree.name} {event} rc {p.returncode}\n{text}\n')
        self.heard += [(now(), tree.name, *m) for m in HEAD.findall(text)]

    def look(self, tree, path):
        self.hook(tree, 'PostToolBatch', tool_calls=[dict(tool_name='Read', tool_use_id=str(uuid.uuid4()), tool_input=dict(file_path=str(tree / path)))])

    def edit(self, tree, path, old, new):
        f = tree / path
        change = dict(file_path=str(f), old_string=old, new_string=new)
        self.hook(tree, 'PreToolUse', tool_name='Edit', tool_input=change)
        text = f.read_text()
        if old not in text:
            raise RuntimeError(f'{path} has no {old!r}')
        f.write_text(text.replace(old, new))
        self.saved = now()
        self.hook(tree, 'PostToolBatch', tool_calls=[dict(tool_name='Edit', tool_use_id=str(uuid.uuid4()), tool_input=change)])

    # ---- reading from outside
    def sql(self, store, query, *args):
        try:
            with contextlib.closing(sqlite3.connect(f'file:{self.state}/{store}.sqlite?mode=ro', uri=True, timeout=5)) as db:
                return db.execute(query, args).fetchall()
        except sqlite3.OperationalError as e:
            if re.search('no such table|unable to open|locked|busy', str(e)):
                return []
            raise

    def listed(self):
        """All three worktrees know their test files and no test waits."""
        got = self.sql('store', 'select count(key),sum(pending is not null) from test_file_keys')
        return bool(got) and got[0][0] >= 3 * FILES and not got[0][1]

    def linted(self):
        return dict(self.sql('lint', "select s.worktree_id||' '||c.path,s.judged_key from states s join checks c on c.id=s.check_id "
                                     "where s.outcome!='pending' and not s.stale and s.judged_key is not null"))

    def idle(self, until):
        last, since = None, now()
        while now() < until:
            seen = recorder.signature(self.state)
            if last is None or recorder.apart(last, seen) > STIR:
                last, since = seen, now()
            elif now() - since >= QUIET:
                return True
            sleep(.1)
        return False

    def sample(self):
        with open('/proc/stat') as f:
            cpu = [int(x) for x in f.readline().split()[1:9]]
        wrote = 0
        for d in os.scandir('/proc'):
            with contextlib.suppress(OSError, ValueError):
                if d.name.isdigit():
                    line = Path(d.path, 'cmdline').read_bytes().replace(b'\0', b' ').decode(errors='replace')
                    if str(self.p.base) in line and '/there/' not in line and processes.DAEMON.search(line):
                        wrote += int(re.search(r'wchar: (\d+)', Path(d.path, 'io').read_text())[1])
        return time.monotonic_ns(), processes.live(), cpu, wrote

    # ---- one step
    def step(self, name, do=None, least=0, most=60, done=lambda: True, expect=None, meanwhile=None):
        """Runs `do`, lets the sessions go on for `least` seconds and until `done`, then waits for the daemon to rest."""
        if now() - self.began > LIMIT:
            self.steps.append(dict(name=name, skipped=True))
            return
        before, first, start = self.sample(), len(self.heard), now()
        self.saved = start
        end = min(start + most, self.began + LIMIT + 60)
        if do:
            do()
        told, n, rounds, finished = {}, 0, 0, False
        while now() < end:
            if do:                              # nobody works during a rest
                self.look(self.p.trees[0], 'src/only.mjs')
                rounds += 1
                if rounds % 4 == 0:             # the other two sessions work less
                    for t in self.p.trees[1:]:
                        self.look(t, 'src/m01.mjs')
                for _ in range(4):              # one tool call in two seconds
                    if meanwhile:
                        meanwhile(n)
                    n += 1
                    sleep(.5)
            else:
                sleep(1)
            for at, tree, outcome, what in self.heard[first:]:
                if expect and tree == 'w1' and outcome == expect and TITLE in what:
                    told.setdefault(TITLE, round(at - self.saved, 1))
            finished = done() and (not expect or bool(told))
            if now() - start >= least and finished:
                break
        settled = self.idle(end + 10) if do else True
        after = self.sample()
        spent = [b - a for a, b in zip(before[2], after[2])]
        news = [(tree, outcome, what) for _, tree, outcome, what in self.heard[first:]]
        right = [x for x in news if expect and x[:2] == ('w1', expect) and TITLE in x[2]]
        self.steps.append(dict(
            name=name, seconds=round(now() - start, 1), settled=finished and settled, saves=n if meanwhile else 0, told=told, missing=[TITLE] if expect and not told else [],
            wrong=[' '.join(x) for x in news if x not in right] + [f'told {len(right)} times: {TITLE}'] * (len(right) > 1),
            daemon_wrote=max(0, after[3] - before[3]), steal=round(100 * spent[7] / max(1, sum(spent)), 1),
            busy=round(100 - 100 * (spent[3] + spent[4]) / max(1, sum(spent)), 1), marks=(before[:2], after[:2])))
        print(name, {k: v for k, v in self.steps[-1].items() if k != 'marks'}, flush=True)

    def all(self):
        p, (one, *_) = self.p, self.p.trees
        def start():
            for t in p.trees:
                p.sq(t, 'start')
                self.hook(t, 'SessionStart', source='startup')
        def everything():
            known = self.sql('store', "select count(*) from known_states where validity='current'")
            return self.listed() and bool(known) and known[0][0] >= CHECKS and len(self.linted()) >= 3 * FILES
        self.step('start', start, 15, 150, everything)
        remote = [x.strip() for x in p.sq(one, 'status', '--full', ok=False).splitlines() if 'Remote:' in x]
        print(remote, self.sql('store', "select worktree_id,validity,outcome,count(*) from known_states group by 1,2,3"), flush=True)
        if not any('awake' in x for x in remote):
            raise RuntimeError(f'the other machine is not in use: {remote}')
        self.step('rest', None, 60, 60)
        scene = os.environ['SCENE']
        self.mine = (self.sql('store', 'select id from worktrees where root=?', str(one)) or [('?',)])[0][0]
        over, seen = threading.Event(), [0]
        def watch():
            """The most files of w1 that were without a key at one time."""
            with contextlib.closing(sqlite3.connect(f'file:{self.state}/store.sqlite?mode=ro', uri=True, timeout=5)) as db:
                while not over.is_set():
                    with contextlib.suppress(sqlite3.OperationalError):
                        n = db.execute('select count(*) from test_file_keys where worktree_id=? and key is null', (self.mine,)).fetchone()[0]
                        seen[0] = max(seen[0], n)
                    over.wait(.01)
        def session(tree, n):
            """Tool calls every two seconds; in 'full' also turns and edits of its own."""
            while not over.is_set():
                if scene == 'full' and n % 6 == 0:
                    self.hook(tree, 'UserPromptSubmit', prompt='go on')
                self.hook(tree, 'PreToolUse', tool_name='Bash', tool_input=dict(command='ls'))
                self.hook(tree, 'PostToolBatch', tool_calls=[dict(tool_name='Bash', tool_use_id=str(uuid.uuid4()), tool_input=dict(command='ls'))])
                if scene == 'full' and n % 6 == 3:
                    f = tree / 'src/m07.mjs'
                    text = f.read_text()
                    f.write_text(text.rstrip() + ' // more\n')
                    self.hook(tree, 'PostToolBatch', tool_calls=[dict(tool_name='Edit', tool_use_id=str(uuid.uuid4()), tool_input=dict(file_path=str(f), old_string=text, new_string=text))])
                if scene == 'full' and n % 6 == 5:
                    self.hook(tree, 'Stop', stop_hook_active=False)
                n += 1
                over.wait(2)
        work = [threading.Thread(target=watch)]
        work += [threading.Thread(target=session, args=(t, i * 3)) for i, t in enumerate(p.trees[1:])] if scene != 'quiet' else []
        without = []
        def ten():
            for t in work:
                t.start()
            try:
                for n in range(10):
                    seen[0] = 0
                    self.edit(one, 'src/m01.mjs', 'value = 1;', 'value = 1; /* again */')
                    end = now() + 30
                    sleep(2)
                    while now() < end and not self.listed():
                        sleep(.5)
                    without.append(seen[0])
                    print('EDIT', n, 'files without a key', seen[0], flush=True)
                    for _ in range(3):
                        self.look(one, 'src/only.mjs')
                        sleep(2)
            finally:
                over.set()
                for t in work:
                    t.join()
        self.took.clear()
        self.step('ten edits', ten, 5, 200, self.listed)
        ms = sorted(x[2] for x in self.took)
        print('RESULT', json.dumps(dict(label=self.label, scene=scene, without=without, narrow=sum(n <= 8 for n in without),
              hooks=len(ms), median=ms[len(ms) // 2], p95=ms[len(ms) * 95 // 100], longest=ms[-1], slowest=sorted(self.took, key=lambda x: -x[2])[:4])), flush=True)

    def main(self):
        for said in self.p.make():
            print(said[:200], flush=True)
        print(f'project ready after {now() - self.began:.0f}s', flush=True)
        self.state.mkdir(exist_ok=True)
        stop = self.out / 'stop'
        trace = processes.Trace(self.out)
        follow = sp.Popen([sys.executable, '-B', Path(__file__).with_name('recorder.py'), self.state, self.out, stop])
        self.began = now()
        error = None
        try:
            self.all()
        except Exception:
            error = traceback.format_exc()[-1500:]
        finally:
            version = self.p.sq(self.p.trees[0], '--version', ok=False)
            stop.touch()
            lost = follow.wait(30)
            trace.stop()
            for t in self.p.trees:
                self.p.sq(t, 'stop', ok=False)
            shutil.copytree(self.state / 'logs', self.out / 'logs', dirs_exist_ok=True) if (self.state / 'logs').exists() else None
        if lost:
            error = error or 'the recorder ended with an error'
        self.costs_ = self.costs()
        print('COST', json.dumps([{k: s.get(k) for k in ('name', 'seconds', 'rows', 'tables', 'longest_lock', 'daemon_wrote', 'settled')} for s in self.costs_ if s['name'] == 'ten edits']), flush=True)
        return dict(label=self.label, version=version, error=error, hooks=dict(self.hooks), cpu=cpu_model(), steps=self.costs_)

    def costs(self):
        trace = processes.read(self.out / 'processes.txt', str(self.p.base))
        writes = list(rows.changes(self.out, self.state))
        locks = json.loads((self.out / 'locks.json').read_text())
        for s in self.steps:
            if 'marks' not in s:
                continue
            before, after = s.pop('marks')
            mine = [x for x in writes if before[0] < x[0] <= after[0]]
            tables = sum((x[2] for x in mine), collections.Counter())
            cpu, starts = processes.between(*trace, before, after)
            held = [(round((b - a) / 1e6), store) for store, a, b in locks if a < after[0] and b > before[0]]
            s.update(rows=tables.total(), tables=dict(tables.most_common(8)), log_bytes=sum(x[3] for x in mine) * recorder.PAGE,
                     unseen=sum(x[4] for x in mine), cpu=cpu, starts=starts, children=sum(starts.get('child', {}).values()), longest_lock=max(held, default=(0, '')))
        return self.steps


def cpu_model():
    names = re.findall(r'model name\s*: (.*)', Path('/proc/cpuinfo').read_text())
    return f'{names[0]} x{len(names)}'


if __name__ == '__main__':
    label, package, work, result = sys.argv[1], *(Path(x).resolve() for x in sys.argv[2:5])
    got = Check(label, package, work).main()
    result.write_text(json.dumps(got, indent=1) + '\n')
    print(json.dumps(got, indent=1))
    sys.exit(2 if got['error'] else 0)

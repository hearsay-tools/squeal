# Independent review of 032-1170. One private world per route, in RUNNER_TEMP only.
import json, os, pathlib, re, shutil, signal, subprocess as sp, sys, tempfile, threading, time
SRC = os.getcwd(); MAC = sys.platform == 'darwin'; RT = os.path.realpath(os.environ['RUNNER_TEMP'])
STAGE = os.path.realpath('stage'); OLD = os.path.realpath('stable')
T0 = time.time(); FAILS = []
def say(*a): print(f'[{time.time()-T0:7.2f}]', *a, flush=True)
def expect(ok, what):
    say('OK  ' if ok else 'RED ', what)
    if not ok: FAILS.append(what)
def clip(s, n=700): return s if len(s) <= n else s[:n] + ' ...'

class World:
    def __init__(w, name, plugins=None, watcher=True):
        w.dir = tempfile.mkdtemp(prefix='w', dir=RT); w.home = w.dir + '/h'; w.plugins = plugins or SRC
        for d in ('h', 'h/.codex', 'bin', 'srv', 'tool', 'hub/.claude-plugin', 'hub/.agents/plugins', 'tmp', 'p'): os.makedirs(f'{w.dir}/{d}')
        os.mkdir(w.dir + '/run', 0o700)
        for t in ('claude', 'codex'): os.symlink(f'{RT}/tools/node_modules/.bin/{t}', f'{w.dir}/bin/{t}')
        w.env = {k: v for k, v in os.environ.items() if k in ('LANG', 'USER', 'LOGNAME', 'SHELL')}
        w.env.update(HOME=w.home, CODEX_HOME=w.home + '/.codex', TMPDIR=w.dir + '/tmp', XDG_RUNTIME_DIR=w.dir + '/run', DISABLE_AUTOUPDATER='1',
            PATH=f"{w.home}/.local/bin:{w.dir}/bin:{os.environ['PATH']}", SQUEAL_MARKETPLACE='http://127.0.0.1:8765/hub.git', GIT_CONFIG_NOSYSTEM='1')
        if MAC and watcher:
            os.makedirs(w.home + '/node_modules/@parcel'); os.symlink(SRC + '/node_modules/@parcel/watcher', w.home + '/node_modules/@parcel/watcher')
        for k, v in (('user.email', 'probe@example.com'), ('user.name', 'probe'), ('init.defaultBranch', 'main')): w.sh('git', 'config', '--global', k, v)
        for r in ('tool', 'hub'): w.sh('git', 'init', '-q', cwd=f'{w.dir}/{r}'); os.symlink(f'{w.dir}/{r}/.git', f'{w.dir}/srv/{r}.git')
        w.mode('ok'); w.bg = []; w.native = w.home + '/.local/share/squeal/native'
        w.spawn(['node', SRC + '/docs/specifications/001-core-loop/research/probes/release-hub/git-http.mjs', w.dir + '/srv', '8765'])
        w.spawn([sys.executable, SRC + '/scripts/r1170/mirror.py', '8766', STAGE, w.dir + '/mode', w.dir + '/mirror.log'])
        w.net = dict(SQUEAL_INSTALL_SH=f'file://{STAGE}/install.sh', SQUEAL_RELEASE_SOURCE='http://127.0.0.1:8766', NODE_OPTIONS=f'--require={SRC}/scripts/r1170/fetch.cjs', R_LATEST=STAGE)
        p = w.dir + '/p'; w.p = p; w.sh('git', 'init', '-q', cwd=p); os.mkdir(p + '/node_modules')
        w.put('package.json', '{"name":"probe","private":true,"type":"module"}')
        w.put('.gitignore', 'node_modules\n')
        w.put('squeal.config.json', '{"nodeTest":[{"name":"probe","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}')
        w.put('a.mjs', 'export const a = 1;\n'); w.put('a.test.mjs', 'import test from "node:test"; import {a} from "./a.mjs"; test("flip",()=>{ if (a!==1) throw Error("NEWFAIL"); });\n')
        w.put('old.test.mjs', 'import test from "node:test"; test("before",()=>{ throw Error("OLDFAIL"); });\n')
        w.sh('git', 'add', '.', cwd=p); w.sh('git', 'commit', '-qm', 'fixture', cwd=p)
        w.sh('git', 'worktree', 'add', '-q', w.dir + '/b', cwd=p); os.mkdir(w.dir + '/b/node_modules')
        import socket
        for port in (8765, 8766):
            for _ in range(100):
                try: socket.create_connection(('127.0.0.1', port), 1).close(); break
                except OSError: time.sleep(.1)
            else: raise SystemExit(f'no server on {port}')
        say('WORLD', name)
    def mode(w, m): open(w.dir + '/mode', 'w').write(m)
    def put(w, name, text, tree=None):
        f = f'{tree or w.p}/{name}'; open(f + '.new~', 'w').write(text); os.replace(f + '.new~', f)
    def spawn(w, cmd, **k):
        p = sp.Popen(cmd, env=w.env, stdin=sp.DEVNULL, stdout=sp.DEVNULL, stderr=sp.DEVNULL, **k); w.bg.append(p); return p
    def sh(w, *cmd, cwd=None, env={}, check=True, timeout=400, show=False):
        t = time.time()
        r = sp.run(cmd, cwd=cwd or getattr(w, 'p', w.dir), env={**w.env, **env}, stdin=sp.DEVNULL, stdout=sp.PIPE, stderr=sp.STDOUT, text=True, timeout=timeout)
        if show or (check and r.returncode): say(f'$ {" ".join(cmd)[-150:]} -> {r.returncode} in {time.time()-t:.1f}s\n' + clip(r.stdout, 1800))
        if check and r.returncode: raise SystemExit(f'setup failed: {cmd}')
        return r
    def squeal(w, *a, **k):
        # Only an update needs the answers of fetch.cjs. A daemon must not inherit NODE_OPTIONS.
        env = {**w.net, **k.pop('env', {})}
        if a[0] != 'update' and 'R_ARCH' not in w.net: env.pop('NODE_OPTIONS', None)
        return w.sh('squeal', *a, **{'check': False, 'show': True, **k, 'env': env})
    def hook_files(w):
        import hashlib
        return {str(f)[len(w.home):]: hashlib.sha256(f.read_bytes()).hexdigest()[:12] for f in sorted(pathlib.Path(w.home + '/.codex/plugins/cache').rglob('hooks.json'))}
    def pin(w, root, v):
        shutil.rmtree(w.dir + '/tool/plugins', ignore_errors=True)
        for h in ('claude-code', 'codex'): shutil.copytree(f'{root}/plugins/{h}', f'{w.dir}/tool/plugins/{h}', symlinks=True, ignore=shutil.ignore_patterns('node_modules'))
        t = w.dir + '/tool'; w.sh('git', 'add', '-Af', '.', cwd=t); w.sh('git', 'commit', '-qm', v, '--allow-empty', cwd=t); w.sh('git', 'branch', '-f', 'pin-' + v, cwd=t)
        sha = w.sh('git', 'rev-parse', 'HEAD', cwd=t).stdout.strip()
        for d in ('.claude-plugin', '.agents/plugins'):
            m = json.load(open(f'{SRC}/{d}/marketplace.json')); m['name'] = 'hearsay'; s = m['plugins'][0]
            s['source'] = dict(source='git-subdir', url='http://127.0.0.1:8765/tool.git', path=s['source'][2:], ref='pin-' + v, sha=sha)
            json.dump(m, open(f'{w.dir}/hub/{d}/marketplace.json', 'w'))
        w.sh('git', 'add', '.', cwd=w.dir + '/hub'); w.sh('git', 'commit', '-qm', v, '--allow-empty', cwd=w.dir + '/hub')
    def install_old(w):
        w.pin(OLD, '0.1.812'); w.sh('sh', OLD + '/install.sh')
        expect(w.version() == '0.1.812', 'starts from the real 0.1.812')
    def refresh(w):
        w.pin(w.plugins, '0.2.0')
        for c in (['claude', 'plugin', 'marketplace', 'update', 'hearsay'], ['claude', 'plugin', 'update', 'squeal@hearsay'], ['codex', 'plugin', 'marketplace', 'upgrade', 'hearsay']): w.sh(*c, env=w.net)
        say('REFRESHED to', w.root())
    def version(w, **k): return w.sh('squeal', '--version', check=False, **k).stdout.strip().split('\n')[-1]
    def root(w): return json.load(open(w.home + '/.claude/plugins/installed_plugins.json'))['plugins']['squeal@hearsay'][0]['installPath']
    def state(w):
        n = pathlib.Path(w.native); cur = os.readlink(n/'current') if (n/'current').is_symlink() else None
        got = lambda f: (n/f).read_text()[:90] if (n/f).is_file() else None
        return dict(current=cur, pending=(n/'pending.json').exists(), previous=(n/'previous.json').exists(), pin=got('rollback-pin'), target=got('rollback-target'))
    def installer(w): return [int(l.split()[0]) for l in sp.run(['ps', '-axww', '-o', 'pid=,command='], capture_output=True, text=True).stdout.splitlines() if any(x in l for x in ('--bootstrap', '--recover', 'm.install(')) and 'ps -axww' not in l]
    def settle(w, limit=200):
        t = time.time(); time.sleep(.3)
        while w.installer() and time.time() - t < limit: time.sleep(.2)
        say(f'INSTALLER gone after {time.time()-t:.1f}s', w.state()); return time.time() - t
    def owners(w):
        found = []
        for row in sp.run(['ps', '-axww', '-o', 'pid=,command='], capture_output=True, text=True).stdout.splitlines():
            if (' daemon ' not in row and ' --serve-live' not in row) or w.dir not in row: continue
            pid, cmd = row.split(None, 1)
            files = sp.run(['lsof', '-nP', '-p', pid, '-Fn'], capture_output=True, text=True).stdout.splitlines()
            locks = sorted({f.split('/squeal/')[-1] for f in files if '/.git/squeal/locks/' in f or f.endswith('/.git/squeal/daemon-lifetime.lock')})
            if locks: found.append(('rust ' + (re.search(r'versions/([^/]+)/', cmd) or ['', '?'])[1] if '/versions/' in cmd and '/bin/squeal' in cmd else 'ts', pid, locks))
        say('OWNERS', found); return found
    def one_owner(w, kind, per_tree=1):
        # 0.1.812 has one daemon for each worktree, the Rust program one for the clone.
        o = w.owners()
        for _ in range(10):  # The hook just before this starts a daemon and does not wait for its lock.
            if o: break
            time.sleep(.5); o = w.owners()
        locks = [l for x in o for l in x[2] if not l.endswith('-journal')]
        expect(o and all(x[0] == kind for x in o) and len(locks) == len(set(locks)) and (kind == 'ts' or len(o) == 1), f'one owner for each lock, all {kind}')
    def close(w):
        say('MIRROR', open(w.dir + '/mirror.log').read().strip()[-600:] if os.path.exists(w.dir + '/mirror.log') else 'unused')
        for f in w.bg: f.kill()
        for row in sp.run(['ps', '-axww', '-o', 'pid=,command='], capture_output=True, text=True).stdout.splitlines():
            if w.dir in row and str(os.getpid()) != row.split()[0]:
                try: os.kill(int(row.split()[0]), 9)
                except OSError: pass
        time.sleep(.5); sp.run(['chmod', '-R', 'u+w', w.dir]); shutil.rmtree(w.dir, ignore_errors=True)

class Session:
    """A session keeps the plugin folder it loaded. Hooks run as the harness runs them, with its timeouts."""
    def __init__(s, w, name, tree=None, harness='claude', attended=True):
        s.w, s.name, s.tree, s.h, s.log, s.waiters, s.ms, s.ends = w, name, tree or w.p, harness, [], [], [], []
        s.env = {**w.env, **w.net}
        if harness == 'claude':
            s.env.pop('NODE_OPTIONS'); s.root = w.root()
            s.env.update(CLAUDE_PLUGIN_ROOT=s.root, CLAUDE_PROJECT_DIR=s.tree, CLAUDE_CODE_SESSION_ID=name, CLAUDE_CODE_SESSION_ATTENDED='1' if attended else '0', CLAUDE_CODE_ENTRYPOINT='cli' if attended else 'sdk-cli')
        else:
            s.root = w.home + '/.codex/plugins/cache/hearsay/squeal/1.0.4'
            s.env.update(PLUGIN_ROOT=s.root, PLUGIN_DATA=w.home + '/.codex/plugins/data/squeal-hearsay')
        s.hooks = json.load(open(s.root + '/hooks/hooks.json'))['hooks']
    def fire(s, event, **extra):
        if s.h == 'claude': extra['transcript_path'] = s.w.dir + '/none'  # Codex takes another file name for a side thread.
        payload = json.dumps(dict(cwd=s.tree, session_id=s.name, hook_event_name=event, source='startup', prompt='go', turn_id='t', stop_hook_active=False,
            permission_mode='default', tool_name='Bash', tool_input={'command': 'true'}, tool_response={}, tool_calls=[], **extra))
        run = []
        for hook in [h for g in s.hooks.get(event, []) for h in g['hooks']]:
            cmd = [os.path.expandvars(x) if '$' not in x else x.replace('${CLAUDE_PLUGIN_ROOT}', s.root) for x in [hook['command'], *hook['args']]] if 'args' in hook else ['sh', '-c', hook['command']]
            out = tempfile.TemporaryFile('w+', dir=s.w.dir); err = tempfile.TemporaryFile('w+', dir=s.w.dir)
            t = time.time()
            try: p = sp.Popen(cmd, cwd=s.tree, env=s.env, stdin=sp.PIPE, stdout=out, stderr=err, text=True)
            except OSError as e: s.log.append(f'{event}: {e}'); say('HOOK FAILED', s.name, event, e); continue
            try: p.stdin.write(payload); p.stdin.close()
            except OSError: pass
            if hook.get('asyncRewake'): s.waiters.append((p, err)); continue
            run.append((p, out, err, t, hook['timeout'], cmd[-1].split('/')[-1]))
        text = ''
        for p, out, err, t, limit, name in run:
            try: p.wait(max(.01, limit - (time.time() - t)))
            except sp.TimeoutExpired: p.kill(); p.wait(); say('HOOK TIMEOUT', s.name, event, name); FAILS.append(f'hook timeout {s.name} {event}')
            ms = int(1000 * (time.time() - t)); s.ms.append((event, ms))
            out.seek(0); err.seek(0); o, e = out.read().strip(), err.read().strip()
            if o or e or p.returncode: say(f'HOOK {s.name} {event} {ms}ms rc={p.returncode}', clip(o, 900), ('STDERR ' + clip(e, 300)) if e else '')
            text += o + e
        s.log.append(text); return text
    def woken(s):
        """Text of each ended idle waiter. Claude Code wakes the agent with it, and the next Stop arms another."""
        text = ''
        for w in s.waiters[:]:
            if w[0].poll() is None: continue
            s.waiters.remove(w); w[1].seek(0); t = w[1].read().strip(); s.ends.append(w[0].returncode)
            say(f'WAITER {s.name} ended rc={w[0].returncode}', clip(t)); text += t
        s.log.append(text); return text
    def told(s, what): return sum(t.count(what) for t in s.log)
    def slowest(s): return max((m for _, m in s.ms), default=0)
    def end(s):
        for p, _ in s.waiters: p.kill(); p.wait()
        s.waiters = []

FAILTXT, PASSTXT = 'a.test.mjs', 'FAIL -> PASS'
def fails(s): return s.told('NEWFAIL')
def poll(sessions, seconds, until=None):
    t = time.time()
    while time.time() - t < seconds:
        for s in sessions:
            s.fire('PostToolBatch' if s.h == 'claude' else 'PostToolUse'); s.woken()
        if until and until(): return True
        time.sleep(1.5)
    return False

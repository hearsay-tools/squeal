import sys; from probe import *
NEW = '0.2.0'
def begin(w, waiters=True, start=True):
    w.install_old()
    a, b, x = Session(w, 'A', attended=waiters), Session(w, 'B', w.dir + '/b', attended=waiters), Session(w, 'X', harness='codex')
    for s in (a, b, x): s.fire('SessionStart')
    if start:
        w.squeal('start'); w.squeal('status', '--wait', '20000'); w.squeal('status', '--wait', '20000', cwd=w.dir + '/b')
    for s in (a, b, x): s.fire('UserPromptSubmit'); s.fire('PostToolBatch' if s.h == 'claude' else 'PostToolUse')
    return a, b, x
def by_hand(w):
    return w.sh('sh', w.root() + '/dist/install.sh', '--bootstrap', '--version', NEW, env=w.net, check=False, show=True)
def switched(w): return w.state()['current'] == 'versions/0.2.0' and not w.state()['pending']

def work(waiters):
    """Two worktrees, three open sessions, edits throughout, one old failure and one made during the switch."""
    w = World(f'work waiters={waiters}'); a, b, x = begin(w, waiters); every = [a, b, x]
    say('told before the switch', {s.name: s.told('OLDFAIL') for s in every}); w.owners(); hooks = w.hook_files(); say('CODEX HOOK FILES', hooks)
    for s in every: s.fire('Stop')
    say('waiters alive', {s.name: [p.pid for p, _ in s.waiters if p.poll() is None] for s in every})
    stop = threading.Event()
    def edit():
        i = 0
        while not stop.wait(.4):
            i += 1; w.put('note.txt', str(i)); w.put('note.txt', str(i), w.dir + '/b')
    threading.Thread(target=edit, daemon=True).start()
    w.refresh(); t = time.time(); n = Session(w, 'N', attended=waiters); n.fire('SessionStart'); every.append(n)
    time.sleep(1); w.put('a.mjs', 'export const a = 2;\n'); say('FAILURE MADE')
    ok = poll(every, 75, lambda: switched(w)); say(f'switched={ok} {time.time()-t:.1f}s after SessionStart', w.state())
    expect(ok, 'the new default is in use within 75 s of the first new session')
    poll(every, 12); w.owners(); say('NEWFAIL told', {s.name: fails(s) for s in every})
    if not ok:
        by_hand(w); n2 = Session(w, 'N2'); n2.fire('SessionStart'); every.append(n2); w.settle(); poll(every, 4)
        expect(switched(w), 'a second new session gets the default')
        say('CONTROL: end the idle waiters'); [s.end() for s in every]
        n3 = Session(w, 'N3', attended=False); n3.fire('SessionStart'); w.settle(); every = [n3]
        for s in (a, b, n): s.fire('PostToolBatch')
        expect(switched(w), 'control: without idle waiters it switches')
    w.squeal('status', '--wait', '20000'); stop.set(); w.one_owner('rust 0.2.0')
    for s in (a, x, n):
        # Rust registers each open session of 0.1 once (retire_legacy_consumers). That status lists every known failure, also one that 0.1 has told.
        news = [t for t in s.log if 'NEWFAIL' in t]; again = [t for t in news[1:] if 'registered at revision' in t]; say(s.name, 'told', len(news), 'of which repeated in the status at its registration', len(again))
        expect(len(news) - len(again) == 1 and len(again) <= 1, f'{s.name} is told of the new failure once ({len(news)}, {len(again)} in a registration)')
    expect(w.hook_files() == hooks and hooks, 'the installed Codex hook definitions did not change')
    x2 = Session(w, 'X2', harness='codex'); x2.fire('SessionStart'); time.sleep(3); x2.fire('UserPromptSubmit'); expect(x2.told('OLDFAIL') >= 1, 'a new Codex session is registered')
    w.put('a.mjs', 'export const a = 1;\n'); poll([a, x, n, x2], 8)
    for s in (a, x, n): expect(s.told(PASSTXT) == 1, f'{s.name} is told of the recovery once ({s.told(PASSTXT)})')
    say('SLOWEST HOOKS ms', {s.name: s.slowest() for s in (a, b, x, n)}); w.close()

def three():
    """Three idle attended sessions with a live waiter each. None of them runs a hook during the switch."""
    w = World('three idle sessions'); a, b, x = begin(w, True); c = Session(w, 'C'); c.fire('SessionStart'); c.fire('UserPromptSubmit'); old = [a, b, c]
    for s in old: s.fire('Stop')
    time.sleep(3); [s.woken() for s in old]
    alive = {s.name: [p.pid for p, _ in s.waiters if p.poll() is None] for s in old}; say('WAITERS', alive); expect(all(len(v) == 1 for v in alive.values()), 'each of the three has one live waiter')
    for s in old: s.ends.clear()
    w.refresh(); t = time.time(); n = Session(w, 'N'); text = n.fire('SessionStart'); expect('Installing Squeal' in text, 'the new session is told')
    w.put('a.mjs', 'export const a = 2;\n'); w.put('a.mjs', 'export const a = 2;\n', w.dir + '/b')
    while time.time() - t < 75 and not switched(w): time.sleep(.2)
    say(f'SWITCHED {switched(w)} after {time.time()-t:.1f}s'); expect(switched(w), 'the switch works beside three live waiters')
    w.settle(); [s.woken() for s in old]; say('ENDS', {s.name: s.ends for s in old})
    w.squeal('status', '--wait', '20000'); w.squeal('status', '--wait', '20000', cwd=w.dir + '/b')
    every = old + [n]
    for s in every: s.fire('UserPromptSubmit')
    for s in every: s.fire('PostToolBatch')
    [s.woken() for s in every]
    for s in every: expect(fails(s) == 1, f'{s.name} hears of the failure during the switch once ({fails(s)})')
    for t2 in (None, w.dir + '/b'): w.put('a.mjs', 'export const a = 1;\n', t2)
    poll(every, 8)
    for s in every: expect(s.told(PASSTXT) == 1, f'{s.name} hears of the recovery once ({s.told(PASSTXT)})')
    # A waiter wakes its session only for tests that still run when the turn ends, so the test gets slow and the turn ends inside it.
    slow = 'import test from "node:test"; import {a} from "./a.mjs"; test("flip", async()=>{ await new Promise(r=>setTimeout(r,6000)); if (a!==1) throw Error("NEWFAIL"); });\n'
    for t2 in (None, w.dir + '/b'): w.put('a.test.mjs', slow, t2)
    time.sleep(1); poll(every, 14)
    for s in every: s.ends.clear()
    for t2 in (None, w.dir + '/b'): w.put('a.mjs', 'export const a = 3;\n', t2)
    time.sleep(2)
    for s in every: s.fire('Stop')
    t = time.time()
    while time.time() - t < 40 and not all(fails(s) >= 2 for s in every): [s.woken() for s in every]; time.sleep(.3)
    say('WOKEN', {s.name: (s.ends, fails(s)) for s in every})
    for s in every: s.fire('PostToolBatch')
    for s in every: expect(2 in s.ends and fails(s) == 2, f'{s.name} is woken from idle with the next failure, once ({fails(s)-1})')
    w.one_owner('rust 0.2.0'); w.close()

def net():
    w = World('net'); a, b, x = begin(w, False); w.refresh()
    for mode in ('404', 'cut', 'corrupt', 'hang', 'proxydown', 'slow:125000'):
        say('=====', mode); w.mode('ok' if mode == 'proxydown' else mode); s = Session(w, 'N' + mode, attended=False)
        if mode == 'proxydown': s.env.update(http_proxy='http://127.0.0.1:9', https_proxy='http://127.0.0.1:9')
        text = s.fire('SessionStart'); expect('ot watching tests' in text, f'{mode}: the session is told it is not watched')
        w.settle(); st = w.state(); expect(not st['current'] and not st['pending'], f'{mode}: nothing is half installed')
        a.fire('PostToolBatch'); w.one_owner('ts')
        if mode in ('404', 'corrupt'): r = w.squeal('status'); expect(r.returncode != 0 and 'failed' in r.stdout, f'{mode}: the command says why')
        say('LEFT', sp.run(f"find {w.dir}/tmp {w.home}/.local/share -maxdepth 5 -name '*squeal-*'", shell=True, capture_output=True, text=True).stdout.split())
    w.mode('slow:625000'); s = Session(w, 'N5M', attended=False); s.fire('SessionStart'); took = w.settle()
    expect(switched(w), f'5 Mbit/s installs ({took:.0f}s)'); s.fire('UserPromptSubmit'); w.squeal('status', '--wait', '20000'); w.one_owner('rust 0.2.0'); w.close()

def fs():
    w = World('fs'); a, b, x = begin(w, False); w.refresh(); share = w.home + '/.local/share'; os.makedirs(share, exist_ok=True)
    def attempt(name):
        s = Session(w, 'N' + name, attended=False); t = s.fire('SessionStart'); w.settle(); by_hand(w)
        expect(not switched(w) and not w.state()['pending'], f'{name}: nothing is half installed'); a.fire('PostToolBatch'); w.one_owner('ts')
    if not MAC:
        for name, at in (('full-data', share), ('full-tmp', w.dir + '/tmp')):
            sp.run(['sudo', 'mount', '-t', 'tmpfs', '-o', f'size=24m,uid={os.getuid()},mode=700', 'tmpfs', at], check=True)
            attempt(name); sp.run(['sudo', 'umount', '-l', at], check=True)
    os.chmod(share, 0o555); attempt('readonly-data'); os.chmod(share, 0o755)
    os.makedirs(w.home + '/.cache', exist_ok=True); shutil.rmtree(w.home + '/.cache'); os.close(os.open(w.home + '/.cache', os.O_CREAT))
    say('===== two sessions at once'); n, m = Session(w, 'N1', attended=False), Session(w, 'N2', w.dir + '/b', attended=False)
    ts = [threading.Thread(target=s.fire, args=('SessionStart',)) for s in (n, m)]; [t.start() for t in ts]; [t.join() for t in ts]; w.settle()
    expect(switched(w), 'two sessions at once: installed'); [s.fire('UserPromptSubmit') for s in (n, m)]
    w.squeal('status', '--wait', '20000'); w.one_owner('rust 0.2.0'); say('N1 told', n.log[-1][:200]); use(w, n, 'first of two sessions'); w.close()

def proxy():
    w = World('proxy'); a, b, x = begin(w, False); w.refresh(); n = Session(w, 'N', attended=False)
    n.env.update(SQUEAL_RELEASE_SOURCE='http://localhost:1/r', http_proxy='http://127.0.0.1:8766'); n.fire('SessionStart'); w.settle()
    expect(switched(w), 'installs through a proxy'); w.close()

def oldupdate():
    """The user types squeal update on 0.1.812, with three sessions open and no idle waiter."""
    w = World('squeal update on 0.1.812'); a, b, x = begin(w, False); w.pin(SRC, NEW); hooks = w.hook_files(); u = w.squeal('update'); say('after the command', w.state()); expect(u.returncode == 0, 'squeal update ends well')
    w.put('a.mjs', 'export const a = 2;\n'); poll([a, x], 6); t = time.time(); r = w.squeal('status', '--wait', '20000'); say(f'first command after it took {time.time()-t:.1f}s'); expect(switched(w), 'the first command finishes the switch')
    poll([a, x], 6); w.one_owner('rust 0.2.0')
    for s in (a, x): expect(fails(s) >= 1, f'{s.name} is told of the failure ({fails(s)})')
    expect(w.hook_files() == hooks, 'the installed Codex hook definitions did not change'); w.close()

def power(w):
    """What a computer that loses power leaves: no process runs its exit code."""
    for row in sp.run(['ps', '-axww', '-o', 'pid=,command='], capture_output=True, text=True).stdout.splitlines():
        pid, cmd = row.split(None, 1)
        if any(x in cmd for x in ('--bootstrap', '--recover', 'm.install(')) or (w.dir in cmd and (' daemon ' in cmd or ' store-process' in cmd or 'serve-live' in cmd)):
            try: os.kill(int(pid), 9)
            except OSError: pass
def kill(moment):
    w = World('kill ' + moment); a, b, x = begin(w, False); w.refresh()
    if moment == 'download': w.mode('slow:2000000')
    n = Session(w, 'N', attended=False); fg = None; pend, cur = w.native + '/pending.json', w.native + '/current'
    if moment.startswith('fg'): fg = sp.Popen(['squeal', 'status'], cwd=w.p, env={**w.env, **w.net}, stdout=sp.PIPE, stderr=sp.STDOUT, text=True, start_new_session=True)
    else: n.fire('SessionStart')
    end = time.time() + 90
    while time.time() < end:
        if moment == 'download' and os.path.exists(w.dir + '/mirror.log') and 'tar.gz' in open(w.dir + '/mirror.log').read(): time.sleep(2); break
        if moment in ('pending', 'fg-int', 'fg-term') and os.path.exists(pend): break
        if moment == 'current' and os.path.lexists(cur) and os.path.exists(pend): break
    if fg: os.killpg(fg.pid, signal.SIGINT if moment == 'fg-int' else signal.SIGTERM); say('STOPPED the command', clip(fg.communicate(timeout=60)[0]))
    else: power(w)
    time.sleep(1.5); st = w.state(); say('LEFT BEHIND', st); w.mode('ok'); say('moment hit:', st['pending'] or moment == 'download')
    n2 = Session(w, 'AFTER', attended=False); n2.fire('SessionStart'); w.settle(); n2.fire('UserPromptSubmit'); a.fire('PostToolBatch'); w.owners()
    r = w.squeal('status', '--wait', '20000'); u = w.squeal('update'); n3 = Session(w, 'NEXT', attended=False); n3.fire('SessionStart'); w.settle()
    v = w.version(env=w.net); good = v in ('0.1.812', NEW) and r.returncode == 0
    expect(good, f'{moment}: after the interruption Squeal works again by itself or through squeal update (version {clip(v, 200)!r})')
    if not good:
        w.sh('sh', STAGE + '/install.sh', env=w.net, check=False, show=True); expect(w.version(env=w.net) == NEW, f'{moment}: running install.sh by hand repairs it')
    w.squeal('start'); w.squeal('status', '--wait', '20000'); w.owners(); w.close()

def runs(w): return sp.run([sys.executable, '-c', "import sqlite3,sys;c=sqlite3.connect('file:'+sys.argv[1]+'?mode=ro',uri=True);print(c.execute('select count(*),min(started_at),sum(ended_at is null) from runs').fetchone(),c.execute('pragma integrity_check').fetchone())", w.p + '/.git/squeal/store.sqlite'], capture_output=True, text=True).stdout.strip()
OFF = dict(SQUEAL_RELEASE_SOURCE='/nowhere', https_proxy='http://127.0.0.1:9', HTTPS_PROXY='http://127.0.0.1:9', NODE_OPTIONS='')
def use(w, s, tag):
    """One failure and its recovery on whatever program is selected."""
    for text, mark in (('2', 'NEWFAIL'), ('1', PASSTXT)):
        before = s.told(mark); w.put('a.mjs', f'export const a = {text}; // {tag}\n')
        poll([s], 25, lambda: s.told(mark) > before); poll([s], 3); expect(s.told(mark) == before + 1, f'{tag}: {mark} told once ({s.told(mark)-before})')
def rollback(mutant=False):
    root = None
    if mutant:
        root = RT + '/mutant'; shutil.copytree(SRC + '/plugins', root + '/plugins', symlinks=True, dirs_exist_ok=True); f = root + '/plugins/claude-code/dist/native.mjs'
        t = open(f).read(); assert t.count('pin() === "0.1.812"') == 1; open(f, 'w').write(t.replace('pin() === "0.1.812"', 'false'))
    w = World(f'rollback mutant={mutant}', root); a, b, x = begin(w, False); say('RUNS ts', runs(w)); w.refresh()
    n = Session(w, 'N', attended=False); n.fire('SessionStart'); w.settle(); expect(switched(w), 'forward 1'); n.fire('UserPromptSubmit')
    for i in range(1 if mutant else 4): use(w, n, f'rust{i}')
    for turn in (1, 2):
        say('===== back', turn, runs(w)); r = w.squeal('update', '--rollback', env=OFF); expect(r.returncode == 0, f'offline rollback {turn}')
        expect(w.version(env=OFF) == '0.1.812', f'back {turn}: 0.1.812 answers')
        t = Session(w, f'T{turn}', attended=False); t.fire('SessionStart'); y = Session(w, f'Y{turn}', harness='codex'); y.fire('SessionStart'); t.fire('UserPromptSubmit')
        w.squeal('status', '--wait', '20000', env=OFF); w.one_owner('ts'); say('RUNS after back', runs(w)); use(w, t, f'ts{turn}')
        w.refresh(); q = Session(w, f'Q{turn}', attended=False); q.fire('SessionStart'); w.settle(); q.fire('UserPromptSubmit')
        expect(w.version(env=w.net) == '0.1.812', f'back {turn}: the next plugin refresh keeps 0.1.812'); w.one_owner('ts')
        if mutant: w.close(); return
        f = w.squeal('update', env=OFF); say('FORWARD offline rc', f.returncode); expect(w.version(env=OFF) in ('0.1.812', NEW), f'forward offline {turn}: something still works')
        f = w.squeal('update'); expect(f.returncode == 0 and w.version(env=w.net) == NEW, f'forward {turn}')
        g = Session(w, f'G{turn}', attended=False); g.fire('SessionStart'); g.fire('UserPromptSubmit'); w.squeal('status', '--wait', '20000'); w.one_owner('rust 0.2.0'); use(w, g, f'again{turn}')
    w.squeal('update', '--rollback', env=OFF); r = w.squeal('update', '--rollback', env=OFF); say('a rollback of a rollback: rc', r.returncode); expect(w.version(env=OFF) == '0.1.812', 'still works after it'); w.close()

def beta():
    w = World('beta'); b256 = '0.2.0-beta.256'; old = f'{SRC}/old/{b256}'; w.install_old()
    w.sh('sh', old + '/install.sh', '--native', '--version', b256, '--yes', '--claude', '--codex', env=dict(SQUEAL_RELEASE_SOURCE=old), show=True); expect(w.version() == b256, 'on beta.256')
    a = Session(w, 'A'); a.fire('SessionStart'); a.fire('UserPromptSubmit'); w.squeal('status', '--wait', '20000'); a.fire('Stop'); w.owners(); w.refresh()
    n = Session(w, 'N'); n.fire('SessionStart'); w.settle(); expect(switched(w), 'the plugin refresh takes a beta to the default with a session open')
    if not switched(w): w.squeal('update', '--yes'); expect(switched(w), 'squeal update --yes takes it')
    n.fire('UserPromptSubmit'); a.fire('PostToolBatch'); w.squeal('status', '--wait', '20000'); w.one_owner('rust 0.2.0'); use(w, n, 'default')
    r = w.squeal('update', '--rollback', env=OFF); expect(r.returncode == 0 and w.version(env=OFF) == b256, 'back to beta.256 offline')
    n = Session(w, 'N2'); n.fire('SessionStart'); w.settle(); n.fire('UserPromptSubmit'); expect(w.version(env=w.net) == b256, 'a new session keeps it'); w.squeal('status', '--wait', '20000'); w.one_owner('rust ' + b256); use(w, n, 'beta')
    for s in (a, n): s.end()
    r = w.squeal('update', '--yes'); expect(w.version(env=w.net) == NEW, 'and forward again'); w.close()

def uninstall():
    w = World('uninstall'); w.pin(SRC, NEW); w.sh('sh', STAGE + '/install.sh', env=w.net, show=True); expect(w.version(env=w.net) == NEW, 'a fresh install')
    n = Session(w, 'N', attended=False); n.fire('SessionStart'); n.fire('UserPromptSubmit'); w.squeal('status', '--wait', '20000'); w.one_owner('rust 0.2.0')
    for i in (1, 2):
        w.sh('sh', STAGE + '/install.sh', '--uninstall', env=w.net, check=False, show=True); say('after uninstall', i, w.state(), sp.run(f'ls -A {w.native} {w.home}/.local/bin; cat {w.home}/.local/state/squeal/installed', shell=True, capture_output=True, text=True).stdout)
        w.sh('claude', 'plugin', 'list', show=True, check=False)
        try: s = Session(w, f'U{i}', attended=False)
        except Exception as e: say('no plugin left:', repr(e)); break
        s.fire('SessionStart'); w.settle(); expect(not switched(w), f'uninstall {i} is not undone by the next session')
    w.close()

def longrun():
    w = World('longrun'); a, b, x = begin(w, False)
    w.put('long.test.mjs', 'import test from "node:test"; test("long", async()=>{ await new Promise(r=>setTimeout(r,170000)); });\n'); time.sleep(6); w.squeal('status'); w.refresh()
    n = Session(w, 'N', attended=False); n.fire('SessionStart'); say('took', w.settle(260)); st = w.state(); say('after one attempt with a 170 s test running', st); w.owners()
    n2 = Session(w, 'N2', attended=False); n2.fire('SessionStart'); w.settle(260); expect(switched(w), 'the next session installs once the long test ended'); w.owners(); w.close()

def unsupported():
    w = World('unsupported'); a, b, x = begin(w, False); w.refresh(); w.net['R_ARCH'] = 'riscv64'
    n = Session(w, 'N', attended=False); n.env.update(NODE_OPTIONS=w.net['NODE_OPTIONS'], R_ARCH='riscv64'); n.fire('SessionStart'); time.sleep(2); w.settle(); n.fire('UserPromptSubmit')
    r = w.squeal('--version'); expect('0.1.812' in r.stdout.split('\n')[-2], 'unsupported keeps 0.1.812'); w.squeal('status', '--wait', '20000'); w.one_owner('ts'); use(w, n, 'unsupported')
    r = w.sh('sh', STAGE + '/install.sh', env=w.net, check=False, show=True); expect(r.returncode != 0 and '0.1.812' in r.stdout, 'the installer refuses first'); w.close()

def nowatcher():
    w = World('no @parcel/watcher', watcher=False); w.install_old(); a = Session(w, 'A', attended=False); a.fire('SessionStart'); w.squeal('start'); r = w.squeal('status', '--wait', '20000'); w.owners(); a.fire('UserPromptSubmit')
    w.refresh(); n = Session(w, 'N', attended=False); n.fire('SessionStart'); w.settle(); expect(switched(w), 'installs without it'); n.fire('UserPromptSubmit'); w.squeal('status', '--wait', '20000'); w.one_owner('rust 0.2.0'); use(w, n, 'nowatcher')
    r = w.squeal('update', '--rollback', env=OFF); say('ROLLBACK rc', r.returncode); s = Session(w, 'S', attended=False); s.fire('SessionStart'); w.squeal('status', '--wait', '10000', env=OFF); w.owners(); w.close()

def recovery():
    w = World('recovery before first resumed prompt'); a,b,x = begin(w,True)
    w.put('a.mjs','export const a = 2;\n'); poll([a,x],14,lambda: min(fails(a),fails(x))>0)
    for s in (a,x):
        s.fire('Stop'); s.woken(); expect(fails(s)==1, s.name+' saw failure before cutover')
    w.refresh(); n=Session(w,'New',attended=False); n.fire('SessionStart'); w.settle(); expect(switched(w),'did switch'); n.fire('UserPromptSubmit'); poll([n],10,lambda:fails(n)>0)
    say('NEW BEFORE FIX',n.log); expect(fails(n)==1,'new session saw failure')
    w.put('a.mjs','export const a = 1;\n'); poll([n],15,lambda:n.told(PASSTXT)>0); expect(n.told(PASSTXT)==1,'control sees recovery'); w.squeal('status','--wait','20000','a.test.mjs')
    for s in (a,x):
        s.woken(); s.fire('UserPromptSubmit')
    poll([a,x],5)
    for s in (a,x):
        say('RESUMED',s.name,s.ends,s.log); expect(s.told(PASSTXT)==1,s.name+' received closure on return')
    w.one_owner('rust 0.2.0'); w.close()

def reader():
    w = World('non-waiter read-only reader'); a,b,x=begin(w,True); a.fire('Stop'); time.sleep(1)
    locks=list(pathlib.Path(w.p+'/.git/squeal/locks').glob('waiter-*.sqlite')); say('LOCKS',locks); lock=locks[0]
    w.put('inspect.cjs', '''const fs=require('node:fs');const opened=process.argv.slice(2).map(p=>fs.openSync(p,'r')); fs.writeFileSync('ready',String(process.pid));setTimeout(()=>{},60000);''')
    proc=w.spawn(['node','--no-warnings','inspect.cjs',str(lock),a.root+'/dist/waiter.mjs'],cwd=w.p)
    time.sleep(.5); assert int(open(w.p+'/ready').read())==proc.pid
    w.refresh(); n=Session(w,'N',attended=False); n.fire('SessionStart'); w.settle(); a.woken(); say('READER',proc.pid,'exit',proc.poll(),'WAITER',a.ends); expect(proc.poll() is None,'read-only reader left alone'); w.close()

def waiting():
    w=World('two manual native lock waiters'); a,b,x=begin(w,False); w.refresh(); n=Session(w,'N',attended=False); n.fire('SessionStart'); w.settle(); n.fire('UserPromptSubmit'); w.squeal('start'); w.one_owner('rust 0.2.0')
    cmd=['node',w.root()+'/dist/cli/squeal.mjs','daemon',w.p,'--await-lock','6000']; waiting=[w.spawn(cmd,cwd=w.p) for i in range(2)]
    time.sleep(1.5); say('WAITING', [(p.pid,p.poll()) for p in waiting]); w.owners(); r=w.squeal('update','--rollback','--yes',env=OFF); say('FIRST',r.returncode,w.state(),runs(w)); w.owners()
    if r.returncode!=0:
        w.squeal('status','--wait','10000'); expect(switched(w),'still native on refusal'); say('WAITERS ENDED',[p.wait(timeout=15) for p in waiting]); w.one_owner('rust 0.2.0'); r=w.squeal('update','--rollback','--yes',env=OFF)
    say('END',r.returncode,w.state(),runs(w)); expect(r.returncode==0 and w.version(env=OFF)=='0.1.812','offline way back'); w.squeal('start',env=OFF); w.one_owner('ts'); w.close()

def keep():
    w=World('keep user-owned plugin'); w.pin(SRC,NEW); w.sh('claude','plugin','marketplace','add',w.env['SQUEAL_MARKETPLACE']); w.sh('claude','plugin','install','squeal@hearsay'); installed=w.root()
    settings=pathlib.Path(w.home+'/.claude/settings.json'); data=json.loads(settings.read_text()); data['enabledPlugins']['other@elsewhere']=False; data['theme']='dark'; settings.write_text(json.dumps(data));
    w.sh('sh', STAGE+'/install.sh',env=w.net,show=True); expect(switched(w),'installed'); w.sh('sh',STAGE+'/install.sh','--uninstall',env=w.net,show=True)
    say('KEPT',w.root(),settings.read_text()); expect(installed==w.root() and os.path.isfile(installed+'/dist/native.mjs') and data==json.loads(settings.read_text()),'preexisting Claude plugin and settings unchanged'); w.sh('codex','plugin','list',show=True,check=False); w.close()

def refused():
    w=World('one injected disk failure after waiters end'); a,b,x=begin(w,True); [s.fire('Stop') for s in (a,b)]; time.sleep(2); w.refresh()
    w.put('fault.cjs', '''const fs=require('node:fs');const rename=fs.renameSync;fs.renameSync=function(from,to,...rest){if(to.endsWith('/squeal/native/current'))throw Error('test disk failure writing current');return rename(from,to,...rest)};'''); n=Session(w,'N',attended=False); n.env['NODE_OPTIONS']='--require='+w.p+'/fault.cjs'; n.fire('SessionStart'); w.settle();
    [s.woken() for s in (a,b)]; say('WAITER ENDS',a.ends,b.ends); expect(not switched(w) and not w.state()['pending'],'injected failure restored old selection'); msg=n.fire('UserPromptSubmit'); expect('test disk failure' in msg and 'test disk failure' not in n.fire('UserPromptSubmit'),'injected fault visible once')
    for s in (a,b,x): s.fire('UserPromptSubmit')
    w.squeal('status','--wait','20000',env=OFF); w.owners()
    for tree in [w.p,w.dir+'/b']: w.put('a.mjs','export const a = 2;\n',tree)
    poll([a,b,x],12,lambda:min(map(fails,[a,b,x]))>0)
    for s in (a,b,x): expect(fails(s)==1,s.name+' heard next failure after refusal')
    w.close()

def reason():
    w=World('two sessions, previous errors'); a,b,x=begin(w,False); w.refresh(); w.mode('404'); f=pathlib.Path(w.home+'/.local/state/squeal/install.json'); f.write_text(json.dumps(dict(version='0.1.812',at=1,error='earlier-version'))); n=Session(w,'N',attended=False); m=Session(w,'M',attended=False); text=n.fire('SessionStart'); expect('earlier-version' not in text,'reject different version'); w.settle(); say('OUTCOME',f.read_text()); n.fire('UserPromptSubmit'); n.fire('UserPromptSubmit'); expect(n.told('last attempt failed')==1,'one failure on prompt')
    f.write_text(json.dumps(dict(version=NEW,at=1,error='very-old-reason'))); m.fire('SessionStart'); w.settle(); say('STALE NOTICE',m.log); w.mode('ok'); ts=[threading.Thread(target=s.fire,args=('SessionStart',)) for s in (Session(w,'R1',attended=False),Session(w,'R2',attended=False))]; [t.start() for t in ts]; [t.join() for t in ts]; w.settle(); expect(switched(w) and not f.exists(),'success clears outcome'); w.close()

def offline():
    w=World('killed during recovery and two offline commands'); a,b,x=begin(w,True); a.fire('Stop'); w.refresh(); n=Session(w,'N',attended=False); n.fire('SessionStart'); pend=w.native+'/pending.json'; end=time.time()+40
    while not os.path.exists(pend) and time.time()<end: time.sleep(.005)
    assert os.path.exists(pend); power(w); time.sleep(.5); say('KILLED',w.state()); assert os.path.exists(pend)
    w.put('cut.cjs', '''const fs=require('node:fs');const unlink=fs.unlinkSync;fs.unlinkSync=function(p,...rest){if(p.endsWith('/squeal/native/pending.json'))process.kill(process.pid,'SIGKILL');return unlink(p,...rest)};''')
    w.sh('squeal','status',env={**OFF,'NODE_OPTIONS':'--require='+w.p+'/cut.cjs'},check=False,show=True,timeout=30); say('AFTER SECOND CUT',w.state()); expect(os.path.exists(pend),'interrupted repair still journalled')
    cmd=['squeal','status']; ps=[sp.Popen(cmd,cwd=w.p,env={**w.env,**OFF},stdout=sp.PIPE,stderr=sp.STDOUT,text=True) for i in range(2)]
    for p in ps: say('OFFLINE',clip(p.communicate(timeout=40)[0]),p.returncode)
    say('OFFLINE STATE',w.state()); expect(not os.path.exists(pend),'offline repair cleared journal'); a.fire('UserPromptSubmit'); w.owners(); w.squeal('status','--wait','10000'); expect(switched(w),'restored network installs'); w.close()

def bootstrap(w, script=None, **extra):
    r=w.sh('sh', script or STAGE+'/install.sh','--bootstrap','--version',NEW,env={**w.net, **extra},check=False,show=True)
    say('RESULT',r.returncode,w.state()); return r

def pending_input(w,entry,opts={},args=[],fds=()):
    p=sp.Popen([entry+'/hooks/run','node','--disable-warning=ExperimentalWarning',entry+'/dist/waiter.mjs',*args],stdin=sp.PIPE,stdout=sp.DEVNULL,stderr=sp.PIPE,cwd=w.p,env={**w.env,**opts},pass_fds=fds)
    w.bg.append(p);return p

def mixed():
    import fcntl
    w=World('non-owners'); w.install_old(); root=w.root()
    d=pathlib.Path(w.p)/'.git/squeal/locks';d.mkdir(parents=True,exist_ok=True)
    inherited=open(d/'waiter-0000000000000001.sqlite','w+b');fcntl.lockf(inherited,fcntl.LOCK_EX,510,0x40000002)
    w.put('held.cjs', '''const { DatabaseSync }=require('node:sqlite');const db=global.db=new DatabaseSync(process.env.FILE);db.exec(process.env.SQL);require('node:fs').writeFileSync(process.env.READY,'ok')''')
    def held(name,file,sql): return dict(NODE_OPTIONS='--require='+w.p+'/held.cjs', FILE=str(d/file),SQL=sql,READY=w.p+'/'+name)
    ps={'stdin':pending_input(w,root), 'proxy':pending_input(w,root,dict(NODE_USE_ENV_PROXY='1')), 'inherited':pending_input(w,root,fds=(inherited.fileno(),)), 'shared':pending_input(w,root,held('shared','waiter-0000000000000002.sqlite','CREATE TABLE a(x);BEGIN;SELECT * FROM a')), 'different':pending_input(w,root,held('different','other.sqlite','BEGIN EXCLUSIVE')), 'arguments':pending_input(w,root,args=['--option','two words','two\nlines']), 'idle':pending_input(w,root,held('idle','waiter-0000000000000003.sqlite','BEGIN EXCLUSIVE'))}
    time.sleep(1)
    for name,p in ps.items():
        say('BEFORE',name,p.pid,p.poll(),p.stderr.read()[:300] if p.poll()!=None else '');assert p.poll() is None
    for name in ('shared','different','idle'):assert os.path.exists(w.p+'/'+name)
    r=bootstrap(w,USER='-review user\nsecond',LOGNAME='-review user\nsecond');time.sleep(.4)
    expect(r.returncode==1 and not switched(w) and not w.state()['pending'],'ambiguous: refused, no journal')
    for name,p in ps.items():
        named='PID '+str(p.pid)+':' in r.stdout
        say('AFTER',name,p.pid,'named',named,'exit',p.poll());expect(p.poll() is None,'no signal '+name)
        if name!='idle':expect(named,'named '+name)
    inherited.close();w.close()

def others():
    w=World('two independent repositories'); a,b,x=begin(w,True); other=w.dir+'/-other repo'; w.sh('git','clone','-q',w.p,other);os.mkdir(other+'/node_modules')
    c=Session(w,'C',other);c.env['NODE_USE_ENV_PROXY']='1';c.fire('SessionStart');w.squeal('status','--wait','20000',cwd=other);c.fire('UserPromptSubmit');
    old=[a,b,c]
    for s in old:s.fire('Stop')
    time.sleep(2);alive=[]
    for s in old:
        s.woken()
        if not s.waiters:s.fire('Stop');time.sleep(1);s.woken()
        s.ends.clear();live=[p for p,_ in s.waiters if p.poll() is None];expect(len(live)==1,'one live waiter '+s.name);alive+=live
        for p in live:say('REAL',s.name,p.pid,w.sh('ps','-ww','-p',str(p.pid),'-o','args=').stdout.strip())
    w.owners();w.refresh();n=Session(w,'N',attended=False);n.fire('SessionStart');w.settle();[s.woken() for s in old];say('AFTER',[(p.pid,p.poll()) for p in alive]);w.owners()
    expect(switched(w) and all(p.poll()==-15 for p in alive),'both forms and two clones switched; each old waiter ended')
    if switched(w):
        n.fire('UserPromptSubmit');w.squeal('start');w.one_owner('rust 0.2.0');r=w.squeal('update','--rollback','--yes',env=OFF);say('BACK',r.returncode,w.state(),w.version(env=OFF));expect(r.returncode==0 and w.version(env=OFF)=='0.1.812','offline way back');w.squeal('start',env=OFF);w.one_owner('ts')
    else: n.fire('UserPromptSubmit')
    w.close()

def missing():
    if not MAC:return
    w=World('missing Perl');a,b,x=begin(w,True);a.fire('Stop');time.sleep(2);a.woken();live=[p for p,_ in a.waiters if p.poll() is None];assert live
    src=pathlib.Path(STAGE+'/install.sh').read_text();assert '/usr/bin/perl' in src;w.put('absent.sh',src.replace("command('/usr/bin/perl'", "command('"+w.dir+"/no-perl'"))
    r=bootstrap(w,w.p+'/absent.sh');say('PERL',[(p.pid,p.poll()) for p in live]);expect(r.returncode==1 and not switched(w) and not w.state()['pending'] and all(p.poll() is None and 'PID '+str(p.pid)+':' in r.stdout for p in live),'no Perl: refuse, name PID, leave alive');w.close()


def space():
    w=World('ordinary plugin path with spaces');w.install_old();root=w.root();new=w.home+'/my config';target=root.replace(w.home+'/.claude',new);os.rename(w.home+'/.claude',new);w.env['CLAUDE_CONFIG_DIR']=new
    registry=pathlib.Path(new+'/plugins/installed_plugins.json');registry.write_text(registry.read_text().replace(json.dumps(root),json.dumps(target)));w.root=lambda: target
    a=Session(w,'Spaced');a.fire('SessionStart');w.squeal('status','--wait','20000');a.fire('UserPromptSubmit');a.fire('PostToolBatch');a.fire('Stop');time.sleep(2);a.woken()
    if not a.waiters:a.fire('Stop');time.sleep(1);a.woken()
    live=[p for p,_ in a.waiters if p.poll() is None];assert len(live)==1;say('REAL SPACED', live[0].pid,repr(w.sh('ps','-ww','-p',str(live[0].pid),'-o','args=').stdout));w.owners()
    p=pending_input(w,target);time.sleep(.4);assert p.poll() is None;r=bootstrap(w);say('STARTING',p.pid,p.poll(),'OWNER',live[0].pid,live[0].poll());expect(r.returncode!=0 and 'PID '+str(p.pid)+':' in r.stdout and not switched(w) and p.poll() is None and live[0].poll() is None,'delayed stdin: no silent switch and no signal')
    p.stdin.close();p.wait(timeout=10);r=bootstrap(w);say('SPACE AFTER',live[0].pid,live[0].poll());expect(r.returncode==0 and switched(w) and live[0].poll()==-15,'spaced plugin switch ends only registered waiter');w.owners();w.close()

ROUTES = {'space':space,'others':others,'missing':missing,**{k: globals()[k] for k in ('recovery','reader','waiting','keep','refused','reason','offline','three','net', 'fs', 'rollback', 'beta', 'uninstall', 'longrun', 'unsupported', 'nowatcher', 'proxy', 'oldupdate')}, 'work': lambda: work(False), 'work-waiters': lambda: work(True), 'mutant': lambda: rollback(True),
    **{'kill-' + m: (lambda m=m: kill(m)) for m in ('download', 'pending', 'current', 'fg-int', 'fg-term')}}
red = {}
for name in sys.argv[1:]:
    print(f'::group::{name}', flush=True); FAILS.clear()
    try: ROUTES[name]()
    except BaseException as e:
        import traceback; traceback.print_exc(file=sys.stdout); FAILS.append(f'CRASHED {e!r}'); os.system(f"pkill -9 -f {RT}/w; pkill -9 -f '[-]-bootstrap'; pkill -9 -f 'm[.]install'; pkill -9 -f git-http.mjs; pkill -9 -f mirror.py")
    if name == 'mutant': FAILS[:] = [] if any('NEWFAIL' in f for f in FAILS) else ['the mutant was not caught']  # Broken on purpose: it must be red.
    red[name] = list(FAILS); print('::endgroup::', flush=True)
print('\nSUMMARY'); [print('GREEN' if not f else 'RED  ', n, *('\n        ' + x for x in f)) for n, f in red.items()]
sys.exit(any(red.values()))

# 032-1170, rehearsal of the release: all five harnesses on one machine. Claude Code, Codex, Pi and OpenCode are
# the real programs. Antigravity has no package to install here: agy below copies a plugin as the real one does.
import glob
from probe import *
NEW = '0.2.0'; OFF = dict(SQUEAL_RELEASE_SOURCE='/nowhere', https_proxy='http://127.0.0.1:9', HTTPS_PROXY='http://127.0.0.1:9', NODE_OPTIONS='')
AGY = '''#!/bin/sh
d=$HOME/.gemini/config/plugins/squeal
case "$1 $2" in
"--version ") echo 1.4.2 ;;
"help plugin") echo "install uninstall validate" ;;
"plugin install") mkdir -p "${d%/*}"; rm -rf "$d"; cp -R "$3" "$d" ;;
"plugin uninstall") rm -rf "$d" ;;
*) echo "agy stand-in: $*" >&2; exit 1 ;;
esac
'''
def tools(w):
    oc = [f for f in glob.glob(SRC + '/node_modules/.pnpm/opencode-ai@*/node_modules/opencode-*/bin/opencode') if '/opencode-ai/' not in f and 'musl' not in f and 'baseline' not in f]
    say('OPENCODE', oc); assert len(oc) == 1
    texts = dict(pi=f'#!/bin/sh\nexec node {SRC}/node_modules/@earendil-works/pi-coding-agent/dist/bundle/cli.js "$@"\n', opencode=f'#!/bin/sh\nexec {oc[0]} "$@"\n', agy=AGY)
    for name, text in texts.items(): f = f'{w.dir}/bin/{name}'; open(f, 'w').write(text); os.chmod(f, 0o755)
    for name in ('pi', 'opencode', 'agy'): w.sh(name, '--version', show=True)
def read(path):
    try: return json.load(open(path))
    except OSError: return {}
def shape(w):
    share = w.home + '/.local/share/squeal'; agent = w.home + '/.pi/agent'; link = share + '/opencode/current'
    return dict(claude=w.root().split('/')[-1], squeal=w.version(env=OFF), pi=[os.path.normpath(os.path.join(agent, p if isinstance(p, str) else p['source'])).split('/')[-1] for p in read(agent + '/settings.json').get('packages', [])],
        opencode=[os.path.realpath(p[5:]).split('/')[-1] for f in glob.glob(w.home + '/.config/opencode/*.json*') if 'lock' not in f and 'package' not in f for p in read(f).get('plugin', [])], agy=read(w.home + '/.gemini/config/plugins/squeal/plugin.json').get('version'))
def shaped(w, v, what):
    s = shape(w); say(what, s); expect(s['squeal'] == v and s['pi'] == [v] and s['opencode'] == [v] and s['agy'] == v, f'{what}: Pi, OpenCode, Antigravity and the command are at {v}, each once')
def antigravity(w, tag):
    """Each hook command as Antigravity runs it, with the recorded payloads of the tests."""
    root = w.home + '/.gemini/config/plugins/squeal'; data = w.home + '/.gemini/antigravity-cli/plugin_data/squeal'; os.makedirs(data, exist_ok=True); tree = w.p
    def fire(event, name):
        text = open(f'{SRC}/test/fixtures/antigravity-hooks/{name}.json').read().replace('/home/user/project', tree)
        payload = json.loads(text); payload.update(cwd=tree, workspacePaths=[tree], conversationId='G' + tag)
        entry = json.load(open(root + '/hooks.json'))['squeal'][event][0]
        r = sp.run(['sh', '-c', entry['command']], cwd=root, env={**w.env, **OFF, 'PLUGIN_ROOT': root, 'PLUGIN_DATA': data}, input=json.dumps(payload), capture_output=True, text=True, timeout=20)
        if r.returncode or r.stdout.strip() or r.stderr.strip(): say('AGY', event, r.returncode, clip(r.stdout.strip(), 500), clip(r.stderr.strip(), 300))
        return r.stdout
    def until(mark):
        for _ in range(20):
            if mark in fire('PreInvocation', 'pre-invocation-after-tools'): return True
            time.sleep(1)
        return False
    fire('SessionStart', 'session-start'); w.squeal('status', '--wait', '20000', env=OFF); fire('PreInvocation', 'pre-invocation-first')
    w.put('a.mjs', f'export const a = 2; // {tag}\n'); expect(until('NEWFAIL'), f'{tag}: Antigravity hears of a new failure')
    w.put('a.mjs', f'export const a = 1; // {tag}\n'); expect(until('FAIL -> PASS'), f'{tag}: and of the recovery')
def real(w, tag):
    """A real Pi and a real OpenCode session with a scripted model, on the packages this machine has installed."""
    pi = [os.path.normpath(os.path.join(w.home + '/.pi/agent', p if isinstance(p, str) else p['source'])) for p in read(w.home + '/.pi/agent/settings.json')['packages']]
    env = {**w.env, 'R_PI': pi[0], 'R_OC': w.home + '/.local/share/squeal/opencode/current', 'R_TAG': tag, 'TMPDIR': w.dir + '/tmp', 'CI': 'true', 'GITHUB_ACTIONS': ''}
    r = sp.run(['pnpm', 'exec', 'vitest', 'run', 'test/e2e/rehearsal-sessions.test.ts'], cwd=SRC, env=env, stdin=sp.DEVNULL, stdout=sp.PIPE, stderr=sp.STDOUT, text=True, timeout=400)
    say(f'REAL SESSIONS {tag} rc={r.returncode}\n' + r.stdout[-(1500 if r.returncode == 0 else 6000):]); expect(r.returncode == 0, f'{tag}: real Pi and OpenCode sessions hear of a new failure')
    # Vitest has deleted the two repositories. See the route gone for what an update says until their daemons end.
    ended(w, tag)
def ended(w, tag, limit=120):
    """How long squeal update refuses after a repository with a live daemon was deleted."""
    t = time.time(); texts = []
    while time.time() - t < limit:
        r = w.sh('squeal', 'update', '--check', check=False, env={k: v for k, v in w.net.items() if k != 'NODE_OPTIONS'})
        text = [l for l in r.stdout.splitlines() if l.startswith('squeal update:')]
        if r.returncode == 0 and not any('No such file' in l for l in text): break
        if text[-1:] != texts[-1:]: texts += text[-1:]
        time.sleep(.5)
    took = time.time() - t; say(f'{tag}: update --check answers after {took:.1f}s; before that', texts); return took, texts
def hooks(w, tag, kind):
    from routes import use
    w.squeal('status', '--wait', '20000', env=OFF)
    for harness in ('claude', 'codex'):
        s = Session(w, tag + harness, harness=harness, attended=False); s.fire('SessionStart'); s.fire('UserPromptSubmit'); use(w, s, f'{tag} {harness}')
    w.one_owner(kind)
def five():
    """0.1.812 in five harnesses, squeal update to 0.2.0, the way back, and forward again."""
    w = World('five harnesses, 0.1.812 to 0.2.0 and back'); tools(w); w.install_old(); shaped(w, '0.1.812', 'START')
    a, x = Session(w, 'A', attended=False), Session(w, 'X', harness='codex'); [s.fire('SessionStart') for s in (a, x)]; w.squeal('start'); w.squeal('status', '--wait', '20000')
    antigravity(w, 'old'); real(w, 'old')
    w.pin(SRC, NEW); files = w.hook_files(); u = w.squeal('update'); expect(u.returncode == 0, 'squeal update ends well')
    w.squeal('status', '--wait', '20000'); shaped(w, NEW, 'UPDATED'); expect(shape(w)['claude'] == NEW, 'the Claude Code plugin is at 0.2.0')
    hooks(w, 'new', 'rust 0.2.0'); antigravity(w, 'new'); real(w, 'new'); expect(w.hook_files() == files and files, 'the Codex hook definitions did not change')
    r = w.squeal('update', '--rollback', env=OFF); expect(r.returncode == 0, 'offline way back'); shaped(w, '0.1.812', 'BACK')
    hooks(w, 'back', 'ts'); antigravity(w, 'back'); real(w, 'back')
    r = again(w, 'five'); expect(r.returncode == 0, 'forward again'); s = shape(w); say('AGAIN', s); expect(s['squeal'] == NEW and len(s['pi']) == len(s['opencode']) == 1, 'AGAIN: the command is at 0.2.0, Pi and OpenCode have Squeal once'); hooks(w, 'again', 'rust 0.2.0'); antigravity(w, 'again'); real(w, 'again'); w.close()
def silent(only):
    w = World('silent Antigravity' + (', no Pi or OpenCode' if only else '')); tools(w)
    if only: [os.remove(f'{w.dir}/bin/{n}') for n in ('pi', 'opencode')]
    w.install_old(); w.squeal('start'); w.squeal('status', '--wait', '20000'); w.pin(SRC, NEW); w.squeal('update'); w.squeal('status', '--wait', '20000')
    expect(w.squeal('update', '--rollback', env=OFF).returncode == 0, 'way back'); expect(again(w, 'Antigravity').returncode == 0, 'forward again'); return w
def installer(w, what):
    r = w.sh('sh', STAGE + '/install.sh', env=w.net, check=False, show=True); expect(r.returncode == 0, f'{what}: the installer ends well'); expect(w.version(env=OFF) == NEW, f'{what}: at 0.2.0'); w.squeal('status', '--wait', '20000'); antigravity(w, what)
def agyonly():
    """Does the installer repair it on a machine without Pi and OpenCode?"""
    w = silent(True); installer(w, 'installer'); w.close()
def agyback():
    """With Pi and OpenCode: back once more, then forward by the installer instead of squeal update."""
    w = silent(False); r = w.squeal('update', '--rollback', env=OFF); expect(r.returncode == 0, 'back once more'); installer(w, 'back, then installer'); w.close()
def piagain():
    """squeal update brought this version. Then somebody runs the installer of the same version."""
    w = World('installer after squeal update'); tools(w); v = '0.2.0-beta.257'; old = f'{SRC}/old/{v}'; w.install_old()
    w.sh('sh', old + '/install.sh', '--native', '--version', v, '--yes', '--pi', '--opencode', env=dict(SQUEAL_RELEASE_SOURCE=old), show=True); expect(w.version(env=OFF) == v, 'on beta.257')
    w.pin(SRC, NEW); r = w.squeal('update', '--yes'); expect(r.returncode == 0 and w.version(env=OFF) == NEW, 'squeal update takes it to 0.2.0')
    r = w.sh('sh', STAGE + '/install.sh', env=w.net, check=False, show=True); expect(r.returncode == 0, 'the installer of the same version ends well')
    r = w.sh('sh', STAGE + '/install.sh', '--uninstall', env=w.net, check=False, show=True); expect(r.returncode == 0, 'uninstall ends well'); w.close()
def fresh():
    """The normal installer on a machine that never had Squeal."""
    w = World('fresh install in five harnesses'); tools(w); w.pin(SRC, NEW)
    w.sh('sh', STAGE + '/install.sh', env=w.net, show=True); shaped(w, NEW, 'FRESH'); expect(shape(w)['claude'] == NEW, 'the Claude Code plugin is at 0.2.0')
    exe = os.path.realpath(w.native + '/current/bin/squeal'); say(sp.run(['file', exe], capture_output=True, text=True).stdout.strip())
    hooks(w, 'fresh', 'rust 0.2.0'); antigravity(w, 'fresh'); real(w, 'fresh')
    r = w.sh('sh', STAGE + '/install.sh', env=w.net, show=True); shaped(w, NEW, 'SECOND RUN')
    w.sh('sh', STAGE + '/install.sh', '--uninstall', env=w.net, show=True); say('AFTER UNINSTALL', sp.run(f"find {w.home}/.local {w.home}/.gemini {w.home}/.pi {w.home}/.config/opencode -maxdepth 6 -not -path '*/node_modules/*' -type f", shell=True, capture_output=True, text=True).stdout)
    expect(not os.path.exists(w.home + '/.local/bin/squeal') and not w.state()['current'], 'uninstall removes the program'); w.close()
def gone():
    """A repository is deleted while its daemon runs, and the user updates another one."""
    w = World('deleted repository')
    w.pin(SRC, NEW); w.sh('sh', STAGE + '/install.sh', env=w.net); other = w.dir + '/other'
    w.sh('git', 'clone', '-q', w.p, other); os.mkdir(other + '/node_modules')
    for tree in (w.p, other): w.squeal('start', cwd=tree); w.squeal('status', '--wait', '20000', cwd=tree)
    w.owners(); shutil.rmtree(other); r = w.squeal('update'); say('update at once: rc', r.returncode)
    took, texts = ended(w, 'deleted repository'); expect(took < 60, f'an update works again within a minute ({took:.1f}s)')
    expect(r.returncode == 0, 'squeal update beside the daemon of a deleted repository'); w.close()
def freshno():
    """A machine without a native build and without Squeal: refused before anything is changed."""
    w = World('fresh install without a native build'); w.pin(SRC, NEW); w.net['R_ARCH'] = 'riscv64'
    before = sorted(str(f) for f in pathlib.Path(w.home).rglob('*')); r = w.sh('sh', STAGE + '/install.sh', env=w.net, check=False, show=True)
    expect(r.returncode != 0 and 'no package for' in r.stdout, 'refused with the reason'); expect(sorted(str(f) for f in pathlib.Path(w.home).rglob('*')) == before, 'nothing was written in HOME'); w.close()
def betaupdate():
    """The user of a beta types squeal update, with a session open."""
    from routes import use
    w = World('beta by squeal update'); v = '0.2.0-beta.257'; old = f'{SRC}/old/{v}'; w.install_old()
    w.sh('sh', old + '/install.sh', '--native', '--version', v, '--yes', '--claude', '--codex', env=dict(SQUEAL_RELEASE_SOURCE=old), show=True); expect(w.version() == v, 'on beta.257')
    a = Session(w, 'A', attended=False); a.fire('SessionStart'); a.fire('UserPromptSubmit'); w.squeal('status', '--wait', '20000')
    w.pin(SRC, NEW); r = w.squeal('update'); say('without --yes: rc', r.returncode, w.state())
    if not w.state()['current'].endswith('/' + NEW): r = w.squeal('update', '--yes')
    expect(r.returncode == 0 and w.version(env=w.net) == NEW, 'squeal update takes beta.257 to 0.2.0'); a.fire('PostToolBatch'); w.squeal('status', '--wait', '20000'); w.one_owner('rust 0.2.0'); use(w, a, 'open session')
    r = w.squeal('update', '--rollback', '--yes', env=OFF); say('ROLLBACK from the default lands on', w.version(env=OFF)); expect(r.returncode == 0 and w.version(env=OFF) == v, 'back to beta.257 offline'); w.close()
def again(w, tag, limit=420):
    """squeal update, repeated as its refusal says, and how long it refuses."""
    t = time.time(); last = None
    while True:
        r = w.squeal('update', show=False); text = r.stdout.strip()
        if r.returncode == 0 or time.time() - t > limit: break
        if text != last: say(f'{tag}: refused after {time.time()-t:.1f}s\n{text}'); last = text
        time.sleep(3)
    say(f'{tag}: rc {r.returncode} after {time.time()-t:.1f}s\n{clip(text, 1500)}'); return r
def goneold(linked=False):
    """0.1.812 with a daemon in a clone (or a linked worktree) that is deleted, then squeal update."""
    what = 'linked worktree' if linked else 'clone'
    w = World(f'0.1.812, deleted {what}'); w.install_old(); other = w.dir + '/other'
    if linked: w.sh('git', 'worktree', 'add', '-q', '--detach', other)
    else: w.sh('git', 'clone', '-q', w.p, other)
    os.makedirs(other + '/node_modules', exist_ok=True)
    for tree in (w.p, other): w.squeal('start', cwd=tree, env=OFF); w.squeal('status', '--wait', '20000', cwd=tree, env=OFF)
    w.owners(); w.pin(SRC, NEW); shutil.rmtree(other); t = time.time(); r = again(w, f'0.1.812, deleted {what}')
    # The plugins are new now. The first command or session installs the native program.
    first = None
    while time.time() - t < 120:
        s = w.squeal('status', '--wait', '20000'); done = 'Squeal 0.1 processes' not in s.stdout and 'failed' not in s.stdout.split('Revision')[0]
        first = done if first is None else first
        if done: break
        time.sleep(1)
    say(f'0.1.812, deleted {what}: first command installs: {first}; installed after {time.time()-t:.1f}s', w.state())
    expect(r.returncode == 0 and first, f'the first command beside a deleted {what} installs 0.2.0'); w.squeal('start'); w.squeal('status', '--wait', '20000'); expect(w.version(env=OFF) == NEW, 'at 0.2.0'); w.one_owner('rust 0.2.0'); w.close()
def goneoldtree(): goneold(True)
FIVE = {f.__name__: f for f in (five, fresh, freshno, betaupdate, gone, goneold, goneoldtree)}; FIVE.update(agyonly=agyonly, agyback=agyback, piagain=piagain)

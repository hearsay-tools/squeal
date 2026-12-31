from w import *
# Step 4. Git settings by side, with a sleeping (command provider) or a lost machine.
part = sys.argv[1]
acquire = 'echo "$(date +%s.%N) wake" >> "$HOME/../wakes"; echo \'{"v":1,"id":"box","destination":"fake","sleepOnIdle":true}\''
pool = dict(target=None, start=None, provider='command', providerConfig=dict(acquire=['/bin/sh', '-c', acquire], wake=['/bin/sh', '-c', 'echo "$(date +%s.%N) resume" >> "$HOME/../wakes"'], sleep=['/bin/sh', '-c', 'touch "$HOME/../asleep"']))
if part == 'lost': pool = dict(start='eager', whenLost='local')
TH, HE, NO = 'test/there.test.mjs', 'test/here.test.mjs', 'test/none.test.mjs'
setup = lambda mode: f'#!/bin/sh\ngit config probe.mode {mode}\n'
files = {TH: CFG + "import {v} from '../src/c.mjs'; it('v',()=>expect(v).toBeGreaterThan(0));\n", HE: CFG, NO: reads('c'), 'src/c.mjs': 'export const v=1;\n', 'setup.sh': setup('good')}
s = World('machine', files, dict(remote=dict(setup='setup.sh', alwaysLocal=[HE])), pools=pool)
os.chmod(s.trees[0] / 'setup.sh', 0o755); s.g('add', '.'); s.g('commit', '-qm', 'mode', '--allow-empty')
(s.b / 'with-git').write_text(''); s.start(); r = s.sq('run', 'tests', '--wait', '90000'); log('run', r[0], (r[1] + r[2])[-300:].replace('\n', ' | '))
good = {TH: 'pass', HE: 'pass', NO: 'pass'}
check(s.until(good, 60) is not None, 'first results', s.store())
r = s.sq('status', '--full'); log([x.strip() for x in r[1].splitlines() if 'emote' in x][:6])
log('remote-git rows', s.q("select key,value from meta where key like 'remote-git:%'"))
log('machine trees', set((s.b / 'trees').read_text().split()) if (s.b / 'trees').exists() else None, 'host starts', len((s.b / 'ssh.log').read_text().splitlines()))
log('settings there', [p.read_text()[-60:] for p in (s.b / 'there').glob('**/.git/config') if 'node_modules' not in str(p)])
def sleep():
    r = s.sq('pools', 'sleep'); log('pools sleep', r[0], (r[1] + r[2])[-160:].replace('\n', ' | ')); s.machine('slow'); time.sleep(.5)
def case(what, do, truth, undo=None, others=None):
    """truth: file -> its verdict after the change. `others`: files that must keep their pass without a run."""
    s.machine('ok'); time.sleep(1); sleep(); at = int(time.time() * 1000); do(); t = time.monotonic(); seen = {}
    while time.monotonic() - t < 4:
        for p, must in truth.items():
            c, st, m = s.named(p); k = (p, c, st.get(p), m.get('reason'), (m.get('waitsFor') or {}).get('what')); 
            if k not in seen: log('  ', what, k, m['took'])
            seen[k] = seen.get(k, 0) + 1
            if must == 'fail': (c != 0) or check(False, f'{what}: {p} still passes', m)
            else: (c != 1) or check(False, f'{what}: {p} fails', m)
    log(what, 'seen', seen)
    c, st, m = s.named(*truth, wait=60000); check(c == (1 if 'fail' in truth.values() else 0), f'{what}: --wait', c, st, m)
    x = s.until(truth, 60); time.sleep(2); ran = s.runs(at); check(x is not None and s.store() == truth, f'{what}: right in the end', x, s.store())
    log(what, 'runs', ran); [check(p not in ran, f'{what}: {p} is left alone', ran) for p in others or []]
    if undo: s.machine('ok'); at = int(time.time() * 1000); undo(); c, st, m = s.named(*good, wait=60000); check(c == 0, f'{what} undone: --wait', c, st, m); check(s.until(good, 60) is not None, f'{what} undone', s.store()); log(what, 'undo runs', s.runs(at))
if part == 'asleep':
    case('nothing', lambda: None, good, others=good)
    case('our settings', lambda: s.g('config', 'probe.mode', 'bad'), {**good, HE: 'fail'}, lambda: s.g('config', '--unset', 'probe.mode'), [TH, NO])
    case('setup script', lambda: s.put('setup.sh', setup('bad')), {**good, TH: 'fail'}, lambda: s.put('setup.sh', setup('good')), [HE])
    lock = (s.trees[0] / 'package-lock.json').read_text()
    case('lockfile', lambda: s.put('package-lock.json', lock + '\n'), good, lambda: s.put('package-lock.json', lock))
    case('new file', lambda: s.put('test/new.test.mjs', T + "it('n',()=>{});\n"), good if False else {**good, 'test/new.test.mjs': 'pass'}, others=good)
    case('edit', lambda: s.put('src/c.mjs', 'export const v=2;\n'), {**good, NO: 'fail', 'test/new.test.mjs': 'pass'}, others=[HE, 'test/new.test.mjs'])
    log('wakes', (s.b / 'wakes').read_text().splitlines())
else:
    def cut():
        n = 0
        for d in os.scandir('/proc'):
            if d.name.isdigit():
                with contextlib.suppress(OSError):
                    if f'HOME={s.b}/there'.encode() in Path(d.path, 'environ').read_bytes().split(b'\0'): os.kill(int(d.name), 9); n += 1
        log('connection cut', n)
    # The settings there become bad: it fails there and passes here.
    s.put('setup.sh', setup('bad')); c, st, m = s.named(TH, wait=60000); check(c == 1, 'fails there', c, st, m)
    s.until({**good, TH: 'fail'}, 60); s.machine('lost'); cut(); time.sleep(3); at = int(time.time() * 1000)
    s.put('src/c.mjs', 'export const v=2;\n'); t = time.monotonic(); seen = {}
    while time.monotonic() - t < 25:
        for p in (TH, NO, HE):
            c, st, m = s.named(p); k = (p, c, st.get(p), m.get('reason')); seen[k] = seen.get(k, 0) + 1
            if p == TH and c == 0: check(False, 'lost: a pass from a run here answers for the machine', m)
            if p == NO and c == 0: check(False, 'lost: old pass of the edited test', m)
    log('lost seen', seen, 'runs', s.runs(at)); x = s.store(); check(x.get(TH) != 'pass', 'lost: the store has no pass of it', x); check(x.get(NO) == 'fail' and x.get(HE) == 'pass', 'lost: the others run here and are saved', x)
    c, st, m = s.named(TH, wait=8000); check(c == 3 or c == 1, 'lost: --wait', c, st, m)
    s.machine('ok'); at = int(time.time() * 1000); c, st, m = s.named(TH, wait=60000); check(c == 1, 'back: --wait has the verdict of the machine', c, st, m)
    x = s.until({TH: 'fail', NO: 'fail', HE: 'pass'}, 60); time.sleep(4); check(x is not None, 'back: all right', x, s.store()); log('back runs', s.runs(at))
    at = int(time.time() * 1000); s.put('src/c.mjs', 'export const v=1;\n'); s.put('setup.sh', setup('good')); c, st, m = s.named(*good, wait=60000); check(c == 0, 'all good again', c, st, m); time.sleep(3); log('runs', s.runs(at))
if bad: s.dump()
s.sq('stop'); end()

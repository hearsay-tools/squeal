from w import *
# After a lost machine is back: which request gets the verdict? argv: part, version.
part, label = sys.argv[1], sys.argv[2]
TH, NO = 'test/there.test.mjs', 'test/none.test.mjs'
setup = lambda mode: f'#!/bin/sh\ngit config probe.mode {mode}\n'
files = {TH: CFG + "import {v} from '../src/c.mjs'; it('v',()=>expect(v).toBeGreaterThan(0));\n", NO: reads('c'), 'src/c.mjs': 'export const v=1;\n', 'setup.sh': setup('good') if part != 'setup-same' else '#!/bin/sh\nmkdir -p out\necho good > out/made\n'}
s = World('back', files, dict(remote=dict(setup='setup.sh')), pools=dict(start='eager', whenLost='not-run' if part.startswith('notrun') else 'local'), label=label)
os.chmod(s.trees[0] / 'setup.sh', 0o755); s.g('add', '.'); s.g('commit', '-qm', 'mode', '--allow-empty')
(s.b / 'with-git').write_text(''); s.start(); s.sq('run', 'tests', '--wait', '90000')
check(s.until({TH: 'pass', NO: 'pass'}, 60) is not None, 'first results', s.store()); t0 = time.time()
def ask(what, wait=20000):
    at = int(time.time() * 1000); a = time.time(); c, st, m = s.named(TH, wait=wait); time.sleep(.3)
    hosts = [l.split()[1] for l in (s.b / 'ssh.log').read_text().splitlines() if float(l.split()[0]) >= a]
    log(f'+{a-t0:5.1f}', what, 'exit', c, st.get(TH), m.get('outcome'), m.get('reason'), 'took', m['took'], 'ssh', len(hosts), set(hosts), 'runs', s.runs(at)); return c
def quiet(sec):
    at = int(time.time() * 1000); a = time.time(); time.sleep(sec); log(f'+{a-t0:5.1f}', f'{sec}s without a word: runs', s.runs(at), 'ssh', len([l for l in (s.b / 'ssh.log').read_text().splitlines() if float(l.split()[0]) >= a]), s.store())
if part == 'setup-same':
    # Both sides have the settings of `git init`. The setup also makes an ignored file, which another test reads.
    s.put('test/made.test.mjs', T + "import {v} from '../src/c.mjs'; it('m',()=>{expect(v).toBeGreaterThan(0);expect(readFileSync('out/made','utf8')).toBe('good\\n')});\n"); time.sleep(5); log('before', s.store())
    s.put('setup.sh', '#!/bin/sh\nmkdir -p out\necho bad > out/made\ngit config probe.mode bad\n'); ask('setup changed, machine awake'); quiet(8)
    s.put('src/c.mjs', 'export const v=1; // more\n'); ask('after an edit that runs it there'); time.sleep(3); log('store', s.store()); s.sq('stop'); s.start(); time.sleep(6); ask('after a restart'); log('store', s.store()); s.sq('stop'); end()
if part == 'setup':
    s.put('setup.sh', setup('bad')); ask('setup changed, machine awake'); quiet(20); ask('20 s later')
    s.put('src/c.mjs', 'export const v=1; // more\n'); c = ask('after an edit that runs it there'); log('there', c); end()
s.machine('lost'); n = 0
for d in os.scandir('/proc'):
    if d.name.isdigit():
        with contextlib.suppress(OSError):
            if f'HOME={s.b}/there'.encode() in Path(d.path, 'environ').read_bytes().split(b'\0'): os.kill(int(d.name), 9); n += 1
log('cut', n); time.sleep(3); s.put('src/c.mjs', 'export const v=2;\n'); quiet(5)
if part in ('asked', 'asked-twice', 'notrun-asked', 'retry'): ask('asked while lost', 8000)
if part == 'asked-twice': ask('asked again while lost', 8000)
s.machine('ok'); log('the machine is back')
c = ask('first wait after it'); time.sleep(2); c = ask('second wait'); quiet(35 if part != 'retry' else 2); c = ask('later')
r = s.sq('status', TH); log('text', r[0], (r[1] + r[2]).replace('\n', ' | ')[:900])
r = s.sq('why', TH); log('why', r[0], (r[1] + r[2]).replace('\n', ' | ')[:900])
if c == 3:
    at = int(time.time() * 1000); r = s.sq('retry', TH); log('squeal retry', r[0], (r[1] + r[2]).replace('\n', ' | ')[:400]); time.sleep(4); log('runs', s.runs(at)); c = ask('after squeal retry')
if c == 3: s.put('src/c.mjs', 'export const v=2; // more\n'); c = ask('after an edit'); time.sleep(1); c = ask('and once more')
check(c == 0, 'a verdict in the end'); s.sq('stop'); end()

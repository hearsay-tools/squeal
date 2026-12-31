from w import *
# Step 3. Withdrawal by one row, a sleeping machine, named status, a CI import, SIGKILL.
acquire = 'echo "$(date +%s.%N) wake" >> "$HOME/../wakes"; echo \'{"v":1,"id":"box","destination":"fake","sleepOnIdle":true}\''
pool = dict(target=None, start=None, provider='command', providerConfig=dict(acquire=['/bin/sh', '-c', acquire], wake=['/bin/sh', '-c', 'echo "$(date +%s.%N) resume" >> "$HOME/../wakes"'], sleep=['/bin/sh', '-c', 'touch "$HOME/../asleep"']))
if sys.argv[1] == 'local': pool = None
files = {'test/list.test.mjs': LIST, 'data/one': '', 'src/c.mjs': 'export const v=1;\n', **{f'test/t{i}.test.mjs': reads('c') for i in range(12)}, 'test/lone.test.mjs': T + "it('l',()=>{});\n"}
s = World('mark', files, {}, pools=pool, trees=1)
donor = s.b / 'donor'; s.g('clone', '-q', s.trees[0], donor); sp.run(['cp', '-al', s.trees[0] / 'node_modules', donor / 'node_modules'], check=True); s.trees.append(donor)
time.sleep(2.2)
r = s.sq('start', w=1); r = s.sq('run', '--all', '--wait', '90000', w=1); log('donor run', r[0], r[1][-200:])
r = s.sq('export', '--out', s.b / 'ci.json.gz', w=1); log('export', r[0], r[1][-200:], r[2][-200:]); s.sq('stop', w=1)
s.start(); r = s.sq('run', 'tests', '--wait', '60000'); log('run', r[0], r[1][-200:].replace('\n', ' | '))
good = {k: 'pass' for k in files if k.startswith('test/')}
check(s.until(good, 60) is not None, 'first results', s.store())
L = 'test/list.test.mjs'; O = 'test/lone.test.mjs'
def sleep():
    if pool: r = s.sq('pools', 'sleep'); log('pools sleep', r[0], (r[1] + r[2])[-160:].replace('\n', ' | '), 'asleep', (s.b / 'asleep').exists()); s.machine('slow')
def watch(truth, sec, what, extra=lambda: None):
    """Named snapshots and the store as fast as they come: nothing may pass that must fail."""
    t = time.monotonic(); seen = {}; marks = 0
    while time.monotonic() - t < sec:
        for p, must in truth.items():
            c, st, m = s.named(p); w = m.get('waitsFor'); k = (p, c, st.get(p), m.get('reason'), (w or {}).get('what'))
            if k not in seen: log('  ', what, k, m)
            seen[k] = seen.get(k, 0) + 1
            if must == 'fail' and c == 0: check(False, f'{what}: {p} passes from an old state', m)
            if must == 'pass' and c == 1: check(False, f'{what}: {p} fails', m)
            if c == 3 and m.get('reason') == 'unsynced' and not w and not m.get('unseen'): check(False, f'{what}: unsynced without a word for what', m)
        x = s.store(); marks += s.marked()
        for p, must in truth.items():
            if must == 'fail' and x.get(p) == 'pass': check(False, f'{what}: the store has {p} pass', x)
    log(what, 'seen', seen, 'marked reads', marks)
n = 0
def broken(on):
    (s.trees[0] / 'data/two').write_text('') if on else (s.trees[0] / 'data/two').unlink()
for case in ('plain', 'import', 'kill', 'import+kill'):
    sleep(); before = int(time.time() * 1000); n += 1
    broken(True); s.put(f'test/new{n}.test.mjs', T + "it('n',()=>{});\n")
    truth = {L: 'fail', O: 'pass'}
    if 'import' in case:
        for _ in range(200):
            if s.marked(): break
            time.sleep(.005)
        r = s.sq('import', s.b / 'ci.json.gz'); log(case, 'import', r[0], (r[1] + r[2])[-300:].replace('\n', ' | '), 'marked', s.marked())
        c, st, m = s.named(L); check(c != 0, f'{case}: named after the import', c, st, m)
    if 'kill' in case:
        for _ in range(100):
            if s.marked(): break
            time.sleep(.01)
        log(case, 'marked at the kill', s.marked()); s.kill()
        c, st, m = s.named(L); check(c != 0, f'{case}: named without a daemon', c, st, m)
        s.start(); c, st, m = s.named(L); check(c != 0, f'{case}: named after the restart', c, st, m)
    watch(truth, 4, case)
    c, st, m = s.named(L, O, wait=40000); check(c == 1 and st.get(L) == 'current' and st.get(O) == 'current', f'{case}: --wait gets the verdict', c, st, m)
    x = s.until({**good, L: 'fail', f'test/new{n}.test.mjs': 'pass'}, 60); check(x is not None, f'{case}: all right in the end', x, s.store())
    s.machine('ok'); log(case, 'runs', s.runs(before)); sleep(); before = int(time.time() * 1000)
    broken(False); s.put(f'test/new{n}.test.mjs', T + "it('n',()=>{throw 1});\n")
    watch({f'test/new{n}.test.mjs': 'fail'}, 2, case + ' back')
    c, st, m = s.named(L, f'test/new{n}.test.mjs', wait=40000); check(c == 1, f'{case}: --wait after the way back', c, st, m)
    x = s.until({**good, f'test/new{n}.test.mjs': 'fail'}, 60); check(x is not None, f'{case}: right after the way back', x, s.store())
    s.machine('ok'); log(case, 'back runs', s.runs(before)); (s.trees[0] / f'test/new{n}.test.mjs').unlink(); s.until(good, 40); time.sleep(1)
if bad: s.dump()
s.sq('stop'); end()

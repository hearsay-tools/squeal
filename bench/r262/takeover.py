from w import *
# Step 5. argv: the older version.
old = sys.argv[1]; N = 200
files = {f'src/m{i:02}.mjs': 'export const v=1;\n' for i in range(20)}
files.update({f'test/f{i:03}.test.mjs': reads(f'm{i % 20:02}') for i in range(N)})
files['test/cfg.test.mjs'] = CFG; files['test/head.test.mjs'] = T + "it('h',()=>expect(readFileSync('.git/HEAD','utf8')).toContain('main'));\n"
files['test/bad.test.mjs'] = T + "it('b',()=>{throw Error('stored')});\n"
s = World('take', files, {}, label=old)
full = {k: 'pass' for k in files if k.startswith('test/')}; full['test/bad.test.mjs'] = 'fail'
def now(): return int(time.time() * 1000)
def move(m, v): s.put(f'src/m{m:02}.mjs', f'export const v={v};\n'); full.update({f'test/f{i:03}.test.mjs': 'pass' if v == 1 else 'fail' for i in range(N) if i % 20 == m})
def right(what, limit=90):
    x = s.until(full, limit, every=.3); st = s.store(); time.sleep(4)
    check(x is not None, what, x, {k: (v, st.get(k)) for k, v in full.items() if st.get(k) != v})
def ran(at, what, none=False):
    r = s.runs(at); odd = {k: v for k, v in r.items()}
    log(what, 'runs of', len(odd), 'files, more than once', {k: v for k, v in odd.items() if v > 1}, sorted(odd)[:12]); return odd
s.start(); r = s.sq('run', '--all', '--wait', '100000'); log(r[0], r[1][-200:].replace('\n', ' | ')); right('first results of ' + old)
# At rest, asked stop.
s.sq('stop'); at = now(); s.use('candidate'); s.start(); right('candidate at rest'); r = ran(at, 'takeover at rest')
check(not [k for k in r if '/f' in k], 'no ordinary test runs again', sorted(r))
c, st, m = s.named('test/bad.test.mjs'); check(c == 1, 'the stored failure is still told', c, st, m)
at = now(); move(1, 2); right('candidate: an edit'); check(len(ran(at, 'edit')) == 10, 'the edit runs its ten tests')
# And back, with work open.
move(2, 2); time.sleep(.3); r = s.sq('stop'); log('stop', r[0], r[1][-100:]); at = now(); s.use(old); s.start(); right(old + ' after the candidate, open edit'); ran(at, 'back to ' + old)
for f, w in (('test/f002.test.mjs', 1), ('test/f003.test.mjs', 0), ('test/bad.test.mjs', 1)):
    c, st, m = s.named(f, wait=30000); check(c == w, f'{old}: {f}', c, st, m)
# The older one is stopped in the middle of an edit, a new file and a fix; the candidate takes over at once.
move(1, 1); move(3, 2); s.put('test/new.test.mjs', T + "it('n',()=>{throw 1});\n"); full['test/new.test.mjs'] = 'fail'; time.sleep(.3)
at = now(); r = s.sq('stop'); s.use('candidate'); s.start()
for _ in range(12):
    for f in ('test/f003.test.mjs', 'test/new.test.mjs', 'test/bad.test.mjs'):
        c, st, m = s.named(f); (c != 0) or check(False, f'taken over with open work: {f} passes', st, m)
right('candidate takes over open work of ' + old); r = ran(at, 'open takeover'); log('ordinary files that ran', len([k for k in r if '/f' in k]), 'of 20 that changed')
check(len([k for k in r if '/f' in k]) <= 20, 'only what changed runs')
# The older one is killed with work open.
s.sq('stop'); s.use(old); s.start(); right(old + ' again'); move(3, 1); move(4, 2); time.sleep(.4)
s.kill(); at = now(); s.use('candidate'); s.start()
c, st, m = s.named('test/f004.test.mjs'); check(c != 0, 'after a kill: no old pass', c, st, m)
right('candidate after a killed ' + old); r = ran(at, 'killed takeover'); check(len([k for k in r if '/f' in k]) <= 20, 'only what changed runs after a kill')
# Withdrawn by the candidate, stopped cleanly while it stands.
s.put('test/new2.test.mjs', T + "it('n',()=>{throw 1});\n"); full['test/new2.test.mjs'] = 'fail'
with contextlib.closing(sqlite3.connect(f'file:{s.state}/store.sqlite?mode=ro', uri=True, timeout=5)) as db:
    key = 'dev.withdrawn.' + s.id(); was = False; t0 = time.monotonic()
    while not was and time.monotonic() - t0 < 6: was = bool(db.execute('select 1 from meta where key=?', (key,)).fetchall())
r = s.sq('stop'); log('marked', was, 'at the stop; after it', s.marked()); check(not s.marked(), 'a clean stop leaves no mark')
s.use(old); at = now(); s.start(); right(old + ' after a stop with a mark'); r = ran(at, 'back with a mark')
if bad: s.dump()
s.sq('stop'); end()

from w import *
# Step 5, stable 0.1.812 -> argv[1] (candidate or previous) and back. A stored result of stable may be stale there, never wrong.
new = sys.argv[1]; N = 200
files = {f'src/m{i:02}.mjs': 'export const v=1;\n' for i in range(20)}
files.update({f'test/f{i:03}.test.mjs': reads(f'm{i % 20:02}') for i in range(N)})
files['test/cfg.test.mjs'] = CFG; files['test/head.test.mjs'] = T + "it('h',()=>expect(readFileSync('.git/HEAD','utf8')).toContain('main'));\n"
files['test/bad.test.mjs'] = T + "it('b',()=>{throw Error('stored')});\n"
s = World('ts', files, {}, label='stable')
full = {k: 'pass' for k in files if k.startswith('test/')}; full['test/bad.test.mjs'] = 'fail'
now = lambda: int(time.time() * 1000)
def move(m, v): s.put(f'src/m{m:02}.mjs', f'export const v={v};\n'); full.update({f'test/f{i:03}.test.mjs': 'pass' if v == 1 else 'fail' for i in range(N) if i % 20 == m})
def honest(what, sec, *named):
    """For some seconds: what is current is right, and a named status never says the wrong word."""
    t = time.monotonic(); wrong = {}; seen = {}
    while time.monotonic() - t < sec:
        x = s.store(); wrong.update({k: v for k, v in x.items() if v in ('pass', 'fail') and k in full and v != full[k]})
        for f in named:
            c, st, m = s.named(f); k = (f, c, st.get(f), m.get('reason')); seen[k] = seen.get(k, 0) + 1
            if c == (0 if full[f] == 'fail' else 1): wrong[f] = (c, st, m)
    x = s.store(); n = {}
    for k in full: n[x.get(k)] = n.get(x.get(k), 0) + 1
    log('   ', what, 'states', n, 'named', seen); return wrong
def all_run(what):
    r = s.sq('run', '--all', '--wait', '100000'); x = s.until(full, 60, every=.3); st = s.store()
    check(x is not None and r[0] == 1, what, r[0], {k: (v, st.get(k)) for k, v in full.items() if st.get(k) != v})
s.start(); all_run('first results of stable')
at = now(); s.sq('stop'); s.use(new); s.start(); w = honest('at rest', 12, 'test/bad.test.mjs', 'test/f001.test.mjs', 'test/cfg.test.mjs'); log('taken over at rest: runs', len(s.runs(at)), 'wrong', w)
c, o, e, t = s.sq('status'); log('status', c, o[:900].replace('\n', ' | '))
at = now(); all_run(f'{new}: the whole suite after the takeover'); log('runs', len(s.runs(at)))
at = now(); s.sq('stop'); s.use('stable'); s.start(); w = honest('back', 5, 'test/bad.test.mjs', 'test/f001.test.mjs'); log('back at rest: runs', len(s.runs(at)), 'wrong', w)
all_run('stable: the whole suite')
move(1, 2); s.put('test/new.test.mjs', T + "it('n',()=>{throw 1});\n"); full['test/new.test.mjs'] = 'fail'; time.sleep(.3)
at = now(); s.sq('stop'); s.use(new); s.start(); w = honest('open work', 8, 'test/f001.test.mjs', 'test/new.test.mjs', 'test/bad.test.mjs', 'test/f002.test.mjs')
check(not w, 'open work of stable: nothing current is wrong, no wrong word', w); log('runs', len(s.runs(at))); all_run(f'{new}: the whole suite after open work')
move(2, 2); time.sleep(.3); at = now(); s.sq('stop'); s.use('stable'); s.start(); w = honest('back open', 8, 'test/f002.test.mjs', 'test/bad.test.mjs', 'test/f003.test.mjs')
check(not w, f'open work of {new} in stable: nothing current is wrong', w); all_run('stable: the whole suite again')
move(3, 2); time.sleep(.3); s.kill(); s.use(new); s.start(); w = honest('killed', 8, 'test/f003.test.mjs', 'test/bad.test.mjs', 'test/f004.test.mjs')
check(not w, 'stable killed with open work: nothing current is wrong', w); all_run(f'{new}: the whole suite after a kill')
if bad: s.dump()
s.sq('stop'); end()

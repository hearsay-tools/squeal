from w import *
# An older daemon is killed some time after an edit; the new one starts. Do the tests of the edit run by themselves? argv: old, new.
old, new = sys.argv[1], sys.argv[2]; M = 6
files = {f'src/m{i}.mjs': 'export const v=1;\n' for i in range(M)}; files.update({f'test/f{i:02}.test.mjs': reads(f'm{i % M}') for i in range(24)})
s = World('killed', files, {}, label=old); full = {k: 'pass' for k in files if k.startswith('test/')}
def all_run():
    r = s.sq('run', '--all', '--wait', '60000'); check(s.until(full, 60) is not None, 'all right', r[0])
s.start(); all_run(); s.sq('stop'); s.use(new); s.start(); all_run(); s.sq('stop'); s.use(old); s.start(); all_run()
v = 1
for delay in (0, .05, .1, .2, .3, .5, .8, .1, .3, .5):
    v = 3 - v; time.sleep(2); at = int(time.time() * 1000)
    s.put('src/m1.mjs', f'export const v={v};\n// {delay} {time.time()}\n'); full.update({f'test/f{i:02}.test.mjs': 'pass' if v == 1 else 'fail' for i in range(24) if i % M == 1})
    time.sleep(delay); s.kill(); before = s.runs(at); s.use(new); t = int(time.time() * 1000); s.start(); x = s.until(full, 10); st = s.store()
    log('KILL', old, '->', new, 'after', delay, 'ran before', len(before), 'after', len(s.runs(t)), 'right by itself', x, {k: a for k, a in st.items() if a != full[k]})
    [check(False, 'a wrong word', k, a) for k, a in st.items() if a in ('pass', 'fail') and a != full[k]]
    all_run(); s.sq('stop'); s.use(old); s.start(); all_run()
s.sq('stop'); end()

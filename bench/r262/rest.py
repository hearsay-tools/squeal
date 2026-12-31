from w import *
# Step 2. A worktree at rest with a pause above 30 s. argv: which part.
part = sys.argv[1]
files = {'test/a.test.mjs': reads('a'), 'test/b.test.mjs': reads('b'), 'test/cfg.test.mjs': CFG, 'src/a.mjs': 'export const v=1;\n', 'src/b.mjs': 'export const v=1;\n'}
s = World('rest', files, {}, trees=2)
s.start(); r = s.sq('run', '--all', '--wait', '60000'); s.start(1); r = s.sq('run', '--all', '--wait', '60000', w=1)
want = {'test/a.test.mjs': 'pass', 'test/b.test.mjs': 'pass', 'test/cfg.test.mjs': 'pass'}
check(s.until(want, 90) is not None, 'first results', s.store())
def rest(sec=110):
    t = time.time(); time.sleep(sec); l = s.looks(t)
    log('states', s.store()); log(f'rested {sec}s; git status calls of both worktrees', l); return l
rest()
if part == 'news':
    s.put('src/a.mjs', 'export const v=2;\n'); check((x := s.until({'test/a.test.mjs': 'fail'}, 40)) is not None and x < 15, 'an ordinary edit at rest', x)
    rest(100)
    s.put('test/n.test.mjs', T + "it('n',()=>{throw Error('new')});\n"); check((x := s.until({'test/n.test.mjs': 'fail', 'test/b.test.mjs': 'pass'}, 60)) is not None and x < 20, 'a new file at rest', x, s.store())
    rest(100)
    s.g('config', 'probe.mode', 'bad'); check((x := s.until({'test/cfg.test.mjs': 'fail'}, 70)) is not None and x < 45, 'a changed .git/config at rest', x, s.store())
elif part == 'commit':
    before = s.runs()
    s.put('src/b.mjs', 'export const v=2;\n', 1); s.g('commit', '-qam', 'other', w=1)
    check((x := s.until({'test/b.test.mjs': 'fail'}, 60, 1)) is not None and x < 20, 'edit and commit in w2 seen in w2', x)
    time.sleep(5); check(s.store() == want, 'w1 keeps its results', s.store())
    c, st, m = s.named('test/a.test.mjs', 'test/b.test.mjs', 'test/cfg.test.mjs'); check(c == 0, 'w1 named after the commit of w2', c, st, m)
    rest(100)
    # w1 moves to that commit with plumbing alone, from outside: index and files follow.
    s.g('merge', '-q', '--ff-only', 'w2'); check((x := s.until({'test/b.test.mjs': 'fail', 'test/a.test.mjs': 'pass'}, 60)) is not None and x < 35, 'w1 takes the commit', x)
    rest(100)
    s.g('config', 'probe.mode', 'bad')
    c, st, m = s.named('test/cfg.test.mjs'); check(c != 0 , 'named right after the changed config at rest', c, st, m)
    c, st, m = s.named('test/cfg.test.mjs', wait=20000); check(c == 1, 'named --wait after it', c, st, m)
elif part.startswith('gitfail'):
    t = time.time(); s.mood('fail')
    if part == 'gitfail-edit':
        s.put('src/a.mjs', 'export const v=2;\n'); time.sleep(3)
        for a in ((), ('test/a.test.mjs',), ('test/b.test.mjs',)):
            c, o, e, d = s.sq('status', *a); check(c == 3 and ', current' not in o, f'status {a} while git fails', c, (o + e)[-300:].replace('\n', ' | '))
        for a in (('why', 'a'), ('failures',), ('checks',), ('code',)):
            c, o, e, d = s.sq(*a); check(c == 3, f'{a} while git fails', c)
        hold = 40
    else: hold = 70  # nobody asks
    while time.time() - t < hold: time.sleep(1)
    said = s.looks(t); log('looks while git failed', said); calls = [l.split(' ', 2) for l in (s.b / 'git.log').read_text().splitlines()]
    log('git calls that failed', len([1 for a, m, _ in calls if m == 'fail' and float(a) >= t]), [(round(float(a) - t, 1), c[:60]) for a, m, c in calls if m == 'fail' and float(a) >= t][:14])
    s.mood('ok'); t = time.time()
    if part == 'gitfail-edit':
        x = s.until({'test/a.test.mjs': 'fail'}, 330); check(x is not None, 'after git works again the edit is noticed without a request', x)
    else:
        while time.time() - t < 320:
            time.sleep(.2)
            ok = [x for x in s.looks(t) if x[1] == 'ok']
            if ok: break
        log('first good look after git works again', ok[:3], 'after', round(time.time() - t, 1)); time.sleep(3)
    c, o, e, d = s.sq('status'); check(c == 0 and 'No verdict' not in o + e, 'status after git works again', c, (o + e)[:300].replace('\n', ' | '))
    c, st, m = s.named('test/a.test.mjs'); check(c == (1 if part == 'gitfail-edit' else 0), 'named after it', c, st, m)
    c, st, m = s.named('test/b.test.mjs', 'test/cfg.test.mjs'); check(c == 0, 'named others after it', c, st, m)
if bad: s.dump()
s.sq('stop'); end()

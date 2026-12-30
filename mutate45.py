"""Takes one part of the rule out: a test has to fail. mutate45.py <first> <last>"""
import re, subprocess, sys
D = 'crates/squeal-daemon/src/'
I, C, T = D + 'test_news/images.rs', D + 'test_news/cache.rs', D + 'writer/transaction.rs'
SITES = [('always room for a decode ahead', I, 'taken.is_empty() ||', 'true ||'),
         ('decode does not ask for room', C, 'kept.is_none() && epoch.images.fits(wt)', 'kept.is_none()'),
         ('a quiet hook is no use', C, '        e.images.used(wt);\n', ''),
         ('one on its way does not count', I, 'l.decoding.is_some() || l.image().is_some_and', 'l.image().is_some_and'),
         ('one unread counts too', I, 'read.elapsed() <= UNREAD)', 'read.elapsed() <= UNREAD * 99)'),
         ('several first decodes at once', I, 'own > 0 && own', 'own'),
         ('nothing goes before a whole read', I, '        let coming = Self::size(&lines, lines.get(wt));\n', '        if TOGETHER > 0 {\n            return;\n        }\n        let coming = Self::size(&lines, lines.get(wt));\n'),
         ('no look at each commit', T, 'if epoch.unread()', 'if false && epoch.unread()')]
rc = 0
for n in range(int(sys.argv[1]), int(sys.argv[2])):
    name, file, old, new = SITES[n]
    before = open(file).read(); assert before.count(old) == 1, (file, old, before.count(old))
    open(file, 'w').write(before.replace(old, new))
    p = subprocess.run(['cargo', 'test', '--locked', '-p', 'squeal-daemon', '--features', 'dev-harness', '--lib', '--', 'test_news::'], capture_output=True, text=True)
    open(file, 'w').write(before)
    ran = 'test result' in p.stdout
    failed = sorted(set(re.findall(r'^    (\S+::\S+)$', p.stdout.split('failures:')[-1], re.M))) if 'failures:' in p.stdout else []
    print('MUTANT', name, '| caught by' if failed else '| NOT CAUGHT', len(failed), failed[:6], '' if ran else p.stderr[-2000:], flush=True)
    rc |= not failed
sys.exit(rc)

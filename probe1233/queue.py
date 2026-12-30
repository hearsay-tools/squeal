"""queue.py <package> <work>: rows per save with 2,500 files while 100 wait."""
import re, sys
from pathlib import Path
t = Path(__file__).with_name('cost.py').read_text()
def sub(a,b):
    global t; assert a in t, a; t = t.replace(a,b,1)
sub("test('f{i} works',()=>{{ if(!v) throw 1; }});\\n\")", "test('f{i} works',()=>{{ if(!v) throw 1; }});\\n\" if i < F-100 else \"import test from 'node:test';\\nimport {existsSync} from 'node:fs';\\nimport {setTimeout} from 'node:timers/promises';\\nimport {v} from '../src/shared.mjs';\\n\" + f\"test('f{i} works',async()=>{{ while(!existsSync('../go')) await setTimeout(100); }});\\n\")")
sub("sh('git','init'", "(one/'src/shared.mjs').write_text('export const v = 1;\\n'); (base/'go').write_text('')\nsh('git','init'")
sub("a = wrote(); time.sleep(10)", """(base/'go').write_text(''); print(sh(pkg/'bin/squeal','run','test/f2499.test.mjs','--wait','60000')[-200:])
(one/'src/shared.mjs').write_text('export const v = 1; // known\\n'); time.sleep(3); print(sh(pkg/'bin/squeal','status','--wait','200000')[-300:])
def waiting():
    with db() as d: return d.execute("select pending,count(*),min(revision),max(revision) from test_file_keys where pending is not null group by 1").fetchall()
print('WAITING before', waiting()); (base/'go').unlink(); (one/'src/shared.mjs').write_text('export const v = 1; // queue\\n'); time.sleep(12); print('WAITING', waiting())
a = wrote(); time.sleep(10)""")
sub("said = sh(pkg/'bin/squeal','status','--wait','60000',f'test/f{i*7:04}.test.mjs').splitlines()[-1][:120]", "time.sleep(4); said = waiting()")
sub("sh(pkg/'bin/squeal','stop')", "(base/'go').write_text(''); s = time.monotonic(); print('AT THE END', sh(pkg/'bin/squeal','status','--wait','200000')[-300:], round(time.monotonic()-s,1), 's', waiting()); sh(pkg/'bin/squeal','stop')")
exec(compile(t,'cost','exec'))

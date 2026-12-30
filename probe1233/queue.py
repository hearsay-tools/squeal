"""queue.py <package> <work>: rows per save while 100 of 700 files wait for the other worktree."""
import sys
from pathlib import Path
t = Path(__file__).with_name('cost.py').read_text()
def sub(a,b,n=1):
    global t; assert t.count(a) >= 1, a; t = t.replace(a,b,n)
sub('F = 2500','F = 700')
sub("test('f{i} works',()=>{{ if(!v) throw 1; }});\\n\")", "test('f{i} works',()=>{{ if(!v) throw 1; }});\\n\" if i < F-100 else \"import test from 'node:test';\\nimport {existsSync} from 'node:fs';\\nimport {setTimeout} from 'node:timers/promises';\\nimport {v} from '../src/shared.mjs';\\n\" + f\"test('f{i} works',async()=>{{ while(!existsSync('../go')) await setTimeout(100); }});\\n\")")
sub("sh('git','init'", "(one/'src/shared.mjs').write_text('export const v = 1;\\n'); (base/'go').write_text('')\nsh('git','init'")
sub("json.dumps(dict(nodeTest", "json.dumps(dict(baseline=dict(onStart='lookup-then-run-missing'),nodeTest")
sub("a = wrote(); time.sleep(10)", """w1 = one
def waiting():
    with db() as d: return d.execute("select substr(w.root,-2),pending,count(*),min(revision),max(revision) from test_file_keys k join worktrees w on w.id=k.worktree_id where pending is not null group by 1,2").fetchall()
print(sh(pkg/'bin/squeal','run','--all','--wait','280000')[-200:]); print('WAITING before', waiting()); sh('git','commit','-qam','known')
two = base/'w2'; sh('git','worktree','add','-q','-b','two',two); (two/'node_modules').mkdir(); one = two; time.sleep(2.5); print(sh(pkg/'bin/squeal','start')[:100]); time.sleep(8); print('w2', waiting(), sh(pkg/'bin/squeal','status')[:200]); sh(pkg/'bin/squeal','stop')
(base/'go').unlink(); (w1/'src/shared.mjs').write_text('export const v = 1; // queue\\n'); time.sleep(8); (two/'src/shared.mjs').write_text('export const v = 1; // queue\\n'); sh(pkg/'bin/squeal','start'); time.sleep(6); sh(pkg/'bin/squeal','stop'); print('stopped', waiting()); sh(pkg/'bin/squeal','start'); time.sleep(8); print('WAITING', waiting())
real = db
db = lambda: contextlib.closing(sqlite3.connect(f'file:{w1}/.git/squeal/store.sqlite?mode=ro', uri=True, timeout=10))
a = wrote(); time.sleep(10)""")
sub("said = sh(pkg/'bin/squeal','status','--wait','60000',f'test/f{i*7:04}.test.mjs').splitlines()[-1][:120]", "time.sleep(4); said = waiting()")
sub("sh(pkg/'bin/squeal','stop')", "(base/'go').write_text(''); s = time.monotonic(); print('AT THE END', sh(pkg/'bin/squeal','status','--wait','200000')[-200:], round(time.monotonic()-s,1), 's'); time.sleep(15); print('LEFT', waiting()); sh(pkg/'bin/squeal','stop'); one = w1; sh(pkg/'bin/squeal','stop')") if False else None
t = t[:t.rindex("sh(pkg/'bin/squeal','stop')")] + """(base/'go').write_text(''); s = time.monotonic(); print('AT THE END', sh(pkg/'bin/squeal','status','--wait','200000')[-200:], round(time.monotonic()-s,1), 's'); time.sleep(15); print('LEFT', waiting()); sh(pkg/'bin/squeal','stop'); one = w1; sh(pkg/'bin/squeal','stop')"""
exec(compile(t.replace("f'file:{one}/.git","f'file:{one if (one/\".git\").is_dir() else base/\"w1\"}/.git"),'cost','exec'))

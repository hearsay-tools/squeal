import { execFileSync } from "node:child_process";
import { expect, it } from "vitest";

// Exercise the verdicts without importing the trial's argument parser or claiming the host lock.
function verdict(code: string) {
  return execFileSync(
    "python3",
    [
      "-B",
      "-c",
      `
import sys, types
sys.path.insert(0, 'bench/beta-check')
sys.modules['observe'] = types.ModuleType('observe')
def check(ok, why):
    if not ok: raise AssertionError(why)
sys.modules['observe'].check = check
from load import *
${code}`,
    ],
    { encoding: "utf8" },
  ).trim();
}

it("rejects even a transient complete short list, but allows discovery to catch up", () => {
  expect(
    verdict(`
for complete in (False, True):
    try:
        print(whole(dict(complete=complete, testFiles=[{}], verdict=dict(testFiles=1)), 2622))
    except AssertionError: print('short')
`),
  ).toBe("False\nshort");
});

it("gates each measure at its own ratio, with unequal work overriding even a failure", () => {
  expect(
    verdict(`
import many
from many import compare
many.record = lambda *a, **k: None
base = dict(total_cpu_s=10, daemon_pss=10, total_pss=10, wchar=10, silent=0, answer_s=10, tests=10, rows=10, steal_pct=5)
for delta in (dict(total_cpu_s=15, tests=11, answer_s=11), dict(total_cpu_s=15.01), dict(silent=1),
              dict(answer_s=11.01), dict(total_cpu_s=20, tests=12), dict(tests=8), dict(wchar=30),
              dict(rows=16), dict(rows=16, steal_pct=5.1), dict(timeout=1), dict(oom=1), dict(keyed_min=2000)):
    note = []
    try:
        compare(base, dict(base, **delta), note)
        print('pass')
    except AssertionError: print('fail')
    except ValueError: print('error')
    assert 'stable' in note[0] and 'beta' in note[0] and 'ratio' in note[0]
lookup = dict(base, tests=0)
compare(lookup, lookup, [])
try: compare(lookup, lookup, [], (base, dict(base, oom=1)))
except ValueError: print('error')
try: compare(lookup, base, [])
except ValueError: print('error')
`),
  ).toBe(
    "pass\nfail\nfail\nfail\nerror\nerror\nfail\nfail\nerror\nerror\nerror\nerror\nerror\nerror",
  );
});

it("shows the start byte allowance without relaxing the single edit limit", () => {
  expect(
    verdict(`
import many
base = dict(wchar=100, steal_pct=0, tests=0)
many.record = lambda name, result, detail: print(result, 'stable 100' in detail and 'beta ' in detail and 'limit' in detail)
assert many.LIMITS['start']['wchar'] == 2.1
assert many.LIMITS['edit']['wchar'] == 1.5
for phase in ('start', 'edit'):
    for value in (many.LIMITS[phase]['wchar']*100, many.LIMITS[phase]['wchar']*100+1):
        try: many.compare(base, dict(base, wchar=value), [], phase=phase); print('ok')
        except AssertionError: print('over')
`),
  ).toBe("MEASURED True\nok\nMEASURED True\nover\nok\nover");
});

it("counts a committed rewrite even when the value is unchanged, but not a rollback", () => {
  expect(
    verdict(`
import sqlite3, many
with sqlite3.connect(':memory:') as db:
    db.execute('create table meta(key text primary key, value text)')
    db.execute('create table known_states(id integer primary key, outcome text)')
    many.counters(db)
    db.execute("insert into known_states values(1,'pass')")
    db.execute("update known_states set outcome='pass'")
    db.commit()
    db.execute('delete from known_states')
    db.rollback()
    print(db.execute('select n from load_count').fetchone()[0])
`),
  ).toBe("2");
});

it("waits for the whole listing, allowing unkeyed manual files but not pending work", () => {
  expect(
    verdict(`
import sqlite3, many
with sqlite3.connect(':memory:') as db:
    db.execute('create table test_file_keys(worktree_id, project, key, pending)')
    many.store = lambda sql,*params: db.execute(sql,params).fetchall()
    db.executemany("insert into test_file_keys values('x','unit',1,null)", [()] * 2331)
    print(many.settled(['x']))
    db.executemany("insert into test_file_keys values('x','e2e',null,null)", [()] * 140)
    print(many.settled(['x']))
    db.execute("update test_file_keys set pending='queued' where rowid=1")
    print(many.settled(['x']))
`),
  ).toBe("[]\n[('x', 2331)]\n[]");
});

it("repairs both Git links after a boat mount moves, rejecting other mismatches", () => {
  expect(
    verdict(`
from pathlib import Path
from tempfile import TemporaryDirectory
with TemporaryDirectory() as d:
    w = Path(d)/'c'; w.mkdir()
    where = sys.modules['where'] = types.ModuleType('where')
    where.A = where.IN = Path(d)/'a'; sys.modules['seed'] = types.ModuleType('seed')
    from prepare import links
    g = where.A/'.git/worktrees/c'; g.mkdir(parents=True)
    (w/'.git').write_text(f'gitdir: /var/lib/ascii-lazy/retired{g}\\n')
    (g/'gitdir').write_text(f'/var/lib/ascii-lazy/retired{w}/.git\\n')
    links(w); links(w)
    assert (w/'.git').read_text() == f'gitdir: {g}\\n' and (g/'gitdir').read_text() == f'{w}/.git\\n'
    (g/'gitdir').write_text('unexpected')
    try: links(w)
    except RuntimeError: print('rejected')
    (g/'gitdir').unlink(); (g/'gitdir').symlink_to(w/'.git')
    try: links(w)
    except RuntimeError as e: print(e)
`),
  ).toBe("rejected\nunexpected worktree symlink");
});

it("records expensive edits without waiving a missing or invalid arm", () => {
  expect(
    verdict(`
from pathlib import Path
from tempfile import TemporaryDirectory
import json, re, many
inputs = sys.modules['inputs'] = types.ModuleType('inputs')
with TemporaryDirectory() as d:
    inputs.W = inputs.R = Path(d)
    inputs.P, inputs.STABLE, inputs.json, inputs.re = Path, '0.1.812', json, re
    inputs.opt = types.SimpleNamespace(command='run', node_bin='node')
    import common
    common.EV.mkdir()
    common.log = lambda *a: None
    many.check, many.step = common.check, common.step
    base = dict(wchar=100, total_cpu_s=1, rows=10, steal_pct=0, tests=0, edits=10)
    over = dict(base, rows=16)
    for edit in (base, over, {}, dict(over, oom=1), dict(over, edits=9), dict(over, wchar=None), over):
        many.cost_per_edit({True:(base, base), False:(base, edit)})
        row = common.results[-1]
        print(row['result'], row['required'])
        if row['result'] == 'FAIL':
            assert 'rows' in row['detail'] and 'ratio' in row['detail']
            many.LIMITS['block_edit'] = True
`),
  ).toBe("PASS True\nFAIL False\nERROR True\nERROR True\nERROR True\nERROR True\nFAIL True");
});

it("charges a signal to the product unless the OOM kill count rose, even on an early exit", () => {
  expect(
    verdict(`
from pathlib import Path
from tempfile import TemporaryDirectory
import json, re
inputs = sys.modules['inputs'] = types.ModuleType('inputs')
with TemporaryDirectory() as d:
    inputs.W = inputs.R = Path(d)
    inputs.P, inputs.STABLE, inputs.json, inputs.re = Path, '0.1.812', json, re
    inputs.opt = types.SimpleNamespace(command='run', node_bin='node')
    import common
    common.EV.mkdir()
    common.log = lambda *a: None
    events, vm = Path(d)/'memory.events', Path(d)/'vmstat'
    vm.write_text('oom_kill 200\\n')
    read = common.oom
    common.oom = lambda: read(events, vm)
    print(common.oom())
    for count, signal in [(3, True), (5, True), (4, False)]:
        events.write_text('oom 7\\noom_kill 3\\n')
        with common.step('Quick saves'), common.no_oom():
            events.write_text(f'oom_kill {count}\\n')
            if signal: raise common.Product('hook exited -9')
        row = common.results[-1]
        print(row['result'], f'oom_kill {count-3}' in row['detail'])
`),
  ).toBe("200\nFAIL False\nERROR True\nERROR True");
});

it("limits the sum, counting a live child and its reaped work exactly once", () => {
  expect(
    verdict(`
import many
# pid -> (parent, start time, own ticks, waited ticks); store is a daemon too.
ps = {1:(0,1,80,10),2:(1,2,20,0),3:(1,3,7,5),4:(3,4,8,0),5:(0,5,500,0)}
roots = {1:1, 2:2}
print(many.cpu_ticks(many.family(ps, roots), roots))
ps[1] = (0,1,80,30)
del ps[3],ps[4]
print(many.cpu_ticks(many.family(ps, roots), roots))
try: many.family(ps, {1:2})
except ValueError: print('changed')
many.record = lambda *a, **k: None
for phase in ('start', 'edit'):
    base = dict(cpu_s=1, children_cpu_s=9, total_cpu_s=10, wchar=10, tests=0, steal_pct=0)
    many.compare(base, dict(base, cpu_s=14, children_cpu_s=1, total_cpu_s=15), [], phase=phase)
    try: many.compare(base, dict(base, children_cpu_s=15, total_cpu_s=16), [], phase=phase)
    except AssertionError: print('over')
`),
  ).toBe("(100, 30)\n(100, 30)\nchanged\nover\nover");
});

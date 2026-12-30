import { execFileSync } from "node:child_process";
import { expect, it } from "vitest";

// Real disposable worktrees, store swap, steps and verdict. No session, network or host lock.
function trial(body: string, version = 256) {
  execFileSync("python3", [
    "-B",
    "-c",
    `
import sys, types, json, os, re, sqlite3, subprocess as sp, tempfile, contextlib, io
from pathlib import Path
sys.path.insert(0, 'bench/beta-check')
tmp = tempfile.TemporaryDirectory()
x = sys.modules['inputs'] = types.ModuleType('inputs')
x.W = Path(tmp.name); x.R = x.W/'trial'; x.STATE = x.W/'state.json'
x.P, x.STABLE, x.json, x.re, x.os, x.sp = Path, '0.1.812', json, re, os, sp
x.opt = types.SimpleNamespace(command='run', node_bin='node', local=True, store=True, setup_only=False, trees=3)
x.release = dict(version='0.2.0-beta.${version}')
x.OK, x.PRODUCT, x.NO_VERDICT, x.DIRTY = 0,1,2,4
import common, check, prepare, seed, pair as m
from common import A, B, G, W, run, Product
common.EV.mkdir(); A.mkdir(parents=True)
run(A,'git','init','-q')
run(A,'git','-c','user.name=trial','-c','user.email=test@example.com','commit','-qm','pin','--allow-empty')
m.PIN = run(A,'git','rev-parse','HEAD').strip()
run(A,'git','worktree','add','-q','--detach',B,m.PIN)
G.mkdir(); db = G/'store.sqlite'
with contextlib.closing(sqlite3.connect(db)) as con:
    con.executescript('create table meta(key primary key,value); create table worktrees(id,root,common_dir);')
for name in ['code','lint']: (G/(name+'.sqlite')).touch()
original = db.stat().st_ino
before = run(A,'git','worktree','list','--porcelain')
prepare.clones = prepare.installs = prepare.package = lambda: 'ok'
seed.histories = lambda *a: None
check.mine = lambda: []
check.began = check.now()
started = []; calls = []
check.begin = lambda: started.append(True)
m.Meter.watch = lambda s, done: None
m.oom = lambda: 0
def command(w,*args,**kw):
    if args[0] in ('git','cp'): return run(w,*args,**kw)
    return types.SimpleNamespace(returncode=0)
m.run = command
def play(trees, stable, pool, meter, b, c, budget=1200):
    assert db.stat().st_ino != original
    calls.append(stable)
    b.update(tests=0,rows=10,total_cpu_s=10,daemon_pss=10,total_pss=10,wchar=10,silent=0,answer_s=10,
             steal_pct=0,states_min=3000,keyed_min=2300,seconds=10,oom=0)
    c.update(b,edits=10)
    fault(stable, b, c, meter)
m.play = play
def run_trial():
    with contextlib.redirect_stdout(io.StringIO()) as summary:
        check.trial(); check.finish(True)
    out = json.loads((W/'result.json').read_text())
    if started:
        assert db.stat().st_ino == original and run(A,'git','worktree','list','--porcelain') == before
    return out, summary.getvalue()
${body}`,
  ]);
}

it("runs the beta and ordinary checks after stable times out", () => {
  expect(() =>
    trial(`
def fault(stable,b,c,meter):
    if stable: raise TimeoutError('listing')
out, summary = run_trial()
assert calls == [True,False] and started, (calls, started, out)
assert out['verdict'] == 'PASS' and 'NOT MEASURED' in summary
assert [r['step'] for r in out['recorded'] if r['result']=='NOT MEASURED'] == ['Many worktrees','Cost per edit']
`),
  ).not.toThrow();
});

it.each([
  "b.update(timeout='listing')",
  "c.update(timeout='edit 9',edits=6)",
  "b.pop('answer_s')",
  "b.update(states_min=2470)",
  "b.update(keyed_min=2000)",
  "b.update(oom=1)",
  "c.update(oom=1)",
  "c.update(edits=9)",
  "raise Product('hook exited -9')",
  "meter.ended.add((12,1))",
])("requires beta failure despite high steal and unfinished stable: %s", (fault) => {
  trial(
    `
def fault(stable,b,c,meter):
    if stable: raise Product('stable hook')
    b.update(steal_pct=12)
    ${fault}
out, summary = run_trial()
assert calls == [False,True] and started and out['verdict']=='FAIL', out
assert out['not_passed'][0]['result']=='FAIL'
`,
    257,
  );
});

it.each([true, false])("repeats a high-steal pair at most once (recovered: %s)", (recovered) => {
  trial(`
def fault(stable,b,c,meter):
    if not stable and (len(calls)==2 or ${recovered ? "False" : "True"}): c.update(steal_pct=5.1)
out, summary = run_trial()
assert calls == [True,False]*2 and started and out['verdict']=='PASS', (calls, out)
rows = [r for r in out['recorded'] if r['step'] in ('Many worktrees','Cost per edit')]
assert len(rows) == ${recovered ? 0 : 2} and all(r['result']=='NOT MEASURED' for r in rows), rows
assert 'steal' in summary
`);
});

it("does not repeat without time for another pair", () => {
  trial(`
m.now = lambda: len(calls)*601
def fault(stable,b,c,meter): b.update(steal_pct=11)
out, summary = run_trial()
assert calls == [True,False] and started and out['verdict']=='PASS' and 'NOT MEASURED' in summary
`);
});

it.each(["raise ValueError('bad counter')", "c.update(wchar=None)", "c.update(tests=1)"])(
  "proves restoration and continues even on a driver error: %s",
  (fault) => {
    trial(`
def fault(stable,b,c,meter):
    if not stable: ${fault}
out, summary = run_trial()
assert started and out['verdict']=='NO VERDICT' and out['not_passed'][0]['result']=='ERROR', out
`);
  },
);

it("will not run ordinary checks on an unproven restoration", () => {
  trial(`
def fault(stable,b,c,meter):
    if not stable: (W/'original'/'store.sqlite').write_bytes(b'changed')
out, summary = run_trial()
assert not started and out['verdict']=='NO VERDICT' and out['not_passed'][0]['result']=='ERROR', out
`);
});

it("counts a stable restart, leaves its CPU out but still gates other measures", () => {
  trial(`
def fault(stable,b,c,meter):
    if stable:
        meter.ended.add((12,1)); b.update(total_cpu_s=None); c.update(total_cpu_s=None)
    else: b.update(wchar=22)
out, summary = run_trial()
assert started and out['verdict']=='FAIL' and 'wchar' in out['not_passed'][0]['detail'], out
assert 'stable restarted 1 time' in summary and 'NOT MEASURED' in summary
`);
});

it.each([true, false])("keeps the existing edit gate (blocking: %s)", (blocking) => {
  trial(`
m.LIMITS['block_edit'] = ${blocking ? "True" : "False"}
def fault(stable,b,c,meter):
    if not stable: c.update(rows=16)
out, summary = run_trial()
row, = [r for r in out['${blocking ? "not_passed" : "recorded"}'] if r['step']=='Cost per edit']
assert started and row['result']=='FAIL' and 'ratio' in row['detail'] and 'rows' in row['detail'], out
assert out['verdict']=='${blocking ? "FAIL" : "PASS"}'
`);
});

it("runs both arms after a stable restart with usable non-CPU numbers", () => {
  trial(`
def fault(stable,b,c,meter):
    if stable:
        meter.ended.add((12,1)); b.update(total_cpu_s=None); c.update(total_cpu_s=None)
out, summary = run_trial()
assert started and out['verdict']=='PASS' and 'stable restarted 1 time' in summary
assert any('stable restarted' in r['step'] and r['result']=='NOT MEASURED' for r in out['recorded'])
`);
});

it.each(["stable", "both"])("does not blame the beta for OOM in %s", (who) => {
  trial(`
def fault(stable,b,c,meter):
    if ${who === "both" ? "True" : "stable"}: c.update(oom=1)
out, summary = run_trial()
assert started and out['verdict']=='${who === "both" ? "NO VERDICT" : "PASS"}' and 'OOM' in summary, out
`);
});

it("retains an observed beta failure even if preparing the following stable copy fails", () => {
  trial(
    `
def fault(stable,b,c,meter):
    seed.histories = lambda *a: (_ for _ in ()).throw(ValueError('cannot seed'))
    raise Product('hook error')
out, summary = run_trial()
assert started and out['verdict']=='FAIL' and 'hook error' in summary, out
assert any(x['result']=='ERROR' for x in out['not_passed'])
`,
    257,
  );
});

it("does not repeat unequal work to turn an error into a pass", () => {
  trial(`
def fault(stable,b,c,meter):
    b.update(tests=10 if stable else 12,steal_pct=6)
out, summary = run_trial()
assert started and calls==[True,False] and out['verdict']=='NO VERDICT' and 'unequal' in summary
`);
});

it("reports a beta restart on the retry rather than waiving it as noisy", () => {
  trial(`
def fault(stable,b,c,meter):
    b.update(steal_pct=6)
    if len(calls)==4: meter.ended.add((14,1))
out, summary = run_trial()
assert started and calls==[True,False]*2 and out['verdict']=='FAIL' and 'beta restarted 1 time' in summary
`);
});

it("keeps an OOM kill across a failed hook", () => {
  trial(`
m.oom = lambda: int(len(calls)==2)
def fault(stable,b,c,meter):
    if not stable: raise Product('hook error')
out, summary = run_trial()
assert started and out['verdict']=='FAIL' and 'beta hit OOM' in summary and 'hook error' in summary
`);
});

it("requires a proof that a stopped arm has no live process", () => {
  trial(`
check.mine = lambda: [(1,'daemon')]
m.wait_for = lambda test,end,why: test() or (_ for _ in ()).throw(TimeoutError(why))
def fault(stable,b,c,meter): pass
out, summary = run_trial()
assert not started and out['verdict']=='NO VERDICT' and 'still serving' in summary
`);
});

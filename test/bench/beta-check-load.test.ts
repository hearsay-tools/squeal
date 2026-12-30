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
from many import compare
base = dict(cpu_s=10, daemon_pss=10, total_pss=10, wchar=10, silent=0, answer_s=10, tests=10, rows=10, steal_pct=5)
for delta in (dict(cpu_s=15, tests=11, answer_s=11), dict(cpu_s=15.01), dict(silent=1),
              dict(answer_s=11.01), dict(cpu_s=20, tests=12), dict(tests=8), dict(wchar=16),
              dict(rows=16), dict(rows=16, steal_pct=5.1), dict(timeout=1)):
    note = []
    try:
        compare(base, dict(base, **delta), note)
        print('pass')
    except AssertionError: print('fail')
    except ValueError: print('error')
    assert 'stable' in note[0] and 'beta' in note[0] and 'ratio' in note[0]
`),
  ).toBe("pass\nfail\nfail\nfail\nerror\nerror\nfail\nfail\nerror\nerror");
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

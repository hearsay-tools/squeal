import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { afterEach, expect, it } from "vitest";
import { MIGRATIONS } from "../../src/core/store/schema.js";

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

/**
 * Runs the real "B fix" scenario on a store that this test fills, with a clock
 * that only its own waits move. The hooks are replaced: the one of the edit
 * makes the store what the beta leaves there, the later ones say what is told.
 * The host lock gets a name of its own, as in beta-check-logs.test.ts.
 */
const DRIVER = `
import json, os, sqlite3, sys, time, types
class Uid(int):
    def __format__(self, spec): return 'test-%d' % os.getpid()
uid = Uid(os.getuid()); os.getuid = lambda: uid
sys.path.insert(0, sys.argv.pop(1)); sys.dont_write_bytecode = True
case = json.loads(sys.argv.pop(1))
import observe, scenario as s
os.unlink(s.lock.path)
A, B = s.A, s.B; clock = [2000.0]
def wait(x): clock[0] += x
time.time = lambda: clock[0]
s.now = observe.now = lambda: clock[0]; s.sleep = observe.sleep = wait
s.ids.update({A: 'aa', B: 'bb'})
file, title = s.files[B], s.titles[B]
s.original[B] = "x('fix-and-review')\\n"; (B / file).write_text("x('wrong-beta-b')\\n")
def write(*rows):
    with sqlite3.connect(s.G / 'store.sqlite') as c:
        for q, *args in rows: c.execute(q, args)
def run(id, w, at, end='completed', path=file):
    write(('insert into runs values(?,?,2,?,null,?,?,?,?)', id, w, json.dumps([dict(project='test:unit', path=path)]), '', at - 900, at, end))
def result(id, w, at, outcome='pass'):
    write(("insert or replace into results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) values(1,'good',?,1,?,2,1,?,?,?)", outcome, w, id, at, at))
write(("insert into checks values(1,'test','test:unit',?,?,null,null,null,0,1)", file, title),
      ("insert into test_file_keys values('bb','test:unit',?,'bad',1,null)", file),
      ("insert into known_states(worktree_id,check_id,outcome,validity,origin_kind) values('bb',1,'fail','current','own')",))
if case.get('before'):
    r = case['before']; run(r['id'], r['w'], 1940_000, r.get('end', 'completed'), r.get('path', file)); result(r['id'], r['w'], 1940_000)
news = [case.get('told', 1)]
def event(w, kind, tool='Read', old='', new=''):
    text = ''
    if tool == 'Edit':
        at = int(clock[0] * 1000) + 200
        write(("update test_file_keys set key='good',revision=2",))
        if case.get('run'):
            run(case['run'], 'bb', at + 900); result(case['run'], 'bb', at + 900)
        if case.get('after'):
            run(case['after'], 'aa', at + 1500); result(case['after'], 'aa', at + 1500)
        if not case.get('lost'):
            write(("update known_states set outcome='pass'",),
                  ("insert into transitions(worktree_id,check_id,kind,from_outcome,to_outcome,revision,at) values('bb',1,'fail-to-pass','fail','pass',2,?)", at))
        clock[0] += 2
    elif w == B and kind == 'PostToolBatch' and news[0]:
        news[0] -= 1; text = f'PASS  [test:unit] {file} > {title}\\n      FAIL -> PASS'
    s.heard[w].append((clock[0], kind + ' ' + tool, text)); s.spent[w].append((clock[0] * 1000, .01))
s.event = event
s.sq = lambda *a, **k: types.SimpleNamespace(returncode=0) if 'expect' in k else ''
s.scenario('B fix', B, False)
from common import results
print('@' + json.dumps({r['step']: [r['result'], r['detail']] for r in results}))
`;

type Case = {
  before?: { id: string; w: string; end?: string; path?: string };
  run?: string;
  after?: string;
  lost?: boolean;
  told?: number;
};

function fix(given: Case): Record<string, [string, string]> {
  const top = mkdtempSync(join(tmpdir(), "bct-"));
  dirs.push(top);
  const store = join(top, "w/p/a/.git/squeal/store.sqlite");
  for (const dir of [
    dirname(store),
    join(top, "w/evidence"),
    join(top, "w/p/b/packages/cezar/test/unit"),
  ])
    mkdirSync(dir, { recursive: true });
  const db = new DatabaseSync(store);
  for (const step of MIGRATIONS) step(db);
  db.close();
  writeFileSync(
    join(top, "w/state.json"),
    JSON.stringify({ release: { stable: "0.1.1" }, ids: {} }),
  );
  const args = [resolve("bench/beta-check"), JSON.stringify(given), "cleanup", "--local"];
  const printed = execFileSync(
    "python3",
    ["-c", DRIVER, ...args, "--work", join(top, "w"), "--node-bin", dirname(process.execPath)],
    { encoding: "utf8", env: { PATH: process.env.PATH, HOME: top } },
  );
  return JSON.parse(printed.slice(printed.lastIndexOf("@") + 1));
}
const RUN = "B fix automatic run: pass";
const ONCE = "B fix pass reported once";
const ofA = { id: "a-0000-44", w: "aa" };

it("takes a pass of the other worktree for the result, names it with its age, and sees it told once", () => {
  const steps = fix({ before: ofA });
  expect(steps[RUN]).toEqual([
    "PASS",
    expect.stringMatching(/TAKEN OVER without a run, from run \S+ of a, 6\ds old/),
  ]);
  expect(steps[ONCE]).toEqual(["PASS", expect.stringContaining("told 1 times")]);
});

it("still fails when a pass that was taken over is told twice or never", () => {
  for (const told of [2, 0]) {
    const steps = fix({ before: ofA, told });
    expect(steps[RUN]?.[0]).toBe("PASS");
    expect(steps[ONCE]).toEqual(["FAIL", expect.stringContaining(`told ${told} times`)]);
  }
});

it("names the worktree's own earlier run", () => {
  const steps = fix({ before: { id: "b-0000-01", w: "bb" } });
  expect(steps[RUN]).toEqual(["PASS", expect.stringMatching(/TAKEN OVER .* of b, 6\ds old/)]);
});

it("names a run after the edit as before, also when the other worktree ran the same text later", () => {
  expect(fix({ before: ofA, run: "b-0000-07" })[RUN]).toEqual([
    "PASS",
    expect.stringContaining("b's own run"),
  ]);
  const replaced = fix({ run: "b-0000-07", after: "a-0000-50" })[RUN];
  expect(replaced).toEqual(["PASS", expect.stringContaining("its row is now of a's later run")]);
  expect(replaced?.[1]).not.toContain("TAKEN OVER");
});

it("takes nothing from a run that did not complete or did not have the file", () => {
  for (const wrong of [{ end: "crashed" }, { path: "other.test.ts" }])
    expect(fix({ before: { ...ofA, ...wrong } })[RUN]).toEqual([
      "FAIL",
      expect.stringContaining("no completed run of this file gave the result"),
    ]);
});

it("still fails when the store has the pass but the worktree never took it", () => {
  const steps = fix({ before: ofA, lost: true });
  expect(steps[RUN]).toEqual(["FAIL", expect.stringContaining("no result of the edited test")]);
  expect(steps[ONCE]?.[0]).toBe("SKIPPED");
});

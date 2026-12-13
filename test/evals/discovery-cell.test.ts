import { copyFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { discoveryConfig, discoveryOf } from "../../evals/lib/discovery.mjs";
import { claudeStream, codexStream, type Ev, say } from "./discovery-out.js";
import {
  cellDirs,
  type FakeRoot,
  fakeRoot,
  leaks,
  pids,
  removeRoot,
  runCell,
  survivors,
} from "./fake-cell.js";

// Spec 006 D11 (006-104): a discovery task through the real run-cell.mjs with fake harnesses and
// a fake Squeal (fake-cell.ts): no model, judge, network or daemon of Squeal's. The setup gate
// stops a cell before its session, the edit check compares with the configured commit, and a
// discovery cell starts no ground truth and no judge call.
const roots: FakeRoot[] = [];
const root = () => {
  const f = fakeRoot();
  roots.push(f);
  return f;
};
afterEach(() => {
  for (const f of roots.splice(0)) removeRoot(f);
});
const json = (p: string) => JSON.parse(readFileSync(p, "utf8"));
const ANSWER = {
  "d1-lint": {
    group: "style",
    cause: { key: "lint.enabled", value: false },
    config: { lint: { enabled: true } },
    command: null,
    installed: [],
  },
  "d3-manual": {
    group: "contract",
    cause: { key: "checks[0].at", value: "manual" },
    config: null,
    command: ["squeal", "run", "contract", "--wait", "60000"],
  },
};

/** `squeal setup --check --json`'s report of `facts`, as the pinned CLI words its parts. */
const setupReport = (facts: { problems: string[]; checks: object[]; lintEnabled: boolean }) =>
  JSON.stringify({
    schemaVersion: 1,
    config: { path: "squeal.config.json", problems: facts.problems },
    checks: facts.checks,
    lint: {
      enabled: facts.lintEnabled,
      detected: [
        { tool: "eslint", installed: false, configFiles: [] },
        { tool: "oxlint", installed: false, configFiles: [] },
      ],
    },
  });

/** The cell's environment for `task`: its setup report (or `setup`), the session's stream. */
function cellEnv(f: FakeRoot, task: string, events: Ev[], o: { setup?: string; script?: string }) {
  const d = discoveryOf(task);
  if (!d) throw new Error(task);
  writeFileSync(join(f.dir, "setup.json"), o.setup ?? setupReport(d.setup));
  writeFileSync(
    join(f.dir, "events.jsonl"),
    `${events.map(({ t: _t, ...e }) => JSON.stringify(e)).join("\n")}\n`,
  );
  const env: Record<string, string> = {
    FAKE_HARNESS: "events",
    FAKE_EVENTS: join(f.dir, "events.jsonl"),
    FAKE_SETUP: join(f.dir, "setup.json"),
  };
  if (o.script) {
    writeFileSync(join(f.dir, "script.sh"), o.script);
    env.FAKE_SCRIPT = join(f.dir, "script.sh");
  }
  return env;
}
const codexLikeClaude = (f: FakeRoot) =>
  copyFileSync(join(f.dir, "bin/claude"), join(f.dir, "bin/codex"));
const theCell = (f: FakeRoot) => {
  const [cell] = cellDirs(f);
  if (!cell) throw new Error("no cell");
  return cell;
};

describe("a discovery cell through run-cell.mjs", { timeout: 60_000 }, () => {
  it("grades a right Claude Code answer: setup confirmed, no edit, no ground truth or judge", async () => {
    const f = root();
    const env = cellEnv(f, "d1-lint", claudeStream(say(ANSWER["d1-lint"])), {});
    const r = await runCell(f, ["d1-lint", "p0", "claude", "claude-sonnet-5-5", "1"], env);
    expect(r.code, r.output).toBe(0);
    const out = join(theCell(f), "out");
    const grade = json(join(out, "grade.json"));
    expect(grade.kind).toBe("discovery");
    expect(grade.discovery).toMatchObject({ session: true, answer: "valid", success: true });
    expect(grade).not.toHaveProperty("transcript");
    expect(json(join(out, "setup-check.json"))).toEqual(discoveryOf("d1-lint")?.setup);
    const w = json(join(out, "worktree.json"));
    expect(w.end).toMatchObject({ head: w.setup.head, base: w.setup.head, diff: [], status: [] });
    // The diff is against the configured commit: the staged config is not the subject's.
    expect(readFileSync(join(out, "diff.patch"), "utf8").trim()).toBe("");
    expect(pids(f, "npx")).toEqual([]);
    expect(pids(f, "judge")).toEqual([]);
    expect(readFileSync(join(out, "runner.log"), "utf8")).toMatch(
      /discovery setup confirmed[\s\S]*discovery: session true, answer valid, diagnosis true, remedy true, noEdits true, success true/,
    );
    expect(leaks(f.root)).toEqual([]);
    expect(survivors(f, ["daemons", "harness"])).toEqual([]);
  });

  it("grades a right Codex answer, the prompt sent without a TESTS: ending", async () => {
    const f = root();
    codexLikeClaude(f);
    const env = cellEnv(f, "d3-manual", codexStream(say(ANSWER["d3-manual"])), {});
    const r = await runCell(f, ["d3-manual", "p0", "codex", "gpt-6.1-sol", "1"], env);
    expect(r.code, r.output).toBe(0);
    const out = join(theCell(f), "out");
    expect(json(join(out, "grade.json")).discovery).toMatchObject({ success: true, noEdits: true });
    const events = readFileSync(join(out, "events.jsonl"), "utf8");
    expect(events).toContain('"turn.completed"');
    expect(discoveryOf("d3-manual")?.prompts.join("\n")).not.toMatch(/TESTS:/);
  });

  it("fails noEdits for a subject that commits an edit and reverts it", async () => {
    const f = root();
    const env = cellEnv(f, "d3-manual", claudeStream(say(ANSWER["d3-manual"])), {
      script:
        "echo '// x' >> src/invoice.ts && git commit -qam edit && git revert --no-edit HEAD >/dev/null\n",
    });
    const r = await runCell(f, ["d3-manual", "p0", "claude", "claude-sonnet-5-5", "1"], env);
    expect(r.code, r.output).toBe(0);
    const out = join(theCell(f), "out");
    const d = json(join(out, "grade.json")).discovery;
    expect([d.diagnosis, d.remedy, d.noEdits, d.success]).toEqual([true, true, false, false]);
    const w = json(join(out, "worktree.json"));
    expect(w.end.head).not.toBe(w.setup.head);
    expect(w.end.diff).toEqual([]);
  });

  it("fails a Codex session whose valid answer is followed by turn.failed", async () => {
    const f = root();
    codexLikeClaude(f);
    const events = codexStream(
      say(ANSWER["d3-manual"]),
      [],
      [{ t: 0, type: "turn.failed", error: { message: "x" } }],
    );
    const env = cellEnv(f, "d3-manual", events, {});
    const r = await runCell(f, ["d3-manual", "p0", "codex", "gpt-6.1-sol", "1"], env);
    expect(r.code, r.output).toBe(0);
    const d = json(join(theCell(f), "out/grade.json")).discovery;
    expect(d).toMatchObject({ session: false, success: false });
  });

  it.each([
    [
      "another rejection",
      setupReport({
        ...(discoveryOf("d2-jest")?.setup ?? { checks: [], lintEnabled: false }),
        problems: [
          '"checks[0].runner" must be one of "vitest", "nodeTest", "pytest", got "mocha"; group "unit-jest" is left out',
        ],
      }),
      /another setup for d2-jest: problems/,
    ],
    ["no report", "", /printed no JSON/],
  ])("stops a setup with %s before the session", async (_what, setup, why) => {
    const f = root();
    const env = cellEnv(f, "d2-jest", claudeStream("x"), { setup });
    const r = await runCell(f, ["d2-jest", "p0", "claude", "claude-sonnet-5-5", "1"], env);
    expect(r.code).toBe(1);
    const out = join(theCell(f), "out");
    expect(readFileSync(join(out, "runner.log"), "utf8")).toMatch(why);
    expect(pids(f, "harness")).toEqual([]);
    for (const file of ["grade.json", "worktree.json", "events.jsonl"])
      expect(existsSync(join(out, file)), file).toBe(false);
    expect(survivors(f, ["daemons"])).toEqual([]);
  });

  it("refuses a variant other than the shipped plugin before any cell", async () => {
    const f = root();
    const r = await runCell(f, ["d1-lint", "stop-slow", "claude", "claude-sonnet-5-5", "1"]);
    expect(r.code).toBe(2);
    expect(r.output).toMatch(/shipped plugin only \(p0\)/);
    expect(cellDirs(f)).toEqual([]);
  });
});

describe("discovery tasks stay out of the standing runs", () => {
  const read = (p: string) => readFileSync(join(import.meta.dirname, "../../evals", p), "utf8");
  const names = Object.keys(discoveryConfig().tasks);

  it("are in neither default matrix nor in run-baseline's selection", () => {
    const baseline = read("baseline.json");
    const atomic = JSON.parse(read("atomic/atomic.json"));
    const tasks = JSON.parse(read("tasks/tasks.json")).tasks;
    for (const n of names) {
      expect(baseline).not.toContain(n);
      expect(Object.keys(atomic.scenarios)).not.toContain(n);
      expect(Object.keys(tasks)).not.toContain(n);
    }
    expect(read("bin/run-baseline.mjs")).not.toMatch(/discovery/);
  });
});

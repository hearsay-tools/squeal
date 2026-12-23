import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";

const { CELLS, GROUPS, chosenCells, schedule, selectCells, templateKey } = await import(
  "../../bench/run-all.mjs" as string
);
const { daemonsOf, firstMessage, refused, stepper } = await import(
  "../../bench/used-cell.mjs" as string
);
const { holdTracker, summarizeHolds, writersOf } = await import(
  "../../bench/lock-watch.mjs" as string
);
const { briefErrors, ownHolds, sessionFacts, usedReport } = await import(
  "../../bench/used-report.mjs" as string
);
const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});
type Cell = { name: string; used?: string };
const names = (cells: Cell[]) => cells.map((c) => c.name);

it("runs the used store only when named, for a pair in the default profile", () => {
  const paired = { profiled: true };
  expect(names(chosenCells("used-store", paired))).toEqual(["used-store"]);
  expect(names(chosenCells("@used", paired))).toEqual(["used-store"]);
  expect(names(chosenCells("", paired))).toEqual(["ref", "wt-3", "wt-6"]);
  for (const spec of ["", "@all"])
    expect(selectCells(spec).filter((c: Cell) => c.used)).toEqual([]);
  expect(GROUPS.all).not.toContain("used-store");
  expect(() => chosenCells("used-store", { profiled: false })).toThrow("only in the default");
  expect(() => chosenCells("ref,used-store", { profiled: true, profile: "oxlint" })).toThrow(
    "only in the default",
  );
  for (const aged of ["store-1.7g", "store-7g", "churn", "ff"])
    expect(() => chosenCells(aged, paired)).toThrow("unsupported cell for Rust");
});

it("gives the used cells their own template and leaves every other cell's as it was", () => {
  const keys = CELLS.map((c: Cell) => [c.name, templateKey(c)]);
  const used = keys.filter(([name]: string[]) => name?.startsWith("used-"));
  expect(used).toEqual([
    ["used-store", "p2550-c17-f0-used"],
    ["used-store-small", "p60-c17-f0-used"],
  ]);
  expect(new Set(keys.map(([, key]: string[]) => key))).toEqual(
    new Set(["p100", "p500", "p2000", "p2000-c10-f30", ...used.map(([, key]: string[]) => key)]),
  );
  const plugins = [
    { label: "ts", backend: "ts" },
    { label: "rust", backend: "rust" },
  ];
  const legs = schedule(chosenCells("used-store", { profiled: true }), plugins, 1);
  expect(legs).toMatchObject([
    { name: "used-store@ts", used: "full", worktrees: 2 },
    { name: "used-store@rust", used: "full", worktrees: 2 },
  ]);
});

it("reads WAL writer locks and nothing else from /proc/locks", () => {
  const text = [
    "1: POSIX  ADVISORY  WRITE 42 fd:01:131075 120 120",
    "1: -> POSIX  ADVISORY  WRITE 43 fd:01:131075 120 120",
    "2: POSIX  ADVISORY  READ  42 fd:01:131075 123 123",
    "3: POSIX  ADVISORY  WRITE 44 fd:01:9 121 122",
    "4: OFDLCK ADVISORY  WRITE -1 fd:01:7 0 EOF",
    "5: FLOCK  ADVISORY  WRITE 45 fd:01:8 0 EOF",
  ].join("\n");
  expect([...writersOf(text)]).toEqual(["131075:42", "7:-1"]);
});

it("folds samples into holds, longest first, with one still open at the end", () => {
  const tracker = holdTracker();
  const by = (...ids: string[]) => new Map(ids.map((id) => [id, "store"]));
  tracker.sample(0, by("1:a"));
  tracker.sample(20, by("1:a"));
  tracker.sample(40, by());
  tracker.sample(60, by("1:a", "2:b"));
  tracker.sample(2060, by("1:a"));
  tracker.sample(2360, by("1:a"));
  expect(summarizeHolds(tracker.holds())).toEqual({
    maxMs: 2300,
    over250ms: 1,
    longest: [
      { store: "store", at: 60, ms: 2300 },
      { store: "store", at: 0, ms: 20 },
      { store: "store", at: 60, ms: 0 },
    ],
  });
  expect(summarizeHolds([])).toEqual({ maxMs: 0, over250ms: 0, longest: [] });
});

it("asks for a first message until a real one comes, and never takes a refusal for one", async () => {
  let at = 1000;
  const answers = [
    { code: 1, text: null },
    { code: 0, text: "SQUEAL: hook unavailable" },
    { code: 0, text: "SQUEAL · all 60 test files are current" },
  ];
  const ctx = {
    now: () => at,
    bridge: {
      sessionStart: async () => {
        at += 100;
        return { ms: 100, stderr: "", ...(answers.shift() ?? { code: 0, text: null }) };
      },
    },
  };
  const wait = async (ms: number) => {
    at += ms;
  };
  const first = await firstMessage(ctx, "/r", 1000, 120_000, wait);
  expect(first.ms).toBe(2300);
  expect(first.attempts).toHaveLength(3);
  expect((await firstMessage(ctx, "/r", at, 5000, wait)).ms).toBeNull();
  expect(refused("registration unavailable")).toBe(true);
  expect(refused(null)).toBe(false);
});

it("never takes a daemon's child, sampled before its exec, for another daemon", () => {
  const daemon = { pid: 10, parent: 1, type: "daemon" };
  const peer = { pid: 20, parent: 2, type: "daemon" };
  const forked = { pid: 11, parent: 10, type: "daemon" };
  const child = { pid: 12, parent: 10, type: "child" };
  expect(daemonsOf([daemon, forked, child, peer])).toEqual([daemon, peer]);
});

it("goes on after a failed step and keeps its reason", async () => {
  const errors: string[] = [];
  const step = stepper(errors, () => 0);
  await step.run("full run wt0", () => Promise.reject(Error("unexpected end of file")));
  expect(await step.run("sessions", async () => 7)).toBe(7);
  expect(errors).toEqual(["full run wt0: unexpected end of file"]);
  expect(step.steps.map((s: { ok: boolean }) => s.ok)).toEqual([false, true]);
});

const hook = (name: string, text: string | null, code = 0) => ({
  kind: "hook",
  hook: name,
  text,
  code,
});
const edit = (type: string, verdictMs: number | null, pushMs: number | null = null) => ({
  kind: "step",
  type,
  verdictMs: verdictMs ?? 60_000,
  outcome: verdictMs === null ? "timeout" : "settled",
  pushMs,
  pushOk: type === "benign" || type === "broad" ? null : pushMs !== null,
});

it("counts each silent hook, late result and missed alert beside the middle value", () => {
  const facts = sessionFacts([
    hook("session-start", "registration unavailable"),
    hook("session-start", "SQUEAL · ready"),
    hook("post-tool-batch", null),
    hook("pre-tool-use", null, 1),
    edit("benign", 100),
    edit("break", null, null),
    edit("fix", 9000, 700),
    edit("broad", 80_000),
    { kind: "step", type: "status" },
  ]);
  expect(facts).toMatchObject({
    expected: 4,
    silent: 2,
    hooks: 4,
    refusedHooks: 2,
    edits: 3,
    result: { n: 2, maxMs: 9000 },
    broad: { n: 1, maxMs: 80_000 },
    alerts: 2,
    alert: { n: 1, maxMs: 700 },
  });
});

it("keeps each reason of a failed leg and counts its failed edit checks", () => {
  const reason = "full run wt0: unexpected end of file";
  const twice = ["wt0: missed break 3", "wt1: wrong or late broad 23", "missed break 3"];
  expect(briefErrors([reason, ...twice, "wrong backend, shape or exit"])).toEqual([
    reason,
    "wrong backend, shape or exit",
    "2 failed checks of edits; first: wt0: missed break 3",
  ]);
  expect(briefErrors([])).toEqual([]);
});

it("takes a backend's own holds from the last counters that could be read", () => {
  const writers = { main: { writeMaxHoldUs: 2_500_000, writeHoldsOver250ms: 3 }, code: {} };
  expect(ownHolds({ backend: "rust", preStop: null, used: { lastStats: { writers } } })).toEqual({
    maxMs: 2500,
    over250ms: 3,
  });
  expect(ownHolds({ backend: "rust" })).toBeNull();
  const logs = { store: { longWriteHoldsMs: [300, 2406] } };
  expect(ownHolds({ backend: "ts", logs })).toEqual({ maxMs: 2406, over250ms: 2 });
});

it("shows a failed leg's numbers and reason beside a correct one's", () => {
  const dir = mkdtempSync(join(tmpdir(), "bench-used-"));
  dirs.push(dir);
  const plan = (backend: string) => ({
    name: `used-store@${backend}`,
    base: "used-store",
    rep: 1,
    used: "full",
    worktrees: 2,
    backend,
  });
  const cells = [plan("ts"), plan("rust"), { ...plan("rust"), name: "used-store@none", rep: 2 }];
  const before = { store: { bytes: 5e9, wal: 0, rows: { results: 3_700_000 } } };
  const legs = {
    ts: { firstMessage: [{ ms: 800, attempts: [{}] }], locks: { maxMs: 900, over250ms: 2 } },
    rust: {
      lastStats: {
        ownerFailures: 1,
        cleanupFailures: 0,
        writers: { main: { writeMaxHoldUs: 5_611_000, writeHoldsOver250ms: 2 } },
      },
      firstMessage: [{ ms: null, attempts: [{ text: null, stderr: "hook | unavailable" }] }],
      locks: { maxMs: 20_400, over250ms: 9 },
      steps: [
        { name: "start wt0", ok: true },
        { name: "full run wt0", ok: false },
      ],
    },
  };
  for (const [backend, used] of Object.entries(legs)) {
    const path = join(dir, "cells", `used-store@${backend}`);
    mkdirSync(path, { recursive: true });
    writeFileSync(
      join(path, "cell.json"),
      JSON.stringify({ backend, used: { before, ...used }, errors: [] }),
    );
    writeFileSync(join(path, "session-wt0.jsonl"), `${JSON.stringify(edit("fix", 90, 70))}\n{"ki`);
  }
  const reason = "full run wt0: unexpected end of file";
  const errors = {
    "used-store@ts": [],
    "used-store@rust": [reason],
    "used-store@none": ["missing cell"],
  };
  const { lines, legs: data } = usedReport(dir, { cells }, errors);
  const text = lines.join("\n");
  expect(text).toContain("| Leg | correct | **failed** at full run wt0 |");
  expect(text).toContain("| store.results rows | 3,700,000 | 3,700,000 |");
  expect(text).toContain("| **none** in 1 asks; last: hook \\| unavailable |");
  expect(text).toMatch(/Longest store lock.*not measured; 0\.90 s \| 5\.61 s; 20 s \|/);
  expect(text).toMatch(/Failures the daemon counts itself.*\| not measured \| 1; 0 \|/);
  expect(text).toContain(`- used-store@rust: ${reason}`);
  expect(data["used-store@none"]).toMatchObject({ before: null, errors: ["missing cell"] });
  expect(usedReport(dir, { cells: [{ name: "ref" }] }, {})).toEqual({ lines: [], legs: null });
});

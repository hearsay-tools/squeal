import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";
import { usedPair } from "./used-fixture.js";

const { CELLS, GROUPS, chosenCells, measuredPlugins, schedule, selectCells, templateKey } =
  await import("../../bench/run-all.mjs" as string);
const { daemonsOf, firstMessage, listed, refused, stepper } = await import(
  "../../bench/used-cell.mjs" as string
);
const { holdTracker, summarizeHolds, writersOf } = await import(
  "../../bench/lock-watch.mjs" as string
);
const { namedHolds, ownHolds, sessionFacts } = await import("../../bench/used-facts.mjs" as string);
const { briefErrors, usedReport } = await import("../../bench/used-report.mjs" as string);
const { trend } = await import("../../bench/trend.mjs" as string);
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
    ["used-store-plain", "p2550-c17-f0-used-plain"],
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
  // Each hold over 250 ms is kept: a slow edit names the one that overlaps it.
  const many = Array.from({ length: 12 }, (_, at) => ({ store: "store", at, ms: 300 }));
  expect(summarizeHolds([...many, { store: "store", at: 99, ms: 9 }]).longest).toEqual(many);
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

it("asks until the test files are listed and keeps the last answer when they never are", async () => {
  let at = 0;
  const answers = [() => ({ code: 0, status: { testFilesListed: true } })];
  const ctx = {
    now: () => at,
    bridge: {
      status: async () =>
        (
          answers.pop() ??
          (() => {
            throw Error("end of file");
          })
        )(),
    },
  };
  const wait = async (ms: number) => {
    at += ms;
  };
  answers.push(() => ({ code: 0, status: { testFilesListed: false } }));
  expect(await listed(ctx, "/r", 0, 5000, wait)).toEqual({ ms: 1000 });
  expect(await listed(ctx, "/r", 0, 5000, wait)).toEqual({ ms: null, last: "end of file" });
});

it("runs one leg of a used-store pair on request, and of no other cell", () => {
  const plugins = [{ backend: "ts" }, { backend: "rust" }];
  const used = chosenCells("used-store-plain", { profiled: true });
  expect(measuredPlugins(plugins, undefined, used)).toBe(plugins);
  expect(measuredPlugins(plugins, "rust", used)).toEqual([{ backend: "rust" }]);
  for (const [list, only, spec] of [
    [plugins, "rust", "ref"],
    [plugins, "go", "used-store"],
    [plugins.slice(0, 1), "ts", "used-store"],
  ])
    expect(() => measuredPlugins(list, only, chosenCells(spec, { profiled: true }))).toThrow(
      "--only",
    );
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

it("names the writes that held a lock longest, as each backend reports them", () => {
  const logs = `x long write: store.sqlite write lock held 683 ms by storeClosures < run; 128 rows written
y long write: code.sqlite write lock held 6145 ms by #write < #record; 14803 rows written`;
  expect(namedHolds({ backend: "ts" }, logs)).toEqual([
    { store: "code", ms: 6145, by: "#write < #record", rows: 14803 },
    { store: "store", ms: 683, by: "storeClosures < run", rows: 128 },
  ]);
  const hold = { kind: "listing", mode: "immediate", holdUs: 5_600_000, changes: 7 };
  const writers = { main: { recentHolds: [hold, { ...hold, mode: "deferred", holdUs: 9e6 }] } };
  const lastStats = { writers };
  expect(namedHolds({ backend: "rust", preStop: { writers }, used: { lastStats } })).toEqual([
    { store: "store", ms: 5600, by: "listing", rows: 7 },
  ]);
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
    ts: {
      listed: [{ ms: 900 }],
      firstMessage: [{ ms: 800, attempts: [{}] }],
      locks: { maxMs: 900, over250ms: 2 },
    },
    rust: {
      listed: [{ ms: null, last: "x" }],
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
  expect(text).toMatch(/Longest store lock.*not measured; 0\.90 s \| failed leg: 5\.61 s; 20 s \|/);
  expect(text).toMatch(/Failures the daemon counts itself.*\| not measured \| 1; 0 \|/);
  expect(text).toContain(
    "| Test files listed, wt0 / wt1 | 0.90 s / not measured | **never**; last: x",
  );
  expect(text).toContain("do not compare them with the other leg's");
  expect(text).not.toContain("Only the");
  expect(usedReport(dir, { cells, only: "rust" }, errors).lines.join()).toContain("never a pass");
  expect(text).toContain(`- used-store@rust: ${reason}`);
  expect(data["used-store@none"]).toMatchObject({ before: null, errors: ["missing cell"] });
  expect(usedReport(dir, { cells: [{ name: "ref" }] }, {})).toEqual({ lines: [], legs: null });
});

it("shows no leg of a pair that does not match as correct, and keeps a good leg whose peer failed", () => {
  const mismatch = "missing leg or unmatched clone, keys, work or edits";
  const legs = ["ref@ts-abc", "ref@rust-def"];
  const good = usedPair(() => {});
  expect(good.correctness).toBe("pass");
  expect(good.scorecard).toContain("| Leg | correct | correct |");
  expect(good.scorecard).toContain("samples each process's memory | every 500 ms | every 500 ms |");
  expect(good.used["ref@ts-abc"].sampleMs).toBe(500);
  expect(trend([{ ...good, dir: "pair" }])).toContain("ref (500 ms samples): ");
  const unmatched = usedPair((cell) => {
    if (cell.backend === "rust") Object.assign(cell.final[0], { keysHash: "other" });
  });
  expect(unmatched.correctness).toBe("failed");
  for (const leg of legs) expect(unmatched.used[leg].errors).toEqual([mismatch]);
  expect(unmatched.scorecard).toContain("| Leg | **failed** | **failed** |");
  expect(unmatched.scorecard).toMatch(/\| Edit to result \| failed leg: .* \| failed leg: /);
  const peer = usedPair((cell) => {
    if (cell.backend === "rust") cell.errors.push("no first message");
  });
  expect(peer.gateFails["ref@ts-abc"]).toEqual([mismatch]);
  expect(peer.used["ref@ts-abc"].errors).toEqual([]);
  expect(peer.used["ref@rust-def"].errors).toEqual(["no first message"]);
  expect(peer.scorecard).toContain("| Leg | correct | **failed** |");
  expect(peer.scorecard).toMatch(/\| Edit to result \| p50 .* \| failed leg: /);
});

it("never compares or pools legs and repetitions sampled at different intervals", () => {
  const reason = "sampled at different intervals: 100 ms, 500 ms";
  // A cell.json without the field was sampled every 100 ms.
  for (const old of [{ sampleMs: 100 }, { sampleMs: undefined }]) {
    const mixed = usedPair((cell) => {
      if (cell.backend === "ts") Object.assign(cell, old);
    });
    expect(mixed.correctness).toBe("failed");
    for (const leg of ["ref@ts-abc", "ref@rust-def"]) {
      expect(mixed.gateFails[leg]).toContain(reason);
      expect(mixed.used[leg].errors).toEqual([reason]);
      expect(mixed.scores[leg]).toBeNull();
    }
    expect(mixed.scorecard).toContain("| ref | not compared: sampled at different intervals");
    expect(mixed.scorecard).not.toContain("| ref | peak.pss");
  }
  const same = usedPair((cell) => {
    delete cell.sampleMs;
  });
  expect(same.correctness).toBe("pass");
  expect(same.scorecard).toContain("| ref | peak.pss");
  // Two repetitions of one backend, scored 40 at 100 ms and 80 at 500 ms.
  const cells = [1, 2].map((rep) => ({ name: `ref@ts-r${rep}`, base: "ref", rep, plugin: "ts" }));
  const run = {
    dir: "pair",
    correctness: "pass",
    meta: {
      format: "squeal-pair/1",
      startedAt: "2026-12-23T00:00:00Z",
      plugins: [{ label: "ts" }],
      cells,
    },
    scores: { "ref@ts-r1": 40, "ref@ts-r2": 80 },
    used: { "ref@ts-r1": { sampleMs: 100 }, "ref@ts-r2": { sampleMs: 500 } },
  };
  expect(trend([run])).toContain("| ref (100 ms samples): 40, ref (500 ms samples): 80 |");
  // A scores.json from before the field, and a leg whose cell.json could not be read.
  const old = { ...run, used: { "ref@ts-r1": {}, "ref@ts-r2": { sampleMs: null } } };
  expect(trend([old])).toContain("| ref (100 ms samples): 40, ref (unknown sampling): 80 |");
  expect(trend([{ ...run, used: undefined }])).toContain("| ref: 60 |");
});

it("counts the daemons of each leg and how long they lived, and fails no leg for it", () => {
  const daemon = (pid: number, first: number, exit: number | null, parent = 1) => ({
    ...{ pid, parent, type: "daemon", first, exit, last: 90_000 },
  });
  const row = "| Daemons started (TS: one for each worktree) |";
  const result = usedPair(
    () => {},
    (path, backend) => {
      const processes = [
        daemon(10, 0, 12_000),
        // Gone in under a second, and a child of a daemon sampled before its exec.
        daemon(11, 12_000, 12_999),
        daemon(12, 13_000, null),
        daemon(13, 20_000, 60_000, 12),
        { ...daemon(14, 0, 80_000), type: "child" },
      ];
      const text = JSON.stringify({ processes });
      writeFileSync(join(path, "samples.json"), backend === "ts" ? text.slice(0, 50) : text);
    },
  );
  expect(result.correctness).toBe("pass");
  expect(result.used["ref@rust-def"].daemons).toEqual({ count: 2, minMs: 12_000, maxMs: 77_000 });
  expect(result.scorecard).toContain(`${row} not measured | 2; lived 12 s to 77 s |`);
  // No samples.json at all.
  expect(usedPair(() => {}).scorecard).toContain(`${row} not measured | not measured |`);
});

it("fails a leg whose lock watcher failed or that lacks a number, and says which", () => {
  const reason = "lock watch: EACCES opening /proc/locks";
  const watch = usedPair((cell) => {
    if (cell.backend === "ts") cell.used.locks = { error: "EACCES opening /proc/locks" };
  });
  expect(watch.correctness).toBe("failed");
  expect(watch.gateFails["ref@ts-abc"]).toContain(reason);
  expect(watch.used["ref@ts-abc"]).toMatchObject({
    errors: [reason],
    own: { maxMs: 300, over250ms: 1 },
    kernel: { error: "EACCES opening /proc/locks" },
  });
  expect(watch.scorecard).toContain("not measured: EACCES opening /proc/locks | 0.00 s; 0.04 s |");
  expect(watch.used["ref@rust-def"].errors).toEqual([]);
  for (const [key, text] of [
    ["locks", "store locks not watched"],
    ["before", "store not measured before the start"],
    ["firstMessage", "first session message not measured"],
    ["listed", "listing of the test files not measured"],
  ] as const) {
    const result = usedPair((cell) => {
      if (cell.backend === "rust") delete cell.used[key];
    });
    expect(result.used["ref@rust-def"].errors).toEqual([text]);
    expect(result.correctness).toBe("failed");
  }
});

it("still reports what a leg with a damaged cell.json left, and the other leg", () => {
  const result = usedPair(
    () => {},
    (path, backend) => {
      if (backend !== "ts") return;
      const file = join(path, "cell.json");
      writeFileSync(file, readFileSync(file, "utf8").slice(0, 200));
      mkdirSync(join(path, "logs"));
      writeFileSync(
        join(path, "logs/daemon-1.log"),
        "long write: store.sqlite write lock held 900 ms by prune < run; 12 rows written\n",
      );
    },
  );
  expect(result.correctness).toBe("failed");
  const ts = result.used["ref@ts-abc"];
  expect(ts.errors).toEqual([expect.stringMatching(/^cell\.json: .*JSON/)]);
  expect(ts.own).toEqual({ maxMs: 900, over250ms: 1 });
  expect(ts.longest).toMatchObject([{ by: "prune < run", rows: 12 }]);
  expect(ts.sessions.edits).toBeGreaterThan(0);
  expect(result.used["ref@rust-def"]).toMatchObject({ errors: [], kernel: { maxMs: 40 } });
  expect(result.scorecard).toContain("| Leg | **failed** | correct |");
  expect(result.scorecard).toContain("- ref@ts-abc: cell.json: ");
});

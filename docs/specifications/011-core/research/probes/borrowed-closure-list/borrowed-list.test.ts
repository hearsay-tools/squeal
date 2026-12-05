import { spawnSync } from "node:child_process";
import { appendFileSync, realpathSync, writeFileSync } from "node:fs";
import { cpus, loadavg } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { worktreeIdFor } from "../../../../../../src/core/fs/git-layout.js";
import type { Policy } from "../../../../../../src/core/types/policy.js";
import { git } from "../../../../../../test/hash/git-repo.js";
import { RUN_MISSING } from "../../../../../../test/helpers/baseline.js";
import { SLOW } from "../../../../../../test/scheduler/cleanup.js";
import { addWorktree, createRepo, openRepoStore } from "../../../../../../test/scheduler/repo.js";
import { type Harness, openHarness } from "../../../../../../test/scheduler/vitest-harness.js";

/*
 * Row 011-487, wave 149 R1 (throwaway research probe; the fix row may move it
 * under `test/scheduler/`). Two git worktrees of one repository on one store,
 * the real scheduler, the real Vitest adapter and real keying.
 *
 * A is the main worktree, B a branch worktree. B walks `T` last, so the one
 * shared `test_files` row of `T` holds B's list. A then starts again with
 * `baseline.onStart: "lookup-only"` (the default) and keys `T` from that row.
 * The probe records, for `T` in A: the key, the list, the state, whether a
 * walk (`runner.closure`) ran for `T`, and whether `runner.affected` was
 * asked, before and after an edit in A to a path B's list lacks.
 *
 * 1. delete: B's `T` drops its import of `src/x.ts`.
 * 2. move: `T` is unchanged; B's `src/h.ts` no longer re-exports `src/x.ts`.
 * 3. absent: `T` imports extensionless `../src/x` behind a fallback. A ran
 *    it while `src/x` had no file (key K0 over `T` alone), then gained
 *    `src/x.ts`; B has `src/x.js` instead. B's list names `src/x.js`, which is
 *    absent in A, so A's key over B's list is K0: a lookup hit on A's own
 *    pass from before `src/x.ts` existed.
 */

const T = "test/t.test.ts";
const LOOKUP_ONLY: Partial<Policy> = { baseline: { onStart: "lookup-only" } };
const EVIDENCE = join(import.meta.dirname, "evidence.jsonl");

const record = (value: Record<string, unknown>) =>
  appendFileSync(EVIDENCE, `${JSON.stringify({ at: new Date().toISOString(), ...value })}\n`);

interface Started {
  readonly h: Harness;
  readonly walked: string[];
  readonly affected: string[][];
}

/** A start of `root` under `policy`, its walks and `affected` asks recorded. */
async function started(
  root: string,
  repo: { commonDir: string },
  policy: Partial<Policy>,
): Promise<Started> {
  const store = openRepoStore(repo.commonDir);
  store.worktrees.upsert({
    id: worktreeIdFor(root),
    root,
    commonDir: repo.commonDir,
    isMain: root === realpathSync(join(repo.commonDir, "..")),
    registeredAt: Date.now(),
    daemon: null,
  });
  const h = await openHarness(root, store, repo.commonDir, { policy });
  const walked: string[] = [];
  const affected: string[][] = [];
  const closure = h.runner.closure.bind(h.runner);
  h.runner.closure = async (testFile) => {
    walked.push(testFile.path);
    return closure(testFile);
  };
  const ask = h.runner.affected.bind(h.runner);
  h.runner.affected = async (paths) => {
    affected.push([...paths]);
    return ask(paths);
  };
  await h.scheduler.start();
  await h.quiet();
  return { h, walked, affected };
}

/** What A holds for `T`: key, list, outcome and validity, and the shared row's writer. */
function snapshot(s: Started, label: string) {
  const state = s.h.store.knownStates
    .list(s.h.worktreeId)
    .filter((row) => row.check.testPath === T)
    .sort((x, y) => (x.check.kind === "test" ? -1 : 0) - (y.check.kind === "test" ? -1 : 0))[0];
  const row = s.h.store.testFiles.get({ project: "", path: T });
  const view = {
    label,
    check: state === undefined ? null : state.check.kind,
    key: s.h.keyOf(T),
    list: row?.closure.paths ?? null,
    listWriter: row?.updatedBy === s.h.worktreeId ? "this worktree" : "other worktree",
    outcome: state?.outcome ?? null,
    validity: state?.validity ?? null,
    pendingPhase: state?.pendingPhase ?? null,
    walkedT: s.walked.filter((path) => path === T).length,
    affectedAsks: s.affected.length,
    runsOfT: s.h.runsOf(T).length,
  };
  record(view);
  return view;
}

function loadGate(name: string): void {
  const load = loadavg()[0] ?? 0;
  record({ case: name, phase: "load", load, cpus: cpus().length });
  if (load > cpus().length) throw new Error(`load ${load} above ${cpus().length} CPUs`);
}

/** A repository with `T` and `files` committed on main. */
function repoWith(files: Record<string, string>) {
  const repo = createRepo();
  for (const [path, text] of Object.entries(files)) writeFileSync(join(repo.main, path), text);
  git(repo.main, ["add", "-A"]);
  git(repo.main, ["commit", "-qm", "main: T"]);
  return repo;
}

/** B: a branch worktree with `files` written (a `null` deletes), committed, started to walk and run. */
async function branchWalks(
  repo: ReturnType<typeof createRepo>,
  files: Record<string, string | null>,
): Promise<string[]> {
  const bRoot = addWorktree(repo.main, repo.dir, "b");
  for (const [path, text] of Object.entries(files)) {
    if (text === null) git(bRoot, ["rm", "-q", path]);
    else writeFileSync(join(bRoot, path), text);
  }
  git(bRoot, ["add", "-A"]);
  git(bRoot, ["commit", "-qm", "B"]);
  const b = await started(bRoot, repo, RUN_MISSING);
  expect(b.walked).toContain(T);
  const list = b.h.store.testFiles.get({ project: "", path: T })?.closure.paths ?? [];
  await b.h.scheduler.close();
  return [...list];
}

/** The edit in A, handed to the scheduler as the change feed would, then a quiet point. */
async function editInA(a: Started, path: string, text: string): Promise<void> {
  a.h.write(path, text);
  await a.h.batch(path);
  await a.h.quiet();
}

describe("a worktree keyed by another branch's closure list (row 011-487)", SLOW, () => {
  it("1. delete: B's T drops the import; A's lookup-only restart walks T and the edit re-keys it", async () => {
    loadGate("delete");
    const repo = repoWith({
      "src/x.ts": "export const x = 1;\n",
      [T]: 'import { expect, it } from "vitest";\nimport { x } from "../src/x.ts";\n\nit("x", () => expect(x).toBe(1));\n',
    });
    const a0 = await started(repo.main, repo, RUN_MISSING);
    const own = a0.h.keyOf(T);
    expect(a0.h.store.testFiles.get({ project: "", path: T })?.closure.paths).toContain("src/x.ts");
    await a0.h.scheduler.close();

    const bList = await branchWalks(repo, {
      [T]: 'import { expect, it } from "vitest";\n\nit("x", () => expect(1).toBe(1));\n',
    });
    record({ case: "delete", bList });
    expect(bList).not.toContain("src/x.ts");

    const a = await started(repo.main, repo, LOOKUP_ONLY);
    const start = snapshot(a, "delete: A after lookup-only restart");
    await editInA(a, "src/x.ts", "export const x = 2;\n");
    const edited = snapshot(a, "delete: A after editing src/x.ts");
    expect(start.walkedT, "the miss at the borrowed key is walked").toBe(1);
    expect(start.key).toBe(own);
    expect(start.validity).toBe("current");
    expect(edited.key).not.toBe(own);
    expect(edited.outcome, "re-keyed and run at once: x = 2 fails").toBe("fail");
  });

  it("2. move: T unchanged, B's h.ts stops re-exporting x.ts; A walks T at restart", async () => {
    loadGate("move");
    const repo = repoWith({
      "src/x.ts": "export const x = 1;\n",
      "src/h.ts": 'export { x } from "./x.ts";\n',
      [T]: 'import { expect, it } from "vitest";\nimport { x } from "../src/h.ts";\n\nit("x", () => expect(x).toBe(1));\n',
    });
    const a0 = await started(repo.main, repo, RUN_MISSING);
    const own = a0.h.keyOf(T);
    await a0.h.scheduler.close();

    const bList = await branchWalks(repo, { "src/h.ts": "export const x = 1;\n" });
    record({ case: "move", bList });
    expect(bList).not.toContain("src/x.ts");

    const a = await started(repo.main, repo, LOOKUP_ONLY);
    const start = snapshot(a, "move: A after lookup-only restart");
    await editInA(a, "src/x.ts", "export const x = 2;\n");
    const edited = snapshot(a, "move: A after editing src/x.ts");
    expect(start.walkedT).toBe(1);
    expect(start.key).toBe(own);
    expect(start.validity).toBe("current");
    expect(edited.key).not.toBe(own);
    expect(edited.outcome, "re-keyed and run at once: x = 2 fails").toBe("fail");
  });

  it("3. absent: B's list names a path absent in A; A's restart hits K0 and an edit A's T reads stays current", async () => {
    const { a, k0, start } = await absentSetup("absent", DYNAMIC);
    // T now loads src/x.ts here; an edit that makes it fail.
    await editInA(a, "src/x.ts", "export const x = 2;\n");
    const edited = snapshot(a, "absent: A after editing src/x.ts");
    // A full-suite request: does it run T?
    await a.h.scheduler.requestFullSuite();
    await a.h.quiet();
    const full = snapshot(a, "absent: A after a full-suite request");
    const truth = vitestHere(a.h.root);
    record({ case: "absent", phase: "ground truth: vitest run test/t.test.ts in A", ...truth });
    expect(start.key).toBe(k0);
    expect(start.walkedT).toBe(0);
    expect(start.validity).toBe("current");
    expect(edited.key).toBe(k0);
    expect(edited.outcome).toBe("pass");
    expect(edited.validity).toBe("current");
    expect(full.runsOfT, "the full suite does not run a current file").toBe(0);
    expect(truth.status, "Vitest on A's tree fails T").not.toBe(0);
  });

  it("3b. absent, with an add in the same batch: the host's affected is asked and re-keys T", async () => {
    const { a, k0 } = await absentSetup("absent-host", DYNAMIC);
    a.h.write("src/x.ts", "export const x = 2;\n");
    a.h.write("src/y.ts", "export const y = 1;\n");
    await a.h.batch("src/x.ts", "src/y.ts");
    await a.h.quiet();
    const edited = snapshot(a, "absent-host: A after editing src/x.ts and adding src/y.ts");
    record({ case: "absent-host", affected: a.affected });
    expect(a.affected.length, "the host was asked").toBeGreaterThan(0);
    expect(edited.key).not.toBe(k0);
  });

  it("3c. absent, static import: A's restart hits its own FAIL at K0 and holds it through an edit", async () => {
    const { a, k0, start } = await absentSetup("absent-static", STATIC);
    await editInA(a, "src/x.ts", "export const x = 1; // touched\n");
    const edited = snapshot(a, "absent-static: A after editing src/x.ts");
    const truth = vitestHere(a.h.root);
    record({ case: "absent-static", phase: "ground truth: vitest run test/t.test.ts in A", ...truth });
    expect(start.key).toBe(k0);
    expect(start.check).toBe("file");
    expect(start.outcome).toBe("fail");
    expect(start.validity).toBe("current");
    expect(edited.key).toBe(k0);
    expect(edited.outcome).toBe("fail");
    expect(truth.status, "Vitest on A's tree passes T").toBe(0);
  });
});

// The no-edit case: the hit itself is the false pass.
describe("a worktree keyed by another branch's closure list, no edit (row 011-487)", SLOW, () => {
  it("3d. absent, main's src/x.ts already fails T: the restart's hit is a false pass with no edit", async () => {
    const { a, k0, start } = await absentSetup("absent-at-start", DYNAMIC, "export const x = 2;\n");
    const truth = vitestHere(a.h.root);
    record({ case: "absent-at-start", phase: "ground truth: vitest run test/t.test.ts in A", ...truth });
    expect(start.key).toBe(k0);
    expect(start.walkedT).toBe(0);
    expect(start.outcome).toBe("pass");
    expect(start.validity).toBe("current");
    expect(truth.status, "Vitest on A's tree fails T").not.toBe(0);
  });
});

/** T reads ../src/x when it exists, a default otherwise: a pass with or without the file. */
const DYNAMIC =
  'import { expect, it } from "vitest";\n\nconst mod = await import("../src/x").catch(() => ({ x: 1 }));\n\nit("x", () => expect(mod.x).toBe(1));\n';
/** T imports ../src/x statically: it fails while no file resolves it. */
const STATIC =
  'import { expect, it } from "vitest";\nimport { x } from "../src/x";\n\nit("x", () => expect(x).toBe(1));\n';

/**
 * A ran T with no src/x (key K0 over T alone, its list the absent
 * candidates); B adds src/x.js and walks T last; main gains src/x.ts while
 * no daemon runs in A; A starts again, lookup-only.
 */
async function absentSetup(name: string, text: string, xOnMain = "export const x = 1;\n") {
  loadGate(name);
  const repo = repoWith({ [T]: text });
  const a0 = await started(repo.main, repo, RUN_MISSING);
  const k0 = a0.h.keyOf(T);
  const list0 = a0.h.store.testFiles.get({ project: "", path: T })?.closure.paths ?? [];
  record({ case: name, phase: "A ran with no src/x", k0, list0 });
  expect(list0).toContain("src/x.ts");
  expect(list0).toContain("src/x.js");
  await a0.h.scheduler.close();

  const bList = await branchWalks(repo, { "src/x.js": "export const x = 1;\n" });
  record({ case: name, bList });
  expect(bList).toContain("src/x.js");
  expect(bList).not.toContain("src/x.ts");

  writeFileSync(join(repo.main, "src/x.ts"), xOnMain);
  git(repo.main, ["add", "-A"]);
  git(repo.main, ["commit", "-qm", "main: add src/x.ts"]);

  const a = await started(repo.main, repo, LOOKUP_ONLY);
  const start = snapshot(a, `${name}: A after lookup-only restart`);
  return { a, k0, start };
}

/** Vitest itself on `root`'s tree: `vitest run test/t.test.ts`, bounded. */
function vitestHere(root: string): { status: number | null; tail: string } {
  const bin = join(import.meta.dirname, "../../../../../../node_modules/.bin/vitest");
  const out = spawnSync(bin, ["run", T, "--maxWorkers=1"], {
    cwd: root,
    encoding: "utf8",
    timeout: 60_000,
    env: { ...process.env, CI: "1" },
  });
  const text = `${out.stdout}${out.stderr}`.split("\n").filter((line) => /Tests|FAIL|expected|✓|×/.test(line));
  return { status: out.status, tail: text.slice(0, 6).join(" | ") };
}

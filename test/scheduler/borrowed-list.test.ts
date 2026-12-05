import { spawnSync } from "node:child_process";
import { mkdirSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import type { Policy } from "../../src/core/types/policy.js";
import { git } from "../hash/git-repo.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { SLOW } from "./cleanup.js";
import { addWorktree, createRepo, openRepoStore } from "./repo.js";
import { type Harness, openHarness } from "./vitest-harness.js";

/*
 * Row 011-487 (spec 011 C3, amended 2026-12-05; `research/borrowed-closure-list.md`,
 * moved from its probe): two git worktrees of one repository on one store,
 * the real scheduler, the real Vitest adapter and real keying. A is the main
 * worktree, B a branch worktree; B walks `T` last, so the shared `test_files`
 * row of `T` holds B's list, and A starts again `lookup-only` from it.
 *
 * 1. delete: B's `T` drops its import of `src/x.ts` (a miss, walked).
 * 2. move: `T` is unchanged; B's `src/h.ts` no longer re-exports `src/x.ts`.
 * 3. absent: `T` imports extensionless `../src/x`. A ran it while `src/x` had
 *    no file (key K0 over `T` alone), then gained `src/x.ts`; B resolved
 *    `src/x.js`, absent in A, so A's key over B's list is K0. Before the row
 *    that hit held a false pass; now B's walk proves B's list not here and
 *    A walks `T`.
 */

const T = "test/t.test.ts";
const LOOKUP_ONLY: Partial<Policy> = { baseline: { onStart: "lookup-only" } };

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
  // Registered as a daemon registers it: pruning keeps the walks at the keys its rows hold.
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

/** What A holds for `path`: key, outcome, validity, walks and runs. */
function snapshot(s: Started, path = T) {
  const state = s.h.store.knownStates
    .list(s.h.worktreeId)
    .filter((row) => row.check.testPath === path)
    .sort((x, y) => (x.check.kind === "test" ? -1 : 0) - (y.check.kind === "test" ? -1 : 0))[0];
  return {
    check: state?.check.kind ?? null,
    key: s.h.keyOf(path),
    outcome: state?.outcome ?? null,
    validity: state?.validity ?? null,
    walked: s.walked.filter((p) => p === path).length,
    affectedAsks: s.affected.length,
    runs: s.h.runsOf(path).length,
  };
}

/** A repository with `files` committed on main. */
function repoWith(files: Record<string, string>) {
  const repo = createRepo();
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(repo.main, path)), { recursive: true });
    writeFileSync(join(repo.main, path), text);
  }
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
    const repo = repoWith({
      "src/x.ts": "export const x = 1;\n",
      [T]: 'import { expect, it } from "vitest";\nimport { x } from "../src/x.ts";\n\nit("x", () => expect(x).toBe(1));\n',
    });
    const a0 = await started(repo.main, repo, RUN_MISSING);
    const own = a0.h.keyOf(T);
    await a0.h.scheduler.close();

    const bList = await branchWalks(repo, {
      [T]: 'import { expect, it } from "vitest";\n\nit("x", () => expect(1).toBe(1));\n',
    });
    expect(bList).not.toContain("src/x.ts");

    const a = await started(repo.main, repo, LOOKUP_ONLY);
    const start = snapshot(a);
    await editInA(a, "src/x.ts", "export const x = 2;\n");
    const edited = snapshot(a);
    expect(start.walked, "the miss at the borrowed key is walked").toBe(1);
    expect(start.key).toBe(own);
    expect(start.validity).toBe("current");
    expect(edited.key).not.toBe(own);
    expect(edited.outcome, "re-keyed and run at once: x = 2 fails").toBe("fail");
  });

  it("2. move: T unchanged, B's h.ts stops re-exporting x.ts; A walks T at restart", async () => {
    const repo = repoWith({
      "src/x.ts": "export const x = 1;\n",
      "src/h.ts": 'export { x } from "./x.ts";\n',
      [T]: 'import { expect, it } from "vitest";\nimport { x } from "../src/h.ts";\n\nit("x", () => expect(x).toBe(1));\n',
    });
    const a0 = await started(repo.main, repo, RUN_MISSING);
    const own = a0.h.keyOf(T);
    await a0.h.scheduler.close();

    const bList = await branchWalks(repo, { "src/h.ts": "export const x = 1;\n" });
    expect(bList).not.toContain("src/x.ts");

    const a = await started(repo.main, repo, LOOKUP_ONLY);
    const start = snapshot(a);
    await editInA(a, "src/x.ts", "export const x = 2;\n");
    const edited = snapshot(a);
    expect(start.walked).toBe(1);
    expect(start.key).toBe(own);
    expect(start.validity).toBe("current");
    expect(edited.key).not.toBe(own);
    expect(edited.outcome, "re-keyed and run at once: x = 2 fails").toBe("fail");
  });

  it("3. absent: B's list names a target absent in A; A walks T at restart and the edit runs it", async () => {
    const { a, k0, start } = await absentSetup(DYNAMIC);
    expect(start.walked, "B's resolved src/x.js is absent here: walked").toBe(1);
    expect(start.key, "keyed from A's own list, which names src/x.ts").not.toBe(k0);
    expect(start.validity).not.toBe("current");
    await editInA(a, "src/x.ts", "export const x = 2;\n");
    const edited = snapshot(a);
    expect(edited.runs).toBeGreaterThan(0);
    expect(edited.outcome, "Vitest's verdict").toBe(vitestHere(a.h.root));
    expect(edited.outcome).toBe("fail");
  });

  it("3b. absent, with an add in the same batch: T is walked at start and the edit re-keys it", async () => {
    const { a, k0, start } = await absentSetup(DYNAMIC);
    expect(start.walked).toBe(1);
    a.h.write("src/x.ts", "export const x = 2;\n");
    a.h.write("src/y.ts", "export const y = 1;\n");
    await a.h.batch("src/x.ts", "src/y.ts");
    await a.h.quiet();
    const edited = snapshot(a);
    expect(edited.key).not.toBe(k0);
    expect(edited.key).not.toBe(start.key);
    expect(edited.outcome).toBe("fail");
  });

  it("3c. absent, static import: A's own FAIL at K0 is not taken; the edit runs T and it passes", async () => {
    const { a, k0, start } = await absentSetup(STATIC);
    expect(start.walked).toBe(1);
    expect(start.key).not.toBe(k0);
    expect(start.validity).not.toBe("current");
    await editInA(a, "src/x.ts", "export const x = 1; // touched\n");
    const edited = snapshot(a);
    expect(edited.outcome, "Vitest's verdict").toBe(vitestHere(a.h.root));
    expect(edited.outcome).toBe("pass");
    expect(edited.validity).toBe("current");
  });

  it("3d. absent, main's src/x.ts already fails T: no false pass at start; the full suite fails it", async () => {
    const { a, k0, start } = await absentSetup(DYNAMIC, "export const x = 2;\n");
    expect(start.walked).toBe(1);
    expect(start.key).not.toBe(k0);
    expect(start.validity).not.toBe("current");
    await a.h.scheduler.requestFullSuite();
    await a.h.quiet();
    const full = snapshot(a);
    expect(full.outcome, "Vitest's verdict").toBe(vitestHere(a.h.root));
    expect(full.outcome).toBe("fail");
  });

  it("3e. as 3d with an empty src/x.js directory in A: a directory is no file, so B's list is not proven (review 011-487-0.1.756 B1)", async () => {
    const { a, k0, start } = await absentSetup(DYNAMIC, "export const x = 2;\n", (root) =>
      mkdirSync(join(root, "src/x.js"), { recursive: true }),
    );
    expect(start.walked, "the directory at B's resolved src/x.js reads absent: walked").toBe(1);
    expect(start.key).not.toBe(k0);
    expect(start.validity).not.toBe("current");
    await a.h.scheduler.requestFullSuite();
    await a.h.quiet();
    const full = snapshot(a);
    expect(full.outcome, "Vitest's verdict").toBe(vitestHere(a.h.root));
    expect(full.outcome).toBe("fail");
  });
});

/*
 * A Vite `resolve.alias` import (`@x/x` to `src/x`). Forward, the rule holds:
 * B's walk resolved the alias to `src/x.js`, absent in A, so A walks. In
 * reverse a gap stays that the rule cannot see: an aliased import that
 * resolves nowhere lists no candidate (A's list is `T` and its snapshot
 * path), so a worktree that has `src/x.js` keys `T` from it at K0 and takes
 * A's pass without a walk. Nothing in the list is absent there.
 */
describe("a path alias and the borrowed list (row 011-487)", SLOW, () => {
  const ALIASED = DYNAMIC.replace('"../src/x"', '"@x/x"');
  const CONFIG =
    'import { fileURLToPath } from "node:url";\nimport { defineConfig } from "vitest/config";\n\n' +
    'export default defineConfig({\n  resolve: { alias: { "@x": fileURLToPath(new URL("./src", import.meta.url)) } },\n' +
    '  test: { include: ["test/**/*.test.ts"], testTimeout: 60_000 },\n});\n';

  /** A ran T while `@x/x` resolved nowhere: K0, and A's list with no candidate. */
  async function aliasRepo() {
    const repo = repoWith({ [T]: ALIASED, "vitest.config.ts": CONFIG });
    const a0 = await started(repo.main, repo, RUN_MISSING);
    const k0 = a0.h.keyOf(T);
    const list0 = a0.h.store.testFiles.get({ project: "", path: T })?.closure.paths ?? [];
    expect(
      list0.filter((path) => path.startsWith("src/")),
      "no candidate listed",
    ).toEqual([]);
    await a0.h.scheduler.close();
    return { repo, k0 };
  }

  it("forward: B's walk resolved @x/x to src/x.js, absent in A; A walks T at restart", async () => {
    const { repo, k0 } = await aliasRepo();
    const b = await started(addWorktree(repo.main, repo.dir, "b"), repo, RUN_MISSING);
    // Added after B's start: the add reaches T and B's walk names src/x.js.
    b.h.write("src/x.js", "export const x = 1;\n");
    await b.h.batch("src/x.js");
    await b.h.quiet();
    expect(b.h.store.testFiles.get({ project: "", path: T })?.closure.paths).toContain("src/x.js");
    await b.h.scheduler.close();

    writeFileSync(join(repo.main, "src/x.ts"), "export const x = 1;\n");
    git(repo.main, ["add", "-A"]);
    git(repo.main, ["commit", "-qm", "main: add src/x.ts"]);
    const a = await started(repo.main, repo, LOOKUP_ONLY);
    const start = snapshot(a);
    expect(start.walked, "B's resolved src/x.js is absent here: walked").toBe(1);
    expect(start.key).not.toBe(k0);
    await editInA(a, "src/x.ts", "export const x = 2;\n");
    expect(snapshot(a).outcome).toBe("fail");
  });

  it("reverse, a known gap: B with src/x.js keys T from A's candidate-less list and takes A's pass", async () => {
    const { repo, k0 } = await aliasRepo();
    const bRoot = addWorktree(repo.main, repo.dir, "b");
    writeFileSync(join(bRoot, "src/x.js"), "export const x = 2;\n");
    git(bRoot, ["add", "-A"]);
    git(bRoot, ["commit", "-qm", "B: src/x.js"]);
    const b = await started(bRoot, repo, LOOKUP_ONLY);
    const start = snapshot(b);
    // The gap, recorded as it stands: no listed path is absent in B, so the rule proves A's list.
    expect(start.walked).toBe(0);
    expect(start.key).toBe(k0);
    expect(start.outcome).toBe("pass");
    expect(start.validity).toBe("current");
    expect(vitestHere(bRoot), "Vitest on B's tree").toBe("fail");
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
async function absentSetup(
  text: string,
  xOnMain = "export const x = 1;\n",
  beforeRestart: (root: string) => void = () => {},
) {
  const repo = repoWith({ [T]: text });
  const a0 = await started(repo.main, repo, RUN_MISSING);
  const k0 = a0.h.keyOf(T);
  const list0 = a0.h.store.testFiles.get({ project: "", path: T })?.closure.paths ?? [];
  expect(list0).toContain("src/x.ts");
  expect(list0).toContain("src/x.js");
  await a0.h.scheduler.close();

  const bList = await branchWalks(repo, { "src/x.js": "export const x = 1;\n" });
  expect(bList).toContain("src/x.js");
  expect(bList).not.toContain("src/x.ts");

  writeFileSync(join(repo.main, "src/x.ts"), xOnMain);
  git(repo.main, ["add", "-A"]);
  git(repo.main, ["commit", "-qm", "main: add src/x.ts"]);
  beforeRestart(repo.main);

  const a = await started(repo.main, repo, LOOKUP_ONLY);
  return { a, k0, start: snapshot(a) };
}

/** Vitest itself on `root`'s tree, `vitest run test/t.test.ts`, bounded: its verdict. */
function vitestHere(root: string): "pass" | "fail" {
  const bin = join(import.meta.dirname, "../../node_modules/.bin/vitest");
  const out = spawnSync(bin, ["run", T, "--maxWorkers=1"], {
    cwd: root,
    encoding: "utf8",
    timeout: 60_000,
    env: { ...process.env, CI: "1" },
  });
  return out.status === 0 ? "pass" : "fail";
}

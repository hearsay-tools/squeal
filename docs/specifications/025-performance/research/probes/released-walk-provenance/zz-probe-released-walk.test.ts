import { appendFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { join } from "node:path";
import { expect, it } from "vitest";
import { createFsHasher } from "../../src/core/hash/hasher.js";
import { statCandidates } from "../../src/core/revision/reconcile.js";
import { LIST_PACKAGES_TABLE } from "../../src/core/store/list-packages.js";
import { OWN_WALKS_TABLE } from "../../src/core/store/list-walks.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { RelativePath } from "../../src/core/types/common.js";
import { git } from "../hash/git-repo.js";
import { type CatchUpRepo, type CatchUpSide, catchUpSide } from "./catch-up-fixture.js";
import {
  FILES,
  installGraph,
  packagesIn,
  packagesRepo,
  SRC,
  setImports,
  T,
} from "./stored-packages-fixture.js";

/*
 * THROWAWAY research probe (released-walk-provenance, spec 025). Not product
 * tests. Question: does released code trust a walk whose listed file changed
 * and was restored while the runner walked it?
 *
 * The runner's closure reads `SRC` from disk: `import "<pkg>";` lines are
 * package imports, `import "./<name>";` lines list `src/<name>.ts`. A race
 * hook runs inside the awaited closure call: it writes the intermediate
 * bytes, the walk reads them, then the original bytes are written back.
 */

type Race = { mid: string; batch?: "between" | "between-await" | "after" } | null;

interface Probe {
  readonly side: CatchUpSide;
  walks(): number;
  key(): string | null | undefined;
  current(): boolean;
  arm(race: Race): void;
  failNext(): void;
  close(): Promise<void>;
  run(): Promise<void>;
  apply(): Promise<void>;
}

function listOf(root: string): string[] {
  const text = readFileSync(join(root, SRC), "utf8");
  const local = [...text.matchAll(/^import "\.\/([^"]+)";$/gm)].map((m) => `src/${m[1]}.ts`);
  return [T, SRC, ...local];
}

async function start(
  repo: CatchUpRepo,
  root: string,
  opts: { fail?: boolean; race?: Race; throwFirst?: boolean; runMissing?: boolean; walkEntries?: boolean } = {},
): Promise<Probe> {
  let walks = 0;
  let race: Race = opts.race ?? null;
  let throwNext = opts.throwFirst === true;
  let pendingBatch: Promise<void> | null = null;
  const hasher = createFsHasher(root, "sha1");
  // biome-ignore lint/style/useConst: assigned after the side exists
  let sideRef: CatchUpSide | undefined;
  const side = catchUpSide(repo, root, {
    files: FILES,
    hostSlots: 1,
    policy: { baseline: { onStart: opts.runMissing ? "lookup-then-run-missing" : "lookup-only" } },
    wrapRunner: (runner) => {
      const env = runner.environment.bind(runner);
      runner.environment = async () =>
        (await env()).map((e) => ({ ...e, packages: { imports: [], builtins: [] } }));
      runner.closure = async (testFile) => {
        walks++;
        if (throwNext) {
          throwNext = false;
          throw new Error("probe: closure fails once");
        }
        const r = race;
        race = null;
        const original = readFileSync(join(root, SRC), "utf8");
        if (r !== null) {
          writeFileSync(join(root, SRC), r.mid);
          if ((r.batch === "between" || r.batch === "between-await") && sideRef !== undefined) {
            const s = sideRef;
            const paths = await statCandidates([SRC as RelativePath], hasher);
            // A refinement's runner phase holds no lock: awaited. A start holds it: fired.
            pendingBatch = s.scheduler.handleBatch({ trigger: "watch", paths });
            if (r.batch === "between-await") {
              await pendingBatch;
              pendingBatch = null;
            }
          }
        }
        const paths = listOf(root);
        const imports = packagesIn(root);
        if (r !== null) {
          writeFileSync(join(root, SRC), original);
          if (r.batch === "after" && sideRef !== undefined) {
            const s = sideRef;
            const cands = await statCandidates([SRC as RelativePath], hasher);
            pendingBatch = s.scheduler.handleBatch({ trigger: "watch", paths: cands });
          }
        }
        if (process.env.PROBE_TRACE) log("walk", { n: walks, raced: r !== null, paths, imports: imports.map((i) => i.name), stack: new Error().stack?.split("\n").slice(2, 9).map((l) => l.trim().replace(/\(.*\/src\//, "(src/")) });
        const entries = opts.walkEntries
          ? paths
              .filter((path) => existsSync(join(root, path)))
              .map((path) => ({
                path,
                sha1: createHash("sha1").update(readFileSync(join(root, path))).digest("hex"),
                static: (path === T ? [SRC] : path === SRC ? paths.slice(2) : []).filter((t) =>
                  existsSync(join(root, t)),
                ).sort(),
                dynamic: [],
              }))
          : undefined;
        return {
          testFile,
          paths,
          packages: { imports, builtins: [] },
          ...(entries === undefined ? {} : { imports: entries as never }),
        };
      };
      if (opts.fail) runner.failing.add(T);
      return runner;
    },
  });
  sideRef = side;
  await side.scheduler.start();
  await side.quiet();
  if (pendingBatch !== null) {
    await pendingBatch;
    await side.quiet();
  }
  const settle = async () => {
    if (pendingBatch !== null) {
      await pendingBatch;
      pendingBatch = null;
    }
    await side.quiet();
  };
  return {
    side,
    walks: () => walks,
    key: () =>
      side.store.testFileKeys.list(side.worktreeId).find((k) => k.testFile.path === T)?.key,
    current: () => side.current(T),
    arm: (r) => {
      race = r;
    },
    failNext: () => {
      throwNext = true;
    },
    close: async () => {
      await settle();
      await side.scheduler.close();
      side.stopBeat();
    },
    run: async () => {
      await side.scheduler.requestFullSuite();
      await expect.poll(() => side.current(T)).toBe(true);
      await side.quiet();
    },
    apply: async () => {
      const paths = await statCandidates([SRC as RelativePath], hasher);
      await side.scheduler.handleBatch({ trigger: "watch", paths });
      await settle();
      await settle();
    },
  };
}

interface Seen {
  readonly walks: number;
  readonly key: string | null | undefined;
  readonly current: boolean;
}

async function seen(repo: CatchUpRepo, root: string): Promise<Seen & { side: CatchUpSide }> {
  const s = await start(repo, root, { fail: true });
  const out = { walks: s.walks(), key: s.key(), current: s.current() };
  await s.close();
  return { ...out, side: s.side };
}

const BOTH = 'import "ext";\nimport "ext2";\n';
const EXT_ONLY = 'import "ext";\n';
const SLOW = { timeout: 180_000 };

function log(label: string, value: unknown): void {
  // biome-ignore lint/suspicious/noConsole: probe output
  const line = `PROBE ${label} ${JSON.stringify(value)}\n`;
  if (process.env.PROBE_OUT) appendFileSync(process.env.PROBE_OUT, line);
  else console.log(line);
}

/** Main ran with `ext` and `ext2` at the first install: the pass at `old`. */
async function seeded(): Promise<{ repo: CatchUpRepo; old: string | null | undefined }> {
  const repo = packagesRepo();
  installGraph(repo.main);
  writeFileSync(join(repo.main, SRC), BOTH);
  const first = await start(repo, repo.main);
  await first.run();
  const old = first.key();
  await first.close();
  return { repo, old };
}

function dropPackages(side: CatchUpSide): void {
  connectionOf(side.store).run(`DELETE FROM ${LIST_PACKAGES_TABLE}`);
}

function revisionsOf(side: CatchUpSide): unknown {
  return side.store.revisions
    .range(side.worktreeId, 0, 1_000_000)
    .map((r) => ({ n: r.number, changes: r.changes.map((c) => [c.path, c.oldHash?.slice(0, 8), c.newHash?.slice(0, 8)]) }));
}

for (const batch of [undefined, "between", "after"] as const) {
  it(`P1 startup resolveClosures: edit and restore inside the walk, batch ${batch}`, SLOW, async () => {
    const { repo, old } = await seeded();
    installGraph(repo.main, true);
    // The start walks (the install moved the view); the walk reads `ext` alone, then SRC is restored.
    const b = await start(repo, repo.main, {
      race: { mid: EXT_ONLY, ...(batch === undefined ? {} : { batch }) },
    });
    const during = { walks: b.walks(), key: b.key(), current: b.current() };
    const revisions = revisionsOf(b.side);
    await b.close();
    const { side, ...next } = await seen(repo, repo.main);
    dropPackages(side);
    const { side: _, ...control } = await seen(repo, repo.main);
    log(`P1-${batch}`, { old, during, next, control, revisions });
    expect(readFileSync(join(repo.main, SRC), "utf8")).toBe(BOTH);
    expect(control.walks).toBe(1);
    expect(control.key).not.toBe(old);
    // Safety assertion: the restarted start keys as a walk here does.
    expect(next.key).toBe(control.key);
  });
}

it("P1-clean startup: the same install move, no race", SLOW, async () => {
  const { repo, old } = await seeded();
  installGraph(repo.main, true);
  const b = await start(repo, repo.main);
  const during = { walks: b.walks(), key: b.key(), current: b.current() };
  await b.close();
  const { side: _, ...next } = await seen(repo, repo.main);
  log("P1-clean", { old, during, next });
  expect(next.current).toBe(false);
  expect(next.key).not.toBe(old);
});

for (const batch of [undefined, "between-await", "after"] as const) {
  it(`P2 refinement applyRunnerPart: edit and restore inside the walk, batch ${batch}`, SLOW, async () => {
    const { repo, old } = await seeded();
    writeFileSync(join(repo.main, SRC), `${BOTH}// other bytes\n`);
    installGraph(repo.main, true);
    const b = await start(repo, repo.main);
    const atStart = { walks: b.walks(), key: b.key(), current: b.current() };
    // An edit back to the seeded bytes: the refinement walks T, the walk reads `ext` alone.
    writeFileSync(join(repo.main, SRC), BOTH);
    b.arm({ mid: EXT_ONLY, ...(batch === undefined ? {} : { batch }) });
    await b.apply();
    // "between-await": the restore itself, as a watcher reports it.
    if (batch === "between-await") await b.apply();
    const during = { walks: b.walks(), key: b.key(), current: b.current() };
    const revisions = revisionsOf(b.side);
    await b.close();
    const { side, ...next } = await seen(repo, repo.main);
    dropPackages(side);
    const { side: _, ...control } = await seen(repo, repo.main);
    log(`P2-${batch}`, { old, atStart, during, next, control, revisions });
    expect(control.walks).toBe(1);
    // A guard variant's re-walk queued T as an edit, whose run stored a real pass at the new key.
    if (batch === undefined) expect(control.current).toBe(false);
    expect(next.key).toBe(control.key);
  });
}

for (const batch of [undefined, "after"] as const) {
  it(`P3 retry storeRunnerRetry: edit and restore inside the retried walk, batch ${batch}`, SLOW, async () => {
    const { repo, old } = await seeded();
    installGraph(repo.main, true);
    // The start's walk fails: T blocked, the ledger broken. `run --all` retries it.
    const b = await start(repo, repo.main, { throwFirst: true });
    const atStart = { walks: b.walks(), key: b.key(), current: b.current() };
    b.arm({ mid: EXT_ONLY, ...(batch === undefined ? {} : { batch }) });
    await b.side.scheduler.requestFullSuite();
    await b.side.quiet();
    const during = { walks: b.walks(), key: b.key(), current: b.current(), runs: b.side.runner.runs.length };
    await b.close();
    const { side, ...next } = await seen(repo, repo.main);
    dropPackages(side);
    const { side: _, ...control } = await seen(repo, repo.main);
    log(`P3-${batch}`, { old, atStart, during, next, control });
    expect(control.walks).toBe(1);
    if (batch === undefined) expect(control.current).toBe(false);
    expect(next.key).toBe(control.key);
  });
}

/*
 * Row 025-49: the own-walk record. The list names `src/gone.ts`, absent here,
 * and the closure returns no walk entries, so row 011-487's rule leaves it
 * unproven (`no-writer-walk`) and only an own-walk record proves it.
 */
async function ownWalkCase(dropOwn: boolean) {
  const repo = packagesRepo();
  installGraph(repo.main);
  writeFileSync(join(repo.main, "src/b.ts"), "export const b = 1;\n");
  git(repo.main, ["add", "src/b.ts"]);
  git(repo.main, ["commit", "-qm", "b"]);
  const OLD = 'import "./gone";\n';
  const NEW = 'import "./b";\n';
  writeFileSync(join(repo.main, SRC), OLD);
  const a = await start(repo, repo.main);
  await a.close();
  // SRC now imports ./b; the start walks (the own view moved), the walk reads the old bytes.
  writeFileSync(join(repo.main, SRC), NEW);
  const b = await start(repo, repo.main, { race: { mid: OLD }, runMissing: true });
  const stored = b.side.store.testFiles.get({ project: "", path: T } as never)?.closure.paths;
  const own = connectionOf(b.side.store).all(`SELECT path, key FROM ${OWN_WALKS_TABLE}`);
  const ownKey = String(own[0]?.key ?? "");
  const atOwnKey = b.side.store.results.byKey(ownKey as never, 0).map((r) => r.outcome);
  const during = { walks: b.walks(), key: b.key(), current: b.current(), stored, own, atOwnKey, runs: b.side.runner.runs.length };
  await b.close();
  // A later edit of src/b.ts, which the stored list does not name.
  writeFileSync(join(repo.main, "src/b.ts"), "export const b = 2;\n");
  const { side, ...next } = await seen(repo, repo.main);
  if (dropOwn) connectionOf(side.store).run(`DELETE FROM ${OWN_WALKS_TABLE}`);
  const { side: _, ...control } = await seen(repo, repo.main);
  return { during, next, control, goneExists: existsSync(join(repo.main, "src/gone.ts")) };
}

it("P4 startup own-walk: an intermediate walk returns the stored list", SLOW, async () => {
  const out = await ownWalkCase(true);
  log("P4", out);
  expect(out.control.walks).toBe(1);
  expect(out.next.walks).toBe(out.control.walks);
  expect(out.next.current).toBe(out.control.current);
});

it("P5 startup, plain stored list (no absent path): an intermediate walk's list", SLOW, async () => {
  const repo = packagesRepo();
  installGraph(repo.main);
  writeFileSync(join(repo.main, "src/b.ts"), "export const b = 1;\n");
  writeFileSync(join(repo.main, "src/c.ts"), "export const c = 1;\n");
  git(repo.main, ["add", "src/b.ts", "src/c.ts"]);
  git(repo.main, ["commit", "-qm", "b c"]);
  writeFileSync(join(repo.main, SRC), 'import "./b";\n');
  const b = await start(repo, repo.main, { race: { mid: 'import "./c";\n' }, runMissing: true });
  const stored = b.side.store.testFiles.get({ project: "", path: T } as never)?.closure.paths;
  const during = { walks: b.walks(), key: b.key(), current: b.current(), stored, runs: b.side.runner.runs.length };
  await b.close();
  writeFileSync(join(repo.main, "src/b.ts"), "export const b = 2;\n");
  const { side, ...next } = await seen(repo, repo.main);
  connectionOf(side.store).run("DELETE FROM test_files");
  const { side: _, ...control } = await seen(repo, repo.main);
  log("P5", { during, next, control });
  expect(next.current).toBe(control.current);
});

/** B races with no run; C runs what it misses; D (b.ts edited) asks for a fail. */
async function laterRunCase(mid: string, first: string, walkEntries: boolean, drop: string) {
  const repo = packagesRepo();
  installGraph(repo.main);
  writeFileSync(join(repo.main, "src/b.ts"), "export const b = 1;\n");
  writeFileSync(join(repo.main, "src/c.ts"), "export const c = 1;\n");
  git(repo.main, ["add", "src/b.ts", "src/c.ts"]);
  git(repo.main, ["commit", "-qm", "b c"]);
  if (first !== "") {
    writeFileSync(join(repo.main, SRC), first);
    const a = await start(repo, repo.main, { walkEntries });
    await a.close();
  }
  writeFileSync(join(repo.main, SRC), 'import "./b";\n');
  const b = await start(repo, repo.main, { race: { mid }, walkEntries });
  const B = { walks: b.walks(), key: b.key(), stored: b.side.store.testFiles.get({ project: "", path: T } as never)?.closure.paths };
  await b.close();
  const c = await start(repo, repo.main, { runMissing: true, walkEntries });
  const C = { walks: c.walks(), key: c.key(), current: c.current(), runs: c.side.runner.runs.length };
  await c.close();
  writeFileSync(join(repo.main, "src/b.ts"), "export const b = 2;\n");
  const d = await start(repo, repo.main, { fail: true, walkEntries });
  const D = { walks: d.walks(), key: d.key(), current: d.current() };
  await d.close();
  connectionOf(d.side.store).run(drop);
  const e = await start(repo, repo.main, { fail: true, walkEntries });
  const control = { walks: e.walks(), key: e.key(), current: e.current() };
  await e.close();
  return { B, C, D, control };
}

it("P4b own-walk, no run in the raced session", SLOW, async () => {
  const out = await laterRunCase('import "./gone";\n', 'import "./gone";\n', false, `DELETE FROM ${OWN_WALKS_TABLE}`);
  log("P4b", out);
  expect(out.D.current).toBe(out.control.current);
});

for (const walkEntries of [false, true]) {
  it(`P5b plain list, no run in the raced session, walk entries ${walkEntries}`, SLOW, async () => {
    const out = await laterRunCase('import "./c";\n', "", walkEntries, "DELETE FROM test_files");
    log(`P5b-${walkEntries}`, out);
    expect(out.D.current).toBe(out.control.current);
  });
}

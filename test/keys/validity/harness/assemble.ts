import { rmSync, symlinkSync, utimesSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { loadPolicy } from "../../../../src/core/daemon/policy.js";
import { readHead } from "../../../../src/core/daemon-loop/head.js";
import { createFsHasher, type Hasher, seedStatCache } from "../../../../src/core/hash/hasher.js";
import { StatCache } from "../../../../src/core/hash/stat-cache.js";
import * as keyIndex from "../../../../src/core/keys/index.js";
import { statCandidates } from "../../../../src/core/revision/reconcile.js";
import type { SchedulerContext } from "../../../../src/core/scheduler/context.js";
import { WorktreeKeys } from "../../../../src/core/scheduler/keying.js";
import { type observedGrowth, prepareObserved } from "../../../../src/core/scheduler/observed.js";
import { changedSince, snapshotInputs } from "../../../../src/core/scheduler/stability.js";
import type { RelativePath, WorktreeId } from "../../../../src/core/types/common.js";
import type { Store } from "../../../../src/core/types/store.js";
import type { AssembleInput, CaseOutput } from "../case.js";
import { git, REPORT, scratchStore, writeTree } from "./shared.js";

const WORKTREE = "validity-a" as WorktreeId;
const OTHER = "validity-b" as WorktreeId;

/** What `observedGrowth` gives, which `prepareObserved` gives too, whole or as its `growth`. */
type Growth = Awaited<ReturnType<typeof observedGrowth>>;
type Prepared = { readonly growth: Growth };

/**
 * Each test file's closure and key as a daemon assembles them (011 C3): a
 * fixture repository with the case's policy, committed and untracked files,
 * keyed by the tree's `WorktreeKeys` over a store of its own schema, the
 * runner's closures given and one environment hash for the project. With
 * `after`, the keys after it too; with `elsewhere`, after this worktree
 * read back what a second one stored (016 D4), and with `relisted` after a
 * revision too (row 016-24); with `stability`, what the stability check then
 * finds as outputs (011-204).
 */
export async function assemble(input: AssembleInput, scratch: string): Promise<CaseOutput> {
  const root = writeTree(join(scratch, "repo"), input.files);
  git(root, ["init", "-q", "-b", "main"]);
  git(root, ["add", "-A"]);
  git(root, ["commit", "-qm", "fixture"]);
  writeTree(root, input.untracked ?? {});
  const store = scratchStore(join(root, ".git"));
  try {
    if (input.cached !== undefined) {
      const cache = new StatCache();
      await seedStatCache(cache, root, input.cached, { objectFormat: "sha1" });
      store.transaction(() => cache.flush(store.fileHashes, WORKTREE));
    }
    rewrite(root, input.rewritten ?? {}, 60_000);
    for (const [path, target] of Object.entries(input.runtime?.links ?? {}))
      symlinkSync(target, join(root, path));
    const hasher = moving(createFsHasher(root, "sha1"), root, input.movedAfterReads ?? {});
    if (input.runtime?.observed !== undefined) {
      store.meta.set(
        "observed.",
        JSON.stringify(Object.fromEntries(input.runtime.observed.map((o) => [o.path, o.paths]))),
      );
    }
    const keys = await keyed(root, store, WORKTREE, input, hasher);
    // Spec 016 D3: the runner the keys name is the environment's. A tree before
    // `runnerOf` gives the environment's name, so both trees agree.
    const runner = keys.runnerOf?.("") ?? input.environment?.runnerName ?? null;
    // 016 D4, O8: whether runs grow the closures. A tree before `observes` reads the policy alone.
    const observes = keys.observes?.("") ?? (keys as unknown as { observing: boolean }).observing;
    const paths = input.closures.map(({ path }) => path);
    const first = keysOf(keys, paths);
    if (input.runtime !== undefined) {
      const stages: unknown[] = [first];
      let freshGrowth: unknown = null;
      let rolledBack: string | null = null;
      for (const restored of input.runtime.restored ?? []) {
        const testFile = { project: "", path: restored.path };
        keys.setClosure({ testFile, paths: [...restored.imports] }, true);
        const fresh = input.closures.find((c) => c.path === restored.path);
        keys.setClosure({ testFile, paths: [...(fresh?.imports ?? [])] });
      }
      if (input.runtime.tentative !== undefined)
        await tentative(keys, input, input.runtime.tentative);
      if (input.runtime.deferred !== undefined)
        await deferred(keys, store, input, input.runtime.deferred);
      await keys.trackUntracked();
      if (input.runtime.freshObserved !== undefined) {
        const report = {
          ...REPORT,
          completedFiles: input.runtime.freshObserved.map(({ path }) => ({ project: "", path })),
          observed: input.runtime.freshObserved.map((o) => ({
            testFile: { project: "", path: o.path },
            paths: o.paths,
            directories: o.directories ?? [],
            ...(o.recursive === undefined ? {} : { recursive: o.recursive }),
            ...(o.written === undefined ? {} : { written: o.written }),
            ...(o.rewritten === undefined ? {} : { rewritten: o.rewritten }),
            ...(o.modules === undefined ? {} : { modules: o.modules }),
          })),
        };
        // Row 011-319: through `prepareObserved`, as the daemon's record reads a run, so its lines
        // run at both trees: before, it also checked the reads' bytes; since, it is `observedGrowth`.
        // A plain hasher: the check's hash reads must not move `movedAfterReads`'s files.
        const context = { root, keys, hasher: createFsHasher(root, "sha1") };
        const prepared: unknown = await prepareObserved(
          context as unknown as SchedulerContext,
          report,
          keys.beginRun(),
        );
        const growth = (
          prepared instanceof Map ? prepared : (prepared as Prepared).growth
        ) as Growth;
        freshGrowth = [...growth];
        for (const [id, addition] of growth) {
          const ref = report.completedFiles.find((ref) => keyIndex.testFileId(ref) === id);
          if (ref !== undefined) keys.addObserved(ref, addition.add);
        }
        try {
          store.transaction(() => {
            keys.writeSeen();
            throw new Error("rollback");
          });
        } catch (error) {
          if (!(error instanceof Error) || error.message !== "rollback") throw error;
        }
        rolledBack = store.meta.get("observed.");
        store.transaction(() => keys.writeSeen());
      }
      for (const o of input.runtime.observed ?? []) {
        const ref = { project: "", path: o.path };
        keys.markModules?.(ref, [...(o.modules ?? [])]);
        keys.markDirect(ref, [...(o.direct ?? [])]);
        keys.addObserved(ref, [...o.paths]);
      }
      keys.writeSeen();
      keys.refreshObserved([""]);
      keys.regrowObserved();
      await keys.trackUntracked();
      for (const policy of input.runtime.policies ?? []) {
        writeTree(root, { "squeal.config.json": JSON.stringify(policy) });
        keys.setPolicy(loadPolicy(root).policy);
        keys.unverifyRuntime?.(["not-this-project"]);
        keys.runtimeUnresolved?.();
        for (const path of [...Object.keys(input.files), ...Object.keys(input.untracked ?? {})]) {
          keys.updateDeclaredInputs([{ path, oldHash: null, newHash: "validity-added" }]);
        }
        await keys.trackUntracked();
        stages.push(keysOf(keys, paths));
      }
      for (const step of input.runtime.verified ?? []) {
        stages.push(await verifiedStep(keys, root, step, paths));
      }
      keys.writeRuntimeApplications?.(input.closures.map(({ path }) => ({ project: "", path })));
      await keys.reconcileRuntime?.(() => readHead(root));
      for (const { path } of input.closures) {
        const ref = { project: "", path };
        keys.runtimeApplication?.(ref);
        keys.runtimeIdentity?.(ref);
        // Row 026-111: what a run compares at its end; a tree before it has none.
        keys.runtimePolicy?.(ref);
        // Row 026-113: a remote run's paths to check, and its end with the remote's check.
        keys.createdByRun?.(ref);
        keys.runtimePolicy?.(ref, []);
        const key = keys.index.key(ref);
        if (key !== null) keys.index.keysReadAsOne(key);
      }
      stages.push(keysOf(keys, paths));
      keys.unverifyRuntime?.([null]);
      await keys.trackUntracked();
      stages.push(keysOf(keys, paths));
      return {
        keys: stages,
        outputs: { raw: store.meta.get("observed."), rolledBack, freshGrowth },
      };
    }
    const stable =
      input.stability === undefined
        ? {}
        : await stability(keys, root, input.closures, input.stability);
    const outputs = { runner, observes, ...stable };
    if (input.otherMachines !== undefined) {
      // Spec 026 D10 (row 026-14): each file's key on another machine; a tree before it, none.
      const machines = input.otherMachines.map((core) =>
        paths.map((path) => keys.keyForCore?.({ project: "", path }, core) ?? null),
      );
      return { keys: { first, core: keys.coreOf?.("") ?? null, machines }, outputs };
    }
    if (input.revised !== undefined) {
      return { keys: [first, ...(await revised(keys, root, input.revised, paths))], outputs };
    }
    if (input.elsewhere !== undefined) {
      storeObserved(await keyed(root, store, OTHER, input), store, input.elsewhere);
      await readBack(keys, input);
      const elsewhere = keysOf(keys, paths);
      if (input.relisted === undefined) return { keys: { first, elsewhere }, outputs };
      relist(keys, root, input.relisted);
      return { keys: { first, elsewhere, relisted: keysOf(keys, paths) }, outputs };
    }
    if (input.after === undefined) {
      // Row 018-88: the entries a daemon notes as selecting nothing, wording only.
      if (input.unmatched === true) {
        return { keys: first, outputs, wording: keys.unmatchedInputs(paths) };
      }
      return { keys: first, outputs };
    }
    for (const { path, imports } of input.after.closures) {
      keys.setClosure({ testFile: { project: "", path }, paths: [...imports] });
    }
    for (const path of input.after.removed) keys.removeTestFile({ project: "", path });
    await keys.trackUntracked();
    return { keys: { first, after: keysOf(keys, paths) }, outputs };
  } finally {
    store.close();
  }
}

/**
 * Row 026-106: one change to the walked readers' runtime files, judged as a
 * content pass judges it (`index.rekey`, then `rejudgeTentative`, which a
 * tree before the row calls for pinned tentative keys only). Returns the
 * keys after it and the readers the change reaches.
 */
async function verifiedStep(
  keys: WorktreeKeys,
  root: string,
  step: RuntimeStep,
  paths: readonly string[],
): Promise<unknown> {
  for (const path of step.deleted ?? []) rmSync(join(root, path), { recursive: true, force: true });
  writeTree(root, step.written ?? {});
  for (const [path, target] of Object.entries(step.linked ?? {}))
    symlinkSync(target, join(root, path));
  const changed = [
    ...(step.deleted ?? []),
    ...Object.keys(step.written ?? {}),
    ...Object.keys(step.linked ?? {}),
  ];
  keys.index.rekey(changed);
  keys.rejudgeTentative?.(changed);
  await keys.trackUntracked();
  // The readers the change reaches (`Ledger.recentOf`); a tree before the row names none.
  const reached = keys.runtimeReaders?.(changed).map((ref) => ref.path) ?? null;
  return { keys: keysOf(keys, paths), reached };
}

type RuntimeStep = NonNullable<NonNullable<AssembleInput["runtime"]>["verified"]>[number];

/**
 * Spec 026 D28.3 (row 026-101): each closure keyed tentatively from its
 * list, as a dormant lookup keys a stored one, settled with `hits` kept,
 * judged again over `rejudged` as a content pass judges it (review 0.1.742
 * B1), then set from the walk, as the woken baseline sets it. A tree before
 * the row has no tentative key: the saved list stays unkeyed. No stage is
 * read before the walk, so both trees end with the same keys.
 */
async function tentative(
  keys: WorktreeKeys,
  input: AssembleInput,
  {
    hits,
    rejudged = [],
  }: { readonly hits: readonly string[]; readonly rejudged?: readonly string[] },
): Promise<void> {
  for (const { path, imports } of input.closures) {
    const stored = { testFile: { project: "", path }, paths: [...imports] };
    if (typeof keys.keyTentatively === "function") keys.keyTentatively(stored);
    else keys.setClosure(stored, true);
  }
  await keys.trackUntracked();
  keys.settleTentative?.((ref) => hits.includes(ref.path));
  keys.rejudgeTentative?.(rejudged);
  for (const { path, imports } of input.closures) {
    keys.setClosure({ testFile: { project: "", path }, paths: [...imports] });
  }
}

/**
 * Row 018-80: a dormant start's keys over each closure's stored list (a
 * runtime-selected one tentatively, each a miss), then an import's observed
 * entries read back with no runner, as the scheduler's `keyImportHere`
 * reads them, settled with `hits` kept, then the walk. A tree before the row
 * regrows the grown files only, so the runtime-selected miss stays unkeyed
 * until the walk; no stage is read before it, so both trees end alike.
 */
async function deferred(
  keys: WorktreeKeys,
  store: Store,
  input: AssembleInput,
  { observed, hits }: NonNullable<NonNullable<AssembleInput["runtime"]>["deferred"]>,
): Promise<void> {
  for (const { path, imports } of input.closures) {
    const stored = { testFile: { project: "", path }, paths: [...imports] };
    if (keys.runtimeSelected?.(stored.testFile) === true) keys.keyTentatively?.(stored);
    else keys.setClosure(stored, true);
  }
  await keys.trackUntracked();
  keys.settleTentative?.(() => false);
  store.transaction(() => store.meta.set("observed.", JSON.stringify(observed)));
  keys.refreshObserved([""]);
  if (typeof keys.regrowDeferred === "function") keys.regrowDeferred([""]);
  else keys.regrowObserved();
  await keys.trackUntracked();
  keys.settleTentative?.((ref) => hits.includes(ref.path));
  for (const { path, imports } of input.closures) {
    keys.setClosure({ testFile: { project: "", path }, paths: [...imports] });
  }
  await keys.trackUntracked();
}

/** Worktree `id`'s keys over `root` and `store`: bootstrapped, its environment read, the runner's closures set. */
async function keyed(
  root: string,
  store: Store,
  id: WorktreeId,
  input: AssembleInput,
  hasher: Hasher = createFsHasher(root, "sha1"),
): Promise<WorktreeKeys> {
  const keys = new WorktreeKeys({
    root,
    worktreeId: id,
    // 018 D1: a `Proxy` of the store, as a test wraps one, has no connection of its own.
    store: input.wrappedStore === true ? new Proxy(store, {}) : store,
    hasher,
    objectFormat: "sha1",
    policy: loadPolicy(root).policy,
    squealVersion: "0.0.0-validity",
    env: {},
    onExtraFiles: () => {},
    now: () => Date.now(),
  });
  await keys.bootstrap(() => readHead(root));
  if (input.environment === undefined) keys.index.setEnvironment("", "environment");
  else await keys.setEnvironments([input.environment]);
  for (const { path, imports, walk, globs } of input.closures) {
    const testFile = { project: "", path };
    keys.setClosure(
      {
        testFile,
        paths: [...imports],
        ...(walk === undefined ? {} : { imports: walk }),
        ...(globs === undefined ? {} : { globs }),
      },
      input.runtime?.saved === true,
    );
    // For coverage only: row 021-28's read of what the worktree keeps, which no key reads.
    keys.keptClosure?.(testFile);
  }
  if (input.refusedWrite === true) await refusedOnce(store, () => keys.trackUntracked());
  await keys.trackUntracked();
  return keys;
}

/**
 * Row 021-08: `call` with its first store transaction refused as a busy
 * store refuses one; throws when `call` asked for none.
 */
async function refusedOnce(store: Store, call: () => Promise<unknown>): Promise<void> {
  const transaction = store.transaction;
  let refused = false;
  const writable = store as { transaction: Store["transaction"] };
  writable.transaction = ((fn: () => unknown) => {
    if (refused) return transaction(fn);
    refused = true;
    throw Object.assign(new Error("database is locked"), { errcode: 5 });
  }) as Store["transaction"];
  try {
    await call();
  } catch (error) {
    if (!refused) throw error;
  } finally {
    writable.transaction = transaction;
  }
  if (!refused) throw new Error("the refused write was never asked for");
}

/**
 * What the other worktree's runs observed, stored through its keys as a
 * record stores it. A tree before D4 stores the observed paths only, and
 * has no start-up entry to leave malformed.
 */
function storeObserved(
  keys: WorktreeKeys,
  store: Store,
  elsewhere: NonNullable<AssembleInput["elsewhere"]>,
) {
  for (const { path, paths, direct } of elsewhere.observed) {
    const testFile = { project: "", path };
    keys.addObserved(testFile, [...paths]);
    if (direct !== undefined) keys.markDirect?.(testFile, [...direct]);
  }
  if (elsewhere.startup !== undefined) keys.seeStartup?.("", [...elsewhere.startup]);
  keys.writeSeen?.();
  const startup = keyIndex.observedStartupMetaKey?.("");
  if (elsewhere.malformed === true && startup !== undefined) {
    store.transaction(() => store.meta.set(startup, "{"));
  }
}

/**
 * This worktree reads back what others stored, as a refinement does: the
 * start-up paths and the grown observed sets of module-load projects, then
 * each runner closure again. A tree before D4 reads the observed sets
 * before it assembles a closure again.
 */
async function readBack(keys: WorktreeKeys, input: AssembleInput): Promise<void> {
  await keys.regrowStartup?.();
  keys.regrowObserved?.();
  keys.refreshObserved([""]);
  for (const { path, imports } of input.closures) {
    keys.setClosure(
      { testFile: { project: "", path }, paths: [...imports] },
      input.runtime?.saved === true,
    );
  }
  await keys.trackUntracked();
  // For coverage only: direct marks decide which file runs first after an edit, no stored row.
  for (const { path } of input.closures) keys.directOf?.({ project: "", path });
  // Row 020-39: the module marks `squeal code` merges into the shared rows, read only here.
  for (const { path } of input.closures) keys.modulesOf?.({ project: "", path });
}

/** `relisted`'s writes and removals, the runs that end, then a revision that reports no change. */
function relist(
  keys: WorktreeKeys,
  root: string,
  relisted: NonNullable<AssembleInput["relisted"]>,
): void {
  for (const [path, text] of Object.entries(relisted.files)) {
    if (text === null) rmSync(join(root, path), { force: true });
    else writeTree(root, { [path]: text });
  }
  for (const { path, directories } of relisted.ran ?? []) {
    keys.listedByRun?.({ project: "", path }, [...directories]);
  }
  keys.rekeyListings([]);
}

/** Row 011-270: the keys after each of `steps` (`revise`). */
async function revised(
  keys: WorktreeKeys,
  root: string,
  steps: NonNullable<AssembleInput["revised"]>,
  paths: readonly string[],
): Promise<unknown[]> {
  const stages: unknown[] = [];
  for (const step of steps) {
    await revise(keys, root, step);
    stages.push(keysOf(keys, paths));
  }
  return stages;
}

/**
 * Row 011-270: `step`'s git commands and writes, then a pass over the cached,
 * extra and written paths, and its revision re-keyed as `rekeyContent` does:
 * listings first, then content.
 */
async function revise(
  keys: WorktreeKeys,
  root: string,
  step: NonNullable<AssembleInput["revised"]>[number],
): Promise<void> {
  for (const args of step.git ?? []) git(root, args);
  const at = await readHead(root);
  const files = step.files ?? {};
  for (const [path, text] of Object.entries(files)) {
    if (text === null) rmSync(join(root, path), { force: true });
    else rewrite(root, { [path]: text }, 90_000);
  }
  if (step.brokenIndex === true) writeFileSync(join(root, ".git", "index"), "not an index");
  const paths = new Set([...keys.cache.paths(), ...keys.extraFiles(), ...Object.keys(files)]);
  const candidates = await statCandidates([...paths], createFsHasher(root, "sha1"));
  const revision = await keys.reconcile({ trigger: "interval", paths: candidates }, async () => at);
  if (revision === null) return;
  keys.rekeyListings(revision.changes);
  keys.index.rekey(revision.changes.map((change) => change.path));
}

/** Writes `files` with an `mtime` `aheadMs` ahead, so each stat moves even where the bytes do not. */
function rewrite(root: string, files: Readonly<Record<string, string>>, aheadMs: number): void {
  writeTree(root, files);
  const later = new Date(Date.now() + aheadMs);
  for (const path of Object.keys(files)) utimesSync(join(root, path), later, later);
}

/** `hasher`, moving each of `moved`'s files' `mtime` after each of its first `n` reads, each time later. */
function moving(hasher: Hasher, root: string, moved: Readonly<Record<string, number>>): Hasher {
  const reads = new Map<string, number>();
  return {
    ...hasher,
    hash: async (path) => {
      const hash = await hasher.hash(path);
      const read = (reads.get(path) ?? 0) + 1;
      reads.set(path, read);
      if (read <= (moved[path] ?? 0)) {
        const later = new Date(Date.now() + 60_000 + read * 1_000);
        utimesSync(join(root, path), later, later);
      }
      return hash;
    },
  };
}

/** The closures' paths snapshotted as keyed, `writes` made, then the stability check's findings. */
async function stability(
  keys: WorktreeKeys,
  root: string,
  closures: AssembleInput["closures"],
  writes: Readonly<Record<string, string>>,
): Promise<{ changed: string[]; touched: string[] }> {
  const paths = [...new Set(closures.flatMap((c) => [c.path, ...c.imports]))] as RelativePath[];
  const snapshot = snapshotInputs(keys.cache, paths);
  rewrite(root, writes, 120_000);
  const moved = await changedSince(snapshot, paths, createFsHasher(root, "sha1"));
  return { changed: [...moved.changed].sort(), touched: [...moved.touched].sort() };
}

function keysOf(keys: WorktreeKeys, paths: readonly string[]): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const path of paths) {
    const testFile = { project: "", path };
    out[path] = { closure: keys.index.closure(testFile)?.paths, key: keys.index.key(testFile) };
  }
  return out;
}

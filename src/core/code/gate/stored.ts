import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { readPolicy } from "../../daemon/policy.js";
import { readHead } from "../../daemon-loop/head.js";
import { compare } from "../../fs/compare.js";
import { worktreeIdFor } from "../../fs/git-layout.js";
import type { Hasher } from "../../hash/hasher.js";
import { testFileId } from "../../keys/reverse-index.js";
import { type DaemonKeying, openDaemonKeying } from "../../scheduler/daemon-keying.js";
import type { WorktreeKeys } from "../../scheduler/keying.js";
import { Connection } from "../../store/connection.js";
import {
  isStoreOpenFailure,
  openStore,
  type ReadOnlyRefusal,
  readOnlyOrWhy,
} from "../../store/open.js";
import { storePaths } from "../../store/paths.js";
import { SCHEMA_VERSION } from "../../store/schema.js";
import { createStore } from "../../store/store.js";
import type { AbsolutePath, RelativePath } from "../../types/common.js";
import type { CheckKey, TestFileRef } from "../../types/keys.js";
import type { Policy } from "../../types/policy.js";
import type { RunnerAdapter } from "../../types/runner.js";
import type { Store } from "../../types/store.js";
import type { ResultRecord } from "../../types/store-records.js";
import { COVERAGE_RECORD_VERSION, decodeRecord } from "../coverage/record.js";
import { codeStorePath } from "../store/open.js";
import { CODE_SCHEMA_VERSION } from "../store/schema.js";
import { createCodeStore } from "../store/store.js";
import type { CodeStore } from "../store/types.js";
import type { GateRun, StoredEvidence } from "./collect.js";
import { FILE_ERROR } from "./evidence.js";
import { Keeper, type KeepOptions, type KeptAt } from "./keep.js";
import { NotRead } from "./stored-unread.js";
import type { TestFileEvidence } from "./types.js";

/*
 * Spec 020 D11.7 (row 020-07c): `--base` reads what a daemon stored. Each
 * selected test file is keyed as a daemon in this worktree keys it: the
 * daemon's `WorktreeKeys`, the adapters a daemon builds, each file's
 * closure, and the observed reads every daemon of the repository stored.
 * The keys live in a scratch store under `$TMPDIR`, seeded with a copy of
 * those observed rows, as `ci export` keys (018 D9). The real stores are
 * opened read-only: a file with results and a coverage record at its key
 * is taken from them, and every other file runs. D17.3 (row 020-17c): the
 * files that run are handed to a `Keeper`, which writes those it may keep
 * at the keys found here.
 */

export interface StoredOptions {
  readonly root: AbsolutePath;
  /** The repository's git common directory, which holds the stores. */
  readonly commonDir: AbsolutePath;
  /** The worktree's own policy, as its daemon reads it: its keys take the head's `inputs`. */
  readonly policy: Policy;
  readonly squealVersion: string;
  /** Allow-listed variables are read from here, as a daemon reads its own. */
  readonly env: NodeJS.ProcessEnv;
  /**
   * Opens the adapters a daemon builds in this worktree, with `tempDir` as
   * their temporary directory; they key and run nothing. The CLI gives them,
   * since nothing under `src/core/code` imports a runner (row 016-36).
   * Called only when `runners` gives none.
   */
  readonly adapters: (tempDir: AbsolutePath) => Promise<readonly RunnerAdapter[]>;
  /**
   * Row 020-51: the adapters the gate's run opened, built as a daemon here
   * builds them (`code-gate-stored.ts`), read when the keys open. The
   * stores are keyed with them, and the run closes them. Absent or empty,
   * `adapters` opens a set of the keys' own.
   */
  readonly runners?: () => readonly RunnerAdapter[];
  /** Why the stores gave nothing, told once; every selected file then runs. */
  readonly note?: (text: string) => void;
  /**
   * Row 020-60 (#200, #214), `--rerun-stored-failures`: each file the
   * stores give a failure is marked to run once more (`storedRerun`), and
   * its rerun may be kept at its key. Absent, no stored file runs.
   */
  readonly rerunFailures?: boolean;
  /** Row 023-19 (review wave-13 B2): the keeper's decisions as they are made (`KeepOptions.decided`). */
  readonly decided?: KeepOptions["decided"];
}

/** A file's key as a daemon here gives it, and the sources its runner's closure loads. */
export interface Keyed {
  readonly key: CheckKey;
  readonly loads: readonly RelativePath[];
}

export interface StoredFiles {
  /** `CollectOptions.stored`: the files with results and a record at their key. */
  readonly stored: StoredEvidence;
  /**
   * Spec 026 D5.1 (row 026-08): `stored`'s lookup alone, for files that do
   * not run (`CollectOptions.leftOutStored`): nothing is expected to be kept.
   */
  readonly peek: StoredEvidence;
  /** `CollectOptions.ran` (D17.3): queues the files a run completed that `stored` keyed and did not find. */
  readonly ran: (run: GateRun) => Promise<void>;
  /** D17.5: writes the queued files, once the report is out and before `close`. */
  flush(): Promise<void>;
  /** Row 023-18 (D2): after `flush`, why each completed file was not kept, by path. */
  notKept(): ReadonlyMap<string, string>;
  /** Review wave-11 B1: after `flush`, each file written, at the key it was written at. */
  kept(): readonly KeptAt[];
  /** Each file's key as a daemon here gives it; `null` when it has none. */
  keys(files: readonly TestFileRef[]): Promise<ReadonlyMap<TestFileRef, CheckKey | null>>;
  /** Closes the stores and the adapters, and removes the scratch store. */
  close(): Promise<void>;
}

/**
 * The stores of `options.commonDir`, read-only. When either store cannot
 * be read, or has another schema than this Squeal's, every selected file
 * runs and none is kept: the lookup tells why once, and each completed
 * file is not kept with that reason (row 011-440). With a store missing,
 * or still being created by another process, every file runs, and the
 * keeper creates it. The adapters start at the first lookup.
 */
export function openStored(options: StoredOptions): StoredFiles {
  const read = readStoresOrWhy(options.commonDir);
  const stores = "unread" in read ? { close: () => {} } : read;
  const notRead = new NotRead("unread" in read ? read.unread : undefined, options.decided);
  const decided = notRead.keeperDecided();
  const keeper = new Keeper({
    root: options.root,
    commonDir: options.commonDir,
    policy: options.policy,
    head: () => readHead(options.root),
    ...(options.note === undefined ? {} : { note: options.note }),
    ...(decided === undefined ? {} : { decided }),
  });
  let keyer: Promise<Keyer> | null = null;
  const keyerOf = () => {
    keyer ??= openKeyer(options, stores.main);
    return keyer;
  };
  const keys = async (files: readonly TestFileRef[]) => {
    const keyed = await (await keyerOf()).keyed(files);
    return new Map(files.map((ref) => [ref, keyed.get(ref)?.key ?? null]));
  };
  let told = false;
  // A store or an adapter that fails here costs only the runs it would have saved.
  const unread = (runner: GateRun["runner"], why: string) => {
    if (!told) options.note?.(`the stores were not read, so every selected file runs: ${why}`);
    told = true;
    notRead.failed(runner, why);
    return new Map<TestFileRef, TestFileEvidence>();
  };
  const worktreeId = worktreeIdFor(options.root);
  const stored: StoredEvidence = async (runner, files) => {
    if (notRead.all !== undefined) return unread(runner, notRead.all);
    try {
      const keyer = await keyerOf();
      const found = new Map<TestFileRef, TestFileEvidence>();
      const runs = new Map<TestFileRef, CheckKey>();
      const again = new Map<TestFileRef, CheckKey>();
      for (const [ref, at] of await keyer.keyed(files)) {
        const evidence = evidenceAt(stores, runner, ref, at);
        if (evidence === null) runs.set(ref, at.key);
        else if (options.rerunFailures === true && evidence.failed.length > 0) {
          // Row 020-60: a stored failure, marked to run once more; it stands until a rerun ends it.
          found.set(ref, { ...evidence, storedRerun: { outcome: "not-finished" } });
          again.set(ref, at.key);
        } else found.set(ref, evidence);
      }
      // Row 011-320: the runtime identity, read as the daemon reads it (difference 2), and the
      // revisions a serving daemon records during the run (review 0.1.458 B1).
      const runtime = {
        identity: (ref: TestFileRef) => keyer.keys.runtimeIdentity(ref),
        rules: options.policy,
        // Review 0.1.458 B3: the policy as a daemon reloads it after an edit during the run.
        rulesNow: () => readPolicy(options.root),
      };
      const store = stores.main;
      const revisions = store === undefined ? {} : { revisions: { store, worktreeId } };
      keeper.expect(runner, keyer.keys, keyer.hasher, runs, { runtime, ...revisions });
      // Row 020-60: a lookup of their own, which only their rerun takes, so a first run of
      // `runs` never drops them; their keep is judged from here to the rerun's end (row 020-55).
      keeper.expect(runner, keyer.keys, keyer.hasher, again, { runtime, ...revisions });
      return found;
    } catch (error) {
      return unread(runner, error instanceof Error ? error.message : String(error));
    }
  };
  const close = async () => {
    keeper.close();
    try {
      await keyer?.then(
        (k) => k.close(),
        () => {},
      );
    } finally {
      stores.close();
    }
  };
  const peek: StoredEvidence = async (runner, files) => {
    const found = new Map<TestFileRef, TestFileEvidence>();
    if (notRead.all !== undefined) return found;
    for (const [ref, at] of await (await keyerOf()).keyed(files)) {
      const evidence = evidenceAt(stores, runner, ref, at);
      if (evidence !== null) found.set(ref, evidence);
    }
    return found;
  };
  return {
    stored,
    peek,
    ran: async (run) => {
      const why = notRead.why(run.runner);
      if (why === undefined) await keeper.ran(run);
      else notRead.ran(run, why);
    },
    flush: () => keeper.flush(),
    notKept: () => new Map([...keeper.notKeptFiles(), ...notRead.files()]),
    kept: () => keeper.keptFiles(),
    keys,
    close,
  };
}

/** The name a stored failure reads under in `failed`: its test's, or `FILE_ERROR` for the file's own. */
const failedName = (r: ResultRecord) => (r.check.kind === "test" ? r.check.fullName : FILE_ERROR);

/** The evidence the stores hold of `ref` at its key; `null` without results and a record there. */
function evidenceAt(
  stores: Partial<Stores>,
  runner: TestFileEvidence["runner"],
  ref: TestFileRef,
  { key, loads }: Keyed,
): TestFileEvidence | null {
  if (stores.main === undefined || stores.code === undefined) return null;
  const results = stores.main.results
    .byKey(key, 0)
    .filter((r) => r.check.project === ref.project && r.check.testPath === ref.path);
  if (results.length === 0) return null;
  const bytes = stores.code.coverage.get({
    resultKey: key,
    providerVersion: COVERAGE_RECORD_VERSION,
  });
  if (bytes === null) return null;
  const failed = [...new Set(results.filter((r) => r.outcome === "fail").map(failedName))].sort(
    compare,
  );
  // Row 023-04: each failed name with the errors stored under it.
  const failures = failed.map((test) => ({
    test,
    errors: results
      .filter((r) => r.outcome === "fail" && failedName(r) === test)
      .flatMap((r) => r.errors),
  }));
  return {
    runner,
    path: ref.path,
    // 015 D8: a record is stored only for a file that ran whole, every test selected.
    completed: true,
    failed,
    skipped: results.some((r) => r.outcome === "skip"),
    loads,
    record: decodeRecord(bytes),
    from: "store",
    ...(failures.length === 0 ? {} : { failures }),
  };
}

export interface Stores {
  readonly main: Store;
  readonly code: CodeStore;
  close(): void;
}

type ReadStores = Partial<Stores> & Pick<Stores, "close">;

/**
 * Each store over a read-only connection, absent when its file is missing
 * or still being created; `null` when one exists that cannot be read as
 * this Squeal's.
 */
export function readStores(commonDir: AbsolutePath): ReadStores | null {
  const read = readStoresOrWhy(commonDir);
  return "unread" in read ? null : read;
}

/** Row 011-440: `readStores`, with why the stores were not read in place of `null`. */
export function readStoresOrWhy(commonDir: AbsolutePath): ReadStores | { readonly unread: string } {
  const paths = storePaths(commonDir);
  const codePath = codeStorePath(commonDir);
  // An unreadable store is no store: every file runs.
  const mainDb = readable(readOnlyOrWhy(paths.database, SCHEMA_VERSION), "main", SCHEMA_VERSION);
  const codeDb = readable(
    readOnlyOrWhy(codePath, CODE_SCHEMA_VERSION),
    "code",
    CODE_SCHEMA_VERSION,
  );
  if (isUnread(mainDb) || isUnread(codeDb)) {
    if (mainDb instanceof DatabaseSync) mainDb.close();
    if (codeDb instanceof DatabaseSync) codeDb.close();
    return {
      unread: [mainDb, codeDb].flatMap((db) => (isUnread(db) ? [db.unread] : [])).join("; "),
    };
  }
  const main =
    mainDb === "missing" ? undefined : createStore(new Connection(mainDb), SCHEMA_VERSION, paths);
  const code =
    codeDb === "missing"
      ? undefined
      : createCodeStore(new Connection(codeDb), CODE_SCHEMA_VERSION, codePath);
  return {
    ...(main === undefined ? {} : { main }),
    ...(code === undefined ? {} : { code }),
    close: () => {
      main?.close();
      code?.close();
    },
  };
}

interface Unread {
  readonly unread: string;
}

const isUnread = (db: DatabaseSync | "missing" | Unread): db is Unread =>
  typeof db === "object" && !(db instanceof DatabaseSync);

/**
 * Row 011-440: the `name` store as the gate reads it. One another process
 * is still creating, at schema version 0 or locked at open, is missing: the
 * keeper opens it with create, waits for its creator under the lock and
 * migrates. Any other refusal is why the stores are not read.
 */
function readable(
  opened: DatabaseSync | "missing" | ReadOnlyRefusal,
  name: "main" | "code",
  version: number,
): DatabaseSync | "missing" | Unread {
  if (opened === "missing" || opened instanceof DatabaseSync) return opened;
  if ("found" in opened) {
    if (opened.found === 0) return "missing";
    return {
      unread: `the ${name} store has schema version ${opened.found}, not this Squeal's ${version}`,
    };
  }
  return opened.busy
    ? "missing"
    : { unread: `the ${name} store could not be read: ${opened.error}` };
}

export interface Keyer {
  keyed(files: readonly TestFileRef[]): Promise<ReadonlyMap<TestFileRef, Keyed>>;
  /** The daemon's keys and hasher behind `keyed`: the keeper checks a run's inputs with them. */
  readonly keys: WorktreeKeys;
  readonly hasher: Hasher;
  close(): Promise<void>;
}

/**
 * The daemon's keys of this worktree over a scratch store, bootstrapped as
 * at a daemon's start, with the adapters' environments and the observed
 * rows of `main` for their projects (`openDaemonKeying`, row 020-51).
 */
export async function openKeyer(options: StoredOptions, main: Store | undefined): Promise<Keyer> {
  const temp = mkdtempSync(join(tmpdir(), "squeal-gate-keys-"));
  // Row 020-51: the run's own adapters when it opened them; else a set this keyer opens and closes.
  const own: RunnerAdapter[] = [];
  let scratch: Store | null = null;
  const close = async () => {
    await Promise.allSettled(own.map((a) => a.close()));
    scratch?.close();
    rmSync(temp, { recursive: true, force: true });
  };
  try {
    const runners = options.runners?.() ?? [];
    if (runners.length === 0) own.push(...(await options.adapters(temp)));
    const adapters = runners.length === 0 ? own : runners;
    const opened = openStore(temp);
    if (isStoreOpenFailure(opened)) throw new Error(`no scratch store: ${opened.reason}`);
    scratch = opened;
    const { root, policy, squealVersion, env } = options;
    const keying = await openDaemonKeying({
      root,
      worktreeId: worktreeIdFor(root),
      store: opened,
      policy,
      squealVersion,
      env,
      adapters,
      ...(main === undefined ? {} : { observedFrom: main }),
    });
    const { keys, hasher } = keying;
    return { keyed: (files) => keyFiles(keying, files), keys, hasher, close };
  } catch (error) {
    await close();
    throw error;
  }
}

/**
 * Keys each of `files` an adapter lists by its runner's closure; a file no
 * adapter lists, or whose closure fails, has none.
 */
async function keyFiles(
  keying: DaemonKeying,
  files: readonly TestFileRef[],
): Promise<ReadonlyMap<TestFileRef, Keyed>> {
  const { closures } = await keying.keyFiles(files);
  const keyed = new Map<TestFileRef, Keyed>();
  for (const ref of files) {
    const closure = closures.get(testFileId(ref));
    const key = closure === undefined ? null : keying.keys.index.key(ref);
    if (closure !== undefined && key !== null) {
      keyed.set(ref, { key, loads: [...closure.paths].sort(compare) });
    }
  }
  return keyed;
}

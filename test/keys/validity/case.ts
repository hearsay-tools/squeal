import type { CheckId } from "../../../src/core/types/check.js";
import type { CoreEnvironmentInputs, TestFileRef } from "../../../src/core/types/keys.js";
import type {
  FileImports,
  FocusedFile,
  RunnerEnvironment,
  RunnerPackages,
  RunReport,
} from "../../../src/core/types/runner.js";

/*
 * A corpus case (task 011-37 section 3): data the harness runs at both trees.
 * Each names in `why` the row or raise it pins. A tree ignores a field it
 * does not know, which is the question asked: what the old code does with
 * the new input.
 */

/** Keys over fixed inputs: the environment hash and a check key. */
export interface KeyInput {
  readonly core: CoreEnvironmentInputs;
  readonly runner: RunnerEnvironment;
  /** Each hashed path's file hash, `null` for an absent file. */
  readonly hashes: Readonly<Record<string, string | null>>;
  readonly testFile: TestFileRef;
  readonly closure: readonly string[];
  /** The test file's installed-dependency segment. */
  readonly dependencies?: string;
  /** An install written under the case's scratch directory, whose fingerprint replaces `core`'s (011-85). */
  readonly installed?: Readonly<Record<string, string>>;
  /**
   * The environment's and the test file's packages over `installed`, keyed
   * through `dependencyKeys`: they replace `core`'s installed dependencies
   * and `dependencies` (011-162).
   */
  readonly packages?: {
    readonly environment: RunnerPackages;
    readonly testFile?: RunnerPackages;
  };
}

/** A run's report of one test file, and the checks its previous key held. */
export interface RowsInput {
  readonly testFile: TestFileRef;
  readonly report: Partial<RunReport>;
  readonly previousChecks: readonly CheckId[];
}

/** A script run in a fixture worktree under the tree's recorder, for one test file. */
export interface ObserveInput {
  readonly files: Readonly<Record<string, string>>;
  /** The test file the script's process works for. */
  readonly testFile: string;
  /** Run as `node -e`, in the worktree. */
  readonly script: string;
  /**
   * The script prints each directory it made under a random name
   * (`mkdtemp`), worktree-relative, one per line; each stands as
   * `<temporary N>` in the outputs (row 016-17).
   */
  readonly temporary?: true;
}

/** Runs several worktrees stored under one key, and the worktree that looks it up. */
export interface AcceptInput {
  readonly testFile: TestFileRef;
  /** In order; each applied to its own worktree's states. */
  readonly runs: readonly {
    readonly worktree: string;
    readonly report: Partial<RunReport>;
    readonly previousChecks?: readonly CheckId[];
    readonly recordedAt: number;
  }[];
  readonly receiver: string;
  /** The runs are stored under the file's key at a format read as one, which the lookup reads (011-38). */
  readonly readAsOne?: true;
  /** The checks the receiver's current results of the file hold before the lookup (D8). */
  readonly current?: readonly CheckId[];
  /** The receiving worktree's `squeal.config.json`. */
  readonly policy?: Readonly<Record<string, unknown>>;
  /** The existing files its declared inputs select (format 12 read them, 004 D6). */
  readonly declared?: readonly string[];
  /** The reason the receiver's own timeout or crash, after it took the runs' results, makes the file unknown (011-59). */
  readonly unknown?: string;
  /**
   * The runs are stored at the key each tree computes for the file in a
   * worktree with this install, and the receiver looks up its own key there
   * with its own keys read as one (task 011-85 R4).
   */
  readonly installed?: Readonly<Record<string, string>>;
  /** With `installed`: paths with no file that the file's closure names, as a snapshot path (task 011-158). */
  readonly absent?: readonly string[];
  /** The packages the test file's closure imports over `installed`; it reaches `child_process` otherwise (011-162 R3). */
  readonly packages?: RunnerPackages;
  /**
   * The receiver is keyed at the key first, and each run is stored as its
   * scheduler stores one (`storeResults`), so a pass that replaces a fail
   * heals the receiver; its states and key row after the runs are an output
   * (review 0.1.266, B1).
   */
  readonly heal?: true;
  /**
   * After the runs, the receiver applies every stored row twice through its
   * own state sink, as two passes of its daemon do, so the second derives
   * each state from the first; its known states after are an output, origin
   * aside (018 D4: an imported row, applied again, stands as it stood).
   */
  readonly reapplied?: true;
}

/** A fixture repository keyed as a daemon keys it. */
export interface AssembleInput {
  /** Runtime contract transitions and protected module evidence through the core owner. */
  readonly runtime?: {
    readonly links?: Readonly<Record<string, string>>;
    readonly restored?: readonly { readonly path: string; readonly imports: readonly string[] }[];
    readonly freshObserved?: readonly {
      readonly path: string;
      readonly paths: readonly string[];
      readonly modules?: readonly string[];
      /** Directories it listed, those listed recursively and those it wrote (`ObservedInputs`); absent: none. */
      readonly directories?: readonly string[];
      readonly recursive?: readonly string[];
      readonly written?: readonly string[];
      /** Files it read and wrote (`ObservedInputs.rewritten`, row 023-47); absent: none. */
      readonly rewritten?: readonly string[];
    }[];
    readonly observed?: readonly {
      readonly path: string;
      readonly paths: readonly string[];
      readonly modules?: readonly string[];
      readonly direct?: readonly string[];
    }[];
    readonly policies?: readonly Readonly<Record<string, unknown>>[];
    readonly saved?: true;
    /**
     * Row 026-101: each closure's stored list keyed tentatively, as a dormant
     * lookup keys a runtime-selected file, then settled with `hits` kept,
     * then walked: no stage reads the tentative keys, so both trees agree.
     * `rejudged` (review 0.1.742 B1): paths a content pass then reports to
     * the pinned files (`rejudgeTentative`), before the walk.
     */
    readonly tentative?: {
      readonly hits: readonly string[];
      readonly rejudged?: readonly string[];
    };
    /**
     * Row 018-80: an import into a worktree whose keying is deferred. Each
     * closure's stored list keyed as a dormant start keys it (a
     * runtime-selected one tentatively, every tentative key a miss), then
     * `observed` stored by the import, read back by `regrowDeferred` (a tree
     * before it: `regrowObserved`), settled with `hits` kept, then walked:
     * no stage reads the keys before the walk, so both trees agree.
     */
    readonly deferred?: {
      readonly observed: Readonly<Record<string, readonly string[]>>;
      readonly hits: readonly string[];
    };
    /**
     * Row 026-106: after the walk, changes to runtime files in turn, each
     * judged as a content pass judges it and its keys a stage: paths
     * `deleted`, files `written`, symlinks `linked` (path to target).
     */
    readonly verified?: readonly {
      readonly deleted?: readonly string[];
      readonly written?: Readonly<Record<string, string>>;
      readonly linked?: Readonly<Record<string, string>>;
    }[];
  };
  /** Committed, `squeal.config.json` among them. */
  readonly files: Readonly<Record<string, string>>;
  /** Written after the commit: gitignored artifacts among them. */
  readonly untracked?: Readonly<Record<string, string>>;
  /**
   * Each test file and the paths the runner reported it imports; with `walk`,
   * the import edges the runner walked too (015 D11), which no key reads and
   * a worktree keeps no copy of since row 021-28 (021 D21.1).
   */
  readonly closures: readonly {
    readonly path: string;
    readonly imports: readonly string[];
    readonly walk?: readonly FileImports[];
    /** Row 023-13: the folders the closure's modules glob (`RunnerClosure.globs`); a tree before it ignores them. */
    readonly globs?: readonly {
      readonly path: string;
      readonly directories: readonly string[];
      readonly recursive: readonly string[];
    }[];
  }[];
  /** Paths among the files the stat cache holds before bootstrap, as a predecessor left them (011-36). */
  readonly cached?: readonly string[];
  /** Written over cached files after the seed, so bootstrap's start pass hashes them again (011-204). */
  readonly rewritten?: Readonly<Record<string, string>>;
  /**
   * After each of a cached, rewritten file's first `n` reads, its `mtime`
   * moves to a later time and its bytes stay, before the reading pass stats
   * it again (011-204): with `n` of 3, it never settles.
   */
  readonly movedAfterReads?: Readonly<Record<string, number>>;
  /**
   * Then written over files with a later mtime, and the closures' paths
   * compared with the stat cache as keyed, as the stability check does
   * (`changedSince`): its changed and touched paths are the outputs (011-204).
   */
  readonly stability?: Readonly<Record<string, string>>;
  /**
   * Row 018-88: the policy `inputs` entries that select nothing
   * (`keys.unmatchedInputs` over the closures' test files), as wording: a
   * daemon note, read by no key.
   */
  readonly unmatched?: true;
  /** Read from the runner (`setEnvironments`) in place of one fixed environment hash (011-36). */
  readonly environment?: RunnerEnvironment;
  /**
   * Spec 026 D10 (row 026-14): each closure's key had it run on each of
   * these machines (`WorktreeKeys.keyForCore`), beside the keys. A tree
   * before 026-14 gives none, and keys under its own machine whatever
   * `environment.core` names.
   */
  readonly otherMachines?: readonly CoreEnvironmentInputs[];
  /** The keys read the store through a `Proxy`, as a test's wrapped store: no connection of its own (018 D1). */
  readonly wrappedStore?: true;
  /**
   * Row 021-08 (spec 021 D2): the first write of the closures' untracked
   * paths is refused, as a busy store refuses `BEGIN IMMEDIATE`, and they
   * are tracked again. A tree before 021-08 forgot the refused call's paths.
   */
  readonly refusedWrite?: true;
  /**
   * Then the runner's closures replace the first ones, the `removed` test
   * files are forgotten, and untracked paths are tracked again (011-36).
   */
  readonly after?: {
    readonly closures: readonly { readonly path: string; readonly imports: readonly string[] }[];
    readonly removed: readonly string[];
  };
  /**
   * 016 D4: once this worktree keyed, a second worktree of the same store
   * keys the same files and stores what its runs observed through its own
   * keys: per test file, paths beyond the closure, and those a process the
   * file started imported (`direct`); the project's start-up paths. This
   * worktree then reads them back as a refinement does. A tree before D4
   * keeps neither direct marks nor start-up paths.
   */
  readonly elsewhere?: {
    readonly observed: readonly {
      readonly path: string;
      readonly paths: readonly string[];
      readonly direct?: readonly string[];
    }[];
    readonly startup?: readonly string[];
    /** Its start-up entry left unparsable, as a broken write would leave it. */
    readonly malformed?: true;
  };
  /**
   * Row 016-24: once this worktree read `elsewhere` back, `files` are
   * written, or removed where `null`; then the runs of `ran` end, each the
   * only file that lists its `directories` (`listedByRun`), and a revision
   * that reports no change re-keys the listings (`rekeyListings`). A tree
   * before 016-24 reads no listed names again at a revision.
   */
  readonly relisted?: {
    readonly files: Readonly<Record<string, string | null>>;
    readonly ran?: readonly { readonly path: string; readonly directories: readonly string[] }[];
  };
  /**
   * Row 011-270: once keyed, each step's git commands run and its `files`
   * are written, or removed where `null`; then a pass over the cached, extra
   * and written paths makes a revision, re-keyed as `rekeyContent` does it:
   * listings first, then content. The keys after each step are compared. A
   * tree before 011-270 keeps a path git sees now as an extra file.
   */
  readonly revised?: readonly {
    readonly git?: readonly (readonly string[])[];
    readonly files?: Readonly<Record<string, string | null>>;
    /** Then `.git/index` is overwritten, so each git command after the head is read fails. */
    readonly brokenIndex?: true;
  }[];
}

/** One file of a finished tier, and what the ledger holds of it when the tier is recorded. */
export interface StoreFile {
  readonly runtimePolicy?: string;
  readonly currentRuntimePolicy?: string;
  readonly path: string;
  /** The file's key now: the one it ran under (default), or one an edit moved it to. */
  readonly key?: "ran" | "moved";
  /** The tier that holds it: this one (default), another (a newer run), or none. */
  readonly running?: "ran" | "other" | null;
  /** The key of its current results: none (default), or one of the above. */
  readonly result?: "ran" | "moved" | null;
  /** The ledger still holds it as selected; default true. */
  readonly held?: boolean;
  /** What must hold still during the run. */
  readonly inputs?: readonly string[];
  readonly forced?: boolean;
  /** Paths the run read beyond its closure (`ObservedGrowth`); `firstSeen` among them. */
  readonly growth?: { readonly growth: readonly string[]; readonly firstSeen?: readonly string[] };
}

/** A finished tier recorded as the scheduler records one: each file's decision. */
export interface StoreInput {
  readonly files: readonly StoreFile[];
  readonly end?: RunReport["end"];
  /** The files the run completed, each with one passing test. */
  readonly completed: readonly string[];
  /** The runner's withholds (`RunReport.withheld`). */
  readonly withheld?: readonly string[];
  /**
   * Paths written during the run whose bytes hash as before: the completion
   * barrier withholds the files whose inputs name one (013-02).
   */
  readonly touched?: readonly string[];
  /** Files the barrier withheld once already at the key they ran under (007-30). */
  readonly touchedBefore?: readonly string[];
  /** Paths whose content changed during the run. */
  readonly changed?: readonly string[];
  /** The install moved: the whole tier is queued again (`true`), or these files. */
  readonly requeue?: true | readonly string[];
  /** A backlog tier an edit cancelled. */
  readonly cancelled?: boolean;
  /** The global setup failed before these files started. */
  readonly startup?: readonly string[];
  /** Files whose run loaded environment files their key lacked (003-43). */
  readonly environment?: readonly string[];
  /**
   * Row 011-321: the files' growth paths are written before the run, then
   * these change or are touched during it. The record reads them as the
   * daemon's does (`observedMoves`) and decides through `recordOutcome`,
   * `runEnd` and `decisionOf`, in place of `touched` and the store harness's
   * own barrier (`harness/store-reads.ts`).
   */
  readonly reads?: { readonly changed: readonly string[]; readonly touched: readonly string[] };
}

/** A fixture the Vitest adapter runs, each run held until the paths it names are heard touched. */
export interface VitestInput {
  /** 032-1096: the first instant the host may load project code, with an inactive unreadable file. */
  readonly hostWithDeniedEnv?: string;
  /** The fixture's files: `$STARTED` and `$HOLD` stand for the held runs' markers, as string literals. */
  readonly files: Readonly<Record<string, string>>;
  /** Policy `vitest.exclude`: test-file globs Squeal does not list (row 011-95). */
  readonly exclude?: readonly string[];
  /** Policy `vitest.excludeProjects`: the projects the instance never creates (row 032-898). */
  readonly excludeProjects?: readonly string[];
  /**
   * In turn on one adapter: the files run, the paths touched once one of
   * them started, the reason the run is then cancelled with, if any (row
   * 011-56), or the reason its signal was aborted with before it started
   * (review 0.1.239 B2), whether its `fileEnded` callback throws (row
   * 011-54), and whether the instance's temp directory is removed before it,
   * so it starts no test file and touches nothing (row 013-06). `edits` are
   * written in turn after the touch, each followed by the `invalidate` and
   * `affected` of its revision's runner part (row 011-95).
   */
  readonly runs: readonly {
    readonly files: readonly TestFileRef[];
    readonly touched: readonly string[];
    readonly cancel?: string;
    readonly cancelBefore?: string;
    readonly fileEndedThrows?: boolean;
    readonly removeTempDir?: boolean;
    readonly edits?: readonly { readonly path: string; readonly text: string }[];
    /** A focused run's texts per file (`RunOptions.checks`, row 011-144): see `selectedOf`. */
    readonly checks?: readonly FocusedFile[];
    /**
     * The harness waits for no held file: at one tree or both the run's
     * workers cannot load the coverage provider, so it starts none (row 015-70),
     * or its file kills its worker at once (row 011-289), or the case touches
     * nothing during the run (032-1424).
     */
    readonly unwaited?: true;
    /**
     * Row 018-38: the run logs into `<scratch>/gone/runs/<at>`, under a store
     * that is not there, as a run a runner host cancels after its daemon died
     * and the checkout went. Only its log needs the folder.
     */
    readonly storeGone?: true;
  }[];
  /**
   * Read each project's environment once open, as the case's keys: its files
   * (row 011-88), and its resolved config and adapter version (row 032-700).
   */
  readonly environment?: true;
  /**
   * Spec 020 D14.4 (row 020-15b): call `globalSetups()` once open, so its
   * lines run. It enters no key, so its answer is no output; a tree without
   * the method skips the call.
   */
  readonly globalSetups?: true;
  /** Row 032-583: list the test files once open, with how many the listing left out, as outputs. */
  readonly listing?: true;
  /**
   * Row 015-108: read these files' closures in turn once open, as the case's
   * keys: each one's paths and packages. Its `imports` are no key, and are
   * left out.
   */
  readonly closures?: readonly TestFileRef[];
  /**
   * Row 011-414: after `closures`, these files written in turn, each with
   * its `invalidate` (an add where none was), then these closures read
   * again on the same adapter, as the case's keys after the first ones: a
   * walk meets files an earlier walk read at other bytes or targets.
   */
  readonly closuresAfter?: {
    /** Row 011-486: a `null` text deletes the path. */
    readonly edits: readonly { readonly path: string; readonly text: string | null }[];
    readonly closures: readonly TestFileRef[];
  };
  /**
   * Row 032-994: these files' closures asked at one time after `closures`,
   * the path heard touched once the fixture's plugin holds a walk, and asked
   * again after the adapter closed: the case's keys too.
   */
  readonly together?: { readonly closures: readonly TestFileRef[]; readonly touched: string };
  /**
   * Row 032-700: after `closures`, these files written in turn, each with its
   * `invalidate`, `affected` and the closures read again, as a daemon follows
   * a tree that ends as it began. There it knows the key it had, so the key
   * stays the first closures' and the later ones are left out.
   */
  readonly thereAndBack?: NonNullable<VitestInput["closuresAfter"]>["edits"];
  /**
   * Row 015-11: coverage on, through Squeal's provider (spec 015 D8). The
   * adapter takes it as its tenth argument, which a release before it
   * ignores, so there the runs are coverage off and must store alike.
   * Row 015-70: `unloadable`, through a provider a client environment's
   * workers cannot load; what `recheck` answers after each run is wording.
   */
  readonly coverage?: true | "unloadable";
  /**
   * Policy `observe.runtimeInputs` on: the recorder runs in the workers and
   * each run reports what its files observed (task 001-132). The outputs
   * compare no observed path; with coverage on, the loaded lists join it
   * (spec 022 D2, row 022-03), so the case runs that code at the candidate.
   */
  readonly observe?: true;
  /**
   * Spec 020 row 020-43: the gate's `fileStarted` hook, the adapter's
   * twelfth argument, which a release before it ignores. What it is told
   * is wording, so the runs must store alike. `bare`: it returns no end,
   * as a caller outside the types may, so the adapter ends each file with
   * its own empty one.
   */
  readonly fileStarted?: "ends" | "bare";
  /**
   * Spec 020 row 020-50 (#207): the gate's `teardown` listener, the
   * adapter's thirteenth argument, which a release before it ignores. What
   * it hears is wording, so the runs must store alike. `throws`: the
   * listener throws, which the adapter sends to its note while Vitest still
   * prints its line.
   */
  readonly teardown?: "hears" | "throws";
  /** Row 032-580: the install of this name in place of the repository's Vitest. */
  readonly install?: "vitest-4.1";
  /** Row 032-603: packages outside the worktree, whose `node_modules` is a link to their folder. */
  readonly linkedInstall?: Readonly<Record<string, string>>;
  /** Row 032-613: packages outside the worktree, each behind its own link in `node_modules`. */
  readonly linkedPackages?: Readonly<Record<string, string>>;
  /** Row 032-880: the files of a folder outside the worktree, which is `sub` in it by a link (`linkOutside`). */
  readonly linkedOutside?: Readonly<Record<string, string>>;
  /** Row 032-580: after `closuresAfter`, the test files each of these paths affects, as an output. */
  readonly affected?: readonly string[];
}

/**
 * A store pruned as a daemon prunes it (spec 001 D8, row 021-09): the rows
 * written straight into a fresh store, then `Store.prune` at 7 days' retention.
 * Ages are days before the prune's `now`.
 */
export interface PruneInput {
  /**
   * Each registered worktree: the main one (`root` its own repository), a live
   * linked one (a root with a `.git` file), or one whose root is gone; with
   * `rows`, a known state and a file hash per row, which go with the worktree.
   */
  readonly worktrees: readonly {
    readonly id: string;
    readonly root: "main" | "live" | "gone";
    readonly rows?: number;
  }[];
  /** Keys a live worktree's test file holds now, so their results stay. */
  readonly liveKeys?: readonly { readonly worktree: string; readonly key: string }[];
  /** Results, `count` checks each under `key`, a long location so deletes free whole pages. */
  readonly results: readonly {
    readonly worktree: string;
    readonly key: string;
    readonly count: number;
    readonly daysAgo: number;
    readonly run: string;
  }[];
  /** Runs, each with a log directory; `endedDaysAgo` `null` while it runs. */
  readonly runs?: readonly {
    readonly id: string;
    readonly worktree: string;
    readonly endedDaysAgo: number | null;
    readonly checkpoint?: string;
  }[];
  readonly checkpoints?: readonly {
    readonly id: string;
    readonly worktree: string;
    readonly completedDaysAgo: number;
  }[];
  /** `store.maxSizeMb`; default none. */
  readonly maxSizeMb?: number;
  /**
   * Row 018-85: seed optional import tables (`"all"` for all five, `"base"` for
   * `imports` + `import_files` only) so the import pruner runs without changing
   * any core validity output.
   */
  readonly imports?: "all" | "base";
  /**
   * Keys asked after the prune which of them have a result, as the code
   * store's prune asks (row 011-315, `ResultRepo.keysWithResults`).
   */
  readonly asked?: readonly string[];
  /**
   * Spec 022 D3 (rows 022-03, 022-05): result keys a loaded list is stored
   * at, in a `loaded_modules` table made by SQL as releases 0.1.496 to
   * 0.1.586 made it. No key reads the table, so what a prune leaves of it
   * is wording: a release before 0.1.496 leaves every list, one from
   * 022-05 on leaves none.
   */
  readonly loadedLists?: readonly string[];
  /**
   * Row 025-10: `meta` rows written by SQL before the prune, such as the
   * replaced failures and unknown runs its expiry steps read; what each key
   * holds after it is an output.
   */
  readonly meta?: Readonly<Record<string, unknown>>;
  /**
   * Row 025-58: worktrees with a listed directory recorded in
   * `worktree_listing_views`, made by SQL as this release makes it. No key
   * reads the table, so what a prune leaves of it is wording: a release
   * before 025-58 leaves every row, one from it on leaves a removed
   * worktree's none.
   */
  readonly listingViews?: readonly string[];
}

/** The Pythons the `adapter:pytest` kind runs on, as CI installs them (`test/helpers/pytest-env.ts`). */
export type PytestPython = "3.10" | "3.13";

/** The variable a driver reads each version's environment from (`python.ts`): its directory, or why there is none. */
export const PYTHONS_VARIABLE = "SQUEAL_VALIDITY_PYTHONS";

export type Pythons = Partial<Record<PytestPython, { env: string } | { reason: string }>>;

/** A fixture the pytest adapter runs on one of the kind's Pythons (row 011-48). */
export interface PytestInput {
  /** The project's environment: one synced per comparison outside the worktree (`python.ts`), which both trees key alike. */
  readonly python: PytestPython;
  /** The worktree's files; `<outside>` in a text names the directory `outside` is written to. */
  readonly files: Readonly<Record<string, string>>;
  /**
   * Files of a directory outside the worktree and any git checkout, at one
   * path per content both trees share, such as an editable install's project
   * (row 027-03, spec 027 D3).
   */
  readonly outside?: Readonly<Record<string, string>>;
  /** The project's policy entry beyond its name; without `python`, the synced environment. */
  readonly project?: {
    readonly include?: readonly string[];
    readonly exclude?: readonly string[];
    readonly args?: readonly string[];
    readonly env?: Readonly<Record<string, string>>;
    /** Relative to the worktree, in place of the synced environment. */
    readonly python?: string;
    /** Spec 027 D1, D2 (row 027-02): the project's per-batch slots. */
    readonly slots?: { readonly toxParallelEnv?: boolean; readonly max?: number };
  };
  /** The synced environment linked in as `.venv`, which D2's discovery finds, in place of a declared one. */
  readonly venv?: true;
  /**
   * In turn on one adapter: edits written and invalidated first (a text,
   * `null` to delete, absent to write the same bytes again), then the files
   * run, under Squeal's deadline (default 60 s).
   */
  readonly runs: readonly {
    readonly files: readonly string[];
    readonly edits?: readonly {
      readonly path: string;
      readonly text?: string | null;
      /**
       * Review 0.1.767 B2 (row 011-493): sent as a named request's touch
       * (`InvalidatedPath.named`), its text, if any, written first; a
       * release before it hears a touch.
       */
      readonly named?: true;
    }[];
    readonly timeoutMs?: number;
    /** A focused run's texts per file path (`RunOptions.checks`, row 011-144): see `selectedOf`. */
    readonly checks?: readonly { readonly path: string; readonly texts: readonly string[] }[];
    /**
     * Row 018-38: the run logs into `<scratch>/gone/runs/<at>`, under a store
     * that is not there, and its stop (`RunOptions.stop`) is already aborted:
     * a run a runner host starts after its daemon died and the checkout went.
     * Its processes write their records into that folder.
     */
    readonly storeGone?: true;
    /**
     * Row 011-240: a `RunOptions.stop` signal for the run: `"aborted"` passes
     * an already-aborted signal; `"on-proof"` aborts once the fixture writes
     * `SQUEAL_VALIDITY_PROOF`.
     */
    readonly stop?: "aborted" | "on-proof";
    /**
     * Row 026-33 (#292): the tier's grant (`RunOptions.workers`), which caps
     * the processes a run outside a group's lane starts at once; a release
     * before it ignores it. Default none.
     */
    readonly workers?: number;
    /** Row 025-46: the run's lane (`RunOptions.lane`). Default none. */
    readonly lane?: string;
    /** Row 025-46: the run's priority (`RunOptions.priority`, `"low"` wraps children in `ionice -c 3 --` on Linux). */
    readonly priority?: "normal" | "low";
  }[];
  /** Paths whose affected test files are read at open and after each run. */
  readonly affected?: readonly string[];
}

/** A fixture the node:test adapter runs on the driver's own Node (row 016-17). */
export interface NodeTestInput {
  /** The worktree's files. */
  readonly files: Readonly<Record<string, string>>;
  /** The project's test-file globs; default `test/*.test.mjs`. */
  readonly include?: readonly string[];
  /** The project's `cwd`, worktree-relative; default the root. */
  readonly cwd?: string;
  /**
   * In turn on one adapter: the files run, and the run's lane
   * (`RunOptions.lane`, rows 004-18 and 019-12); default none.
   */
  readonly runs: readonly {
    readonly files: readonly string[];
    /**
     * Review 0.1.767 B2 (row 011-493): before the run, each path's text,
     * if any, written, then all sent in one `invalidate` as a named
     * request's touches (`InvalidatedPath.named`), which a release before
     * it hears as touches; the keys are read again after.
     */
    readonly named?: readonly { readonly path: string; readonly text?: string }[];
    /**
     * Row 032-1421: before the run, these files written in turn (`null`
     * deletes), each with its `invalidate`, as a daemon tells each revision.
     */
    readonly edits?: readonly { readonly path: string; readonly text: string | null }[];
    readonly lane?: string;
    /** Row 025-46: the run's priority (`RunOptions.priority`, `"low"` wraps children in `ionice -c 3 --` on Linux). */
    readonly priority?: "normal" | "low";
    /**
     * Row 018-38: the run logs into `<scratch>/gone/runs/<at>`, under a store
     * that is not there, and its stop (`RunOptions.stop`) is already aborted:
     * a run a runner host starts after its daemon died and the checkout went.
     * Its processes write their records into that folder.
     */
    readonly storeGone?: true;
    /**
     * Row 011-240: a `RunOptions.stop` signal for the run: `"aborted"` passes
     * an already-aborted signal; `"on-proof"` aborts once the fixture writes
     * `SQUEAL_VALIDITY_PROOF`.
     */
    readonly stop?: "aborted" | "on-proof";
    /** The run's deadline (`RunOptions.timeoutMs`); default 60 s. */
    readonly timeoutMs?: number;
    /**
     * Row 026-33 (#292): the tier's grant (`RunOptions.workers`), which caps
     * the processes a run outside a group's lane starts at once; a release
     * before it ignores it. Default none.
     */
    readonly workers?: number;
  }[];
  /**
   * Spec 020 rows 020-43 and 020-44: the gate's adapter options, which a
   * release before them ignores: a pool of `slots` process slots that every
   * run takes from, as the gate's `SlotPool` gives them, and the file-start
   * hook, whose calls are wording. The runs must store alike.
   */
  readonly gate?: { readonly slots: number };
  /** Row 032-880: the files of a folder outside the worktree, which is `sub` in it by a link (`linkOutside`). */
  readonly linkedOutside?: Readonly<Record<string, string>>;
  /** The project's flags before `--test`; default none. */
  readonly argv?: readonly string[];
  /**
   * The project's environment; default none. A `--require` in its
   * `NODE_OPTIONS` puts the recorder first there too (task 001-390), so a
   * run's failures are read for its signatures (row 018-36).
   */
  readonly env?: Readonly<Record<string, string>>;
  /**
   * Row 026-26: variables of the env the adapter inherits, set in the
   * harness's `process.env` while the case runs, as a daemon's env holds
   * them; default none. Squeal's recorders in an inherited `NODE_OPTIONS`
   * are dropped, a project's own `env` is kept as written.
   */
  readonly inherited?: Readonly<Record<string, string>>;
  /**
   * The adapter's `concurrency` (task 004-37): the files a run in the
   * adapter's own lane starts at once. A group lane's run starts every
   * file. Default none: every run starts every file.
   */
  readonly concurrency?: number;
  /**
   * Row 015-86: Squeal's coverage on, or `off`, through the adapter's
   * `coverage` option, which a release before it ignores, so there the
   * runs take none. Its key's marker is wording, and each record the
   * candidate is handed counts as a file it stores.
   */
  readonly coverage?: true | "off";
}

export type Case = {
  readonly name: string;
  readonly why: string;
  /**
   * Text of the error the last release throws on this input before it keys
   * anything (row 011-310), or at a run whose log folder went while it ran
   * (row 018-38): such a release stored nothing a key of the input can find,
   * so the verdict reports the case instead of asking a raise, while the
   * candidate throws nothing. Inert once the last release keys it.
   */
  readonly lastThrows?: string;
  /**
   * Spec 025 D7.2 (row 025-07): the case runs as under a daemon a Squeal
   * launcher started, with `SQUEAL_OWN_COMPILE_CACHE=1` and an empty
   * `NODE_COMPILE_CACHE` (Node keeps the cache off, so coverage reads alike)
   * in the driver's environment, which the runners take out of the test
   * processes' environment.
   */
  readonly ownCompileCache?: true;
} & (
  | { readonly kind: "key"; readonly input: KeyInput }
  | { readonly kind: "rows"; readonly input: RowsInput }
  | { readonly kind: "observe"; readonly input: ObserveInput }
  | { readonly kind: "accept"; readonly input: AcceptInput }
  | { readonly kind: "assemble"; readonly input: AssembleInput }
  | { readonly kind: "store"; readonly input: StoreInput }
  | { readonly kind: "prune"; readonly input: PruneInput }
  | { readonly kind: "adapter:vitest"; readonly input: VitestInput }
  | { readonly kind: "adapter:pytest"; readonly input: PytestInput }
  | { readonly kind: "adapter:node-test"; readonly input: NodeTestInput }
);

export type CaseKind = Case["kind"];

/**
 * What a tree gave for one case. `keys` are compared and reported; where they
 * are equal, `outputs` must be equal; `wording` is listed and never fails.
 */
export interface CaseOutput {
  readonly keys?: unknown;
  readonly outputs?: unknown;
  readonly wording?: unknown;
  /** The case threw: the message, compared as an output. */
  readonly error?: string;
}

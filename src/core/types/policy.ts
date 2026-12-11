import type { CheckGroup } from "./check-groups.js";
import type { CheckKey, TestFileRef } from "./keys.js";
import type { LintTool } from "./lint.js";
import type { ContainerTarget } from "./policy-containers.js";
import type { JestProject } from "./policy-jest.js";

/**
 * Project policy from `squeal.config.json` at the repository root.
 *
 * Spec 001 D11: "`squeal.config.json` at the repository root, committed, all
 * keys optional". `Policy` is the resolved shape with every default applied;
 * `PolicyFile` is what the file may contain.
 */
export interface Policy {
  readonly interrupt: {
    /** Spec 001 D9: PreToolUse denies once on an undelivered regression. Default `true`. */
    readonly onRegression: boolean;
  };
  readonly stop: {
    /** Default `false`. */
    readonly blockOnKnownFailures: boolean;
    /** Default `false`. */
    readonly requireFullSuite: boolean;
    /** Spec 001 D9: Stop waits "up to `stop.waitMs` for pending checks of the current revision". Default `0`. */
    readonly waitMs: number;
    /**
     * Spec 004 D7: a main agent's Stop blocks, as `requireFullSuite` does,
     * while a slow file is not current at this revision. Default `false`.
     */
    readonly requireSlowSuite: boolean;
    /**
     * Spec 004 D9 as amended 2026-10-12: with `requireSlowSuite` on, how long
     * a main agent's Stop waits for its slow files to become current before
     * it blocks naming the files still running. Default `120000`.
     */
    readonly slowWaitMs: number;
    /**
     * Spec 019 D4 step 3: how many times Stop may hold the agent in one turn
     * for the checks it requires. At least 1. Default `1`.
     */
    readonly maxHolds: number;
  };
  /**
   * Spec 019 D1: named check groups, each with a moment; a check no group
   * owns belongs to the default groups (D2). A bad group is a problem and is
   * left out (001 D11). Default `[]`.
   */
  readonly checks: readonly CheckGroup[];
  readonly testCommand: {
    /**
     * Spec 005 D8: an agent's first test command whose every test file has a
     * current result is denied once, its reason the results. Default `false`.
     */
    readonly denyWhenCurrent: boolean;
  };
  readonly baseline: {
    /**
     * Spec 001 D5: "the baseline is a lookup [...] followed by a run of the
     * misses, or lookup only, per policy." Default `"lookup-only"` (001 D11
     * as amended 2026-10-23, row 011-159): a held inherited fail still runs
     * once (011 C4 step 3).
     */
    readonly onStart: "lookup-then-run-missing" | "lookup-only";
  };
  /**
   * Spec 001 D11: "extra closure globs for fixtures read at runtime, either a
   * list applied to every test file or a map from test-file glob to input
   * globs so one runtime read does not re-key the whole suite." Default `[]`.
   */
  readonly inputs: PolicyInputs;
  /** Exact data files whose observed bytes do not affect selected test readers. Default `[]`. */
  readonly runtimeFiles: readonly RuntimeFileRule[];
  readonly observe: {
    /**
     * Spec 001 D11 as amended (task 001-132): the runner records the project
     * paths each test file reads, spawns or loads at run time, and they join
     * its closure (D3, D4). `false` keys by static imports and declared
     * `inputs` alone, as before. Default `true`.
     */
    readonly runtimeInputs: boolean;
  };
  readonly env: {
    /** Spec 001 D11: "environment variables included in the environment hash." Default `[]`. */
    readonly allowlist: readonly string[];
  };
  readonly runner: {
    /** Test files per tier (D5). Default `4`. */
    readonly tierSize: number;
    /**
     * Test files per tier while the queue holds backlog work only (D5 step 5
     * as amended, task 001-124): every queued backlog file up to this many,
     * and up to `BACKLOG_TIER_BUDGET_MS` of estimated wall time (task
     * 001-366). Default `200`.
     */
    readonly backlogTierSize: number;
    /**
     * Per run. Spec 001 D11: "`runner.timeoutMs` per run (`600000`, because a
     * synchronous loop in a test worker cannot be stopped by the runner's own
     * test timeout)". `null` means no limit.
     */
    readonly timeoutMs: number | null;
    /**
     * Spec 021 D20 (row 021-26): whole minutes with no call after which a
     * local runner host closes; `0` keeps hosts up for the daemon's life.
     * The user config's value wins over this one (D20.4). `null`, the
     * default: from the machine's total memory, one minute per 8 GiB, 2 to 10.
     */
    readonly hostIdleMinutes: number | null;
    /**
     * Spec 001 D11 (row 025-46): niceness, integer 0 to 19, that Squeal's test
     * processes and the process that runs them start at; `0` runs them at the
     * daemon's own priority. Read when the daemon starts. Default `10`.
     */
    readonly nice: number;
  };
  /**
   * Spec 003 D1: node:test projects, validated beside any Vitest project of
   * the repository (D7). A bad entry is a problem with that project skipped
   * (001 D11). Default `[]`.
   */
  readonly nodeTest: readonly NodeTestProject[];
  /**
   * Spec 007 D1: pytest projects, validated beside the Vitest and node:test
   * projects of the repository. A bad entry is a problem with that project
   * skipped (001 D11). Default `[]`.
   */
  readonly pytest: readonly PytestProject[];
  /**
   * Spec 028 D1: Jest projects, by config file, validated beside the other
   * runners' projects. A bad entry, or one whose name another project of
   * any runner holds, is a problem with that project skipped (001 D11).
   * Default `[]`.
   */
  readonly jest: readonly JestProject[];
  /**
   * Spec 027 D4: named container targets, which a project names with its
   * `container` key. A bad target is a problem and is left out (001 D11);
   * a project naming a target this map lacks is skipped. A declaration
   * grants nothing without the user's own consent. Default `{}`.
   */
  readonly containers: Readonly<Record<string, ContainerTarget>>;
  readonly vitest: {
    /**
     * Spec 001 D11 (task 001-349): Vitest project names Squeal never runs,
     * so a project added later runs by default. An excluded project is never
     * created, keyed or counted; a name no project has is a problem, and the
     * rest apply. Default `[]`.
     */
    readonly excludeProjects: readonly string[];
    /**
     * Spec 004 D7 as amended 2026-10-18 (task 004-81): Vitest test-file
     * globs, relative to the worktree root, that Squeal never lists, runs,
     * keys or counts, as `nodeTest[].exclude` and `pytest[].exclude` do for
     * their projects: a suite of a build output Squeal does not produce
     * belongs to CI or the agent. Default `[]`.
     */
    readonly exclude: readonly string[];
  };
  /** Spec 004 D1, D7: the slow suites and how the slow tier runs them. */
  readonly slow: SlowPolicy;
  readonly delivery: {
    /**
     * Spec 001 D9, D11 as amended (task 001-292): after an edit, the delivery
     * names the changed code files no test Squeal runs reads, once per file
     * per consumer. Default `true`.
     */
    readonly uncoveredEdits: boolean;
  };
  readonly daemon: {
    /** Spec 001 D10: idle exit "with no registered consumers (default 60 minutes)". */
    readonly idleExitMinutes: number;
    /**
     * Spec 001 D10 as amended (task 001-415): a daemon with a consumer
     * registered and no edit, tier, wait or request for this long stops; the
     * next hook starts it again. Default `30`.
     */
    readonly unusedExitMinutes: number;
    /**
     * Spec 026 D2.2 (row 026-09): which of the two exit bounds
     * `squeal.config.json` sets; absent when it sets neither. Unset bounds
     * hold the defaults here; the bounds a daemon keeps are `daemonExits`'s
     * (`daemon/policy.ts`), 2 minutes for an edit-free policy.
     */
    readonly set?: { readonly [K in keyof DaemonExits]: boolean };
    /**
     * Spec 023 D7.4 (row 023-40): the most commit worktrees, each with its
     * commit daemon, that live at once on this machine before a new
     * commit's `status --at --run` waits for a place. A whole number of at
     * least 1. Absent (the default) or `null` derives it from free memory,
     * one per GB (`commitWorktreeCeiling`). Optional, so `DEFAULT_POLICY`
     * and every policy written before it stay as they were.
     */
    readonly maxCommitDaemons?: number | null;
  };
  readonly store: {
    /** Spec 001 D8: "drop other keys after 7 days". Default `7`. */
    readonly retentionDays: number;
    /** LRU backstop (D8). D11 gives no default; `null` means no cap. */
    readonly maxSizeMb: number | null;
  };
  /** Spec 015 D1: complexity per function. With `enabled` false Squeal counts nothing and keeps no code store. */
  readonly complexity: {
    /** Default `true` since 2026-10-26 (the human); was `false`. */
    readonly enabled: boolean;
    /** A function fails when its CC is above this. Default `20`, ESLint's default `max`. */
    readonly threshold: number;
    /** Worktree-relative globs of the files counted. Default every extension the counter reads. */
    readonly include: readonly string[];
    /** Globs removed from `include`; a project's list replaces the default. */
    readonly exclude: readonly string[];
    /** A larger file is not counted (D6). Default `524288`, 512 KiB. */
    readonly maxFileBytes: number;
    /** D7: Stop also counts each function that went over since registration. Default `false`. */
    readonly blocking: boolean;
  };
  /** Spec 015 D8 (wave 2): coverage from Squeal's own Vitest and node:test runs. Needs `complexity.enabled`. */
  readonly coverage: {
    /** Default `true`; set `false` to disable coverage collection and both coverage checks. */
    readonly enabled: boolean;
    /** D9's `untested` check, a function no test runs. Needs `enabled`. Default `true`. */
    readonly untested: boolean;
    /** Globs of files that keep their complexity but get no `crap` or `untested` state. Default `[]`. */
    readonly exclude: readonly string[];
    /**
     * Spec 020 D12: coverage of the processes a test starts, too. Needs
     * `enabled`. Default `false`: the tests can then see `NODE_V8_COVERAGE`.
     */
    readonly children: boolean;
  };
  /** Spec 015 D9 (wave 2): CRAP per function. */
  readonly crap: {
    /** D9's `crap` check. Needs `coverage.enabled`. Default `true`. */
    readonly enabled: boolean;
    /** A function fails when its CRAP is above this. Default `30`. */
    readonly threshold: number;
  };
  /** Spec 017 D1: the project's own ESLint. With `enabled` false Squeal loads no ESLint and keeps no lint store. */
  readonly lint: {
    /** Default `false`: it runs the project's own code. Independent of `complexity.enabled`. */
    readonly enabled: boolean;
    /** Globs that narrow the files ESLint's own config lints. Default `["**"]`, which narrows none. */
    readonly include: readonly string[];
    /** Globs removed from `include`. Default `[]`. */
    readonly exclude: readonly string[];
    /** D8: Stop also counts each file that went to `fail` since registration. Default `false`. */
    readonly blocking: boolean;
    /** D11: the tools `enabled` runs, each when the project has it installed. Default `["eslint", "oxlint"]`. */
    readonly tools: readonly LintTool[];
  };
  /** Spec 020 D14: what `squeal code --base` runs, read at the merge base. */
  readonly gate: {
    /**
     * D14.1: the check groups whose test files the gate runs; it replaces
     * the default, every test group whose moment is not `manual`. The
     * default groups `tests` and `slow` count. Default `null`: not set.
     */
    readonly groups: readonly string[] | null;
  };
  /** Spec 018 D41: what `squeal ci proof` may leave out of a tree comparison. */
  readonly ci: {
    readonly proof: {
      /**
       * Globs of paths no test reads, evaluated in order with D35's `!`
       * (a later `!glob` keeps a path an earlier glob ignored). Squeal
       * ignores nothing by default: empty means `ci proof` needs whole-tree
       * equality. A path `inputs` declares, or an export's closure or
       * observed reads hold, is never ignored.
       */
      readonly ignore: readonly string[];
    };
  };
  /** Spec 018 D14: the results CI publishes on git refs, one per main commit. */
  readonly shared: {
    /**
     * The ref prefix CI publishes under (`squeal ci publish`), for example
     * `"refs/squeal"`. Set, the daemon fetches the export of the worktree's
     * nearest main commit in the background and imports it. Default `null`:
     * nothing is fetched (decision filter 5: the project opts in).
     */
    readonly ref: string | null;
    /**
     * Row 018-70 (gh-261): while the export of the worktree's start point is
     * not on the remote yet, the daemon lists the remote again every
     * `everySeconds`, for up to `forSeconds` after the start point moved, and
     * stops when the start point moves again or the daemon stops. CI
     * publishes about 1 to 2 min after main moves. `forSeconds: 0`: one look
     * per start point. Defaults 30 and 600.
     */
    readonly lookAgain: { readonly everySeconds: number; readonly forSeconds: number };
  };
  /**
   * Spec 018 D18: which Node the daemon runs on. `"project"`: the exact
   * version `.node-version` or `.nvmrc` pins, when it is installed, else the
   * Node of the hook or CLI that starts the daemon. `"session"`: always the
   * latter. Read when the daemon starts. Default `"project"`.
   */
  readonly node: "project" | "session";
  /** Spec 021 D19.1: what the project's tests need, checked here and on each remote. */
  readonly requires: {
    /**
     * Commands the tests need on `PATH`, such as `["git", "python3"]`. One
     * missing here is named in status and the tests still run; one missing
     * on a remote refuses that remote. Spec 026 D13.2 (row 026-36): or test-file
     * globs to the commands those files need, `"*"` for every file; a
     * glob's command missing on a remote, or of another version there,
     * keeps only its files here. Default `[]`.
     */
    readonly commands: RequiredCommands;
  };
  /** Spec 021 D9: remote runner hosts, which each user names in their own `remote.json`. */
  readonly remote: {
    /** `false`: the repository forbids remote lanes; every run stays on the user's machine. Default `true`. */
    readonly allowed: boolean;
    /**
     * Spec 021 D19.2: worktree-relative test-file globs whose tests read the
     * repository itself (`.git`), which a remote tree lacks: they always run
     * here. Never merged with `requires.commands` (D19). Default `[]`.
     */
    readonly needsRepository: readonly string[];
    /**
     * Row 021-40 (#294): worktree-relative test-file globs whose tests read
     * this machine itself (its kernel, processes or tools): they always run
     * here, also on a remote whose tree is a Git repository. Unlike
     * `needsRepository`, no condition sends them remote. Default `[]`.
     */
    readonly alwaysLocal: readonly string[];
    /**
     * Spec 026 D8.5 (row 026-107, #308): a test file whose proof names a
     * git-ignored path that exists here and is never synced runs here, on
     * the local bytes, under either `whenLost` (`"here"`), or is refused as
     * before, its status naming the path and the ways out (`"refuse"`).
     * Default `"here"`.
     */
    readonly ignoredInputs: RemoteIgnoredInputs;
    /**
     * Spec 026 D13.1 (row 026-35): a repository-relative path to an
     * executable script that prepares each remote machine, run there before
     * the install and again when its content changes; a failure refuses that
     * remote. Never part of a result key. Default `null`: none.
     */
    readonly setup: string | null;
  };
  /**
   * Spec 025 Wave 9 (row 025-38): temporary Linux watcher opt-out, to be removed
   * in a later release. Optional, so `DEFAULT_POLICY` and `squeal init` stay as
   * they were.
   */
  readonly watcher?: {
    /**
     * `true` makes the daemon on Linux watch every file as well as every
     * directory (chokidar), as releases before this one did; read when the
     * daemon starts; ignored on macOS and other systems. Default `false`.
     */
    readonly legacy?: boolean;
  };
}

/**
 * Spec 026 D13.2 (row 026-36): a command a test needs, with `version`, the
 * argument whose first output line must be equal on this machine and the
 * remote, as `{ "command": "google-chrome", "version": "--version" }`.
 */
export interface CommandNeed {
  readonly command: string;
  readonly version?: string;
}

/**
 * Spec 026 D8.5 (row 026-107): where a test file goes whose proof names a
 * git-ignored local input the remote never gets: `"here"` runs it on this
 * machine; `"refuse"` refuses it, and `whenLost` decides.
 */
export type RemoteIgnoredInputs = "here" | "refuse";

/**
 * `requires.commands`: names every test needs (spec 021 D19.1), or test-file
 * globs, `"*"` for every file, to names or `CommandNeed`s (026 D13.2).
 */
export type RequiredCommands =
  | readonly string[]
  | Readonly<Record<string, readonly (string | CommandNeed)[]>>;

/**
 * Policy `inputs`: input globs for every test file, or test-file glob to the
 * input globs of the test files it matches (spec 001 D3, D11). Globs are
 * worktree-relative, compiled by `globToRegExp` in src/core/keys.
 */
export type PolicyInputs = readonly string[] | Readonly<Record<string, readonly string[]>>;

export interface RuntimeFileRule {
  readonly project: string;
  readonly tests: readonly string[];
  readonly paths: readonly string[];
  /**
   * Row 026-111 (spec 026 D28.3 as amended 2026-12-06): the test run itself
   * creates these paths, so one missing when a reader is keyed keys as
   * present and the run's end checks it is there. Absent means `false`.
   */
  readonly createdByRun?: boolean;
}

/** Classification applied to one reader, stored with its worktree key. */
export interface RuntimeFileApplication {
  readonly paths: readonly string[];
  readonly conflicts: readonly { readonly path: string; readonly reason: string }[];
  readonly verified: boolean;
  /**
   * Row 026-106: the applied `paths` a verified walk found missing; the key
   * names them (`runtimeIdentity`). Absent when none is.
   */
  readonly missing?: readonly string[];
  /**
   * Row 026-111: the applied `paths` every rule naming them for this reader
   * declares `createdByRun`; absent when none is. A missing one is applied
   * as present, never listed in `missing`.
   */
  readonly createdByRun?: readonly string[];
}

export interface AppliedRuntimeReader extends RuntimeFileApplication {
  readonly testFile: TestFileRef;
  readonly key: CheckKey | null;
}
export interface RuntimeFilesStatus {
  readonly pending: boolean;
  readonly readers: readonly AppliedRuntimeReader[];
  readonly notes: readonly string[];
}

/**
 * Spec 004 D7, one object as the 2026-10-08 amendment decides: which test
 * files are slow and how hard the slow tier may load the host.
 */
export interface SlowPolicy {
  /**
   * Spec 004 D1: worktree-relative test-file globs, matched against every
   * runner's test files; a match is a slow file. Default `[]`.
   */
  readonly include: readonly string[];
  /** Workers of one slow run (D2). Default `2`. */
  readonly maxWorkers: number;
  /** The load guard's threshold, one-minute load average per CPU (D3). Default `1.0`. */
  readonly maxLoadPerCpu: number;
  /** How long the load guard defers a slow file before it runs anyway (D3). Default `600000`. */
  readonly maxDeferMs: number;
  /**
   * The most slow files one slow tier runs at once when the machine is idle,
   * and the slot's permits per user (D2 as amended 2026-10-09). Default `4`.
   */
  readonly maxParallel: number;
  /**
   * D2 as amended 2026-10-18 (task 004-82): `"tokens"` orders slow files of
   * one class by evidence, tokens from the revision's changed files matched
   * against each slow file and its helpers, then by duration; `"duration"`
   * by duration alone. Default `"tokens"`.
   */
  readonly rank: "tokens" | "duration";
  // Spec 004 D2, D7 as amended 2026-10-18 (004-79, row 004-80): when the slow tier starts.
  /**
   * `"continuous"`: once the current revision's fast work is done and the
   * revision is `quietMs` old, mid-turn or not. `"idle"`: once every consumer
   * pauses or none is registered. Default `"continuous"`.
   */
  readonly trigger: SlowTrigger;
  /**
   * How long the latest revision must be quiet before a continuous slow tier
   * starts. Default `3000`: past it a longer window barely lowers how often
   * the next edit discards the slow run, and delays every slow result
   * (`docs/specifications/004-slow-suites/tasks/004-80/notes.md`).
   */
  readonly quietMs: number;
}

/** Spec 004 D2 trigger (a): `slow.trigger`. */
export type SlowTrigger = "continuous" | "idle";

/**
 * One node:test project (spec 003 D1). Its identity is `(runner "node-test",
 * name)`.
 */
export interface NodeTestProject {
  /** Unique among `nodeTest` entries; `squeal init` names it after the npm script. */
  readonly name: string;
  /** Relative to the worktree root; absent means the root. */
  readonly cwd?: string;
  /** An executable path or name; absent means the `node` on the daemon's PATH. */
  readonly node?: string;
  /** The flags before `--test`, in order, such as `["--import", "tsx"]`. Default `[]`. */
  readonly argv: readonly string[];
  /** Merged over the daemon's environment, never replacing it. Default `{}`. */
  readonly env: Readonly<Record<string, string>>;
  /** Test-file globs relative to `cwd`. At least one. */
  readonly include: readonly string[];
  /** Globs relative to `cwd` removed from `include`. */
  readonly exclude?: readonly string[];
  /** Spec 004 D1: every file `include` lists is a slow file. Absent means `false`. */
  readonly slow?: boolean;
  /**
   * Spec 020 D15 (row 020-16b): a command `squeal code --base` runs before
   * the entry's first selected file, as the base declares it. The daemon
   * does not open an entry that has one. Absent means none.
   */
  readonly prepare?: NodeTestPrepare;
  /** Spec 027 D4: the `containers` target the project runs in. Absent means the host. */
  readonly container?: string;
}

/** Spec 020 D15.1: a node:test entry's `prepare` command. */
export interface NodeTestPrepare {
  /** An argument list, never a shell string: the executable, then its arguments. */
  readonly command: readonly string[];
  /** Caps the command inside the gate's one budget (D3.4); absent, the budget alone caps it. */
  readonly timeoutSeconds?: number;
}

/**
 * One pytest project (spec 007 D1). Its identity is `(runner "pytest", name)`.
 */
export interface PytestProject {
  /** Unique among `pytest` entries. */
  readonly name: string;
  /** Relative to the worktree root; absent means the root. pytest runs from here. */
  readonly cwd?: string;
  /**
   * An environment directory or interpreter path relative to `cwd`, inside
   * the worktree; absolute only for a declared out-of-tree environment.
   * Absent means D2's discovery (`.venv`, then `.pdm-python`).
   */
  readonly python?: string;
  /** Arguments the project's own command passes that change semantics, such as `--ds=settings`. Default `[]`. */
  readonly args: readonly string[];
  /** Merged over the run environment, never replacing it. Default `{}`. */
  readonly env: Readonly<Record<string, string>>;
  /** Test-file globs relative to `cwd`. At least one. */
  readonly include: readonly string[];
  /** Globs relative to `cwd` removed from `include`. */
  readonly exclude?: readonly string[];
  /** Spec 004 D1: every file `include` lists is a slow file. Absent means `false`. */
  readonly slow?: boolean;
  /** Spec 007 D6: test files per pytest process. Absent means 5. */
  readonly batchSize?: number;
  /** Spec 027 D1, D2: what each batch's slot exports and how many slots there are. */
  readonly slots?: SlotPolicy;
  /** Spec 027 D4: the `containers` target the project runs in. Absent means the host. */
  readonly container?: string;
}

/** Spec 027 D1, D2 (row 027-02): a project's per-batch slots. */
export interface SlotPolicy {
  /** Export `TOX_PARALLEL_ENV=<worktreeSlot>` too, for pytest-django's test database. Absent means `false`. */
  readonly toxParallelEnv?: boolean;
  /** At most this many batches at once, slots `1..max`. Absent means the tier's concurrency. */
  readonly max?: number;
}

/** True when `A` and `B` are the same type. */
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;

type DeepPartial<T> = {
  readonly [K in keyof T]?: Same<T[K], PolicyInputs> extends true
    ? T[K]
    : T[K] extends readonly unknown[]
      ? T[K]
      : T[K] extends object
        ? DeepPartial<T[K]>
        : T[K];
};

/** Contents of `squeal.config.json`. Spec 001 D11: "all keys optional". */
export type PolicyFile = DeepPartial<Policy>;

/** Spec 001 D11 defaults, with spec 004 D7's `slow` and `stop.requireSlowSuite`. */
export const DEFAULT_POLICY: Policy = {
  interrupt: { onRegression: true },
  stop: {
    blockOnKnownFailures: false,
    requireFullSuite: false,
    waitMs: 0,
    requireSlowSuite: false,
    slowWaitMs: 120_000,
    maxHolds: 1,
  },
  checks: [],
  testCommand: { denyWhenCurrent: false },
  baseline: { onStart: "lookup-only" },
  inputs: [],
  runtimeFiles: [],
  observe: { runtimeInputs: true },
  env: { allowlist: [] },
  runner: {
    tierSize: 4,
    backlogTierSize: 200,
    timeoutMs: 600_000,
    hostIdleMinutes: null,
    nice: 10,
  },
  nodeTest: [],
  pytest: [],
  jest: [],
  containers: {},
  vitest: { excludeProjects: [], exclude: [] },
  slow: {
    include: [],
    maxWorkers: 2,
    maxLoadPerCpu: 1,
    maxDeferMs: 600_000,
    maxParallel: 4,
    rank: "tokens",
    trigger: "continuous",
    quietMs: 3_000,
  },
  delivery: { uncoveredEdits: true },
  daemon: { idleExitMinutes: 60, unusedExitMinutes: 30 },
  store: { retentionDays: 7, maxSizeMb: null },
  complexity: {
    enabled: true,
    threshold: 20,
    include: ["**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs,py}"],
    exclude: ["**/dist/**", "**/build/**", "**/vendor/**", "**/*.min.js"],
    maxFileBytes: 524_288,
    blocking: false,
  },
  coverage: { enabled: true, untested: true, exclude: [], children: false },
  crap: { enabled: true, threshold: 30 },
  lint: {
    enabled: false,
    include: ["**"],
    exclude: [],
    blocking: false,
    tools: ["eslint", "oxlint"],
  },
  gate: { groups: null },
  ci: { proof: { ignore: [] } },
  shared: { ref: null, lookAgain: { everySeconds: 30, forSeconds: 600 } },
  node: "project",
  requires: { commands: [] },
  remote: {
    allowed: true,
    needsRepository: [],
    alwaysLocal: [],
    ignoredInputs: "here",
    setup: null,
  },
};

/** Spec 026 D2.2: the daemon's exit bounds, as `daemonExits` resolves them. */
export interface DaemonExits {
  readonly idleExitMinutes: number;
  readonly unusedExitMinutes: number;
}

/**
 * What the one policy loader returns (spec 001 D11, review S3): the policy
 * with the defaults applied for every missing or bad key, and one line per
 * unknown key or value of the wrong type. A missing file has no problems.
 */
export interface LoadedPolicy {
  readonly policy: Policy;
  readonly problems: readonly string[];
  /**
   * The file exists and cannot be read, is not JSON or is not an object, so
   * `policy` is the defaults: a reload keeps the `nodeTest` and `pytest`
   * projects it had (011 C10, *Projects at a reload*, row 011-78).
   */
  readonly unparsed?: true;
  /**
   * Row 011-275 (gh-120; 011 C10): the path of each key this Squeal does not
   * know, each also among `problems`; not applied. Absent when there is none.
   */
  readonly unknownKeys?: readonly string[];
}

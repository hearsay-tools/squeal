import type { CheckError, RunOutcome, TestCheckId } from "./check.js";
import type { CheckPriority } from "./check-groups.js";
import type { AbsolutePath, ProjectName, RelativePath, SourceLocation } from "./common.js";
import type { CoreEnvironmentInputs, TestFileRef } from "./keys.js";
import type { NotRunReason } from "./not-run.js";
import type { RunnerTraits } from "./runner-traits.js";

/**
 * A changed path handed to the runner. The kind tells the adapter whether
 * other cached transforms and specification caches must be dropped.
 *
 * Spec 001 D4: "`invalidate(paths)`: calls `invalidateFile` for each changed
 * path. An add or delete also invalidates the cached transforms it can make
 * wrong, and only those [...]. Calls `clearSpecificationsCache()` when a path
 * matching a test glob was added or removed".
 *
 * `touch` (task 001-159): the file was written and its bytes ended as they
 * were, so no revision names it. A runner may have read other bytes in
 * between: D4, "a touched-unchanged file discards every cached transform".
 */
export interface InvalidatedPath {
  readonly path: RelativePath;
  readonly kind: "add" | "change" | "delete" | "touch";
  /**
   * Review 0.1.767 B2 (row 011-493, 011 C4 case 2 and C14): a `touch` a
   * named request sent, not the disk: nothing was written, it only asks
   * whether the runner's listing lacks a test file at the path
   * (`InvalidateResult.relist`). A runner that tells the two apart drops
   * nothing it read for it, no cache and no instance; one that does not
   * hears a touch.
   */
  readonly named?: true;
}

/** What `invalidate` did. A recreate re-keys every check of the project through the environment hash (D12). */
export interface InvalidateResult {
  /**
   * Projects whose instance was recreated. Spec 001 D4: "recreates the
   * instance when the config file or one of its dependencies changed".
   */
  readonly recreatedProjects: readonly ProjectName[];
  /**
   * Row 011-493 (011 C4 and C14, amended 2026-12-06): a `change` or `touch`
   * path the runner's test globs include, and do not exclude, is missing from
   * its current listing, so the scheduler lists again. Unset when the runner
   * cannot tell; a recreated project lists again without it.
   */
  readonly relist?: boolean;
}

/**
 * The runner-side part of a test file's closure. The core adds policy
 * `inputs` (D3) and builds the final `Closure`.
 *
 * Spec 001 D4: "`closure(testFile) -> paths`: from the same transform graph,
 * plus the additions in D3." The snapshot path and resolution candidates are
 * runner additions because only the runner knows where snapshots live and
 * how imports resolve.
 */
export interface RunnerClosure {
  readonly testFile: TestFileRef;
  /**
   * Transitive static and dynamic project imports, the snapshot path whether
   * or not it exists, and every resolution candidate of an unresolved import
   * (D3). Paths that do not exist hash as absent. `node_modules` excluded.
   */
  readonly paths: readonly RelativePath[];
  /**
   * The installed packages and Node builtins the closure's project files
   * import in one hop (D3, task 001-105). Absent when the runner does not
   * report them: the test file then keys by the whole installed-dependency
   * fingerprint.
   */
  readonly packages?: RunnerPackages;
  /**
   * Spec 015 D11, "New stored data": the direct import targets of each
   * project file the walk transformed, by the bytes the runner read. The
   * core stores them by content; no key reads them. Absent when the runner
   * gives none (Jest, pytest; node:test for a closure its static graph does
   * not complete, row 011-490). Entries may be shared between closures.
   */
  readonly imports?: readonly FileImports[];
  /**
   * Row 023-13: the folders each walked module's literal globs list
   * (`import.meta.glob`, a template-literal `import()`). The core keeps them
   * per module in a shared set every closure that holds the module is keyed
   * with. Absent when the runner has none to report.
   */
  readonly globs?: readonly ModuleGlobs[];
  /**
   * Row 032-1082: the walk depends on something that neither these lists nor
   * the runner's `walks` name, so no other worktree may take it over.
   */
  readonly ownWalk?: boolean;
}

/** Row 032-1082: what leads the imports of a project, as far as only the runner knows. */
export interface WalkSettings {
  /** Canonical text of the resolved settings that lead imports, absolute paths relativized. */
  readonly settings: string;
  /** Files and folders of the worktree that an alias names, there or not. */
  readonly targets: readonly RelativePath[];
  /** Folders whose every file can take an import over: Vite's public folder. */
  readonly folders: readonly RelativePath[];
}

/** Row 023-13: one module's glob folders, as `ObservedInputs` gives listed directories. */
export interface ModuleGlobs {
  /** The module that holds the globs. */
  readonly path: RelativePath;
  /** The folders its globs list. */
  readonly directories: readonly RelativePath[];
  /** Those among `directories` listed with every folder below them. */
  readonly recursive: readonly RelativePath[];
}

/**
 * One walked project file's direct import targets (spec 015 D11). The core
 * stores them under the file's blob id only after it confirms that the
 * bytes on disk still hash to `sha1`: the edges of other bytes never read
 * as current.
 */
export interface FileImports {
  readonly path: RelativePath;
  /** The sha1 of the bytes the runner read and walked, not a git blob id. */
  readonly sha1: string;
  /** Targets of `import` and `export ... from`, and of a `require` the runner resolved: project files, sorted. */
  readonly static: readonly RelativePath[];
  /** Targets of `import()` with a literal specifier: project files, sorted. */
  readonly dynamic: readonly RelativePath[];
}

/**
 * An installed package a project file imports, as Node would look it up: in
 * `<from>/node_modules/<name>`, then in each parent directory's.
 */
export interface PackageImport {
  /** Worktree-relative directory the lookup starts in; `""` is the worktree root. */
  readonly from: RelativePath;
  /** `name` or `@scope/name`, without a subpath. */
  readonly name: string;
  /**
   * The import reads the package's own `package.json` and loads no code, so
   * the package's version keys it even when it ships no runtime file
   * (task 001-109, review wave-11b N2).
   */
  readonly manifest?: boolean;
}

/**
 * First-hop installed packages and Node builtins of a closure. Spec 001 D3
 * (task 001-105): a test file's key holds the lockfile closure of the
 * packages its closure imports directly; one that imports `child_process`,
 * `worker_threads` or `module` keys by the whole fingerprint instead.
 */
export interface RunnerPackages {
  /** Unordered; duplicates allowed. */
  readonly imports: readonly PackageImport[];
  /** Builtin module names without the `node:` prefix or a subpath (`fs`, not `fs/promises`). */
  readonly builtins: readonly string[];
  /**
   * Of an environment's `imports`, those that drive the run in the runner's
   * own process and that no test file imports: the runner (`vitest`) and the
   * config file's imports, its plugins. Their closures start processes and
   * workers, or resolve by hand, by design, so an opaque package in them
   * sends no test file to the whole fingerprint (task 001-109).
   */
  readonly runner?: readonly PackageImport[];
}

/**
 * Runner-side inputs to the environment hash of one project.
 *
 * Spec 001 D3: "Vitest [...] versions, [...] the resolved Vitest config, the
 * contents of the config file and its `configFileDependencies`, the closure of
 * every `setupFiles` and `globalSetup` entry".
 */
export interface RunnerEnvironment {
  readonly project: ProjectName;
  /**
   * The project's root directory relative to the worktree root; absent means
   * the worktree root. The installed lockfile is looked up from here (D3:
   * "installed lockfile metadata under `node_modules`"), so a workspace
   * package with its own `node_modules` is hashed and watched (review N8).
   */
  readonly root?: RelativePath;
  readonly runnerName: string;
  readonly runnerVersion: string;
  readonly adapterVersion: string;
  /**
   * Every path the project's runs report in `RunReport.observed` and
   * `environmentObserved` is a module load, which keys whatever policy
   * `observe.runtimeInputs` says (spec 016 D4, survey O8: node:test and
   * pytest). Absent: observed paths key only while the policy holds. It
   * enters no environment hash.
   */
  readonly observedLoads?: true;
  /**
   * Row 032-899: the folder a file filter of a typed `vitest run` is matched
   * from, `test.dir` or else the root, relative to the worktree root (`""`).
   * It says which files such a command runs, and enters no environment hash.
   * Absent: outside the worktree, or a runner with no such rule.
   */
  readonly filtersFrom?: RelativePath;
  /**
   * Row 032-1082: a walk of this project that another worktree made may stand
   * here once the engine has compared the files that lead imports. Absent: every
   * file is walked here. It enters no environment hash.
   */
  readonly walks?: WalkSettings;
  /** Canonical JSON of the resolved config, absolute paths relativized. */
  readonly resolvedConfig: string;
  /**
   * Config file, its dependencies, setup files and global setup with their
   * closures. Paths only: the core hashes them with its own file hash (D3) and
   * stat cache, and recomputes the environment when one of them changes.
   */
  readonly files: readonly RelativePath[];
  /**
   * Row 032-1096: files that change every result of the project while they
   * are there, by name, present or not: Vitest's env files. `files` holds the
   * present ones. The core watches each, ignored by Git or not, and starts
   * the runner's process anew when one comes, goes or changes. The list
   * itself enters no environment hash.
   */
  readonly optionalFiles?: readonly RelativePath[];
  /**
   * Installed packages every test file of the project can load: the runner
   * itself, and what the setup and `globalSetup` closures and the config
   * files import (D3, task 001-105). Absent when the runner does not report
   * them: every test file then keys by the whole installed-dependency
   * fingerprint.
   */
  readonly packages?: RunnerPackages;
  /**
   * Spec 015 D11 (review 0.1.415 B3, R2-N1): each walked project file of
   * the config, setup and global setup walks, with its direct imports, as a
   * closure's `imports` gives them. The core stores them beside the
   * environment files; no key or environment hash reads them. Absent when
   * the runner gives none.
   */
  readonly imports?: readonly FileImports[];
  /**
   * Spec 015 D11 (review 0.1.415 B3): the files the runner loads first,
   * where every setup chain starts: the config files, `setupFiles` and
   * `globalSetup` entries. In no hash; absent when the runner gives none.
   */
  readonly roots?: readonly RelativePath[];
  /**
   * Spec 026 D10 (row 026-14): under a remote's `environmentMode:
   * "remote-key"`, the remote machine's core inputs. The core keys the
   * project under this core's Node version, platform and arch in place of
   * its own process's; its installed dependencies and allow-listed variables
   * stay this worktree's, which the lane checked equal. Absent: this
   * worktree's own process.
   */
  readonly core?: CoreEnvironmentInputs;
}

/**
 * One check found statically, before the file has run. `check.fullName`
 * carries the same line suffix for duplicate names as a run result (D4).
 *
 * Spec 001 D4: "`enumerate(testFile) -> check ids`: `parseSpecifications`,
 * static [...]. `test.each` appears as one templated entry until the file has
 * run."
 */
export interface EnumeratedCheck {
  readonly check: TestCheckId;
  /** True for an unexpanded `test.each` entry whose `fullName` is the template. */
  readonly templated: boolean;
  readonly location: SourceLocation | null;
}

/** Result of one check in one run. Spec 001 D4: "Results come only from the reporter hooks". */
export interface CheckRunResult {
  readonly check: TestCheckId;
  readonly outcome: RunOutcome;
  readonly durationMs: number;
  readonly location: SourceLocation | null;
  /** Empty unless `outcome` is `fail`. */
  readonly errors: readonly CheckError[];
}

/**
 * The test files a change affects, split by distance in the runner's module
 * graph.
 *
 * Spec 001 D5 step 4 as amended: "test files that import a changed path
 * directly according to the runner's module graph, then transitively
 * affected files". Lessons, defect 3: with barrel imports, every source edit
 * reaches most test files transitively, and the edited module's own test
 * waited behind slow ones.
 */
export interface AffectedTestFiles {
  /**
   * Test files that changed themselves, import a changed path in one hop
   * (statically or dynamically, including a changed path that no longer
   * exists), or own a changed snapshot. Sorted.
   */
  readonly direct: readonly TestFileRef[];
  /**
   * The other affected test files: reached through other modules, or through
   * an environment input (config, setup files). Sorted, disjoint from `direct`.
   */
  readonly transitive: readonly TestFileRef[];
}

/**
 * An import or syntax failure of a whole test file.
 *
 * Spec 001 D4: "File-level errors (import or syntax failures) become a `fail`
 * for every check previously known in that file plus one file-level check."
 * The adapter reports the error; the core, which knows the previously known
 * checks, expands it.
 */
export interface FileLevelError {
  readonly testFile: TestFileRef;
  readonly errors: readonly CheckError[];
}

/**
 * How a run ended. `crashed` and `timed-out` make every check in the tier
 * `unknown` (D12).
 */
export type RunEnd = "completed" | "crashed" | "timed-out";

/**
 * A background tier's grant from the per-user pool, as its run sees it
 * (spec 021 D18, row 021-21; the coordinator, request 66d23a73): a remote
 * run holds no local permit.
 */
export interface LocalPermits {
  /** The run goes to another machine: its permits go back to the pool. Idempotent. */
  away(): void;
  /**
   * The run comes back to run here after `away`: waits for permits as a
   * backlog tier does, and answers the workers granted, or `null` when
   * `signal` aborted meanwhile. Without `away` before, the workers it holds.
   */
  back(signal?: AbortSignal): Promise<number | null>;
}

export interface RunOptions {
  /** Id of the `runs/<run-id>/` directory (D1). */
  readonly runId: string;
  /**
   * Where the adapter writes full runner output: a directory no earlier run
   * used (spec 016 D2). The daemon gives `runs/<run-id>/`. An adapter may
   * read back what its run wrote there, so a reused directory can report an
   * earlier run's results.
   */
  readonly logDir: AbsolutePath;
  /** From policy `runner.timeoutMs`; `null` means no limit. */
  readonly timeoutMs: number | null;
  /**
   * Aborted when the scheduler cancels a backlog tier for an edit (D5 as
   * amended, task 001-124). The run stops as on a timeout: files whose module
   * ended before the cancel are completed, and the report's end is the run's
   * own. An adapter that cannot cancel runs to the end. A `squeal stop`
   * aborts it too, for every tier (D10, task 001-367). Its `reason` is the
   * `CancelCause` when the scheduler names one (row 011-56).
   */
  readonly signal?: AbortSignal;
  /**
   * Aborted by a `squeal stop` alone (D10, task 001-367), for an adapter that
   * keeps running to the end under an edit's cancel (`signal`): it stops its
   * processes, starts no other and reports the files that completed.
   */
  readonly stop?: AbortSignal;
  /**
   * The tier's lane (the lane trait, `RunnerTraits.lane`, or
   * `SLOW_LANE_PREFIX` and it for a slow file, spec 004 D2, or a check
   * group's prefix and it for the group's file, spec 019 D3, or
   * `BESIDE_LANE_PREFIX` and it for a tier beside a batch's, row 011-269):
   * the runner instance that runs it. Absent: the adapter's own.
   */
  readonly lane?: string;
  /**
   * The run's priority, its group's (spec 019 D3, row 019-12). Every run's
   * processes run at `nice` 10 (011 C10); a `"low"` run's also at idle I/O,
   * `ionice -c 3` on Linux. Absent: `"low"` in a slow lane
   * (`SLOW_LANE_PREFIX`), as before groups (spec 004 D2), `"normal"` in any
   * other.
   */
  readonly priority?: CheckPriority;
  /**
   * What the run's processes add to their env: the daemon's mark of the
   * lane (001 D12, task 004-18). An adapter that starts processes per run
   * puts it over its own; one whose workers start with the instance ignores
   * it.
   */
  readonly childEnv?: Readonly<Record<string, string>>;
  /**
   * A warm-up's checkpoint (task 001-307): report what each completed file
   * read as `RunReport.reads`, ignored paths too. It changes no key, closure
   * or result. Absent: the run reports no `reads`.
   */
  readonly observeIgnored?: boolean;
  /**
   * The tier's grant from the per-user pool (spec 001 D11 Capacity, task
   * 001-376): how many test processes a backlog or checkpoint tier may run,
   * one permit each (row 011-96). Absent for an edit's tier, which runs
   * at `runner.tierSize`, and without a pool. Adapters size their runs from
   * it from task 001-378 on.
   */
  readonly workers?: number;
  /**
   * A background tier's run (spec 021 D12, row 021-14; the coordinator,
   * request bbd49224): a backlog tier or the backlog's turn, never an
   * edit's, a slow, a focused or a named wait's batch tier. Only these may
   * go to a remote runner host. Absent: someone waits for it here.
   */
  readonly background?: true;
  /**
   * A background tier's local permits (spec 021 D18, row 021-21): a run
   * sent to another machine gives them back, and one that comes back to run
   * here waits for them again. Absent: the tier holds no grant.
   */
  readonly permits?: LocalPermits;
  /**
   * Called as each test file of the run ends, before the report, by a
   * runner that knows (Vitest: `onTestModuleEnd`, row 011-54): a file whose
   * module ended in a final state before any cancel. The scheduler's
   * supersession cancel and yield remainder take only the files not named
   * (spec 011 C4 step 5). It stores nothing: results wait for the report,
   * the completion barrier and the stability check, and a file named here
   * may still be left out of `completedFiles` (a crash, a withheld file).
   * A runner that never calls it leaves every file of the run unfinished.
   */
  readonly fileEnded?: (testFile: TestFileRef) => void;
  /**
   * A focused run (spec 011 C14 as amended 2026-10-23, row 011-135): per
   * test file of the run, matched by project and path, the texts that
   * select its checks. Such a file runs only the checks whose full name
   * holds a text (`holdsCheckText`, `src/runners/focus.ts`), through the
   * runner's own filter, and the report holds results for those alone, its
   * file errors as for any run, and its count in `RunReport.focused`. A
   * file without an entry runs whole. Given only to an adapter whose focus
   * trait holds for the file (`RunnerTraits.focuses`). Absent: every file
   * runs whole.
   */
  readonly checks?: readonly FocusedFile[];
  /**
   * Awaited by a runner right before it kills a cancelled run's workers
   * past the cancel's grace (Vitest's forced cancel), with the env the
   * runner gave them, for up to a bound of the runner's own: the daemon
   * reads what they started (row 011-245, gh-101). Never called for a run
   * that ends by itself or in the grace. A rejection is the runner's to log;
   * it changes nothing of the run.
   */
  readonly beforeForce?: (env: Readonly<Record<string, unknown>>) => Promise<void>;
}

/** One test file's texts in a focused run (`RunOptions.checks`). */
export interface FocusedFile {
  readonly testFile: TestFileRef;
  /** Literal texts, at least one. A check is selected when its full name holds any one. */
  readonly texts: readonly string[];
}

/**
 * What a focused run's texts selected in one completed file
 * (`RunReport.focused`, spec 011 C14).
 */
export interface FocusedCount {
  readonly testFile: TestFileRef;
  /**
   * The checks the runner collected in the file, selected or not; `null`
   * when its filter hides the others (node:test, spec 003 D5).
   */
  readonly collected: number | null;
  /**
   * Of them, the checks whose full name holds a text, the ones that ran. `0`
   * selected nothing, which is never a pass.
   */
  readonly matched: number;
}

/**
 * Why the scheduler cancelled a run, the `reason` of `RunOptions.signal`
 * (row 011-56): `supersession`, the revisions during it changed an input of
 * every file that had not ended; `backlog`, an edit arrived during a backlog
 * tier (`cancelsBacklog`); `yield`, the tier yielded to an edit's work, a
 * promoted file or a runner part waiting for it (spec 011 C4 step 5);
 * `stop` and `step-down`, the daemon's (D10, C9); `hold`, a `squeal hold`
 * began (011 C9, "Holds", row 011-74).
 */
export type CancelCause = "supersession" | "backlog" | "yield" | "stop" | "step-down" | "hold";

/** The lane of a slow file is this and its runner's lane (spec 004 D2, task 004-18). */
export const SLOW_LANE_PREFIX = "slow:";

/** A slow file's lane: its runs go to a runner instance of their own. */
export function isSlowLane(lane: string): boolean {
  return lane.startsWith(SLOW_LANE_PREFIX);
}

/**
 * The lane of a tier beside a named wait's batch is this and the batch's
 * lane (spec 011 C4 step 5 as amended 2026-10-29, row 011-269): its runs go
 * to a second instance of the lane's runner, so they start while the
 * batch's tier runs.
 */
export const BESIDE_LANE_PREFIX = "beside:";

/** A tier beside a batch's: its runs go to the lane's second instance. */
export function isBesideLane(lane: string): boolean {
  return lane.startsWith(BESIDE_LANE_PREFIX);
}

/**
 * How long one test file took as a whole: collection, setup files, hooks and
 * tests. Review wave 4.5, N1: the sum of test-case durations leaves out
 * `beforeAll`, `afterAll` and collection, so a file whose time goes into a
 * `beforeAll` ranked as short in D5 step 4.
 */
export interface FileDuration {
  readonly testFile: TestFileRef;
  readonly durationMs: number;
}

/**
 * What one completed test file's processes and threads were observed to
 * read at run time (spec 001 D3, D4; task 001-132): project paths it read,
 * stat'ed, loaded or executed and directories it listed, none of them
 * written by the run. Worktree-relative and sorted. Not filtered against the
 * closure or ignored paths; the core does that.
 */
export interface ObservedInputs {
  readonly testFile: TestFileRef;
  readonly paths: readonly RelativePath[];
  /** Positive module-load evidence. Independent of direct-import scheduling. */
  readonly modules?: readonly RelativePath[];
  /** 032-1160: modules observed only by Vite's late computed-import walk. Absent proves none. */
  readonly computedOnly?: readonly RelativePath[];
  /** Directories whose entry names the file read (`readdir`, `opendir`). */
  readonly directories: readonly RelativePath[];
  /**
   * Directories listed with `recursive: true`, each among `directories` too.
   * The core keys each with the listing of every directory below it that
   * holds a tracked file (review wave 12d, B5; task 001-134). Absent: none.
   */
  readonly recursive?: readonly RelativePath[];
  /**
   * Directories the run wrote, created (`mkdtemp` too) or removed that hold
   * one of `paths` or `directories`. The core drops a git-ignored path below
   * one of them, and keeps every other git-ignored path (spec 016 D4, the
   * written-directory bound). Absent: none, or the runner records no writes.
   */
  readonly written?: readonly RelativePath[];
  /**
   * Of `written`, the directories that `mkdtemp` made: no later run finds these
   * names again, so what is missing below one says nothing about the next run
   * (032-784). Absent: none, or the runner does not tell them apart.
   */
  readonly temporary?: readonly RelativePath[];
  /**
   * Row 032-1424: with `temporary`, that nothing which this row leaves out can have shown a name
   * beside one of them: no listing of a folder above it that the run also wrote, no copy or move
   * of one, no process or thread that the run started. Absent, nobody knows.
   */
  readonly unshown?: true;
  /**
   * Row 032-1308: of `written`, the folders that a `mkdir` of the test's own process made and
   * that nothing had where the run took place, by any name, unless another test file of the
   * run used one too. What is below one is the run's own. Another run can find the same name
   * again. Absent: none, or the runner does not tell.
   */
  readonly made?: readonly RelativePath[];
  /**
   * Row 032-1424: with `made`, each other name that the test asked for, wrote or tried to make in
   * the folder that one of these lies in. So it knows of no name there that stands in neither.
   * Absent, something can have shown it more (as for `unshown`), or they are too many.
   */
  readonly beside?: readonly RelativePath[];
  /**
   * Of `paths`, the names that were not there at the moment the run asked for
   * them, each time it did (032-886). Absent: none, or the runner cannot tell.
   */
  readonly absent?: readonly RelativePath[];
  /**
   * Row 023-47: files the run read and also wrote, created or removed, left
   * out of `paths`. The core keys those git tracks as reads (`inputsOfReads`),
   * so a run that rewrote a tracked input it read is not kept at a key
   * without it; a scratch file the run wrote and read back stays out.
   * Absent: none, or the runner records no writes.
   */
  readonly rewritten?: readonly RelativePath[];
  /** Of `rewritten` in a written directory: files whose only read matched
   * this process's preceding write, and a fresh folder it removed around
   * them (032-1136). Not a proof of Git scope or what stands there now. */
  readonly verifiedScratch?: readonly RelativePath[];
  /**
   * Of `rewritten`, the directories that the run did not list: `mkdir -p` and a
   * look at one that stood says nothing of what is in it (032-784). Absent:
   * none, or the runner cannot tell.
   */
  readonly unlisted?: readonly RelativePath[];
  /**
   * Of `paths`, those that put the test file in `direct` when they change, as
   * a one-hop import does: what a process the test file started imported
   * (spec 016 D4, row 007-56). The core keeps them beside the paths, so a
   * restarted daemon and another worktree see them. Absent: none.
   */
  readonly direct?: readonly RelativePath[];
  /**
   * `.git` is among `paths`, and the run only asked whether it is there or of
   * what kind it is, which is all that a key says of it (032-787). Absent: its
   * content may have been read, or the runner cannot tell.
   */
  readonly gitKind?: boolean;
  /**
   * Row 032-1021: the run asked for `.git` and for more of it than `gitKind` says, or for a name
   * below it (032-872), and then `.git` need not be among `paths`. `looks` names
   * the first such calls, a function and a path (`readFileSync .git/HEAD`). `heads` holds what the
   * worktree's `HEAD` said where the run took place, at those calls and after the run: one text
   * when it did not move, `none` where there is no repository. `configs` is the same for the hash
   * of `.git/config` when the run read that or found that one of the names beside it is absent
   * (`other`: one is there), `commits` for the ref file of the branch. `unheld` names the first
   * looks at anything else in the folder `.git`: no key holds it, so the run proves nothing.
   * Absent: no such call was seen.
   */
  readonly gitLook?: {
    readonly looks: readonly string[];
    readonly heads: readonly string[];
    readonly configs?: readonly string[];
    readonly commits?: readonly string[];
    readonly unheld?: readonly string[];
  };
  /**
   * Row 032-880: the modules the run loaded from outside the worktree, by
   * their real paths, installed packages left out. No key holds them. The Rust
   * core saves no result of a file that has one behind a link of the project.
   * Absent: none.
   */
  readonly outside?: readonly AbsolutePath[];
  /**
   * Row 032-1337: paths outside the worktree that an import meant, loaded or not, as the import
   * spelled them. The runner looked for each below the project's root first, and those names are
   * among `absent`. Says nothing of what was there. Absent: none, or the runner does not tell.
   */
  readonly sought?: readonly AbsolutePath[];
}

/** Everything one `run` call produced. Only test files passed to `run` appear here. */
/** Spec 026 D10: a completed test file and the core whose machine ran it. */
export interface FileCore {
  readonly testFile: TestFileRef;
  readonly core: CoreEnvironmentInputs;
}

/** Spec 026 D12 (row 026-28): a completed test file and the remote machine that ran it. */
export interface FileRemote {
  readonly testFile: TestFileRef;
  readonly remote: string;
}

export interface RunReport {
  /** 032-1096: local Vitest process startup proof only. Git blob or proven absence. */
  readonly envLoaded?: Readonly<Record<RelativePath, string | null>>;
  readonly end: RunEnd;
  readonly durationMs: number;
  /**
   * Test files that ran to completion; the rest of the tier has no reliable
   * result. A file whose end may come from Squeal's own cancel, stop or
   * deadline is not completed, unless its runner proves it ended before that
   * (001 D12: "files whose module ended before the cancel keep their
   * results"): Vitest's whole modules after a step-down (row 011-137), and
   * the files of a pytest batch whose process died of the SIGTERM itself
   * (row 011-232). One adapter's `crashed` report lists none: nothing in that
   * run is trusted (D12). The composite runner (spec 003 D7) keeps the
   * completed files of its other parts, since the scheduler trusts a file only
   * when it is listed here, whatever `end` says.
   */
  readonly completedFiles: readonly TestFileRef[];
  readonly results: readonly CheckRunResult[];
  readonly fileErrors: readonly FileLevelError[];
  /**
   * Set when `end` is not `completed`, and when some file of a completed run
   * did not complete (a node:test file whose process died, spec 003 D5): it
   * names that file, so the scheduler's `unknown` reason reads well.
   */
  readonly failure: string | null;
  /**
   * Row 026-72 (spec 026, research/not-run-reasons.md): why a run did not
   * start, as one value from the closed set (`NotRunReason`). Absent: the
   * run started, or an older runner host wrote the report.
   */
  readonly notRun?: NotRunReason;
  /**
   * The duration of each completed file, when the runner reports one (Vitest:
   * the module diagnostic of `onTestModuleEnd`). Optional: a runner without it
   * leaves the file's duration to the sum of its test cases.
   */
  readonly fileDurations?: readonly FileDuration[];
  /**
   * Of the completed files, what each was observed to read at run time, when
   * the runner observes (task 001-132). Absent: nothing observed.
   */
  readonly observed?: readonly ObservedInputs[];
  /**
   * Spec 022 D1: of the completed files, the repository modules each one's
   * worker loaded, one list per file, the file itself among them. The core
   * stores each beside the result it stores the file's run under (D3). Its
   * paths that join a key arrive in `observed` too (D2). Absent: none
   * recorded (coverage off, `isolate: false`, another runner).
   */
  readonly loaded?: readonly LoadedList[];
  /**
   * Of the completed files, what each read at run time, in a run with
   * `RunOptions.observeIgnored` (task 001-307). Only for the warm-up's list of
   * ignored paths: never keyed, never a closure. Absent: not asked, or the
   * runner cannot observe.
   */
  readonly reads?: readonly ObservedInputs[];
  /**
   * Per project, the environment files the run was observed to load: what a
   * node:test preload loads by a computed specifier (spec 003 D5; task
   * 003-43), keyed or not. For a test file whose key lacked one, the core
   * stores nothing, reads the environments again and runs the file again
   * under the key that holds it. Absent: nothing observed.
   */
  readonly environmentObserved?: readonly EnvironmentObserved[];
  /**
   * Of the completed files, those whose module skipped itself as a whole: a
   * pytest module-level skip (spec 007 D6, task 007-23). The core records
   * `skip` for every check of the file's previous key and a `pass` for its
   * file-level check, as it expands `fileErrors`; the file's `results` are the
   * runner's fallback, kept only when the core knows no check of the file.
   * Absent: no file skipped itself (Vitest and node:test never set it).
   */
  readonly skippedFiles?: readonly SkippedFile[];
  /**
   * The run failed to start: it rejected with one error before any test file
   * ran, as a `globalSetup` that throws (task 001-382). The core stores
   * nothing under a key, blocks the projects' files through D5's runner
   * failure path and keeps one known failure per project, its `setup` check.
   * Absent: the run started.
   */
  readonly startupFailure?: StartupFailure;
  /**
   * The projects whose run got past global setup, whatever their files then
   * did: a test that times out or a crash still proves the setup ran (review
   * wave-13bp B4). The core passes their setup checks, with the projects of
   * `completedFiles`. Absent: only the completed files' projects started.
   */
  readonly startedProjects?: readonly ProjectName[];
  /**
   * Spec 026 D10 (row 026-14): the core whose machine ran the completed
   * files, when it may not be the one the project is keyed under (a remote
   * lane, or this machine while keyed to a remote). A file run on another
   * machine than its key's is stored under that machine's key only, never
   * at the key it ran for (vision principle 2). Absent: the keyed machine.
   */
  readonly executedCore?: CoreEnvironmentInputs;
  /**
   * Spec 026 D10: per completed file, the core whose machine ran it, when
   * the parts of a split ran on different machines; it takes precedence
   * over `executedCore`. Absent: `executedCore` holds for every file.
   */
  readonly fileCores?: readonly FileCore[];
  /**
   * Spec 026 D12 (row 026-28): the remote machine that ran the completed
   * files (its machine id, else the lane's target), so a failure it
   * produced names it. Absent: this machine, or the parts of a split ran
   * on different machines (`fileRemotes`).
   */
  readonly remote?: string;
  /**
   * Row 026-28: per completed file run remotely, its remote, when the parts
   * of a split did not all run on one remote; it takes precedence over
   * `remote`. A file not listed ran here.
   */
  readonly fileRemotes?: readonly FileRemote[];
  /**
   * Test files that ran to completion and whose results the runner withheld,
   * not listed in `completedFiles`: bytes the run may have executed moved or
   * were rewritten during it (Vitest, tasks 001-146 and 001-159). `failure`
   * names the paths. The core queues them again as a discarded run, counted
   * toward its limit, instead of leaving them `unknown` at a key no revision
   * moves (issue 10, task 011-06). Absent: none withheld.
   */
  readonly withheld?: readonly TestFileRef[];
  /**
   * Of the completed files given texts (`RunOptions.checks`), what the texts
   * selected in each, sorted as `completedFiles`. Absent: no file had texts.
   */
  readonly focused?: readonly FocusedCount[];
  /**
   * Row 026-113 (spec 026 D28.3 as amended 2026-12-07): per completed file
   * that ran on a remote machine and has `createdByRun` runtime files, those
   * the remote tree did not hold as regular files when the run ended. The
   * end-of-run check reads this list for such a file instead of local disk;
   * a file not listed ran here. Absent: none ran remotely with such files.
   */
  readonly remoteRuntimeUnmade?: readonly FileRuntimeUnmade[];
}

/** One remote file's `createdByRun` runtime files left unmade there (`RunReport.remoteRuntimeUnmade`). */
export interface FileRuntimeUnmade {
  readonly testFile: TestFileRef;
  readonly paths: readonly RelativePath[];
}

/** One completed file's loaded modules (`RunReport.loaded`, spec 022 D1), sorted. */
export interface LoadedList {
  readonly testFile: TestFileRef;
  readonly paths: readonly RelativePath[];
}

/** A run that failed to start (`RunReport.startupFailure`). */
export interface StartupFailure {
  /**
   * The projects whose files cannot run: the one whose `globalSetup` file
   * the error names, else every project of the run.
   */
  readonly projects: readonly ProjectName[];
  /** The run's test files, none of which ran: the files of other projects among them run again. */
  readonly testFiles: readonly TestFileRef[];
  /** That `globalSetup` file, `null` when the error names none. */
  readonly setupFile: RelativePath | null;
  /** The error, with its code and bounded cause chain (task 001-361), phase `setup`. */
  readonly error: CheckError;
}

/** A completed file whose module skipped itself (`RunReport.skippedFiles`). */
export interface SkippedFile {
  readonly testFile: TestFileRef;
  /** The skip's reason, as the runner reported it. */
  readonly reason: string;
}

/** One project's observed environment files (`RunReport.environmentObserved`). */
export interface EnvironmentObserved {
  readonly project: ProjectName;
  readonly paths: readonly RelativePath[];
}

/**
 * A test runner behind a stable interface. Vitest in v1, pytest next.
 *
 * Spec 001 D4: "The adapter exposes, through the runner interface that later
 * adapters will implement: invalidate, affected, closure, enumerate, run."
 * `testFiles`, `environment` and `close` are additions: D5 baseline and
 * `run --all` need every test file, D3 needs the runner's environment inputs,
 * D10 needs a clean shutdown.
 */
/**
 * Spec 020 D14.4: one project's `globalSetup` entries. The root project's
 * run with any selection; another project's run when a file of it runs.
 */
export interface GlobalSetupEntry {
  readonly project: ProjectName;
  /** The root project: Vitest runs its global setup with every run. */
  readonly root: boolean;
  /** Relative to the worktree root when inside it, else absolute; never empty. */
  readonly files: readonly string[];
}

export interface RunnerAdapter {
  readonly name: string;
  readonly adapterVersion: string;

  /**
   * The runner's traits (spec 011 C14, row 011-329): how its test files may
   * be scheduled, stated once by its kind (`src/runners/<runner>/traits.ts`)
   * and carried whole by every layer around it. Synchronous: selection
   * holds the scheduler's lock. A runner that states none has `NO_TRAITS`.
   */
  readonly traits: RunnerTraits;

  /** Spec 001 D4: "`invalidate(paths)`". */
  invalidate(paths: readonly InvalidatedPath[]): Promise<InvalidateResult>;

  /**
   * Spec 026 D8.3, "A runner host here that only ran" (row 026-109):
   * `invalidate` for a runner whose host here a remote lane started only
   * for runs here. A live adapter hears `paths`, but the call neither holds
   * it up (spec 021 D20.2: it does not restart the idle time) nor starts
   * one; a failed creation is retried by the next call. Paths an adapter
   * closed when idle missed are reported at the first invalidation after
   * the next call started one (021 D20.3). Absent: the runner closes no
   * host when idle, and `invalidate` stands in for it.
   */
  invalidateIfLive?(paths: readonly InvalidatedPath[]): Promise<InvalidateResult>;

  /**
   * A bounded look at inputs no watched file shows, such as a pytest
   * environment's installed set in an ignored `.venv` (spec 007 D2 as
   * amended, task 007-26). The scheduler calls it at a reconciliation pass
   * that applied and touched nothing, and nothing else at that pass unless a
   * project is reported recreated, which it then re-keys as it does one
   * `invalidate` reports. So it must cost next to nothing when nothing
   * moved. `invalidate` looks at the same inputs, so a refinement stands in
   * for it. Absent: the runner has no such inputs.
   */
  recheck?(): Promise<InvalidateResult>;

  /**
   * Spec 001 D4: "`affected(changedPaths) -> test files`: the `related` walk
   * [...]. Squeal adds what Vitest's walk misses: all test files of a project
   * when a setup file, its closure, `globalSetup`, or the config changed; the
   * owning test file when a `.snap` changed." Split into direct importers
   * and the rest (D5 step 4); a runner that cannot tell them apart returns
   * every file as transitive.
   */
  affected(changedPaths: readonly RelativePath[]): Promise<AffectedTestFiles>;

  /** Spec 001 D4: "`closure(testFile) -> paths`". */
  closure(testFile: TestFileRef): Promise<RunnerClosure>;

  /** Spec 001 D4: "`enumerate(testFile) -> check ids`". */
  enumerate(testFile: TestFileRef): Promise<readonly EnumeratedCheck[]>;

  /** Every test file of every project, from the runner's own include globs. */
  testFiles(): Promise<readonly TestFileRef[]>;

  /**
   * Spec 020 D14.4 (row 020-15b): each project with a `globalSetup`, the
   * root project's included, read from the config alone: no setup runs, and
   * no key reads it. Absent: the runner has no global setup (node:test).
   */
  globalSetups?(): Promise<readonly GlobalSetupEntry[]>;

  /** Runner-side environment hash inputs, one entry per project. */
  environment(): Promise<readonly RunnerEnvironment[]>;

  /**
   * Spec 001 D4: "`run(testFiles) -> results`: `runTestSpecifications`. [...]
   * `process.exitCode` is reset after each run."
   */
  run(testFiles: readonly TestFileRef[], options: RunOptions): Promise<RunReport>;

  /**
   * The scheduler has no tier queued for `lane` any more: what serves only
   * that lane may close (spec 004 D2: the slow tier's Vitest instance closes
   * when the slow pass drains). Never called while a tier of the lane is in
   * flight; a later tier of the lane may follow.
   */
  releaseLane?(lane: string): Promise<void>;

  close(): Promise<void>;
}

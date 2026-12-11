import { createHash } from "node:crypto";
import { sameList } from "../fs/compare.js";
import { runGit, splitNul } from "../fs/git.js";
import type { ObjectFormat } from "../hash/blob.js";
import { type Hasher, seedStatCache } from "../hash/hasher.js";
import { StatCache } from "../hash/stat-cache.js";
import { encodeSegment, keyFromSegments } from "../keys/check-key.js";
import {
  assembleClosure,
  createDeclaredInputs,
  type DeclaredInputs,
  declaredInputMatcher,
  isClosurePath,
  sameInputs,
  type UnmatchedInputs,
  unmatchedInputs,
} from "../keys/closure.js";
import type { DependencyKeys } from "../keys/dependencies.js";
import { coreEnvironmentInputs } from "../keys/environment.js";
import { sawCi } from "../keys/environment-descriptor.js";
import {
  type EnvironmentRecord,
  environmentHash,
  environmentRecord,
} from "../keys/environment-hash.js";
import { GlobListings } from "../keys/glob-listings.js";
import { KEY_FORMATS_READ_AS_ONE } from "../keys/key-format.js";
import { type KeyChange, KeyIndex, type ReadAsOne } from "../keys/key-index.js";
import { ModuleSets } from "../keys/modules.js";
import {
  gitEntryByKind,
  isObservedToolArtifact,
  Listings,
  listedDirectory,
  listingPath,
  ObservedSets,
} from "../keys/observed.js";
import { testFileId } from "../keys/reverse-index.js";
import { runtimeFilesMetaKey, runtimePolicySignature } from "../keys/runtime-applied.js";
import { RuntimeFiles, runtimeIdentity } from "../keys/runtime-files.js";
import { StartupSets } from "../keys/startup.js";
import { commitBatch, diffBatch, type HeadState, statCandidates } from "../revision/reconcile.js";
import { onMachine, sameMachine } from "../runner-host/remote/remote-key.js";
import { putEnvironments, recordWorktreeEnvironments } from "../store/environments.js";
import type {
  AbsolutePath,
  EpochMs,
  ProjectName,
  RelativePath,
  WorktreeId,
} from "../types/common.js";
import type {
  CheckKey,
  Closure,
  CoreEnvironmentInputs,
  EnvironmentHash,
  FileHash,
  TestFileRef,
} from "../types/keys.js";
import type { Policy, RuntimeFileApplication } from "../types/policy.js";
import type { FileChange, Revision } from "../types/revision.js";
import type { RunnerClosure, RunnerEnvironment } from "../types/runner.js";
import type { Store } from "../types/store.js";
import type { CandidateBatch } from "../types/watcher.js";
import { checkIgnored } from "../watcher/git.js";
import { linkedFiles } from "../watcher/linked-files.js";
import type { ListingViews } from "./listing-view.js";
import { Lockfiles } from "./lockfiles.js";
import { persistedNoteTexts } from "./notes.js";
import { RefusedObserved } from "./refused-observed.js";
import { touchedUnchanged } from "./stability.js";

export interface KeyingOptions {
  readonly root: AbsolutePath;
  readonly worktreeId: WorktreeId;
  readonly store: Store;
  readonly hasher: Hasher;
  readonly objectFormat: ObjectFormat;
  readonly policy: Policy;
  readonly squealVersion: string;
  /** Allow-listed variables are read from here. Defaults to `process.env`. */
  readonly env?: NodeJS.ProcessEnv;
  /** Called with every extra file whenever the list grows. */
  readonly onExtraFiles: (paths: readonly RelativePath[]) => void;
  /** Records a status note: a stale hidden lockfile, once per change (task 001-104). */
  readonly note?: (text: string) => void;
  /** The changed paths git ignores, for `FileChange.ignored` (`IgnoredMarks`, row 011-262); absent, none. */
  readonly ignored?: (paths: readonly RelativePath[]) => Promise<ReadonlySet<RelativePath>>;
  /** When an environment record is stamped (row 011-351): the scheduler's clock, or the host's outside one. */
  readonly now: () => EpochMs;
  /**
   * Row 018-79: a test file's assembled list changed (a walk, a stored
   * list, observed paths, declared inputs), or it has its first one.
   * Called inside keying: the callee only takes note.
   */
  readonly onListChanged?: (testFile: TestFileRef) => void;
}

/** Bumped when the provisional encoding changes; never equal to a real environment hash. */
const PROVISIONAL_ENVIRONMENT = "squeal-provisional-environment/1";

/**
 * What a worktree keeps of a runner's closure (spec 021 D21.1): all of it
 * but `imports`, which no key reads. The import graph is written from the
 * part the runner fetched (`recordImportGraph`), never from this copy.
 */
export type KeptClosure = Omit<RunnerClosure, "imports">;

/** `runner` without `imports`; itself when it has none. */
function kept(runner: RunnerClosure): KeptClosure {
  if (runner.imports === undefined) return runner;
  const { imports: _, ...rest } = runner;
  return rest;
}

/** Row 025-50: what one assembly of a closure took (`WorktreeKeys.#assemble`). */
interface AssemblyInputs {
  readonly paths: readonly RelativePath[];
  readonly declared: readonly RelativePath[];
  /** The observed and glob paths. */
  readonly extra: readonly RelativePath[];
  readonly dependencies: string;
  readonly runtime: string;
  readonly verified: boolean;
  readonly pin?: CheckKey;
}

/** Row 025-50: the closure an assembly set in the index, with what it took beyond the runner's paths. */
interface LastAssembly {
  readonly closure: Closure;
  readonly declared: readonly RelativePath[];
  readonly extra: readonly RelativePath[];
}

const NONE: readonly RelativePath[] = [];

/** Row 018-80: what `regrowDeferred` keyed: the key changes, and the files keyed tentatively. */
export interface DeferredRegrow {
  readonly changes: KeyChange[];
  readonly tentative: readonly TestFileRef[];
}

/**
 * The stat cache, closures, environments and keys of one worktree.
 *
 * Spec 001 D2: "Gitignored files that appear in a known closure (generated
 * code) and the installed-dependency lockfile that the environment hash reads
 * are added to the stat cache and watched individually [...]. A test file is
 * never keyed while any of its closure paths is untracked by the stat cache."
 * Every path a closure or environment names is hashed into the stat cache
 * before it is keyed (review B2); the gitignored ones become extra files.
 */
export class WorktreeKeys {
  readonly cache: StatCache;
  readonly index: KeyIndex;
  /** The paths the last `bootstrap` hashed for the first time, without a revision (row 011-91). */
  seededAtStart: readonly RelativePath[] = [];
  readonly isDeclaredInput = (path: RelativePath): boolean => this.#isDeclared(path);
  /** Each test file's closure, without `imports` (D21.1): 53% of an idle daemon's heap otherwise. */
  readonly #runnerClosures = new Map<string, KeptClosure>();
  readonly #environments = new Map<ProjectName, RunnerEnvironment>();
  /** Each project's core as last keyed: its environment's machine under `remote-key` (026 D10). */
  readonly #cores = new Map<ProjectName, CoreEnvironmentInputs>();
  /** The environment hashes `keyForCore` has stored the descriptors of (026 D10). */
  readonly #putCores = new Set<EnvironmentHash>();
  /** The file hash the key index reads: a listing's, else the stat cache's. */
  readonly #indexHash: (path: RelativePath) => FileHash | null | undefined;
  readonly #environmentFiles = new Set<RelativePath>();
  readonly #extra = new Set<RelativePath>();
  readonly #untracked = new Set<RelativePath>();
  /**
   * Gitignored paths bootstrap dropped from the cache: a predecessor hashed
   * them as declared inputs (004-50, 004-81). They
   * count as untracked, so a closure, an environment or a lockfile naming
   * one hashes it again and watches it.
   */
  readonly #dropped = new Set<RelativePath>();
  /**
   * Gitignored paths watched because the store named them: those bootstrap
   * found cached, and dropped paths a closure tracked again. A predecessor's
   * saved closure can name a path the runner's no longer does (its
   * declaration-only scratch, reviews/wave-5.6.md S1), and a removed
   * project's closures name none, so each is dropped once no closure,
   * environment, lockfile or observed read names it (row 011-36).
   */
  readonly #inherited = new Set<RelativePath>();
  /** Inherited paths the next `#release` judges: new ones, and those a replaced or removed closure named. */
  readonly #unjudged = new Set<RelativePath>();
  /**
   * Extra files git sees now, found before a revision's transaction
   * (`ignoredAmong`); they leave at its listing re-key (`#leave`, row 011-270).
   */
  readonly #seenByGit = new Set<RelativePath>();
  /** The environment names the lockfiles: no inherited path is judged before its first read. */
  #environmentsRead = false;
  /** Each project's environment hash as last stored with its parts (018 D1). */
  #recordedEnvironments: string | null = null;
  /**
   * Spec 021 D2: what each project observed before a `setEnvironments` a
   * busy store refused, which had replaced the environments already; the
   * call that tries again compares with it, not with what the refused one set.
   */
  #observedBefore: Map<ProjectName, boolean> | null = null;
  /**
   * Spec 021 D2: paths hashed into the cache whose write a busy store
   * refused; the next `track` hashes them again, writes them and judges
   * whether git ignores them, as the refused one would have.
   */
  readonly #unstored = new Set<RelativePath>();
  readonly #lockfiles: Lockfiles;
  /** How each project's installed dependencies enter its keys (D3, task 001-105). */
  #dependencies = new Map<ProjectName, DependencyKeys>();
  /** Lockfile paths already checked against `.gitignore`. */
  readonly #ignoreChecked = new Set<RelativePath>();
  #declared: DeclaredInputs = createDeclaredInputs([], []);
  /** What runs observed beyond static closures, shared per project (D3, task 001-132). */
  readonly #observed: ObservedSets;
  readonly #modules: ModuleSets;
  /** Row 023-13: the folders each module's globs list, shared per project. */
  readonly #globs: GlobListings;
  /** What runs loaded at start-up beyond the environments, shared per project (016 D4). */
  readonly #startup: StartupSets;
  /** Test files whose observed set another worktree grew, not assembled again yet (016 D4, O9). */
  readonly #grownElsewhere = new Map<string, TestFileRef>();
  /** Entry names of listed directories, from the tracked files, else from disk (row 016-23). */
  readonly #listings: Listings;
  /**
   * Paths `track` first hashed while runs were in flight, each with the
   * number of the last run begun by then: no hash from before a later run
   * holds them (task 001-134). Tiers of two lanes overlap (task 001-140), so
   * the set is cleared only when a run begins with none in flight.
   */
  readonly #firstHashed = new Map<RelativePath, number>();
  #runsBegun = 0;
  #runsInFlight = 0;
  #policy: Policy;
  #isDeclared: (path: RelativePath) => boolean;
  #runtime: RuntimeFiles;
  readonly #saved = new Set<string>();
  /**
   * Spec 026 D28.3 (row 026-101): saved closures of runtime-selected files a
   * dormant lookup keys tentatively, by `testFileId`: `null` while the lookup
   * runs, then the key its hit adopted, the only key the file may hold
   * until a runner's closure or a public `setClosure` replaces it.
   */
  readonly #tentative = new Map<string, CheckKey | null>();
  /**
   * Row 026-106: the runtime files each verified reader was last assembled
   * with missing (`RuntimeFileApplication.missing`), joined, by
   * `testFileId`. `rejudgeTentative` assembles a verified reader again only
   * when they change.
   */
  readonly #missing = new Map<string, string>();
  readonly #staged = new Set<RelativePath>();
  /**
   * Row 025-65: the paths a start's reconciliation found touched, their stat
   * moved since the stat cache recorded it and their bytes as they were
   * (`touchedUnchanged`, task 001-159, the one test a batch uses too). A
   * walk that ran before the stat moved may have read other bytes, so no
   * stored record naming one proves a closure at this start
   * (`namesStartTouched`): the reconciliation deletes the stored ones
   * (`reconcile`), and this set keeps a list this process took from the
   * store before the touch was found from proving one. The baseline clears
   * it once every listed file naming one was walked.
   */
  readonly startTouched = new Set<RelativePath>();
  /**
   * Row 025-65, repair 2: deletes every stored record naming one of the
   * paths, inside the transaction it is called in; the scheduler sets it
   * before its start's reconciliation (`forgetListsNaming`, `scan`). A
   * field, so the key-format alarm's bundle holds no deletion. Row 025-58:
   * returns every path it forgot, the touched ones with the listings they
   * touch (`forgetStartTouched`), which this start holds as touched too.
   */
  forgetTouched: ((paths: readonly RelativePath[]) => readonly RelativePath[]) | undefined =
    undefined;
  /** Row 025-58: the start's snapshot of the listed directories walk views read (`StartListings`). */
  listingViews: ListingViews | undefined = undefined;
  /**
   * Row 025-50: what each test file's closure in the index was last
   * assembled from, beyond the runner's paths (`#runnerClosures`), by
   * `testFileId`. An assembly from the same inputs is skipped.
   */
  readonly #assembled = new Map<string, LastAssembly>();
  /** How many closures were assembled and set in the index (row 025-50); a test reads it. */
  assemblies = 0;
  /** Stored observed paths closure assembly cannot take (row 011-310, issue #166). */
  readonly #refused: RefusedObserved;

  constructor(private readonly options: KeyingOptions) {
    this.#listings = new Listings(() => this.#listedFiles(), options.root);
    this.#policy = options.policy;
    this.#runtime = new RuntimeFiles(
      options.policy.runtimeFiles,
      options.policy.inputs,
      options.root,
    );
    this.#isDeclared = declaredInputMatcher(options.policy.inputs);
    this.cache = StatCache.load(options.store.fileHashes, options.worktreeId);
    this.#lockfiles = new Lockfiles(
      options.root,
      (text) => options.note?.(text),
      (text) => persistedNoteTexts(options.store, options.worktreeId).has(text),
    );
    this.#observed = new ObservedSets(options.store);
    this.#refused = new RefusedObserved(
      (text) => options.note?.(text),
      (text) => persistedNoteTexts(options.store, options.worktreeId).has(text),
    );
    this.#modules = new ModuleSets(options.store);
    this.#globs = new GlobListings(options.store);
    this.#startup = new StartupSets(options.store);
    this.#indexHash = gitEntryByKind(options.root, (path) => {
      const directory = listedDirectory(path);
      if (directory !== null) return this.#listings.hashOf(directory);
      return this.#dropped.has(path) ? undefined : this.cache.hashOf(path);
    });
    this.index = new KeyIndex(this.#indexHash);
  }

  /**
   * Brings the stat cache up to date at daemon start. Cached paths are
   * reconciled, so what changed while no daemon ran becomes a revision.
   * Tracked and untracked files git knows and the cache does not are hashed
   * without a revision: there is nothing earlier to compare them with. So
   * are the files under a symlinked directory git lists, which the change
   * feed walks (task 001-166).
   * Cached paths git ignores entered the cache because a closure or an
   * environment named them, so they are watched again as extra files, until
   * a release finds nothing names them now (`#inherited`, row 011-36). A
   * daemon before 0.1.220 also hashed gitignored files under declared
   * inputs (a slow file's artifact, 004 D5 before task 004-81; scratch from
   * 0.1.60 to 0.1.73): those are dropped before reconciling, so they neither
   * make a revision nor key a test (004-50, reviews/wave-5.5.md B1). A
   * closure that still names one tracks it again.
   */
  async bootstrap(head: () => Promise<HeadState>): Promise<Revision | null> {
    const listed = splitNul(
      await runGit(this.options.root, [
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
      ]),
    );
    const known = new Set(listed);
    const candidates = new Set(this.#runtime.candidates());
    const unlisted = [...this.cache.paths()].filter((path) => !known.has(path));
    const scratch: RelativePath[] = [];
    for (const path of await checkIgnored(this.options.root, unlisted)) {
      if (candidates.has(path)) {
        this.#staged.add(path);
        this.#extra.add(path);
        this.#inherit(path);
      } else if (this.#isDeclared(path)) scratch.push(path);
      else {
        this.#extra.add(path);
        this.#inherit(path);
      }
    }
    this.#drop(scratch);
    let revision: Revision | null = null;
    if (this.cache.size > 0) {
      const paths = await statCandidates(
        [...this.cache.paths()].filter((path) => !this.#staged.has(path)),
        this.options.hasher,
      );
      revision = await this.reconcile({ trigger: "start", paths }, head);
    }
    // Task 001-166: the files the change feed walks under a symlinked directory git lists.
    const linked = await linkedFiles(this.options.root, listed, this.extraFiles());
    this.seededAtStart = [...listed, ...linked].filter(
      (path) => this.cache.hashOf(path) === undefined,
    );
    await this.#seed(this.seededAtStart);
    this.#declared = createDeclaredInputs(this.#policy.inputs, this.#declarable());
    return revision;
  }

  /**
   * Spec 001 D2's reconciliation (`reconcile` in `reconcile.ts`) on this
   * worktree's cache, as its three steps, so the touched paths are read
   * between the diff and its commit (`touchedUnchanged`) and kept
   * (`startTouched`, row 025-65). Row 025-65, repair 2: the commit that
   * stores a touched path's new stat deletes, in its transaction, every
   * stored record naming it (`forgetTouched`): after it no
   * process can trust a record a walk wrote from other bytes, and a throw
   * leaves the old stat, so the next start finds the touch again. Calls must
   * not overlap (the scheduler's lock).
   */
  async reconcile(batch: CandidateBatch, head: () => Promise<HeadState>): Promise<Revision | null> {
    const { worktreeId, store, hasher } = this.options;
    const diff = await diffBatch(batch, this.cache, hasher);
    const touched = touchedUnchanged(diff, this.cache);
    const paths = diff.changes.map((change) => change.path);
    const state = paths.length > 0 ? await head() : null;
    const ignored = paths.length > 0 ? await this.ignoredAmong(paths) : undefined;
    // The deletion first: `commitBatch` changes the cache in memory, so it is the last write.
    let forgotten: readonly RelativePath[] = touched;
    const revision = store.transaction(() => {
      forgotten = this.forgetTouched?.(touched) ?? touched;
      return commitBatch(diff, this.cache, {
        worktreeId,
        head: state,
        revisions: store.revisions,
        fileHashes: store.fileHashes,
        ...(ignored === undefined ? {} : { ignored: (path: RelativePath) => ignored.has(path) }),
      });
    });
    for (const path of forgotten) this.startTouched.add(path);
    return revision;
  }

  /**
   * Sets the environment hash of every project from runner output (D3). The
   * runner files and each project's installed lockfile are hashed first; the
   * lockfile is looked up from the project's root (review N8). Each project
   * gets its hashes at the formats read as one too (011 C3, task 011-38).
   */
  async setEnvironments(read: readonly RunnerEnvironment[]): Promise<KeyChange[]> {
    const { squealVersion, env } = this.options;
    const policy = this.#policy;
    const environments = this.#withStartup(read);
    const observedBefore =
      this.#observedBefore ??
      new Map([...this.#environments.keys()].map((p) => [p, this.observes(p)]));
    this.#observedBefore = observedBefore;
    this.#environments.clear();
    this.#environmentFiles.clear();
    for (const environment of environments) {
      this.#environments.set(environment.project, environment);
      for (const path of environment.files) this.#environmentFiles.add(path);
    }
    this.#dependencies = await this.#lockfiles.set(environments);
    const lockPaths = this.#lockfiles.paths();
    await this.track([...this.#environmentFiles, ...lockPaths]);
    await this.#watchIgnored(lockPaths);
    // Row 011-36: what the last read named may be named by nothing now.
    this.#environmentsRead = true;
    this.#rejudge(this.#inherited);

    const hashOf = (path: RelativePath) => this.cache.hashOf(path);
    const hashes = new Map<ProjectName, EnvironmentHash>();
    const described: EnvironmentRecord[] = [];
    const readAsOne = new Map<ProjectName, ReadAsOne[]>();
    const formats = Object.keys(KEY_FORMATS_READ_AS_ONE).map(Number);
    const ci = sawCi(env ?? process.env);
    this.#cores.clear();
    for (const environment of environments) {
      const dependencies = this.#dependencies.get(environment.project);
      const own = coreEnvironmentInputs({
        squealVersion,
        installedDependencies: dependencies?.environment ?? "none",
        allowlist: policy.env.allowlist,
        ...(env === undefined ? {} : { env }),
      });
      // Spec 026 D10.2: under `remote-key`, keyed under the remote's machine.
      const core = environment.core === undefined ? own : onMachine(own, environment.core);
      this.#cores.set(environment.project, core);
      // Spec 018 D1: the parts of the hash, from the same inputs in the same call.
      const record = environmentRecord(core, environment, hashOf, ci);
      hashes.set(environment.project, record.hash);
      described.push(record);
      readAsOne.set(
        environment.project,
        formats.map((format) => ({
          environment: environmentHash(core, environment, hashOf, format),
        })),
      );
    }
    this.#recordEnvironments(described);
    // Task 001-105: each test file's packages are keyed against the new install.
    const installed = this.index.setInstalled(
      hashes,
      (ref) => {
        const runner = this.#runnerClosures.get(testFileId(ref));
        // Review wave-11b N1: no closure yet keys by the whole fingerprint, never by no packages.
        if (runner === undefined) return this.#dependencies.get(ref.project)?.of(undefined) ?? "";
        return this.#dependencySegment(runner);
      },
      readAsOne,
    );
    const changes = [
      ...installed,
      ...this.#reobserve(observedBefore),
      ...[...this.#runnerClosures.values()]
        .filter((r) => this.runtimeSelected(r.testFile))
        .flatMap((r) => this.#again(r)),
    ];
    this.#observedBefore = null;
    return changes;
  }

  /**
   * The whole installed-dependency fingerprint `project`'s keys were last
   * read from (`DependencyKeys.installed`); `undefined` before its
   * environment is read. Row 025-49 repair (review 0.1.785 B1): a walk's view
   * holds it, since installed packages can move a key's dependency segment
   * while the environment hash stands.
   */
  installedOf(project: ProjectName): string | undefined {
    return this.#dependencies.get(project)?.installed;
  }

  /** The core `project` is keyed under now (026 D10); `undefined` before its environment is read. */
  coreOf(project: ProjectName): CoreEnvironmentInputs | undefined {
    return this.#cores.get(project);
  }

  /**
   * Spec 026 D10 (row 026-14): `ref`'s key had it run on `core`'s machine,
   * from the closure it is keyed with now; its current key when that is the
   * machine it is keyed under. The other inputs of the project's keyed core
   * stay. Stores the environment's descriptor (018 D1) without making it the
   * worktree's. `null` while `ref` has no key, or `core` keys no environment.
   */
  keyForCore(ref: TestFileRef, core: CoreEnvironmentInputs): CheckKey | null {
    const keyed = this.#cores.get(ref.project);
    const environment = this.#environments.get(ref.project);
    const closure = this.index.closure(ref);
    const runner = this.#runnerClosures.get(testFileId(ref));
    if (keyed === undefined || environment === undefined) return null;
    if (closure === undefined || runner === undefined || this.index.key(ref) === null) return null;
    if (sameMachine(keyed, core)) return this.index.key(ref);
    const record = environmentRecord(
      onMachine(keyed, core),
      environment,
      (path) => this.cache.hashOf(path),
      sawCi(this.options.env ?? process.env),
    );
    if (!this.#putCores.has(record.hash)) {
      putEnvironments(this.options.store, [record], this.options.now());
      this.#putCores.add(record.hash);
    }
    const segments: string[] = [];
    for (const path of closure.paths) {
      const hash = this.#indexHash(path);
      if (hash === undefined) return null;
      segments.push(encodeSegment(path, hash));
    }
    const runtime = this.#runtimeSegment(ref, this.#rawObserved(ref));
    return keyFromSegments(record.hash, ref, segments, this.#dependencySegment(runner), runtime);
  }

  /** 018 D1: stores each project's hash with its parts when one moved since the last record. */
  #recordEnvironments(described: readonly EnvironmentRecord[]): void {
    const hashes = described.map((d) => d.hash).join("\n");
    if (hashes === this.#recordedEnvironments) return;
    const { store, worktreeId } = this.options;
    recordWorktreeEnvironments(store, worktreeId, described, this.options.now());
    this.#recordedEnvironments = hashes;
  }

  /**
   * 016 D4: each environment with its project's stored start-up paths among
   * its files, as `setClosure` adds the observed paths to a closure. Another
   * worktree's are read here, at each read of the environments.
   */
  #withStartup(environments: readonly RunnerEnvironment[]): RunnerEnvironment[] {
    this.#startup.refresh(environments.map((e) => e.project));
    return environments.map((environment) => {
      const startup = this.#startup.of(environment.project);
      if (startup.length === 0) return environment;
      return { ...environment, files: [...new Set([...environment.files, ...startup])] };
    });
  }

  /** 016 D4, O8: the closures of each project whose gate `observes` moved, assembled again. */
  #reobserve(before: ReadonlyMap<ProjectName, boolean>): KeyChange[] {
    const moved = new Set(
      [...this.#environments.keys()].filter((p) => (before.get(p) ?? false) !== this.observes(p)),
    );
    if (moved.size === 0) return [];
    return [...this.#runnerClosures.values()]
      .filter((runner) => moved.has(runner.testFile.project))
      .flatMap((runner) => this.#again(runner));
  }

  /** A test file's installed-dependency segment of its key (D3, task 001-105). */
  #dependencySegment(runner: KeptClosure): string {
    return this.#dependencies.get(runner.testFile.project)?.of(runner.packages) ?? "";
  }

  /**
   * Moves the environment hash of every project whose environment inputs are
   * among `changes`, without the runner, so their keys move in the same
   * transaction as the revision (review B2). The provisional hash never
   * equals a real one, so its keys find no stored result; `setEnvironments`
   * replaces it once the runner answers.
   */
  provisionalEnvironments(changes: readonly FileChange[]): KeyChange[] {
    const inputs = new Map<ProjectName, [RelativePath, FileHash | null][]>();
    for (const change of changes) {
      for (const project of this.#projectsReading(change.path)) {
        inputs.set(project, [...(inputs.get(project) ?? []), [change.path, change.newHash]]);
      }
    }
    return [...inputs].flatMap(([project, changed]) => this.#provisional(project, changed));
  }

  /** A provisional environment hash for `project` from its current one and what changed. */
  #provisional(project: ProjectName, changed: unknown): KeyChange[] {
    const previous = this.index.environment(project);
    if (previous === undefined) return [];
    const encoded = JSON.stringify([PROVISIONAL_ENVIRONMENT, previous, changed]);
    return this.index.setEnvironment(project, createHash("sha256").update(encoded).digest("hex"));
  }

  /**
   * Applies a reloaded policy (spec 001 D11, review S3). New `inputs`:
   * declared inputs are selected again and every closure re-assembled with
   * them. A new `env.allowlist`: every environment hash moves to a
   * provisional one in this call, so no key keeps a result of the old
   * environment; `environment: true` asks the caller to read the
   * environments again, which sets the real hash with the new allowlist.
   */
  setPolicy(policy: Policy): { changes: KeyChange[]; environment: boolean } {
    const previous = this.#policy;
    this.#policy = policy;
    this.#runtime = new RuntimeFiles(policy.runtimeFiles, policy.inputs, this.options.root);
    const changes: KeyChange[] = [];
    if (
      !sameInputs(previous.inputs, policy.inputs) ||
      JSON.stringify(previous.runtimeFiles) !== JSON.stringify(policy.runtimeFiles)
    ) {
      this.#isDeclared = declaredInputMatcher(policy.inputs);
      this.#declared = createDeclaredInputs(policy.inputs, this.#declarable());
      changes.push(...[...this.#runnerClosures.values()].flatMap((runner) => this.#again(runner)));
    }
    // Task 001-132: observed paths join or leave every closure, and the
    // runner's adapter version moves with the recorder.
    const observe = previous.observe.runtimeInputs !== policy.observe.runtimeInputs;
    if (observe) {
      changes.push(...[...this.#runnerClosures.values()].flatMap((runner) => this.#again(runner)));
    }
    const allowlist = !sameList(previous.env.allowlist, policy.env.allowlist);
    if (allowlist || observe) {
      const moved = [
        ["env.allowlist", policy.env.allowlist],
        ["observe", observe],
      ];
      for (const project of this.#environments.keys()) {
        changes.push(...this.#provisional(project, moved));
      }
    }
    return { changes, environment: allowlist || observe };
  }

  /**
   * True when a change to `path` can change an environment hash: a runner
   * file (config, setup files and their closures), an installed lockfile, or
   * a file under its patches directory.
   */
  isEnvironmentInput(path: RelativePath): boolean {
    return this.#projectsReading(path).length > 0;
  }

  /**
   * What a reconciliation pass that found no change reconciles too, because
   * it is in an ignored directory no watch batch reports: installed lockfiles
   * that are not the ones the environment was last hashed with. A first
   * install created one, or another package manager's replaced it; the old
   * and new paths, so the move becomes a revision (review N3).
   */
  async lockfileCandidates(): Promise<RelativePath[]> {
    return this.#lockfiles.moved();
  }

  /**
   * Sets a test file's closure: the runner's paths plus this worktree's
   * declared inputs, and while policy `observe.runtimeInputs` holds, the
   * paths its runs were observed to read (D3, task 001-132). Keeps it
   * without `imports` (D21.1); the caller's `runner` keeps them.
   */
  setClosure(runner: RunnerClosure, saved = false): KeyChange[] {
    // Row 026-101: a caller's closure ends a tentative key; only a re-key of the same closure keeps it.
    this.#tentative.delete(testFileId(runner.testFile));
    return this.#assemble(runner, saved);
  }

  /** `runner` assembled and keyed again as it was set: saved or not, tentative or not. */
  #again(runner: KeptClosure): KeyChange[] {
    return this.#assemble(runner, this.#saved.has(testFileId(runner.testFile)));
  }

  /**
   * Spec 026 D28.3 (row 026-101): keys the stored closure `runner` of a
   * runtime-selected file for a dormant lookup, its runtime files applied
   * by the protection a verified walk uses, the stored paths standing in
   * for the runner's. Any conflict leaves it unkeyed. `settleTentative`
   * keeps the key only where the lookup found a stored result.
   */
  keyTentatively(runner: RunnerClosure): KeyChange[] {
    this.#tentative.set(testFileId(runner.testFile), null);
    return this.#assemble(runner, true);
  }

  /**
   * Spec 026 D28.3 (row 026-101): ends the dormant lookup's tentative keys.
   * Each keyed one `hit` accepts is pinned to its key: a later re-key keeps
   * that key or leaves the file unkeyed. Every other one is put back to its
   * plain saved closure, unkeyed. Returns those put back.
   */
  settleTentative(hit: (ref: TestFileRef) => boolean): TestFileRef[] {
    const back: TestFileRef[] = [];
    for (const [id, pin] of this.#tentative) {
      const runner = this.#runnerClosures.get(id);
      if (pin !== null || runner === undefined) continue;
      const key = this.index.key(runner.testFile);
      if (key !== null && hit(runner.testFile)) {
        this.#tentative.set(id, key);
        this.#again(runner);
      } else {
        this.#tentative.delete(id);
        this.#again(runner);
        back.push(runner.testFile);
      }
    }
    return back;
  }

  /**
   * Review 0.1.742 B1 (row 026-101): a pinned tentative key holds only while
   * each runtime file classifies as at the hit. A runtime file is excluded
   * from every closure, so no index re-key reaches its reader: each pinned
   * file with a selected runtime file at, under or above a changed path is
   * assembled again, and its pin gives the same key or none. A bytes-only
   * edit keeps the key; a deletion or a directory there leaves the file
   * unkeyed, and the file back in place takes the pinned key again.
   *
   * Row 026-106: a verified reader's key names its missing runtime files,
   * so one whose runtime file went missing or came back is assembled
   * again; a bytes-only edit assembles nothing.
   */
  rejudgeTentative(paths: readonly RelativePath[]): KeyChange[] {
    return this.#runtimeReaders(paths).flatMap(([id, runner]) => {
      const pin = this.#tentative.get(id);
      const verified = !this.#saved.has(id);
      if (!verified && (pin === undefined || pin === null)) return [];
      if (verified && missingOf(this.runtimeApplication(runner.testFile)) === this.#missing.get(id))
        return [];
      return this.#again(runner);
    });
  }

  /**
   * Row 026-106: the test files with a selected runtime file at, under or
   * above one of `paths`. A runtime file is in no closure, so the reverse
   * index names none of its readers; an edit of one reaches them here
   * (`Ledger.recentOf`), so the edit that woke a dormant remote runs a
   * reader its missing file keyed apart, as an edit reaches any miss.
   */
  runtimeReaders(paths: Iterable<RelativePath>): TestFileRef[] {
    return this.#runtimeReaders([...paths]).map(([, runner]) => runner.testFile);
  }

  #runtimeReaders(paths: readonly RelativePath[]): [string, KeptClosure][] {
    const touches = (a: string, b: string) =>
      a === b || a.startsWith(`${b}/`) || b.startsWith(`${a}/`);
    const candidates = this.#runtime.candidates();
    if (!paths.some((path) => candidates.some((runtime) => touches(path, runtime)))) return [];
    return [...this.#runnerClosures].filter(([, runner]) => {
      const selected = this.#runtime.selected(runner.testFile);
      return paths.some((path) => selected.some((runtime) => touches(path, runtime)));
    });
  }

  #assemble(runner: RunnerClosure, saved: boolean): KeyChange[] {
    // Row 011-484 (review 0.1.722 B1): a saved combined closure restored from `test_files`
    // can still hold tool-cache and virtualenv artifacts from a release before this row.
    const base = saved
      ? { ...runner, paths: runner.paths.filter((path) => !isObservedToolArtifact(path)) }
      : runner;
    const id = testFileId(base.testFile);
    const previous = this.#runnerClosures.get(id);
    this.#runnerClosures.set(id, kept(base));
    if (saved) this.#saved.add(id);
    else {
      this.#saved.delete(id);
      this.#tentative.delete(id);
    }
    const inputs = this.#assemblyInputs(base, saved);
    // Row 025-50: the same inputs as the closure the index holds assemble the same closure.
    if (previous !== undefined && this.#unchanged(base.testFile, previous, inputs))
      return this.#keepAssembly(base.testFile);
    // Row 011-36: a path the replaced closure named may be named by nothing now.
    this.#rejudge(this.index.closure(base.testFile)?.paths ?? []);
    this.assemblies += 1;
    const before = this.index.closure(base.testFile)?.paths;
    const { declared, extra } = inputs;
    const assembled = assembleClosure(base, declared, extra);
    const update = this.index.setClosure(
      assembled,
      inputs.dependencies,
      inputs.runtime,
      inputs.verified,
      inputs.pin,
    );
    this.#assembled.set(id, { closure: assembled, declared, extra });
    for (const path of update.untracked) this.#untracked.add(path);
    // Row 018-79: an import re-keys a file over this worktree's list, again when it changes;
    // told once the index holds the new list, which the re-key reads.
    if (before === undefined || !sameList(before, assembled.paths)) {
      this.options.onListChanged?.(base.testFile);
    }
    return update.changes;
  }

  /**
   * What an assembly of `base` takes beyond the runner's paths, read now:
   * the declared inputs, the observed and glob paths, and the segments and
   * flags `KeyIndex.setClosure` keys with. Notes its glob folders and its
   * missing runtime files on the way.
   */
  #assemblyInputs(base: RunnerClosure, saved: boolean): AssemblyInputs {
    const id = testFileId(base.testFile);
    const observes = this.observes(base.testFile.project);
    const raw = this.#rawObserved(base.testFile);
    const observed = observes ? this.effectiveObserved(base.testFile, raw) : [];
    // Row 023-13: its modules' glob folders, observed or not; a stored list gains them too.
    const { project } = base.testFile;
    this.#globs.see(project, base.globs ?? [], (d) => this.#listings.below(d));
    const globbed = this.#globs.of(project, base.paths);
    // Row 026-101: a tentative key needs every runtime file applied; one conflict leaves it unkeyed.
    const pin = this.#tentative.get(id);
    const application = this.runtimeApplication(base.testFile);
    const tentative = pin !== undefined && application.conflicts.length === 0;
    if (saved) this.#missing.delete(id);
    else this.#missing.set(id, missingOf(application));
    const declared = this.#declared.for(base.testFile.path);
    const extra = observed.length + globbed.length === 0 ? NONE : [...observed, ...globbed];
    return {
      paths: base.paths,
      declared,
      extra,
      dependencies: this.#dependencySegment(base),
      runtime: this.#runtimeSegment(base.testFile, raw, application),
      verified: !saved || !this.runtimeSelected(base.testFile) || tentative,
      ...(pin === undefined || pin === null ? {} : { pin }),
    };
  }

  /**
   * Row 025-50 (spec 025 D14): whether `inputs` are those the index's
   * closure of `ref` was assembled from: the runner's paths, the declared
   * inputs, the observed and glob paths, and what `KeyIndex.setClosure`
   * holds. A runtime-selected file is always assembled again: its runtime
   * files are read from disk at each assembly.
   */
  #unchanged(ref: TestFileRef, previous: KeptClosure, inputs: AssemblyInputs): boolean {
    if (this.runtimeSelected(ref)) return false;
    const last = this.#assembled.get(testFileId(ref));
    const held = this.index.inputsOf(ref);
    return (
      last !== undefined &&
      held !== undefined &&
      held.closure === last.closure &&
      held.dependencies === inputs.dependencies &&
      held.runtime === inputs.runtime &&
      held.verified === inputs.verified &&
      held.pin === inputs.pin &&
      sameList(previous.paths, inputs.paths) &&
      sameList(last.declared, inputs.declared) &&
      sameList(last.extra, inputs.extra)
    );
  }

  /**
   * The closure of `ref` kept as the index holds it, each path's hash read
   * again as a `setClosure` would: a path the stat cache tracked or moved
   * since re-keys it, and one it still lacks stays untracked.
   */
  #keepAssembly(ref: TestFileRef): KeyChange[] {
    const update = this.index.reread(ref);
    for (const path of update?.untracked ?? []) this.#untracked.add(path);
    return update?.changes ?? [];
  }

  /** What runs observed `ref` read, while its project observes; else none. */
  #rawObserved(ref: TestFileRef): readonly RelativePath[] {
    return this.observes(ref.project) ? this.#observed.of(ref) : [];
  }

  /** `ref`'s runtime segment of its key, with the observed paths `raw` refused (row 011-310). */
  #runtimeSegment(
    ref: TestFileRef,
    raw: readonly RelativePath[],
    application = this.runtimeApplication(ref),
  ): string {
    return this.#refused.keyed(ref, raw, identityOf(application));
  }

  /** The runner's closure of `testFile` as this worktree keeps it (D21.1); undefined before one. */
  keptClosure(testFile: TestFileRef): KeptClosure | undefined {
    return this.#runnerClosures.get(testFileId(testFile));
  }

  /**
   * Adds what a run of `testFile` observed beyond its closure (`additions`,
   * tracked by the caller) to this worktree's view of the shared set, then
   * keys the file with them (D5 as amended, task 001-132); the record's
   * transaction stores them (`writeSeen`, row 016-29). Without the runner's
   * closure the file is not keyed yet, and the set waits for its first
   * `setClosure`.
   */
  addObserved(testFile: TestFileRef, additions: readonly RelativePath[]): KeyChange[] {
    this.#observed.see(testFile, additions);
    const runner = this.#runnerClosures.get(testFileId(testFile));
    return runner === undefined ? [] : this.#again(runner);
  }

  /** Reads what other worktrees observed for `projects` since the last read. */
  refreshObserved(projects: Iterable<ProjectName>): void {
    const listed = [...projects];
    for (const ref of [...this.#observed.refresh(listed), ...this.#modules.refresh(listed)])
      this.#grownElsewhere.set(testFileId(ref), ref);
  }

  /**
   * 016 D4 (O9, task 003-26): reads what other worktrees observed for the
   * projects whose observed paths are module loads, and assembles again the
   * closure of every file whose set grew since, so a key this worktree holds
   * a result under takes the paths. Each refinement asks, the runner-only
   * one the daemon's timer queues too.
   */
  regrowObserved(): KeyChange[] {
    const loads = [...this.#environments.values()].filter(
      (e) => e.observedLoads === true || this.#runtime.candidates().length > 0,
    );
    this.refreshObserved(loads.map((e) => e.project));
    for (const runner of this.#runnerClosures.values()) {
      if (this.runtimeSelected(runner.testFile))
        this.#grownElsewhere.set(testFileId(runner.testFile), runner.testFile);
    }
    const changes = [...this.#grownElsewhere.values()].flatMap((ref) => {
      const runner = this.#runnerClosures.get(testFileId(ref));
      return runner === undefined ? [] : this.#again(runner);
    });
    this.#grownElsewhere.clear();
    return changes;
  }

  /**
   * Row 018-80: the regrow of an import while the runner keying is deferred
   * (spec 026 D1.2, D14.2), with no runner call. Each file whose observed
   * set grew since the last read (`refreshObserved`) is assembled again
   * from the list it is keyed by, as a start keys it (`dormantLookup`): a
   * runtime-selected file on a stored list tentatively, kept only on a hit
   * (`settleTentative`). A runtime-selected file of `projects` the start
   * left unkeyed on a miss is keyed tentatively again: the import may hold
   * its result now. Leaves `regrowObserved` the files it did not reach.
   * Returns the key changes and the files keyed tentatively, which the
   * caller ends with `settleTentative` whether or not a key moved: a pin
   * left `null` is an unfinished lookup that `rejudgeTentative` skips
   * (review 0.1.755 B1).
   */
  regrowDeferred(projects: readonly ProjectName[]): DeferredRegrow {
    const listed = new Set(projects);
    const retried = [...this.#runnerClosures.values()].filter((runner) => {
      const id = testFileId(runner.testFile);
      return (
        listed.has(runner.testFile.project) &&
        this.#saved.has(id) &&
        !this.#tentative.has(id) &&
        this.runtimeSelected(runner.testFile) &&
        this.index.key(runner.testFile) === null
      );
    });
    for (const runner of retried)
      this.#grownElsewhere.set(testFileId(runner.testFile), runner.testFile);
    const tentative: TestFileRef[] = [];
    const changes = [...this.#grownElsewhere.values()].flatMap((ref) => {
      const id = testFileId(ref);
      const runner = this.#runnerClosures.get(id);
      if (runner === undefined) return [];
      if (!this.#saved.has(id) || !this.runtimeSelected(ref)) return this.#again(runner);
      tentative.push(ref);
      return this.keyTentatively(runner);
    });
    this.#grownElsewhere.clear();
    return { changes, tentative };
  }

  /**
   * 016 D4 (007 review wave 2.5, R1): reads the start-up paths other
   * worktrees stored for the projects whose observed paths are module loads,
   * and keys the environments last read with them when a set grew, so no
   * runner needs to recreate its project for them.
   */
  async regrowStartup(): Promise<KeyChange[]> {
    const loads = [...this.#environments.values()].filter((e) => e.observedLoads === true);
    if (this.#startup.refresh(loads.map((e) => e.project)).length === 0) return [];
    return this.setEnvironments([...this.#environments.values()]);
  }

  /** The observed set of `testFile`, whether or not policy keys with it. */
  observedOf(testFile: TestFileRef): readonly RelativePath[] {
    return this.#observed.of(testFile);
  }

  /** The paths that put `testFile` in `direct` (016 D4, row 007-56). */
  directOf(testFile: TestFileRef): readonly RelativePath[] {
    return this.#observed.directOf(testFile);
  }

  /** The module loads of `testFile` in this worktree's view (`markModules`); `squeal code` merges them (row 020-39). */
  modulesOf(testFile: TestFileRef): readonly RelativePath[] {
    return this.#modules.of(testFile);
  }

  /**
   * 016 D4 (row 007-56): paths a process `testFile` started imported join
   * this worktree's marks; the record's transaction stores them (`writeSeen`).
   */
  markDirect(testFile: TestFileRef, paths: readonly RelativePath[]): void {
    this.#observed.mark(testFile, paths);
  }

  markModules(testFile: TestFileRef, paths: readonly RelativePath[]): void {
    this.#modules.mark(testFile, paths);
  }

  runtimeSelected(ref: TestFileRef): boolean {
    return this.#runtime.selected(ref).length > 0;
  }

  runtimeUnresolved(): TestFileRef[] {
    return [...this.#runnerClosures.values()]
      .filter((r) => this.#saved.has(testFileId(r.testFile)) && this.runtimeSelected(r.testFile))
      .map((r) => r.testFile);
  }

  /** Failed discovery cannot authorize an exclusion from historical evidence. */
  unverifyRuntime(projects: readonly (ProjectName | null)[]): KeyChange[] {
    return [...this.#runnerClosures.values()]
      .filter(
        (runner) =>
          this.runtimeSelected(runner.testFile) &&
          (projects.includes(null) || projects.includes(runner.testFile.project)),
      )
      .flatMap((runner) => this.setClosure(runner, true));
  }

  /**
   * `ref`'s runtime files classified. A tentative key (row 026-101) is
   * classified as a verified walk would be, over its stored paths, and
   * still reads `verified: false`: no runner confirmed its closure. A
   * runtime file that is not a regular file conflicts whatever the key
   * state (rows 018-82, 026-106), and its reader has no key.
   */
  runtimeApplication(ref: TestFileRef): RuntimeFileApplication {
    const id = testFileId(ref);
    const runner = this.#runnerClosures.get(id);
    const tentative = this.#tentative.has(id);
    const application = this.#runtime.classify(
      ref,
      (path) => {
        if (runner?.paths.includes(path)) return "runner import, snapshot or unresolved candidate";
        if (this.environmentFiles(ref.project).includes(path))
          return "project environment or startup module";
        if (this.#lockfiles.projectsReading(path).includes(ref.project))
          return "installed dependency";
        if (
          this.#modules.of(ref).includes(path) ||
          this.directOf(ref).includes(path) ||
          (this.#environments.get(ref.project)?.observedLoads === true &&
            this.observedOf(ref).includes(path))
        )
          return "observed module load";
        return undefined;
      },
      runner !== undefined &&
        (!this.#saved.has(id) || tentative) &&
        this.#environments.has(ref.project),
      tentative,
    );
    return tentative ? { ...application, verified: false } : application;
  }

  /**
   * The observed paths among `raw` that key `ref`: those closure assembly
   * takes (`isClosurePath`; row 011-310, issue #166), less virtualenv and
   * tool-cache artifacts a release before row 011-484 stored
   * (`isObservedToolArtifact`) and the runtime files applied to it. Closures, their record-time growth and the release of
   * inherited paths all read the shared set through it.
   */
  effectiveObserved(ref: TestFileRef, raw: readonly RelativePath[]): RelativePath[] {
    const kept = raw.filter((path) => isClosurePath(path) && !isObservedToolArtifact(path));
    return this.#runtime.effective(kept, this.runtimeApplication(ref));
  }

  runtimeIdentity(ref: TestFileRef): string {
    return identityOf(this.runtimeApplication(ref));
  }

  /**
   * What a run of `ref` compares at its end (`TierFile.runtimePolicy`):
   * its runtime identity, and its `createdByRun` runtime files with those
   * not made yet (row 026-111, `RuntimeFiles.runPolicy`). No key reads it.
   * Row 026-113: `unmadeOverride`, the remote tree's check of a file that
   * ran there, stands for this disk's. Absent: this disk's.
   */
  runtimePolicy(ref: TestFileRef, unmadeOverride?: readonly RelativePath[]): string {
    return this.#runtime.runPolicy(ref, this.runtimeApplication(ref), unmadeOverride);
  }

  /**
   * Row 026-113 (spec 026 D28.3): `ref`'s selected `createdByRun` runtime
   * files, which a remote run checks on the remote tree at its end.
   */
  createdByRun(ref: TestFileRef): RelativePath[] {
    return this.#runtime.createdByRun(ref);
  }

  /** Called in the ledger transaction that publishes the matching worktree keys. */
  writeRuntimeApplications(refs: readonly TestFileRef[]): void {
    const key = runtimeFilesMetaKey(this.options.worktreeId);
    if (this.#policy.runtimeFiles.length === 0 && this.options.store.meta.get(key) === null) return;
    const snapshot = {
      signature: runtimePolicySignature(this.#policy),
      readers: refs
        .filter((ref) => this.runtimeSelected(ref))
        .map((testFile) => ({
          testFile,
          key: this.index.key(testFile),
          ...this.runtimeApplication(testFile),
        })),
      notes: this.#runtime.unmatched(refs),
    };
    const text = JSON.stringify(snapshot);
    if (text !== this.options.store.meta.get(key)) this.options.store.meta.set(key, text);
  }

  /** Finish startup classification against original cached hashes before any lookup. */
  async reconcileRuntime(head: () => Promise<HeadState>): Promise<Revision | null> {
    this.#release();
    const retained = [...this.#staged].filter((path) => this.#extra.has(path));
    if (retained.length === 0) {
      this.#staged.clear();
      return null;
    }
    // Row 011-498 (spec 021 D2): a refused reconciliation leaves them staged for the call again.
    const revision = await this.reconcile(
      { trigger: "start", paths: await statCandidates(retained, this.options.hasher) },
      head,
    );
    this.#staged.clear();
    this.index.rekey(retained);
    return revision;
  }

  /**
   * 016 D4: a run's start-up paths (`RunReport.environmentObserved`) join
   * this worktree's view, so the environments read next hold them; the
   * record's transaction stores them (`writeSeen`).
   */
  seeStartup(project: ProjectName, paths: readonly RelativePath[]): void {
    this.#startup.see(project, paths);
  }

  /**
   * Stores what `addObserved`, `markDirect` and `seeStartup` added and the
   * store lacks; inside the record's transaction (row 016-29).
   */
  writeSeen(): void {
    this.#startup.write();
    this.#observed.write();
    this.#modules.write();
    this.#globs.write();
  }

  /** The listing paths a recursive listing of `directory` reads (`Listings.below`, task 001-134). */
  listingsBelow(directory: RelativePath): RelativePath[] {
    return this.#listings.below(directory);
  }

  /**
   * True when what `project`'s runs observed keys its files: while policy
   * `observe.runtimeInputs` holds, and always for a project whose observed
   * paths are module loads (`RunnerEnvironment.observedLoads`, 016 D4, O8).
   */
  observes(project: ProjectName): boolean {
    return (
      this.#policy.observe.runtimeInputs || this.#environments.get(project)?.observedLoads === true
    );
  }

  /**
   * Re-keys the test files that listed a directory an add or delete among
   * `changes` changed the entries of (D3 as amended, task 001-132), or one
   * the watcher sees no file in whose names on disk changed (row 016-24).
   * Ignored files are no entries: what the watcher does not see keys by the
   * names `Listings` reads at each revision. An extra file git sees now
   * leaves first, and counts as an add while present (`#leave`, row 011-270).
   */
  rekeyListings(changes: readonly FileChange[]): KeyChange[] {
    const left = this.#leave();
    const own = changes.filter((c) => !this.#extra.has(c.path) && !left.has(c.path));
    const moved = [
      ...this.#listings.apply(own),
      ...this.#listings.join([...left].filter((path) => this.cache.hashOf(path))),
    ];
    const declared = [...left].some(this.isDeclaredInput) ? this.#selectDeclared() : [];
    return [...(moved.length === 0 ? [] : this.index.rekey(moved)), ...declared];
  }

  /**
   * Row 011-270: the extra files `ignoredAmong` found git sees leave the
   * set, as a restart's `git ls-files` would leave them out of it. Nothing
   * inherits them, so no release drops them from the cache.
   */
  #leave(): Set<RelativePath> {
    const left = new Set([...this.#seenByGit].filter((path) => this.#extra.has(path)));
    this.#seenByGit.clear();
    if (left.size === 0) return left;
    for (const path of left) {
      this.#extra.delete(path);
      this.#inherited.delete(path);
      this.#unjudged.delete(path);
    }
    this.options.onExtraFiles(this.extraFiles());
    return left;
  }

  /**
   * A run of `testFile` listed `directories` (`ObservedInputs.directories`)
   * and ended: the names one the watcher sees no file in holds now are the
   * run's own (`Listings.ran`, row 016-24), when `testFile` alone lists it
   * here. Another reader of it still re-keys at the next revision.
   */
  listedByRun(testFile: TestFileRef, directories: readonly RelativePath[]): void {
    const id = testFileId(testFile);
    this.#listings.ran(
      directories.filter((directory) => {
        const readers = this.index.reverse.referencing([listingPath(directory)]);
        return readers.length > 0 && readers.every((ref) => testFileId(ref) === id);
      }),
    );
  }

  /** The existing files policy `inputs` selects for the test file at `path` (spec 004 D6). */
  declaredFor(path: RelativePath): readonly RelativePath[] {
    return this.#declared.for(path);
  }

  /** Entries of policy `inputs` that select no test file among `testFiles` or no known file (review wave 4.5, S5). */
  unmatchedInputs(testFiles: Iterable<RelativePath>): UnmatchedInputs {
    return unmatchedInputs(this.#policy.inputs, testFiles, this.#knownFiles());
  }

  removeTestFile(ref: TestFileRef): void {
    this.#tentative.delete(testFileId(ref));
    this.#missing.delete(testFileId(ref));
    // Row 011-36: what its closure or its runs named may be named by nothing now.
    this.#assembled.delete(testFileId(ref));
    if (this.#runnerClosures.delete(testFileId(ref))) this.#rejudge(this.#inherited);
    this.index.removeTestFile(ref);
  }

  /**
   * Re-selects declared inputs when one was added or deleted, and re-assembles
   * every closure with them. Returns the key changes, or `null` when no
   * declared input was added or deleted.
   */
  updateDeclaredInputs(changes: readonly FileChange[]): KeyChange[] | null {
    const structural = changes.some(
      (c) => (c.oldHash === null || c.newHash === null) && this.isDeclaredInput(c.path),
    );
    return structural ? this.#selectDeclared() : null;
  }

  /** Selects declared inputs again and re-assembles every closure with them. */
  #selectDeclared(): KeyChange[] {
    this.#declared = createDeclaredInputs(this.#policy.inputs, this.#declarable());
    return [...this.#runnerClosures.values()].flatMap((runner) => this.#again(runner));
  }

  /**
   * Hashes the closure paths the stat cache did not track, then re-keys with
   * them.
   */
  async trackUntracked(): Promise<KeyChange[]> {
    const runtime = new Set(this.#runtime.candidates());
    const paths = [...this.#untracked].filter(
      (path) =>
        !runtime.has(path) ||
        this.index.reverse.referencing([path]).length > 0 ||
        this.#environmentFiles.has(path) ||
        this.#lockfiles.paths().includes(path),
    );
    this.#untracked.clear();
    for (const path of paths) if (this.#dropped.has(path)) this.#inherit(path);
    try {
      if (paths.length > 0) await this.track(paths);
    } catch (error) {
      // Spec 021 D2: a busy store's refusal leaves them untracked for the call that tries again.
      for (const path of paths) this.#untracked.add(path);
      throw error;
    }
    this.#release();
    return paths.length === 0 ? [] : this.index.rekey(paths);
  }

  /** `path` is watched because the store named it: the next release judges it (`#inherited`). */
  #inherit(path: RelativePath): void {
    this.#inherited.add(path);
    this.#unjudged.add(path);
  }

  /** The next release judges again the inherited paths among `paths`. */
  #rejudge(paths: Iterable<RelativePath>): void {
    if (this.#inherited.size === 0) return;
    for (const path of paths) if (this.#inherited.has(path)) this.#unjudged.add(path);
  }

  /**
   * Drops the unjudged inherited paths nothing names now: the closures that
   * named them were saved ones, since replaced by the runner's or removed
   * (`#inherited`). A kept one is judged again only when what named it
   * changes, so a release costs nothing while nothing did.
   */
  #release(): void {
    if (this.#unjudged.size === 0 || !this.#environmentsRead) return;
    const named = new Set([...this.#environmentFiles, ...this.#lockfiles.paths()]);
    for (const runner of this.#runnerClosures.values()) {
      for (const path of this.effectiveObserved(
        runner.testFile,
        this.#observed.of(runner.testFile),
      ))
        named.add(path);
    }
    const unnamed = [...this.#unjudged].filter(
      (path) =>
        !named.has(path) &&
        this.index.reverse.referencing([path]).length === 0 &&
        !(this.#runtime.candidates().includes(path) && this.runtimeUnresolved().length > 0),
    );
    // Spec 021 D2: the write first, so a busy store's refusal leaves them for the next release.
    if (unnamed.length > 0) this.#drop(unnamed);
    this.#unjudged.clear();
    if (unnamed.length === 0) return;
    for (const path of unnamed) {
      this.#inherited.delete(path);
      this.#extra.delete(path);
    }
    this.options.onExtraFiles(this.extraFiles());
  }

  /**
   * The files declared inputs are selected from: those git sees. A
   * gitignored file a closure or an environment named keys only the tests
   * that name it (004-50); none is a declared input, so no build output
   * Squeal does not produce keys a test (004 D5 as amended 2026-10-18).
   */
  #declarable(): RelativePath[] {
    return [...this.cache.paths()].filter((path) => !this.#extra.has(path));
  }

  /** Drops `paths` from the cache and the store; they count as untracked until tracked again. */
  #drop(paths: readonly RelativePath[]): void {
    if (paths.length === 0) return;
    const { store, worktreeId } = this.options;
    const updates = paths.map((path) => ({ kind: "delete", path }) as const);
    store.transaction(() => this.cache.flush(store.fileHashes, worktreeId, updates));
    for (const path of paths) this.#dropped.add(path);
  }

  /** Hashes the untracked ones among `paths`; the gitignored ones become extra files. */
  async track(paths: readonly RelativePath[]): Promise<void> {
    const untracked = [...new Set(paths)].filter(
      (path) =>
        this.cache.hashOf(path) === undefined ||
        this.#dropped.has(path) ||
        this.#unstored.has(path),
    );
    if (untracked.length === 0) return;
    try {
      await this.#seed(untracked);
    } catch (error) {
      for (const path of untracked) this.#unstored.add(path);
      throw error;
    }
    for (const path of untracked) {
      this.#dropped.delete(path);
      this.#unstored.delete(path);
    }
    const ignored = await checkIgnored(this.options.root, untracked);
    const before = this.#extra.size;
    for (const path of ignored) {
      this.#extra.add(path);
      this.#inherit(path);
    }
    if (this.#extra.size > before) this.options.onExtraFiles(this.extraFiles());
  }

  /** A tier starts: paths hashed from here on hold no value from before its run. Returns the run's number. */
  beginRun(): number {
    if (this.#runsInFlight === 0) this.#firstHashed.clear();
    this.#runsInFlight += 1;
    this.#runsBegun += 1;
    return this.#runsBegun;
  }

  /** A tier `beginRun` started was recorded or put back. */
  endRun(): void {
    this.#runsInFlight = Math.max(0, this.#runsInFlight - 1);
  }

  /**
   * True when `track` first hashed `path` after run `run` began: the stat
   * cache held neither its hash nor its absence when the run started, so what
   * the run read cannot be compared with anything (D5 as amended, task 001-134).
   */
  firstHashedDuringRun(path: RelativePath, run: number): boolean {
    return (this.#firstHashed.get(path) ?? 0) >= run;
  }

  /** Gitignored paths watched anyway (D2), sorted. */
  extraFiles(): RelativePath[] {
    return [...this.#extra].sort();
  }

  /**
   * The changed paths among `paths` git ignores, through `KeyingOptions.ignored`
   * (row 011-262). Both revision writers ask it before their transaction,
   * so it also finds the extra files git sees now (row 011-270): those among
   * `paths`, and each one when a `.gitignore` is among them. They leave at
   * the revision's listing re-key (`rekeyListings`).
   */
  async ignoredAmong(paths: readonly RelativePath[]): Promise<ReadonlySet<RelativePath>> {
    const ignored = (await this.options.ignored?.(paths)) ?? new Set<RelativePath>();
    const rules = paths.some((path) => path === ".gitignore" || path.endsWith("/.gitignore"));
    const asked = (rules ? [...this.#extra] : paths.filter((path) => this.#extra.has(path))).filter(
      (path) => !ignored.has(path),
    );
    if (asked.length > 0) await this.#findSeen(asked);
    return ignored;
  }

  /**
   * Adds the paths among `asked` git does not ignore to `#seenByGit`, by
   * the rule `track` and `bootstrap` classify with: `checkIgnored` counts a
   * path git refuses as ignored. A mark's empty answer is no proof, as git
   * may have failed (`IgnoredMarks`). When git fails here too, none is
   * found, and the revision goes on, as its marks do (row 011-262).
   */
  async #findSeen(asked: readonly RelativePath[]): Promise<void> {
    let ignored: Set<RelativePath>;
    try {
      ignored = await checkIgnored(this.options.root, asked);
    } catch {
      return;
    }
    for (const path of asked) if (!ignored.has(path)) this.#seenByGit.add(path);
  }

  /** The files `project`'s environment hash was last read with (D3); none before the first read. */
  environmentFiles(project: ProjectName): readonly RelativePath[] {
    return this.#environments.get(project)?.files ?? [];
  }

  /** The runner `project`'s environment hash names (spec 016 D3); none before the first read. */
  runnerOf(project: ProjectName): string | undefined {
    return this.#environments.get(project)?.runnerName;
  }

  /** What the stability check compares for a test file: its closure, its project's environment files, its lockfile. */
  stabilityPaths(ref: TestFileRef): RelativePath[] {
    const paths = new Set(this.index.closure(ref)?.paths ?? []);
    for (const path of this.#environments.get(ref.project)?.files ?? []) paths.add(path);
    const lockfile = this.#lockfiles.of(ref.project);
    if (lockfile !== null) paths.add(lockfile);
    return [...paths];
  }

  /** Projects whose environment hash reads `path`. */
  #projectsReading(path: RelativePath): ProjectName[] {
    const projects = new Set(this.#lockfiles.projectsReading(path));
    for (const [project, environment] of this.#environments) {
      if (environment.files.includes(path)) projects.add(project);
    }
    return [...projects];
  }

  /** Lockfiles tracked by a reconciliation, not by `track`, are watched too when gitignored (D2). */
  async #watchIgnored(paths: readonly RelativePath[]): Promise<void> {
    const unchecked = paths.filter(
      (path) => !this.#extra.has(path) && !this.#ignoreChecked.has(path),
    );
    if (unchecked.length === 0) return;
    for (const path of unchecked) this.#ignoreChecked.add(path);
    const ignored = await checkIgnored(this.options.root, unchecked);
    const before = this.#extra.size;
    for (const path of ignored) this.#extra.add(path);
    if (this.#extra.size > before) this.options.onExtraFiles(this.extraFiles());
  }

  async #seed(paths: readonly RelativePath[]): Promise<void> {
    if (paths.length === 0) return;
    const { root, objectFormat, hasher, store, worktreeId } = this.options;
    await seedStatCache(this.cache, root, paths, { objectFormat, hasher });
    for (const path of paths) {
      if (!this.#firstHashed.has(path)) this.#firstHashed.set(path, this.#runsBegun);
    }
    store.transaction(() => this.cache.flush(store.fileHashes, worktreeId));
  }

  /** The files a listing names: present, and seen by git (not extra). */
  *#listedFiles(): Iterable<RelativePath> {
    for (const path of this.cache.paths()) {
      if (!this.#extra.has(path) && this.cache.hashOf(path)) yield path;
    }
  }

  #knownFiles(): RelativePath[] {
    return [...this.cache.paths(), ...this.#extra];
  }
}

/** An application's missing runtime files as one comparable value (row 026-106). */
function missingOf(application: RuntimeFileApplication): string {
  return (application.missing ?? []).join("\0");
}

/** The runtime segment an application keys (`runtimeIdentity`, row 026-106). */
function identityOf(application: RuntimeFileApplication): string {
  return runtimeIdentity(application.paths, application.missing);
}

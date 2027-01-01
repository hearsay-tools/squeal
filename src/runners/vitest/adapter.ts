import type { TestSpecification, Vitest } from "vitest/node";
import { withLoaded } from "../../core/ci/loaded-inputs.js";
import { POLICY_FILE } from "../../core/daemon/policy.js";
import { dropOwnCompileCache } from "../../core/env/compile-cache.js";
import { compare } from "../../core/fs/compare.js";
import { lstatOrNull } from "../../core/fs/git-layout.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import { findInstalledLockfile } from "../../core/keys/environment.js";
import { createInputMatcher } from "../../core/keys/glob.js";
import type { HostBefore, HostLoads, LeftOutFiles } from "../../core/runner-host/protocol.js";
import { optimizerOffNote } from "../../core/state/optimizer-note.js";
import type { AbsolutePath, EpochMs, RelativePath } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import type {
  AffectedTestFiles,
  EnumeratedCheck,
  FileImports,
  GlobalSetupEntry,
  InvalidatedPath,
  InvalidateResult,
  RunnerAdapter,
  RunnerClosure,
  RunnerEnvironment,
  RunOptions,
  RunReport,
} from "../../core/types/runner.js";
import { focusedTexts } from "../focus.js";
import { readsOfEvery } from "../observe/inputs.js";
import { withOutside } from "../observe/outside.js";
import { withRecorderSignatures } from "../observe/signature.js";
import { affectedTestFiles } from "./affected.js";
import { AskedImports } from "./asked-imports.js";
import {
  closeBroken,
  closeCrashed,
  instanceTempDirs,
  retireCrashed,
  runnerFailure,
} from "./broken.js";
import type { ConfigChildren } from "./config-children.js";
import { Look } from "./config-looks.js";
import { productsOf, SOON_MS, type Span, waits } from "./config-products.js";
import {
  blobsOf,
  type ConfigReads,
  type ConfigRecorder,
  movedByItself,
  movedSince,
  NO_READS,
} from "./config-reads.js";
import { ConfigStamps } from "./config-stamps.js";
import {
  type CoverageBatch,
  childrenWanted,
  coverageWanted,
  coveredFiles,
  dropPayloads,
  InstanceCoverage,
  inspectorFiles,
  inspectorNote,
  KEPT_NOTE,
  loadedLists,
  providerFailed,
  recordProviderFailure,
  type VitestCoverage,
} from "./coverage.js";
import { closeEmptied } from "./empty-closed.js";
import { everyEnvFile, GivenVariables } from "./env-files.js";
import { type Loaded, observeSetup, observingSetup } from "./env-loaded.js";
import { environmentGraph, projectEnvironment } from "./environment.js";
import { exclusion } from "./exclude.js";
import { Gate, type Hold } from "./gate.js";
import { moduleGlobs } from "./glob-listing.js";
import { fileImports, type ImportsOf, importClosure, missingCandidates } from "./graph.js";
import { loadVitest, type VitestNode } from "./load.js";
import { mayHaveReadTouched, mayHaveRun, withoutFiles, withoutTouched } from "./moved.js";
import { namePattern } from "./name-pattern.js";
import { VitestObserver } from "./observe.js";
import { noteOnce, withoutOptimizer } from "./optimizer.js";
import { OutsideImports } from "./outside-imports.js";
import { ownRoot } from "./own-root.js";
import { closurePackages, environmentPackages } from "./packages.js";
import {
  configFiles,
  findProject,
  globalSetupFiles,
  isTsconfig,
  projectInputs,
  recreateTriggers,
  resolveExtensions,
  snapshotPath,
} from "./project.js";
import { invalidatePublic } from "./public-files.js";
import { createSquealReporter, RunCollector } from "./reporter.js";
import { resolutionInputs } from "./resolution-inputs.js";
import { compareRefs, enumeratedChecks } from "./results.js";
import { abandon, buildReport, execute, unattributedErrors, writeRunLog } from "./run.js";
import { RuntimeImports } from "./runtime-imports.js";
import { SetupReads } from "./setup-reads.js";
import { leftWorktree, walkSettings } from "./shared-walk.js";
import { environments, invalidateStale, SourceStamps } from "./sources.js";
import { invalidateStructural } from "./stale.js";
import { closeRejected, startupFailure, withStartup } from "./startup.js";
import { hearTeardowns } from "./teardown.js";
import { Together } from "./together.js";
import { type Sorted, sortTouched, Touches } from "./touched.js";
import { TurnImports } from "./turn-imports.js";
import { relistFor } from "./unlisted.js";
import { VITEST_ADAPTER_VERSION } from "./version.js";
import { virtualReads, withLooked } from "./virtual-reads.js";

/**
 * Vitest adapter over one warm `vitest/node` instance per worktree.
 *
 * Runs queue behind runs, the runner part behind the runner part, and the
 * two overlap (task 001-150, D5 as amended: `Gate`). What replaces or
 * closes the instance (a start, a recreate, a broken, crashed or hung instance
 * dropped, `close`) waits for both and holds both.
 */
/**
 * What the adapter tells of each instance it starts and asks before each run
 * (task 011-37 section 5, row 011-40): the width a run takes. Width changes
 * nothing a check stores (`maxWorkers` left the environment hash at format
 * 10, task 001-378), so it is answered outside this class, whose code a
 * stored result's meaning rests on (`VitestWidths`, `index.ts`).
 */
export interface VitestHints {
  /** `vitest` started: its configs' widths are each run's ceilings. */
  started(vitest: Vitest): void;
  /** Sizes `vitest`'s next run for `workers`, a tier's grant; absent, the instance's own width. */
  size(vitest: Vitest, workers: number | undefined, testFiles: readonly TestFileRef[]): void;
}

/** Row 032-1360: so long a start waits for the processes of the configuration. */
const CHILDREN_MS = 2_000;

const madeItselfNote = (file: string) =>
  `The Vitest configuration reads ${file} and then writes it anew each time it is loaded. Squeal no longer counts this file as an input of the configuration: an edit of it alone runs no tests.`;

const changesAfterNote = (file: string) =>
  `${file}, which the Vitest configuration reads, changes each time just after the configuration was loaded. Squeal no longer counts this file as an input of the configuration. An edit of it still loads the configuration again.`;

const NO_HINTS: VitestHints = { started: () => {}, size: () => {} };

/**
 * The adapter but its traits, which change nothing a check stores: the sized
 * adapter (`index.ts`) states them (spec 011 C14, row 011-329).
 */
export class VitestAdapter implements Omit<RunnerAdapter, "traits"> {
  /** Once, in a dedicated runner host before loading any project code. */
  static readonly host = observeSetup;
  readonly name = "vitest";
  readonly adapterVersion = VITEST_ADAPTER_VERSION;

  #vitest: Vitest | null = null;
  /** Where the current instance copies transformed modules (`instanceTempDirs`). */
  #tempDirs: AbsolutePath[] = [];
  /** The imports the current instance resolved, and where each led (row 032-718). */
  #asked: AskedImports;
  /** What the current instance read of each project file (task 001-146). */
  #sources: SourceStamps;
  /** Spec 015 D11: each walked file's last `FileImports`, shared by the closures that name it. */
  readonly #imports = new Map<AbsolutePath, FileImports>();
  /** The current instance's config files, stamped before the next one reads them (task 001-157). */
  #configFiles = new Set<AbsolutePath>();
  /** What was on disk of them before the current instance read them. */
  #loaded: Loaded = new Map();
  #config: ConfigStamps | null = null;
  /** Row 032-1360: what the configuration of the current instance read as it was loaded. */
  #reads: ConfigReads = NO_READS;
  /** And what the global setup of each project read. */
  readonly #setups = new SetupReads();
  /** Only an embedded adapter shares its caller's process (notably Vitest 4). */
  readonly #given: GivenVariables | undefined;
  /** Sticky: an imported package may still hold the first instance's environment. */
  restartHost = false;
  /** Row 032-1360: the files that the configuration read, each with the blob id that it did. */
  readAs: Readonly<Record<RelativePath, string | null>> | undefined;
  /** Of these, no inputs, as their change came with the load. The next one is an edit. */
  settled: readonly RelativePath[] | undefined;
  /** What the load of the configuration moved itself, for the process that replaces this one. */
  loads: HostLoads | undefined;
  /**
   * Task 001-157: inputs the current instance read once (its config, its
   * global setup) and may have read other bytes of than those on disk. The
   * next call replaces it; a run under one is not stored.
   */
  #unsure: AbsolutePath[] = [];
  /**
   * Task 001-159: files touched with their bytes ending as they were, since
   * the current instance began to start, whoever wrote them (task 001-168).
   * Task 013-02: one the instance could have read replaces it at the next
   * call and withholds a run's files that may have read it; any other is
   * forgotten once the calls in flight when it was heard have returned.
   */
  readonly #touches = new Touches();
  /** Told of each instance, and asked to size each run (`VitestHints`, row 011-40). */
  readonly #hints: VitestHints;
  /** Installed lockfiles the current instance started with. */
  #lockfiles = new Set<AbsolutePath>();
  /** The next start imports `vitest/node` again: the installed dependencies changed. */
  #reload = false;
  #node: VitestNode;
  #collector: RunCollector | null = null;
  /** What the last listing left out (task 005-26, row 032-583). */
  #leftOut: LeftOutFiles = { excluded: 0, typecheck: 0 };
  /** Bumped per instance, so hooks from an abandoned instance never reach a later run. */
  #generation = 0;
  readonly #gate = new Gate();
  /** Row 032-994: the closures that wait in the runner part are walked in one turn of it. */
  readonly #closures = new Together<TestFileRef, RunnerClosure>();
  /** A run is between its first load and its last check: what the runner part invalidates is logged for it. */
  #running = false;
  #closed = false;
  readonly #note: (text: string) => void;
  readonly #optimizer: (projects: readonly string[]) => void;
  readonly #observer: VitestObserver;
  readonly #runtimeImports: RuntimeImports;
  readonly #outside: OutsideImports;
  readonly #childEnv: Readonly<Record<string, string>>;
  readonly #exclude: () => readonly string[];
  readonly #excludeFiles: () => readonly string[];
  /** Policy `vitest.excludeProjects` and `vitest.exclude` as the current instance started with them (tasks 001-349, 004-81). */
  #excluded = excludedStamp([], []);
  /** Policy `vitest.exclude` as the current instance started with it (task 004-81). */
  #excludedFile: (path: RelativePath) => boolean = () => false;
  /** Spec 015 D8: coverage in the runs Squeal makes anyway; absent, never. */
  readonly #coverage: VitestCoverage | undefined;
  /** Spec 020 D3.5: `false`, Vitest writes no results cache; absent, the config's own. */
  readonly #cache: false | undefined;
  /** Spec 020 row 020-43: told each run's file as it starts (`RunCollector.started`); absent, none. */
  readonly #started: ((testFile: TestFileRef) => () => void) | undefined;
  /** Spec 020 row 020-50: told each file Vitest timed out terminating the worker of; absent, none. */
  readonly #teardown: ((files: readonly RelativePath[]) => void) | undefined;
  /** Whether the current instance started with coverage on, as policy had it then. */
  #coverageOn = false;
  /** The current instance's coverage; `null` with coverage off. */
  #instanceCoverage: InstanceCoverage | null = null;
  /** Every instance's reports directory, removed at `close`: a payload outlives its instance. */
  readonly #coverageDirs: InstanceCoverage[] = [];
  /** The projects of the last `environment` answer that held coverage: their keys hold it. */
  #keyedCoverage: string[] = [];
  /** Spec 022 D2: per project, the files its last `environment` answer named; no list adds them. */
  #environmentFiles = new Map<string, ReadonlySet<RelativePath>>();

  /**
   * `vitest` is the project's own `vitest/node` (`loadVitest`). Only types
   * come from Squeal's Vitest, so loading this module loads no Vitest.
   * `note` records a fact the adapter worked around as a status note (D7).
   * `observe` is policy `observe.runtimeInputs`, read before each call
   * (task 001-132); absent, nothing is observed. `childEnv` goes into every
   * worker's env beside the recorder's and, like it, stays out of the
   * environment hash (D12, task 001-142). `hints` sizes each run (D11, task
   * 001-378; `VitestWidths`); absent, a run takes its configs' own width.
   * `optimizer` hears, at each start, the projects whose config turns the
   * dependency optimizer on, none included (task 001-181). `exclude` is policy
   * `vitest.excludeProjects`, read at each start (task 001-349);
   * `excludeFiles` is policy `vitest.exclude`, read at each start too (spec
   * 004 D7, task 004-81). `coverage` collects coverage in each run while it
   * is enabled (spec 015 D8, row 015-11). `cache` false writes no results
   * cache into the project (spec 020 D3.5, row 020-03). `started` hears each
   * file of a run as it starts, and through what it returns as it ends (spec
   * 020 row 020-43). `teardown` hears the files of each worker Vitest timed
   * out terminating, during a run or the instance's close (row 020-50).
   */
  constructor(
    readonly paths: WorktreePaths,
    vitest: VitestNode,
    note: (text: string) => void = () => {},
    observe: () => boolean = () => false,
    childEnv: Readonly<Record<string, string>> = {},
    hints: VitestHints = NO_HINTS,
    optimizer: (projects: readonly string[]) => void = () => {},
    exclude: () => readonly string[] = () => [],
    excludeFiles: () => readonly string[] = () => [],
    coverage?: VitestCoverage,
    cache?: false,
    started?: (testFile: TestFileRef) => () => void,
    teardown?: (files: readonly RelativePath[]) => void,
    private readonly host?: ReturnType<typeof observeSetup>,
    /** What the process that this one replaces said of its start (row 032-1360). */
    private readonly before?: HostBefore,
  ) {
    this.#given = host ? undefined : new GivenVariables();
    this.loads = before?.loads;
    this.#teardown = teardown;
    this.#coverage = coverage;
    this.#cache = cache;
    this.#started = started;
    this.#exclude = exclude;
    this.#excludeFiles = excludeFiles;
    this.#node = vitest;
    this.#optimizer = optimizer;
    this.#sources = new SourceStamps(paths);
    this.#asked = new AskedImports(paths);
    this.#childEnv = childEnv;
    this.#hints = hints;
    this.#note = note;
    this.#observer = new VitestObserver(paths, observe);
    this.#outside = new OutsideImports(paths);
    this.#runtimeImports = new RuntimeImports(paths, this.#outside, () => this.#sources);
  }

  /** Spec 001 D4: `createVitest('test', { config, watch: false, ... })`, then `standalone()`. */
  async #start(): Promise<Vitest> {
    if (this.#reload) {
      // A worktree that had no `node_modules` ran its parent's Vitest (lessons, defect 12).
      this.#node = await loadVitest(this.paths.root);
      this.#reload = false;
    }
    const current = VitestAdapter.#runOf(new WeakRef(this), ++this.#generation);
    // Spec 025 D7.2: workers spread this process's env at their spawn, and Vitest's `env` option
    // cannot remove a variable, so Squeal's own compile cache leaves the env here.
    dropOwnCompileCache();
    const env = { ...this.#childEnv, ...this.#observer.start().env };
    // Touches heard from here on are after this start read the disk; a failed start keeps all.
    const start = this.host?.();
    this.#setups.clear(start?.readers, this.paths.root);
    const heard = this.#touches.mark();
    const sources = new SourceStamps(this.paths, Date.now, () => this.#observer.active);
    // A just-created nested envDir file can still be within the clock tick
    // on every fast retry. Pre-stamp the uncertain files on the next start.
    const retry = this.#unsure.filter((file) => lstatOrNull(file)?.isFile());
    const config = await ConfigStamps.take(this.paths, [...this.#configFiles, ...retry]);
    const excluded = [...this.#exclude()];
    const excludedFiles = [...this.#excludeFiles()];
    const { project, unknown } = await exclusion(this.#node, this.paths, excluded);
    const coverageOn = coverageWanted(this.#coverage);
    const coverage = this.#startCoverage(coverageOn);
    const { at, overrides } = ownRoot(this.paths);
    const options: Parameters<VitestNode["createVitest"]>[1] = {
      ...at,
      watch: false,
      reporters: [createSquealReporter(current)],
      update: "none",
      includeTaskLocation: true,
      // Task 001-157: a transform `fsModuleCache` serves skips the plugin
      // container, so nothing stamps the bytes it holds (D4). A CLI option,
      // so it reaches every project.
      fsModuleCache: false,
      // Row 013-07: a config's own coverage would clean and rewrite the project's
      // reports and print to the daemon's output. A CLI option wins over the config.
      // Row 015-11: with the policy on, Squeal's own provider instead (spec 015 D8).
      coverage: coverage === null ? { enabled: false } : coverage.options(),
      ...(this.#cache === false ? { cache: false as const } : {}),
      ...(Object.keys(env).length === 0 ? {} : { env }),
      ...(project === undefined ? {} : { project }),
    };
    const create = () => this.#node.createVitest("test", options, overrides);
    this.#given?.takeBack();
    const vitest = await (this.#given ? this.#given.during(create) : create());
    // Review wave-13 B2: every project server's, not only the root's, before any load.
    sources.attach(vitest);
    const asked = new AskedImports(this.paths);
    asked.attach(vitest);
    this.#asked = asked;
    this.#hearTeardowns(vitest);
    this.#sources = sources;
    try {
      // Row 013-08: a client environment loads the provider only from an allowed file.
      coverage?.allow(vitest);
      // Task 001-176: no bundle of the optimizer is ever loaded, whatever a config says (D4).
      const optimized = withoutOptimizer(vitest);
      this.#optimizer(optimized);
      if (optimized.length > 0) noteOnce(this.paths.root, optimizerOffNote(optimized), this.#note);
      await vitest.standalone();
      this.#observer.configure(vitest);
      this.#tempDirs = instanceTempDirs(vitest);
      this.#hints.started(vitest);
      this.#lockfiles = await this.#installedLockfiles(vitest);
      this.#configFiles = configFiles(vitest);
      this.#config = config;
      await this.#sawConfig(vitest, config, start);
      this.#touches.since(heard);
      this.#excluded = excludedStamp(excluded, excludedFiles);
      this.#excludedFile = createInputMatcher(excludedFiles);
      this.#coverageOn = coverageOn;
      this.#instanceCoverage = coverage;
      if (coverage !== null) this.#noteUnisolated(vitest);
      for (const problem of await unknown) {
        noteOnce(this.paths.root, `${POLICY_FILE}: ${problem}`, this.#note);
      }
    } catch (error) {
      await vitest.close();
      throw error;
    }
    return vitest;
  }

  /** Row 032-1360: what the configuration of `vitest` read, and whether that is there still. */
  async #sawConfig(
    vitest: Vitest,
    config: ConfigStamps,
    start: ReturnType<ReturnType<typeof observeSetup>> | undefined,
  ): Promise<void> {
    const recorder = start?.readers.config;
    // The first process does not wait: most configurations write nothing.
    const span = recorder && this.before && (await this.#endOf(recorder));
    const reads =
      recorder?.stop(
        new Set([...this.#configFiles, ...everyEnvFile(vitest, this.paths.root)]),
        new Set([vitest, ...vitest.projects].flatMap((p) => p.vite.config.configFile ?? [])),
      ) ?? NO_READS;
    const own = recorder && this.#productsOf(reads, recorder.children, span);
    this.#reads = own?.reads ?? reads;
    this.#unsure = await this.#unsureOf(config, vitest);
    const blobs = blobsOf(this.#reads);
    // A product is no input. Only its change that this load made may start nothing.
    const made = (own?.made ?? []).flatMap((file) => {
      const blob = new Look(file, "bytes", "", false).blob;
      return blob === undefined ? [] : [[file, blob] as const];
    });
    const named = [...blobs, ...made].flatMap(([file, blob]) => {
      const name = this.paths.toRelative(file);
      return name === null ? [] : [[name, blob] as const];
    });
    this.readAs = named.length === 0 ? undefined : Object.fromEntries(named);
    const settled = (own?.settled ?? []).flatMap((file) => this.paths.toRelative(file) ?? []);
    this.settled = settled.length === 0 ? undefined : settled;
    this.#loaded = new Map();
    if (
      start &&
      this.#observer.active &&
      !vitest.projects.some((p) => p.isBrowserEnabled() || !p.config.isolate)
    ) {
      const env = everyEnvFile(vitest, this.paths.root);
      this.#loaded = await config.loaded(this.paths.root, env, start);
      for (const [file, blob] of blobs) this.#loaded.set(file, blob);
    }
  }

  /** When a load in place of another one ends: with its processes, and some wait for what comes after them. */
  async #endOf(recorder: ConfigRecorder): Promise<Span> {
    await recorder.children.ended(CHILDREN_MS);
    const [from, end, waited] = [recorder.since, Date.now(), waits(this.loads, recorder.since)];
    if (waited) await new Promise((resolve) => setTimeout(resolve, 2 * SOON_MS));
    return { from, end, waited };
  }

  /** What the configuration makes anew in each load after it has read it. */
  #productsOf(reads: ConfigReads, children: ConfigChildren, span: Span | undefined) {
    const counted = this.before?.moved ? movedByItself(reads) : reads;
    const own = productsOf(counted, this.#configFiles, this.loads, children, span);
    this.loads = own.loads;
    for (const file of own.made) {
      const name = this.paths.toRelative(file) ?? file;
      const note = own.settled.includes(file) ? changesAfterNote : madeItselfNote;
      noteOnce(this.paths.root, note(name), this.#note);
    }
    return own;
  }

  /**
   * Row 020-50 (#207): the worktree's files of each teardown timeout line of
   * `vitest`, to `teardown`, until its close. The hook holds no reference to
   * the adapter (row 019-19), only the listener, the paths and the note.
   */
  #hearTeardowns(vitest: Vitest): void {
    const teardown = this.#teardown;
    if (teardown === undefined) return;
    const paths = this.paths;
    const relative = (files: readonly string[]) =>
      files.flatMap((file) => paths.toRelative(file) ?? []);
    hearTeardowns(vitest, (files) => teardown(relative(files)), this.#note);
  }

  /**
   * What the reporter of the instance `generation` gives each hook: the
   * collector of the run in progress while that instance is the current
   * one, else `null`, so hooks from an abandoned instance never reach a
   * later run. Row 019-19: Rolldown's native handles keep every closed
   * instance's config, the reporter among it (`tasks/019-12/notes.md`), so
   * it reaches the adapter only weakly, through a static method whose
   * closure shares no context that holds `this`.
   */
  static #runOf(adapter: WeakRef<VitestAdapter>, generation: number): () => RunCollector | null {
    return () => {
      const live = adapter.deref();
      return live !== undefined && live.#generation === generation ? live.#collector : null;
    };
  }

  /** Spec 015 D8: the coverage of an instance starting with the policy `on`; `null` with it off. */
  #startCoverage(on: boolean): InstanceCoverage | null {
    if (!on || this.#coverage === undefined) return null;
    const coverage = InstanceCoverage.start(this.#coverage);
    this.#coverageDirs.push(coverage);
    return coverage;
  }

  /** Spec 015 D8: a project run with `isolate: false` gets no coverage, and one note. */
  #noteUnisolated(vitest: Vitest): void {
    const shared = vitest.projects.filter((p) => p.config.isolate === false).map((p) => p.name);
    if (shared.length === 0) return;
    const names = shared.map((name) => (name === "" ? "the root project" : `"${name}"`));
    noteOnce(
      this.paths.root,
      `coverage is off in ${names.join(", ")}: its test files share modules (isolate: false), so one file's run cannot be told from another's (spec 015 D8)`,
      this.#note,
    );
  }

  /** The installed lockfile of each project, as the environment hash finds it (D3). */
  async #installedLockfiles(vitest: Vitest): Promise<Set<AbsolutePath>> {
    const found = new Set<AbsolutePath>();
    for (const project of vitest.projects) {
      const lockfile = await findInstalledLockfile(project.config.root, this.paths.root);
      if (lockfile !== null) found.add(lockfile.path);
    }
    return found;
  }

  async open(): Promise<void> {
    this.#vitest = await this.#start();
  }

  #part<T>(fn: (vitest: Vitest, hold: Hold) => Promise<T>): Promise<T> {
    this.#closures.close();
    return this.#gate.part(this.#call(async (hold) => fn(await this.#instance(hold), hold)));
  }

  /** `fn` as one call in flight of its lane (task 013-02, `Touches`). */
  #call<T>(fn: (hold: Hold) => Promise<T>): (hold: Hold) => Promise<T> {
    return (hold) => this.#touches.call(() => fn(hold));
  }

  /**
   * The instance a call of a lane uses; it is not replaced until the call
   * returns. One unsure of its inputs is replaced once per call, and one a
   * pending touch counts for at once.
   */
  async #instance(hold: Hold): Promise<Vitest> {
    let replaced = false;
    const stale = (vitest: Vitest) => this.#stale(vitest, replaced);
    for (;;) {
      if (this.#closed) throw new Error("vitest adapter: closed");
      // Policy `observe.runtimeInputs` moved: the workers' env is set at creation.
      const current = this.#vitest;
      if (current !== null && !(await stale(current))) return current;
      // A failed recreate or a hung run leaves no instance; the next call retries.
      await hold.exclusive(async () => {
        if (this.#closed) return;
        if (this.#vitest === null) this.#vitest = await this.#start();
        else if (await stale(this.#vitest)) {
          replaced = true;
          await this.#recreate(this.#vitest);
        }
      });
    }
  }

  /** Whether the next call replaces `vitest`; one just `replaced` stays, unsure or not. */
  async #stale(vitest: Vitest, replaced = false): Promise<boolean> {
    if (this.restartHost) return false;
    return (
      this.#observer.stale() ||
      (!replaced && this.#unsure.length > 0) ||
      // Row 015-70: another adapter on the same coverage found the provider failing.
      (this.#coverageOn && providerFailed(this.#coverage)) ||
      (await this.#counts(vitest))
    );
  }

  /**
   * Task 013-02: whether a pending touch is one `vitest` could have read.
   * Sorted again at each call, since a transform in flight when it was heard
   * records its reads only as it completes; one that does not count is
   * forgotten once every call in flight then has returned.
   */
  async #counts(vitest: Vitest): Promise<boolean> {
    const pending = this.#touches.pending();
    if (pending.length === 0) return false;
    const sorted = await sortTouched(
      vitest,
      pending.map(this.#absolute),
      this.#lockfiles,
      this.paths,
    );
    const counted = new Set([...sorted.inputs, ...sorted.modules]);
    this.#touches.forget(new Set(pending.filter((path) => !counted.has(this.#absolute(path)))));
    return counted.size > 0;
  }

  readonly #absolute = (path: RelativePath): AbsolutePath => this.paths.toAbsolute(path);

  /**
   * Task 001-146: invalidates what moved since Vite read it. Task 001-157:
   * the config and global setup were read once, so one moved since leaves
   * the instance unsure.
   */
  async #invalidateStale(vitest: Vitest, loadedSince?: EpochMs): Promise<AbsolutePath[]> {
    const moved = await invalidateStale(vitest, this.#sources, loadedSince);
    if (this.#vitest !== vitest) return moved;
    const triggers =
      moved.length === 0 ? new Set() : await recreateTriggers(vitest, this.paths.root);
    const inputs = [
      ...moved.filter((file) => triggers.has(file)),
      ...(this.#config === null ? [] : await this.#unsureOf(this.#config, vitest)),
    ];
    if (inputs.length > 0) this.#unsure = [...new Set([...this.#unsure, ...inputs])].sort();
    return moved;
  }

  /** The files `vitest` read once and may have read other bytes of, its env files among them. */
  async #unsureOf(config: ConfigStamps, vitest: Vitest): Promise<AbsolutePath[]> {
    const env = everyEnvFile(vitest, this.paths.root);
    const unsure = await config.unsure(this.#configFiles, env);
    // Row 032-1360: a module that Node keeps reads nothing again in this process.
    const again = (file: AbsolutePath) => env.has(file) || this.#reads.kept.has(file);
    this.restartHost ||= this.host !== undefined && unsure.some(again);
    return [...unsure, ...this.#readMoved()];
  }

  /** Row 032-1360: what the configuration or a global setup read and would now read otherwise. */
  #readMoved(): AbsolutePath[] {
    const moved = [...movedSince(this.#reads.looks, this.#reads.made), ...this.#setups.moved()];
    this.restartHost ||= moved.length > 0;
    return moved;
  }

  /** Inside `Gate.exclusive`. */
  async #recreate(old: Vitest | null): Promise<Vitest> {
    this.#vitest = null;
    if (old !== null) await closeEmptied(old);
    this.#vitest = await this.#start();
    return this.#vitest;
  }

  /**
   * A `touch` (task 001-159) is heard at once, not behind the run in flight.
   * One the instance could have read (task 013-02) withholds the files of a
   * run in flight that may have read it, and replaces the instance at the
   * next call: every project and environment's transforms and module graph
   * and the global setup go with it. No project counts as recreated for it:
   * the files are the bytes they were, so the environment and the listing
   * are too, and a listing now could find a file the watcher has not
   * reconciled yet, which then never makes a revision.
   */
  invalidate(paths: readonly InvalidatedPath[]): Promise<InvalidateResult> {
    const touches = paths.filter((p) => p.kind === "touch");
    // Row 011-493 (011 C4 case 2): a touched test file the listing lacks, as a named request
    // sends one, lists again. Read from the instance there is: a call would replace it.
    const vitest = this.#vitest;
    const touched = touches.map((p) => this.#absolute(p.path));
    const relist = vitest !== null && relistFor(vitest, touched).length > 0;
    // Review 0.1.767 B2: a named touch wrote nothing, so the instance read nothing it lacks.
    this.#touches.hear(touches.filter((p) => p.named !== true).map((p) => p.path));
    const changed = paths.filter((p) => p.kind !== "touch");
    if (changed.length === 0) {
      return Promise.resolve({ recreatedProjects: [], ...(relist ? { relist } : {}) });
    }
    return this.#invalidate(changed, relist);
  }

  #invalidate(paths: readonly InvalidatedPath[], touched: boolean): Promise<InvalidateResult> {
    return this.#part(async (vitest, hold) => {
      const abs = paths.map((p) => ({ ...p, abs: this.paths.toAbsolute(p.path) }));
      const triggers = await recreateTriggers(vitest, this.paths.root);
      // Spec 001 D4: an install recreates the instance from the worktree's own
      // `vitest/node`. The lockfile it started with covers a change or a
      // removal, the one found now an install into a worktree that had none.
      const lockfiles = new Set([...this.#lockfiles, ...(await this.#installedLockfiles(vitest))]);
      if (abs.some((p) => lockfiles.has(p.abs))) this.#reload = true;
      // Tasks 001-349, 004-81: a revision that moved `vitest.excludeProjects`
      // or `vitest.exclude` reloaded the policy first; the recreate relists.
      const exclusion = excludedStamp(this.#exclude(), this.#excludeFiles()) !== this.#excluded;
      // Row 015-11: so is one that turned coverage on or off (spec 015 D8), or its children's (020 D12).
      const coverage =
        coverageWanted(this.#coverage) !== this.#coverageOn ||
        childrenWanted(this.#coverage) !== (this.#instanceCoverage?.children === true);
      const readOnce = (path: AbsolutePath) =>
        triggers.has(path) || lockfiles.has(path) || isTsconfig(path);
      this.#readMoved();
      if (exclusion || coverage || abs.some((p) => readOnce(p.abs))) {
        const before = vitest.projects.map((p) => p.name);
        // A run in flight uses the instance: the recreate waits for it, and the next run for the recreate.
        const fresh = await hold.exclusive(async () => {
          if (this.#closed) throw new Error("vitest adapter: closed");
          return this.#recreate(this.#vitest);
        });
        const names = new Set([...before, ...fresh.projects.map((p) => p.name)]);
        return { recreatedProjects: [...names].sort() };
      }
      // A run in flight checks the bytes it read only after it ends: what moved
      // is logged before this drops its transform (`SourceStamps.stale`), and
      // what has not moved yet keeps its stamp for that check (task 001-264).
      if (this.#running) {
        this.#sources.hold(vitest);
        await this.#sources.stale(vitest);
      }
      for (const p of abs) vitest.invalidateFile(p.abs);
      await invalidatePublic(vitest, abs);
      const edited = await invalidateStructural(vitest, abs, this.#asked, this.#note);
      // Task 001-146: a file read between a revert and its restore is named by no revision.
      await this.#invalidateStale(vitest);
      // Row 011-493: an edited or touched test file the listing lacks lists again.
      const relist = edited || touched;
      return { recreatedProjects: this.#coverageGone(), ...(relist ? { relist } : {}) };
    });
  }

  /** Task 007-26: nothing to look at but coverage a failed provider turned off (row 015-70). */
  recheck(): Promise<InvalidateResult> {
    return Promise.resolve({ recreatedProjects: this.#coverageGone() });
  }

  /**
   * Row 015-70: the projects whose keys hold coverage a provider failure
   * turned off. They count as recreated, as at a policy change, until an
   * `environment` answer without it re-keys them.
   */
  #coverageGone(): string[] {
    return providerFailed(this.#coverage) ? [...this.#keyedCoverage] : [];
  }

  affected(changedPaths: readonly RelativePath[]): Promise<AffectedTestFiles> {
    return this.#part(async (vitest) => {
      const specs = this.#covered(await testSpecifications(vitest));
      const changed = changedPaths.map((p) => this.paths.toAbsolute(p));
      const { direct, transitive } = await affectedTestFiles(
        vitest,
        specs,
        changed,
        this.paths.root,
        this.#reads,
      );
      return {
        direct: direct.map((s) => this.#ref(s)).sort(compareRefs),
        transitive: transitive.map((s) => this.#ref(s)).sort(compareRefs),
      };
    });
  }

  /** Row 032-994: with every other closure that waits; what the turn finds stale is walked again. */
  closure(testFile: TestFileRef): Promise<RunnerClosure> {
    return this.#closures.ask(testFile, (begin) =>
      this.#part(async (vitest, hold) => {
        const turn = begin();
        const walk = (on: Vitest) => {
          const imports = new TurnImports();
          return turn.answer(
            (ref) => this.#closureOn(on, ref, imports.of),
            () => this.#stale(on),
          );
        };
        await walk(vitest);
        while (turn.left > 0) await walk(await this.#instance(hold));
      }),
    );
  }

  async #closureOn(
    vitest: Vitest,
    testFile: TestFileRef,
    importsOf: ImportsOf,
  ): Promise<RunnerClosure> {
    const project = findProject(vitest, testFile);
    const abs = this.paths.toAbsolute(testFile.path);
    const graph = await importClosure(project, [abs], importsOf);
    // Spec 001 D3: the snapshot path whether or not the file exists, and
    // every resolution candidate of an unresolved import, so the key
    // changes when one appears, incrementally and at bootstrap (review B1).
    // Row 023-14: the manifests its `#` and workspace imports read (`resolution-inputs.ts`).
    const parse = this.#node.parseAst;
    const resolution = await resolutionInputs(project, graph, this.paths, parse);
    const files = new Set([
      ...graph.files,
      ...missingCandidates(graph, resolveExtensions(project)),
      ...resolution.paths,
    ]);
    files.add(snapshotPath(project, abs));
    const paths = [...files]
      .filter((f) => this.paths.isProjectFile(f))
      .map((f) => this.paths.toRelative(f))
      .filter((p): p is RelativePath => p !== null)
      .sort();
    // Task 001-105: the installed packages the closure imports, for the key.
    const packages = closurePackages(graph, this.paths);
    // Spec 015 D11: each walked file's imports, by the bytes Vite read; no key reads them.
    const read = (file: AbsolutePath) =>
      this.#sources.readHash(project.vite.environments.ssr, file);
    const imports = fileImports(graph, this.paths, read, this.#imports);
    // Row 023-13: the folders its modules' globs list, which the core keys it with.
    const globs = await moduleGlobs(project, graph, this.paths, parse);
    // Row 032-1082: what the engine cannot compare in another worktree is walked there.
    const ownWalk = globs.length > 0 || resolution.lost || leftWorktree(graph, this.paths);
    return {
      testFile,
      paths,
      packages,
      imports,
      ...(globs.length > 0 ? { globs } : {}),
      ...(ownWalk ? { ownWalk } : {}),
    };
  }

  enumerate(testFile: TestFileRef): Promise<readonly EnumeratedCheck[]> {
    return this.#part(async (vitest) => {
      const project = findProject(vitest, testFile);
      const spec = project.createSpecification(this.paths.toAbsolute(testFile.path));
      const [module] = await vitest.parseSpecifications([spec]);
      if (!module) return [];
      return enumeratedChecks(module, testFile);
    });
  }

  testFiles(): Promise<readonly TestFileRef[]> {
    return this.#part(async (vitest) => {
      const specs = await vitest.globTestSpecifications();
      // A file `vitest.exclude` drops is left out too: a bare `vitest run` still runs it (005 D8 step 3).
      const run = supported(specs);
      const covered = this.#covered(run);
      this.#leftOut = {
        excluded: run.length - covered.length,
        typecheck: specs.length - run.length,
      };
      return covered.map((s) => this.#ref(s)).sort(compareRefs);
    });
  }

  /** The files the last listing left out, which Vitest's traits answer from (`index.ts`). */
  omittedTestFiles(): number {
    return this.#leftOut.excluded + this.#leftOut.typecheck;
  }

  leftOutFiles(): LeftOutFiles {
    return this.#leftOut;
  }

  /** Spec 020 D14.4: read from each project's resolved config; nothing runs. */
  globalSetups(): Promise<readonly GlobalSetupEntry[]> {
    return this.#part(async (vitest) => {
      const root = vitest.getRootProject();
      const entries: GlobalSetupEntry[] = [];
      for (const project of new Set([root, ...vitest.projects])) {
        const files = globalSetupFiles(project).map((f) => this.paths.toRelative(f) ?? f);
        if (files.length === 0) continue;
        entries.push({ project: project.name, root: project === root, files });
      }
      return entries;
    });
  }

  environment(): Promise<readonly RunnerEnvironment[]> {
    return this.#part(async (vitest) => {
      const context = {
        paths: this.paths,
        runnerVersion: this.#node.version,
        adapterVersion: this.#observer.adapterVersion(this.adapterVersion),
        ...(this.#instanceCoverage === null
          ? {}
          : {
              coverage: this.#instanceCoverage.provider,
              children: this.#instanceCoverage.children,
            }),
      };
      const envs: RunnerEnvironment[] = [];
      for (const project of vitest.projects) {
        const inputs = await projectInputs(vitest, project, this.paths.root, this.#reads);
        // Spec 015 D11 (review 0.1.415 B3): the setup chains' roots and edges; no hash reads them.
        const configs = [vitest.vite.config.configFile, project.vite.config.configFile];
        const walks = walkSettings(project, inputs, this.paths);
        const read = (file: AbsolutePath) =>
          this.#sources.readHash(project.vite.environments.ssr, file);
        envs.push({
          ...projectEnvironment(project, inputs, {
            ...context,
            injected: { ...this.#childEnv, ...this.#observer.injectedFor(project.name) },
          }),
          packages: await environmentPackages(project, inputs, this.paths),
          ...(await environmentGraph(
            configs.filter((file): file is string => file !== undefined),
            project,
            inputs,
            this.paths,
            read,
          )),
          ...(walks === undefined ? {} : { walks }),
        });
      }
      this.#keyedCoverage = this.#instanceCoverage === null ? [] : envs.map((e) => e.project);
      this.#environmentFiles = new Map(envs.map((e) => [e.project, new Set(e.files)]));
      return envs.sort((a, b) => compare(a.project, b.project));
    });
  }

  #unproven(vitest: Vitest, touched: Sorted, loaded: Loaded): Sorted {
    if (!loaded.size) return touched;
    for (const { moduleGraph } of environments(vitest)) {
      for (const file of loaded.keys()) {
        if (
          moduleGraph.fileToModulesMap.has(file) ||
          touched.index?.names(file) ||
          this.#configFiles.has(file)
        )
          loaded.delete(file);
      }
    }
    return { ...touched, inputs: touched.inputs.filter((file) => !loaded.has(file)) };
  }

  run(testFiles: readonly TestFileRef[], options: RunOptions): Promise<RunReport> {
    return this.#gate.run(
      this.#call(async (hold) => {
        // Task 001-146: drops what moved since Vite read it. Task 001-157: an
        // instance unsure of what it read once is then replaced.
        await this.#invalidateStale(await this.#instance(hold));
        const vitest = await this.#instance(hold);
        const specs = testFiles.map((ref) => {
          const project = findProject(vitest, ref);
          const path = this.paths.toAbsolute(ref.path);
          const texts = focusedTexts(options.checks, ref);
          // 013 V4 (row 011-135): the specification's own pattern, never the instance's.
          return texts === null
            ? project.createSpecification(path)
            : project.createSpecification(path, {
                testNamePattern: namePattern(texts, vitest.version),
              });
        });
        const collector = new RunCollector(
          testFiles,
          this.paths,
          options.fileEnded,
          options.checks,
          this.#started,
        );
        if (specs.length === 0) {
          const empty = buildReport(collector, { end: "completed", failure: null, hung: false }, 0);
          writeRunLog(options, collector, empty);
          return empty;
        }
        // D11 Capacity (task 001-378): the tier's grant, under each project's own width.
        this.#hints.size(vitest, options.workers, testFiles);
        const coverage = this.#instanceCoverage;
        const uncovered =
          coverage === null ? null : await this.#uncovered(vitest, coverage, testFiles, options);
        this.#sources.dropBuilt(vitest);
        const exitCode = process.exitCode;
        const unsure = this.#unsure;
        const retiring = this.restartHost;
        const loadedSince = Date.now();
        const started = performance.now();
        this.#collector = collector;
        this.#running = true;
        // Also when nothing records the reads: `#outside` learns from it what Vite served.
        this.#runtimeImports.attach(vitest);
        const projects = specs.map((spec) => spec.project);
        const ran = await this.#setups.watch(vitest, projects, this.paths.root);
        collector.onQueued = ran;
        try {
          const loaded = this.#loaded;
          let execution = await observingSetup(loaded, () =>
            execute(
              vitest,
              specs,
              options.timeoutMs,
              collector,
              options.signal,
              options.beforeForce,
            ),
          );
          ran();
          const setups = this.#setups.observed(vitest, projects, this.paths);
          // Spec 015 D8: taken before a close below empties the instance (review 0.1.295 B3).
          const batches = coverage === null ? [] : coverage.take(vitest);
          const imported = this.#runtimeImports.take();
          // Task 001-146: bytes the run read that moved since; the files that may have run them.
          const stale = await this.#invalidateStale(vitest, loadedSince);
          const moved = [...new Set([...stale, ...unsure])].sort();
          this.#running = false;
          // Task 001-159: touched after this run's instance began to start, and not forgotten since.
          // Task 013-02: sorted now, when the run's transforms have recorded what they read.
          const touched = await sortTouched(
            vitest,
            this.#touches.pending().map(this.#absolute),
            this.#lockfiles,
            this.paths,
          );
          // Task 013-06: read before a close below empties the instance.
          const reran = mayHaveRun(vitest, moved, testFiles, this.paths, retiring);
          const reread = mayHaveReadTouched(
            vitest,
            this.#unproven(vitest, touched, loaded),
            testFiles,
            this.paths,
          );
          const declared = virtualReads(vitest, testFiles, this.paths);
          const outside = this.#outside.take(vitest, testFiles);
          const broken = runnerFailure(collector, { paths: this.paths, tempDirs: this.#tempDirs });
          const rejected = execution.rejected;
          const startup =
            rejected === undefined
              ? null
              : startupFailure(vitest, specs, collector, rejected.error, this.paths);
          const unloaded = this.#unloaded(coverage, collector);
          // Row 011-289: a crash no test file accounts for may leave the instance's cancel pending.
          const crashed = unattributedErrors(collector).length > 0;
          const unfit = broken !== null || rejected !== undefined || unloaded !== null || crashed;
          if (execution.hung || unfit) {
            // The runner part may be using the instance: it is dropped once that call returns.
            const ran = execution;
            execution = await hold.exclusive(async () => {
              if (this.#vitest !== vitest) return ran;
              this.#vitest = null;
              // The workers ignore cancellation. Abandon the instance; the next call starts a new one.
              if (ran.hung) abandon(vitest, collector);
              else if (broken !== null) return closeBroken(vitest, collector, broken);
              // Task 001-382: a rejected run leaves a global setup Vitest will not run again.
              else if (rejected !== undefined) await closeRejected(vitest, collector);
              // Row 015-70: the next call starts an instance with coverage off.
              else if (unloaded !== null) return closeCrashed(vitest, collector, unloaded);
              else await retireCrashed(vitest, collector);
              return ran;
            });
          }
          // Spec 001 D11 Fidelity (task 001-390): a signature of the recorder this run used says so.
          const built = withRecorderSignatures(
            withStartup(
              buildReport(collector, execution, Math.round(performance.now() - started)),
              startup,
            ),
            {
              files: this.#observer.files,
              inNodeOptions: this.#observer.active,
              relativize: (text) => this.paths.relativizeText(text),
            },
          );
          const seen = this.#observer.take(
            built.completedFiles,
            withLooked(imported(built.completedFiles), declared),
            { files: testFiles, served: this.#runtimeImports.served() },
          );
          const observed =
            outside.length === 0 ? seen : withOutside(seen ?? [], outside, built.completedFiles);
          // A warm-up's reads are what the recorder saw, ignored paths too, of every completed
          // file (tasks 001-307, 001-312).
          const reads =
            observed !== undefined && options.observeIgnored === true
              ? { reads: readsOfEvery(observed, built.completedFiles) }
              : {};
          const kept = withoutFiles(
            observed === undefined ? built : { ...built, observed, ...reads },
            reran,
            moved,
            this.paths,
          );
          // Review wave-13e B1: a path the run wrote itself counts too. Writing its bytes proves
          // nothing about which bytes a cache served the run.
          const counted = [...touched.inputs, ...touched.modules].map(
            (file) => this.paths.toRelative(file) ?? file,
          );
          let report = withoutTouched(kept, reread, counted.sort());
          if (uncovered !== null) {
            const clean = !execution.hung && !unfit;
            if (clean) {
              report = this.#withLoaded(vitest, batches, report, uncovered);
              this.#collect(vitest, batches, report, uncovered, options.runId);
            } else dropPayloads(batches);
          }
          // One persisted note for status, besides the crash's delivered line (D5).
          if (broken !== null && report.failure !== null) this.#note(report.failure);
          const startMoved = startMovedOf(retiring, unsure, this.paths);
          report = { ...withEnvLoaded(report, loaded, this.paths), ...setups, ...startMoved };
          writeRunLog(options, collector, report);
          return report;
        } finally {
          ran();
          this.#running = false;
          this.#collector = null;
          // Spec 001 D4: "`process.exitCode` is reset after each run."
          process.exitCode = exitCode;
        }
      }),
    );
  }

  /**
   * Row 015-70: a provider the workers could not load turns coverage off,
   * noted once per coverage (row 015-72). The run's failure is its own.
   */
  #unloaded(coverage: InstanceCoverage | null, collector: RunCollector): string | null {
    if (coverage === null || this.#coverage === undefined) return null;
    const unloaded = recordProviderFailure(this.#coverage, collector, this.paths);
    if (unloaded === null) return null;
    if (unloaded.note !== null) noteOnce(this.paths.root, unloaded.note, this.#note);
    return unloaded.failure;
  }

  /**
   * Spec 015 D8: the files of a run whose workers take no coverage, written
   * for the provider: a focused file, whose run is not the whole file's, and
   * one whose closure or project setup imports `node:inspector`, named once
   * in a note.
   */
  async #uncovered(
    vitest: Vitest,
    coverage: InstanceCoverage,
    testFiles: readonly TestFileRef[],
    options: RunOptions,
  ): Promise<Set<string>> {
    const focused = testFiles.filter((ref) => focusedTexts(options.checks, ref) !== null);
    const reading = await inspectorFiles(vitest, testFiles, this.paths);
    for (const file of reading) noteOnce(this.paths.root, inspectorNote(file), this.#note);
    const skipped = [...focused, ...reading.map((file) => file.ref)];
    coverage.skip(skipped.map((ref) => this.paths.toAbsolute(ref.path)));
    return new Set(skipped.map(fileKey));
  }

  /**
   * Spec 022 D1, D2: a clean run's report with the loaded lists of its
   * completed, covered files, as `#collect` picks their payloads, less a
   * file that failed to load: its worker still hands over a list.
   */
  #withLoaded(
    vitest: Vitest,
    batches: readonly CoverageBatch[],
    report: RunReport,
    uncovered: ReadonlySet<string>,
  ): RunReport {
    const completed = new Set(report.completedFiles.map(fileKey));
    // A file error with no test result is a failed load, as the core's records read it.
    const ran = new Set(
      report.results.map(({ check }) => fileKey({ project: check.project, path: check.testPath })),
    );
    for (const { testFile } of report.fileErrors) {
      if (!ran.has(fileKey(testFile))) completed.delete(fileKey(testFile));
    }
    const wanted = (ref: TestFileRef) =>
      completed.has(fileKey(ref)) && !uncovered.has(fileKey(ref));
    const lists = loadedLists(vitest, batches, wanted, this.paths);
    const none = new Set<RelativePath>();
    return withLoaded(report, lists, (project) => this.#environmentFiles.get(project) ?? none);
  }

  /**
   * Hands the payloads of a clean run's completed, covered files to the
   * records' writer, and drops the rest. A file that completed before a
   * cancel is among them (D8, corrected 2026-10-24).
   */
  #collect(
    vitest: Vitest,
    batches: readonly CoverageBatch[],
    report: RunReport,
    uncovered: ReadonlySet<string>,
    runId: string,
  ): void {
    const completed = new Set(report.completedFiles.map(fileKey));
    const wanted = (ref: TestFileRef) =>
      completed.has(fileKey(ref)) && !uncovered.has(fileKey(ref));
    // Spec 020 D12: the run's instance is the current one; a recreate waits for the run.
    const children = this.#instanceCoverage?.children === true;
    const files = coveredFiles(vitest, batches, wanted, this.#sources, this.paths, children);
    if (this.#instanceCoverage?.kept() === true) noteOnce(this.paths.root, KEPT_NOTE, this.#note);
    if (files.length > 0) this.#coverage?.collected({ runId, files });
  }

  close(): Promise<void> {
    return this.#gate.exclusive(async () => {
      if (this.#closed) return;
      this.#closed = true;
      const vitest = this.#vitest;
      this.#vitest = null;
      // A slow pass's instance among them (spec 004 D2, `withSlowInstance`).
      if (vitest !== null) await closeEmptied(vitest);
      this.#given?.takeBack();
      this.#observer.stop();
      for (const coverage of this.#coverageDirs.splice(0)) coverage.remove();
    });
  }

  /**
   * Spec 004 D7 (task 004-81): without the files policy `vitest.exclude`
   * selects, from the worktree root, so none is listed, keyed, run or
   * counted, nor counted as omitted.
   */
  #covered(specs: readonly TestSpecification[]): TestSpecification[] {
    return specs.filter((spec) => {
      const path = this.paths.toRelative(spec.moduleId);
      return path === null || !this.#excludedFile(path);
    });
  }

  #ref(spec: TestSpecification): TestFileRef {
    const path = this.paths.toRelative(spec.moduleId);
    if (path === null) {
      throw new Error(`vitest adapter: test file outside the worktree: ${spec.moduleId}`);
    }
    return { project: spec.project.name, path };
  }
}

/** Test specifications of every project. Typecheck specs (`tsc`, no module graph) are not supported in v1. */
async function testSpecifications(vitest: Vitest): Promise<TestSpecification[]> {
  return supported(await vitest.globTestSpecifications());
}

function fileKey(ref: TestFileRef): string {
  return `${ref.project}\0${ref.path}`;
}

function excludedStamp(projects: readonly string[], files: readonly string[]): string {
  return JSON.stringify([projects, files]);
}

function supported(specs: readonly TestSpecification[]): TestSpecification[] {
  return specs.filter((s) => s.pool !== "typescript");
}

/** Row 032-1360: for the report of a process that is `retiring`, which files are the reason. */
function startMovedOf(
  retiring: boolean,
  unsure: readonly AbsolutePath[],
  paths: WorktreePaths,
): Partial<RunReport> {
  const startMoved = unsure.map((file) => paths.toRelative(file) ?? file);
  return !retiring || startMoved.length === 0 ? {} : { startMoved };
}

function withEnvLoaded(report: RunReport, loaded: Loaded, paths: WorktreePaths): RunReport {
  if (!loaded.size) return report;
  const envLoaded = Object.fromEntries([...loaded].map(([p, hash]) => [paths.toRelative(p), hash]));
  return { ...report, envLoaded };
}

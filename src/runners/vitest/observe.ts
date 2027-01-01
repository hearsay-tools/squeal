import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, sep } from "node:path";
import type { Vitest } from "vitest/node";
import { compare } from "../../core/fs/compare.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import type { ObservedInputs } from "../../core/types/runner.js";
import { observedInputs } from "../observe/inputs.js";
import { type RecordedFile, recordedFile, takeRecorded } from "../observe/read.js";
import {
  observeEnv,
  observeRecorder,
  RECORDER_VERSION,
  recorderOption,
  unobservedEnv,
} from "../observe/runtime.js";
import { ownNodeOptions } from "../process/recorders.js";
import { instanceTempDirs } from "./broken.js";
import { ownModules, type Served } from "./own-modules.js";
import { plainModules } from "./packages.js";
import type { ImportReads } from "./runtime-imports.js";

/**
 * The suffix an observing instance's adapter version carries, so its
 * environment hash differs. `ci record` and the gate's `--parts` check
 * (spec 020 D13.2) add the same one.
 */
export const OBSERVED_ADAPTER_SUFFIX = `+observe.${RECORDER_VERSION}`;

/** The name of Vitest's copy of a module, a SHA-1. */
const COPY = /^[0-9a-f]{40}$/;

function environmentsOf(vitest: Vitest): string[] {
  const servers = [vitest.vite, ...vitest.projects.map((p) => p.vite)];
  return [...new Set(servers.flatMap((vite) => Object.keys(vite?.environments ?? {})))];
}

/**
 * The recorder in one Vitest instance's workers (spec 001 D4; task 001-132;
 * research observed-runtime-inputs F1). Delivered through `createVitest`'s
 * `env` option, which Vitest spreads into every worker of every project, in
 * both pools: the recorder ahead of the daemon's own `NODE_OPTIONS`, as
 * `--import` of its `file:` URL or beside a `--require` as one
 * (`recorderOption`, task 001-390), and the settings. A project whose config sets
 * `env.NODE_OPTIONS` overrides that, so the recorder goes ahead of its value.
 * Each instance writes into its own directory under the daemon's temp
 * directory, read and emptied after each run. An instance that does not
 * observe keeps another Squeal's recorder, inherited when a test runs this
 * one, out of its workers instead (`unobservedEnv`, task 001-431): the
 * settings through the `env` option, `NODE_OPTIONS` per project once the
 * config resolved, so a config's own value stays the project's in the
 * workers and in the hash (review wave 6, B2).
 */
export class VitestObserver {
  #out: AbsolutePath | null = null;
  /** The env the current instance's workers got from the recorder, or in place of another Squeal's. */
  #injected: Record<string, string> = {};
  /** The inherited `NODE_OPTIONS` without another Squeal's recorder, for an instance that does not observe. */
  #cleaned: string | undefined;
  /** The projects that got `#cleaned` for want of a `NODE_OPTIONS` of their config's. */
  #filled = new Set<string>();
  #recorder: AbsolutePath | null | undefined;
  /** Folders in the worktree that the current instance copies modules to. */
  #copies: ReadonlySet<AbsolutePath> = new Set();

  constructor(
    private readonly paths: WorktreePaths,
    private readonly enabled: () => boolean,
  ) {}

  /** The current instance records. */
  get active(): boolean {
    return this.#out !== null;
  }

  /** The recorder file the current instance's workers load: none while it does not record. */
  get files(): readonly AbsolutePath[] {
    return this.#out !== null && this.#recorder ? [this.#recorder] : [];
  }

  /** Policy `observe.runtimeInputs` moved since the instance started: it must be recreated. */
  stale(): boolean {
    return this.enabled() !== (this.active || this.#recorderMissing());
  }

  /** The adapter version the environment hash carries: an observing instance's differs. */
  adapterVersion(base: string): string {
    return this.active ? `${base}${OBSERVED_ADAPTER_SUFFIX}` : base;
  }

  /** What the recorder added to, or took out of, `project`'s env: left out of its environment hash. */
  injectedFor(project: string): Readonly<Record<string, string>> {
    const cleaned = this.#cleaned;
    return cleaned !== undefined && this.#filled.has(project)
      ? { ...this.#injected, NODE_OPTIONS: cleaned }
      : this.#injected;
  }

  /** The `env` option of the next instance: `{}` when it neither observes nor inherits a recorder. */
  start(): { env?: Record<string, string> } {
    this.stop();
    const recorder = this.enabled() ? this.#find() : null;
    if (recorder === null) {
      const { NODE_OPTIONS: cleaned, ...settings } = unobservedEnv(process.env);
      this.#cleaned = cleaned;
      this.#injected = settings;
      return Object.keys(settings).length === 0 ? {} : { env: settings };
    }
    const out = mkdtempSync(join(tmpdir(), "squeal-observe-"));
    this.#out = out;
    // The temp directory is skipped when it lies inside the worktree, never when the worktree lies in it.
    const temp = tmpdir();
    const contains = `${this.paths.root}${sep}`.startsWith(`${temp}${sep}`);
    const settings = { out, root: this.paths.root, skip: contains ? [] : [temp] };
    this.#injected = observeEnv(recorder, settings, process.env.NODE_OPTIONS);
    return { env: this.#injected };
  }

  /**
   * After `standalone()`: a project's own `env.NODE_OPTIONS` gets the
   * recorder first. Without one, under another Squeal's recorder, a
   * config's own value loses that recorder and every project that inherits
   * none, from its config or the root's, gets the inherited value without it.
   */
  configure(vitest: Vitest): void {
    if (this.#cleaned !== undefined) {
      this.#unobserve(vitest, this.#cleaned);
      return;
    }
    this.#copies = new Set(
      instanceTempDirs(vitest)
        .filter((dir) => this.#out !== null && dir.startsWith(`${this.paths.root}${sep}`))
        .flatMap((dir) => environmentsOf(vitest).map((name) => join(dir, name))),
    );
    const recorder = this.#recorder;
    if (this.#out === null || !recorder) return;
    for (const project of vitest.projects) {
      const env = project.config.env as Record<string, unknown> | undefined;
      const options = env?.NODE_OPTIONS;
      if (env === undefined || typeof options !== "string" || options.includes(recorder)) continue;
      env.NODE_OPTIONS = `${recorderOption(recorder, options)} ${options}`;
    }
  }

  /**
   * Row 032-1329: a config that puts the temporary folder into the worktree is read after `start`.
   * Vitest then copies each module it loads to `<its own folder>/<environment>/<hash>` there, under
   * a name that no later instance has. They are no input. Only names of that form are left out: a
   * setup can put more into the folder, such as a link to what an edit changes.
   */
  #dropCopies(recorded: ReadonlyMap<AbsolutePath, RecordedFile>): void {
    if (this.#copies.size === 0) return;
    for (const { paths, direct, modules, missed } of recorded.values()) {
      for (const set of [paths, direct, modules, missed]) {
        for (const path of set) {
          if (COPY.test(basename(path)) && this.#copies.has(dirname(path))) set.delete(path);
        }
      }
    }
  }

  /**
   * What the run's completed files were observed to read; `undefined` when not
   * observing. `imported`: what else each of them read through imports (rows 032-609, 032-621).
   * `run`: all files of the run, and what Vite served them (`ownModules`).
   */
  take(
    completed: readonly TestFileRef[],
    imported: ReadonlyMap<AbsolutePath, ImportReads> = new Map(),
    run: {
      readonly files: readonly TestFileRef[];
      readonly served: ReadonlyMap<AbsolutePath, readonly Served[]>;
    } = { files: completed, served: new Map() },
  ): ObservedInputs[] | undefined {
    if (this.#out === null) return undefined;
    const recorded = takeRecorded(this.#out);
    this.#dropCopies(recorded);
    const plain = plainModules(imported.keys(), this.paths);
    const files = run.files.map((file) => this.paths.toAbsolute(file.path));
    const own = [...imported.keys()].map(
      (file) =>
        [file, ownModules(file, { recorded, imported, served: run.served, files })] as const,
    );
    const only = new Map<AbsolutePath, Set<AbsolutePath>>();
    for (const [file, { paths, missed, modules, other }] of imported) {
      const entry = recordedFile(recorded, file);
      // Before unioning the recorder and Vite. A worker read, even of the
      // same module, has to survive a remote proof (026-38).
      const late = new Set<AbsolutePath>();
      for (const path of modules) {
        if (!entry.paths.has(path) && !entry.missed.has(path) && !other.has(path) && plain(path))
          late.add(path);
      }
      if (late.size > 0) only.set(file, late);
      for (const path of paths) {
        entry.paths.add(path);
        entry.used.add(path);
      }
      for (const path of missed) entry.missed.add(path);
      for (const path of modules) entry.modules.add(path);
    }
    for (const [file, modules] of own) {
      const entry = recordedFile(recorded, file);
      for (const path of modules) {
        entry.verified ??= new Set();
        entry.verified.add(path);
        entry.modules.delete(path);
      }
    }
    return observedInputs(recorded, completed, this.paths).map((row) => {
      const late = only.get(this.paths.toAbsolute(row.testFile.path));
      const computedOnly = row.modules?.filter((p) => late?.has(this.paths.toAbsolute(p)));
      const sought = imported.get(this.paths.toAbsolute(row.testFile.path))?.sought;
      return {
        ...row,
        ...(computedOnly?.length ? { computedOnly } : {}),
        ...(sought?.size ? { sought: [...sought].sort(compare) } : {}),
      };
    });
  }

  /** Drops the current instance's directory. */
  stop(): void {
    if (this.#out !== null) rmSync(this.#out, { recursive: true, force: true });
    this.#out = null;
    this.#injected = {};
    this.#copies = new Set();
    this.#cleaned = undefined;
    this.#filled.clear();
  }

  #unobserve(vitest: Vitest, cleaned: string): void {
    const own = (env: Record<string, unknown> | undefined) => {
      const options = env?.NODE_OPTIONS;
      if (env === undefined || typeof options !== "string") return false;
      env.NODE_OPTIONS = ownNodeOptions(options) ?? "";
      return true;
    };
    const root = own(vitest.config.env as Record<string, unknown> | undefined);
    for (const project of vitest.projects) {
      if (own(project.config.env as Record<string, unknown> | undefined) || root) continue;
      project.config.env = { ...project.config.env, NODE_OPTIONS: cleaned };
      this.#filled.add(project.name);
    }
  }

  /**
   * The recorder file. A build that did not copy it (`tsc` alone, which
   * emits no `.cjs`) observes nothing and keys as with the policy off; the
   * plugin bundles carry it in `dist/observe/` (`src/harness/build.ts`).
   */
  #find(): AbsolutePath | null {
    if (this.#recorder === undefined) this.#recorder = observeRecorder();
    return this.#recorder;
  }

  /** Enabled but impossible: the instance needs no recreate for it. */
  #recorderMissing(): boolean {
    return this.#recorder === null;
  }
}

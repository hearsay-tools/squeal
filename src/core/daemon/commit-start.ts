import { existsSync } from "node:fs";
import { join } from "node:path";
import { heldAt } from "../commit/held.js";
import { listedDirectory } from "../keys/observed.js";
import { testFileId } from "../keys/reverse-index.js";
import { groupView } from "../scheduler/slow.js";
import type { CommitSetup, CommitSnapshot } from "../types/commit-ask.js";
import type { AbsolutePath, RelativePath, WorktreeId } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { Policy } from "../types/policy.js";
import type { NarrowRunOptions, Scheduler } from "../types/scheduler.js";
import type { Store } from "../types/store.js";
import { AtAsks, listingDone } from "./at-asks.js";
import { listingsHeld } from "./commit-listings.js";
import type { CommitMode } from "./commit-mode.js";

/*
 * Spec 023 D7.3 as amended 2026-11-21 (row 023-40c, the human: "A: daemon
 * owns setup"): a commit daemon's start after its claim. It installs the
 * worktree (frozen, once), then starts as every daemon does (keys, its
 * lookup-only pass), and serves the asks of `status --at --run` meanwhile:
 * an ask is kept at once, and read back with the setup's phase ("install",
 * "starting", "ready", or "failed" with its text).
 */

/** What the daemon gives its commit start. */
export interface CommitStartPorts {
  readonly mode: CommitMode;
  readonly root: AbsolutePath;
  readonly worktreeId: WorktreeId;
  readonly store: Store;
  readonly policy: () => Policy;
  readonly scheduler: () => Scheduler | null;
  /** The daemon's own start once installed (`#run`). */
  readonly run: () => Promise<void>;
  /** The daemon's `run-group-paths` (`#requestGroup`); `null` for a group the policy lacks. */
  readonly request: (
    group: string,
    paths: readonly RelativePath[],
    options: NarrowRunOptions,
  ) => Promise<unknown>;
  /** The setup or an ask changed: the socket thread reads `asks.snapshot()` again. */
  readonly changed: () => void;
  readonly log: (line: string) => void;
}

/** A commit daemon's setup: its phase, its asks, and the start that moves them. */
export class CommitStart {
  #setup: CommitSetup = { phase: "install" };
  readonly #closures = new Map<string, readonly RelativePath[]>();
  /** Settles once `start` did; an ask kept before `start` waits for it too. */
  readonly #started: Promise<void>;
  #settle: () => void = () => {};
  /** Row 023-94: the `commit-wake` requests ended, in the order they came. */
  #wakesEnded = 0;
  /** Review 0.1.675 S1: why the last `#openRunners` failed; `null` once one succeeded. */
  #openFailed: string | null = null;
  #waking: Promise<void> = Promise.resolve();
  readonly asks: AtAsks;

  private readonly ports: CommitStartPorts;

  constructor(ports: CommitStartPorts) {
    this.ports = ports;
    const { store, worktreeId } = ports;
    this.#started = new Promise((resolve) => {
      this.#settle = resolve;
    });
    this.asks = new AtAsks({
      setup: () => this.#setup,
      started: () => this.#started,
      changedSelects: async (paths) => {
        const scheduler = ports.scheduler();
        if (scheduler?.changedSelects === undefined) return null;
        return scheduler.changedSelects(paths);
      },
      rows: (files) =>
        store.testFileKeys.list(worktreeId, files).map((row) => ({
          testFile: row.testFile,
          key: row.key,
          pending: row.pending ?? null,
        })),
      // D4.9: what the closures read that git does not hold at the commit (the tree's HEAD),
      // a path under a tracked symlink held as the link resolves there (row 023-48, V1), and
      // a folder read held when the tree lists exactly the names the commit tracks (row 023-64).
      needs: async (request) => {
        const scheduler = ports.scheduler();
        if (scheduler?.closureReads === undefined) return new Map();
        const atCommit = await heldAt(ports.root, "HEAD");
        const listed = listingsHeld(ports.root, atCommit.blobs);
        const caller = request.root;
        const atHead = caller === undefined ? null : await heldAt(caller, "HEAD").catch(() => null);
        return scheduler.closureReads((path) => {
          if (atCommit.has(path) || listed(path)) return false;
          if (existsSync(join(ports.root, path))) return true;
          return (
            caller !== undefined &&
            atHead !== null &&
            !atHead.has(path) &&
            existsSync(join(caller, path))
          );
        });
      },
      // Row 023-70 (the coordinator agreed, request 47cad2c0), review 0.1.611 B1: a result
      // another tree wrote holds no folder read, since nothing records the names its run listed.
      listings: async (refs) => {
        const scheduler = ports.scheduler();
        if (scheduler?.closureReads === undefined || refs.length === 0) return new Map();
        const ids = new Set(refs.map(testFileId));
        const listings = await scheduler.closureReads((path) => listedDirectory(path) !== null);
        return new Map([...listings].filter(([id]) => ids.has(id)));
      },
      ownResult: (ref, key) =>
        store.results
          .byKey(key)
          .some(
            (r) =>
              r.check.project === ref.project &&
              r.check.testPath === ref.path &&
              r.provenance.worktreeId === worktreeId,
          ),
      stored: (ref, key) =>
        store.results
          .byKey(key)
          .some((r) => r.check.project === ref.project && r.check.testPath === ref.path),
      groupOf: (ref: TestFileRef) => groupView(ports.policy()).of(ref).name,
      request: async (group, paths, options) => {
        const requested = await ports.request(group, paths, options);
        if (requested === null) throw new Error(`no group ${group} in this commit's policy`);
      },
      changed: ports.changed,
      incomplete: () => this.incomplete(),
      listed: () => listingDone(store, worktreeId),
      wake: () => this.#openRunners(),
    });
  }

  get setup(): CommitSetup {
    return this.#setup;
  }

  /** The setup, the asks and the wakes ended, for the socket thread. */
  snapshot(): CommitSnapshot {
    return {
      ...this.asks.snapshot(),
      ...(this.#wakesEnded === 0 ? {} : { wakesEnded: this.#wakesEnded }),
      ...(this.#openFailed === null ? {} : { openFailed: this.#openFailed }),
    };
  }

  /**
   * Row 023-94 (issue #329): a `commit-wake`, which `squeal proof` and
   * `status --at --wait` send. Once the start settled, a ready daemon
   * whose listing never completed opens every runner (`#openRunners`);
   * nothing is selected or queued. Each ends in the order it came, counted
   * in the snapshot's `wakesEnded`.
   */
  wake(): void {
    this.#waking = this.#waking.then(async () => {
      try {
        await this.#started;
        const { store, worktreeId } = this.ports;
        if (this.#setup.phase === "ready" && !listingDone(store, worktreeId))
          await this.#openRunners();
      } finally {
        this.#wakesEnded += 1;
        this.ports.changed();
      }
    });
  }

  /**
   * Row 023-35 (T2), row 023-40c: node:test project `project`'s test files
   * whose static closure is incomplete, as its adapter tells them; the
   * asks' reads carry them.
   */
  closures(project: string, files: readonly RelativePath[]): void {
    this.#closures.set(project, [...files]);
    this.ports.changed();
  }

  /** Per node:test project that told them, its files with an incomplete static closure. */
  incomplete(): Record<string, readonly RelativePath[]> {
    return Object.fromEntries(this.#closures);
  }

  /** Installs, then runs the daemon's start; settles once both did, whether they served or failed. */
  async start(): Promise<void> {
    this.ports.changed();
    try {
      await this.#start();
    } finally {
      this.#settle();
      this.ports.changed();
    }
  }

  /** Whether the tree differs from the commit; then the setup says where and why, and nothing runs. */
  async #changed(by: "git" | "install"): Promise<boolean> {
    const { mode, root, log } = this.ports;
    let path: RelativePath | null;
    try {
      path = (await mode.worktrees.check?.(root)) ?? null;
    } catch (error) {
      const text = error instanceof Error ? error.message : String(error);
      this.#set({ phase: "failed", text: `the check against the commit failed: ${text}` });
      return true;
    }
    if (path === null) return false;
    log(`the commit worktree does not hold ${path} as the commit does (${by}); nothing runs here`);
    this.#set({ phase: "changed", path, by });
    return true;
  }

  #set(setup: CommitSetup): void {
    this.#setup = setup;
    this.ports.changed();
  }

  /**
   * Row 023-94 (issue #329): the start is an explicit request. A commit
   * worktree is a clean checkout with no watcher, so neither an edit nor a
   * dirty path ever opens a runner deferred by a dormant remote (spec 026
   * D14) or by a policy with no test group at `edit` or `pause` (D1): the
   * start wakes the remote, opens every runner and runs the owed baseline,
   * and setup reads `starting` until that ended. A wake that lists nothing
   * (a stack waiting for a lease, a remote refused or lost) still ends the
   * setup; the asks read why from the remote's summary.
   */
  async #openRunners(): Promise<void> {
    const scheduler = this.ports.scheduler();
    try {
      await scheduler?.openRunners?.();
      this.#openFailed = null;
    } catch (error) {
      // Review 0.1.675 S1: kept for the readers until a later try succeeds; the setup stays ready.
      this.#openFailed = error instanceof Error ? error.message : String(error);
      this.ports.log(`the commit daemon could not open its runners: ${this.#openFailed}`);
    }
    this.ports.changed();
  }

  async #start(): Promise<void> {
    const { mode, root, log } = this.ports;
    // Row 023-40c (row 023-07's whole-checkout check): git's own checkout rules, before the install.
    if (await this.#changed("git")) return;
    let failed: string | null;
    try {
      failed = (await mode.worktrees.install?.(root)) ?? null;
    } catch (error) {
      failed = error instanceof Error ? error.message : String(error);
    }
    if (failed !== null) {
      log(`the commit worktree's setup failed: ${failed}`);
      this.#set({ phase: "failed", text: `install: ${failed}` });
      return;
    }
    if (await this.#changed("install")) return;
    this.#set({ phase: "starting" });
    try {
      await this.ports.run();
      await this.#openRunners();
    } finally {
      this.#setup =
        this.ports.scheduler() === null
          ? { phase: "failed", text: "the daemon did not start its scheduler; squeal ps shows it" }
          : { phase: "ready" };
    }
  }
}

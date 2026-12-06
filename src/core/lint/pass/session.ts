import type { ObjectFormat } from "../../hash/blob.js";
import type { RelativePath, RevisionNumber } from "../../types/common.js";
import type { FileHash } from "../../types/keys.js";
import type { LintTool } from "../../types/lint.js";
import { type Disagreement, disagreement, readClosure } from "./held.js";
import type { KeyInputs } from "./keys.js";
import type {
  LintEnvironment,
  LintHeld,
  LintOff,
  LintProvider,
  LintRefresh,
  LintSnapshot,
} from "./provider.js";
import { higher, isConfigOf, isInstall, mayTurnOn, refreshOf } from "./refresh.js";
import type { Unlisted } from "./unlisted.js";

/** Refreshes one pass may run: inputs that move during each make another. */
const ROUNDS = 3;

/** What a pass keys with: the provider's snapshot and the install fingerprint (D5). */
export interface Ready {
  readonly provider: LintProvider;
  readonly snapshot: LintSnapshot;
  readonly installed: string;
  /** Program files TypeScript holds at other bytes than the keys': the next lint call feeds them. */
  readonly feed: readonly RelativePath[];
}

/**
 * The worker still held other bytes than the keys after `ROUNDS`
 * refreshes: the pass keys nothing and looks again. The refresh they call
 * for is due then.
 */
export interface Moving {
  readonly moving: readonly RelativePath[];
  readonly feed: readonly RelativePath[];
}

/**
 * Row 017-41: the provider's load timed out twice in a row (D3's start
 * budget). The pass marks its files `unknown` with the reason; the load
 * is tried again after a config or package change, or in a new session.
 */
export interface Hung {
  readonly hung: string;
}

/**
 * Row 017-41 (review 0.1.762 B1): the provider's load timed out once. The
 * pass marks the tool's files `pending` and looks again soon, when the
 * load is tried again.
 */
export interface Reloading {
  readonly reloading: string;
}

/** A load the start budget ended: the provider rejects with `timedOut` set (`ThreadTimeout`). */
const timedOut = (error: unknown): error is Error =>
  error instanceof Error && (error as { timedOut?: unknown }).timedOut === true;

/** The listing at the pass's revision, as the session reads it (wave 1.7). */
export interface Listing {
  /** A listed file's blob; `null` for a path the listing does not hold. */
  readonly blobOf: (path: RelativePath) => FileHash | null;
  /** The listed files the program segment holds, once a key holds it; `null` while none does (P3). */
  readonly segment: () => ((path: RelativePath) => boolean) | null;
}

const same = (a: LintHeld | undefined, b: LintHeld | undefined) =>
  JSON.stringify(a) === JSON.stringify(b);

/**
 * The provider's life in the pass (D3, D9): opened at the first pass that
 * needs it, refreshed as each pass's changes say, and closed when it turns
 * itself off. Off, it opens again only after a revision changes a path
 * `mayTurnOn` names. A load that times out is closed and tried again at
 * the next pass; a second in a row is `Hung` until such a path changes
 * (row 017-41: timeouts never turn it off).
 */
export class ProviderSession {
  #provider: LintProvider | null = null;
  #snapshot: LintSnapshot | null = null;
  #installed = "none";
  #off: { readonly reason: string; readonly revision: RevisionNumber } | null = null;
  /** Row 017-41: loads that timed out in a row, and the second's reason once it is `Hung`. */
  #timeouts = 0;
  #hung: { readonly reason: string; readonly revision: RevisionNumber } | null = null;
  /** The refresh a pass that ended `Moving` left due. */
  #due: LintRefresh | null = null;
  #listing: Listing = { blobOf: () => null, segment: () => null };
  /** Paths a rule or a module held at other bytes after a lint call: a new thread reads them (P2). */
  readonly #stuck = new Set<RelativePath>();
  /** What the last pass that ended `Moving` disagreed on; the same again is no edit. */
  #lastMoving: string | null = null;
  /** Paths whose disagreement refreshes did not move, at the blob it was seen at. */
  readonly #settled = new Map<RelativePath, FileHash | null>();
  /** Closure paths a lint call of this thread read first (row 017-29). */
  readonly #readByLint = new Set<RelativePath>();
  /** The cursor's closure joined at an open while its inputs stand (row 017-31); a config or thread refresh drops it. */
  readonly #seeded = new Set<RelativePath>();

  constructor(
    private readonly factory: () => LintProvider,
    private readonly installed: () => Promise<string>,
    private readonly unlisted: Unlisted,
    private readonly format: ObjectFormat = "sha1",
    private readonly tool: LintTool = "eslint",
  ) {}

  /** Why it is off, or `null`. */
  get off(): string | null {
    return this.#off?.reason ?? null;
  }

  /**
   * The provider ready to key and lint at `latest`, given the paths
   * changed since the last keying (`since`), or why it is off. Before any
   * lookup, the key inputs the listing does not hold are read on disk
   * (`Unlisted`), each path the worker holds is compared with the pass's
   * blob (P1), and the refresh the disagreements and the revisions' paths
   * call for runs (`refreshOf`). Each refresh may bring new inputs or race
   * an edit: they are compared again, up to `ROUNDS` refreshes. `recorded`
   * is the cursor's inputs record, seeded into a new provider (`#seed`).
   */
  async ready(
    changed: (since: RevisionNumber) => readonly RelativePath[],
    since: RevisionNumber,
    latest: RevisionNumber,
    listing: Listing,
    recorded: KeyInputs["files"] | null = null,
  ): Promise<Ready | LintOff | Moving | Reloading | Hung> {
    this.#listing = listing;
    if (this.#off !== null && !changed(this.#off.revision).some((p) => mayTurnOn(p, this.tool))) {
      return { off: this.#off.reason };
    }
    if (this.#hung !== null) {
      if (!changed(this.#hung.revision).some((p) => mayTurnOn(p, this.tool))) {
        return { hung: this.#hung.reason };
      }
      this.#hung = null;
      this.#timeouts = 0;
    }
    try {
      const ready = await this.#readyNow(changed, since, latest, recorded);
      this.#timeouts = 0;
      return ready;
    } catch (error) {
      if (!timedOut(error)) throw error;
      await this.close().catch(() => {});
      // Once: the pass looks again soon and loads it again.
      if (++this.#timeouts < 2) return { reloading: error.message };
      this.#hung = { reason: error.message, revision: latest };
      return { hung: error.message };
    }
  }

  async #readyNow(
    changed: (since: RevisionNumber) => readonly RelativePath[],
    since: RevisionNumber,
    latest: RevisionNumber,
    recorded: KeyInputs["files"] | null,
  ): Promise<Ready | LintOff | Moving> {
    if (this.#provider !== null) return this.#settle(changed(since), latest);
    const off = await this.#open(latest);
    if (off !== null) return off;
    if (recorded !== null) this.#seed(recorded, changed(since));
    return this.#settle([], latest);
  }

  /**
   * Row 017-31 (Option P): a new provider's thread has read none of the
   * inputs lint calls read lazily, so its closure lacks them and the
   * environment moves at every restart. While no config or install path
   * changed since the cursor and every input its keys hold is at the bytes
   * they hold, the cursor's closure joins the snapshot: the keys equal the
   * cursor's. A key that holds an input its lint did not read is
   * conservative. The joined paths are not `readByLint`: no lint call of
   * this thread read them.
   */
  #seed(recorded: KeyInputs["files"], revised: readonly RelativePath[]): void {
    const snapshot = this.#snapshot as LintSnapshot;
    const isConfig = isConfigOf(this.tool);
    if (revised.some((p) => isConfig(p) || isInstall(p))) return;
    const listed = (path: RelativePath) => this.#listing.blobOf(path) !== null;
    this.unlisted.read(
      recorded.map(([path]) => path),
      listed,
    );
    if (recorded.some(([path, blob]) => this.blobOf(path) !== blob)) return;
    const configs = new Set(snapshot.declaration.configFiles);
    for (const [path] of recorded) if (!configs.has(path)) this.#seeded.add(path);
    this.#snapshot = this.#extend(snapshot);
  }

  /** The compares and refreshes of `ready`, from the revisions' `paths`. */
  async #settle(
    revised: readonly RelativePath[],
    latest: RevisionNumber,
  ): Promise<Ready | LintOff | Moving> {
    const feed = new Set<RelativePath>();
    let paths = revised;
    /** What the worker held of each loaded file it disagreed on, before a refresh below `thread`. */
    let before: ReadonlyMap<RelativePath, LintHeld | undefined> | null = null;
    for (let round = 0; ; round++) {
      const snapshot = this.#snapshot as LintSnapshot;
      const seen = this.#look(snapshot);
      for (const path of seen.feed) feed.add(path);
      let level = higher(refreshOf(paths, seen, snapshot), this.#due);
      // A refresh that did not replace what the worker held, or a lint that did not, calls for a new thread.
      const kept = seen.loaded.some(
        (p) => before?.has(p) && same(before.get(p), snapshot.held?.get(p)),
      );
      if (kept || seen.others.some((p) => this.#stuck.has(p))) level = "thread";
      if (level === null) {
        this.#lastMoving = null;
        return { ...this.#ready(), feed: [...feed] };
      }
      if (round === ROUNDS) {
        this.#due = level;
        const moving = [...seen.loaded, ...seen.renew, ...seen.others, ...seen.walked];
        this.#settles(moving, snapshot);
        return { moving, feed: [...feed] };
      }
      const off = await this.#refresh(level, latest);
      if (off !== null) return off;
      this.#due = null;
      if (level === "thread") this.#stuck.clear();
      before =
        level === "thread" ? null : new Map(seen.loaded.map((p) => [p, snapshot.held?.get(p)]));
      paths = [];
    }
  }

  /** P1 over `snapshot`, its unlisted inputs read on disk first. */
  #look(snapshot: LintSnapshot): Disagreement {
    const { declaration, closure, program, held, walked, lookups } = snapshot;
    const inputs = [...declaration.configFiles, ...closure, ...program];
    const listed = (path: RelativePath) => this.#listing.blobOf(path) !== null;
    this.unlisted.read([...inputs, ...(held?.keys() ?? []), ...(walked?.keys() ?? [])], listed);
    const seen = disagreement(snapshot, this.blobOf, (path, blob) => this.settled(path, blob));
    return { ...seen, lookups: this.unlisted.movedFrom(lookups ?? new Map()) };
  }

  /** A path's blob as this pass keys it: the listing's, or the disk's outside it. */
  readonly blobOf = (path: RelativePath): FileHash | null =>
    this.#listing.blobOf(path) ?? this.unlisted.blobOf(path) ?? null;

  /** Whether refreshes left `path` disagreeing at `blob` twice: the keys that hold it store nothing. */
  settled(path: RelativePath, blob: FileHash | null): boolean {
    if (!this.#settled.has(path)) return false;
    if (this.#settled.get(path) === blob) return true;
    this.#settled.delete(path);
    return false;
  }

  /** A pass ends `Moving` on `paths`; the same disagreement as the last one's is settled. */
  #settles(paths: readonly RelativePath[], snapshot: LintSnapshot): void {
    const blobs = paths.map((p) => [
      p,
      this.blobOf(p),
      snapshot.held?.get(p),
      snapshot.walked?.get(p),
    ]);
    const sign = JSON.stringify(blobs);
    if (sign === this.#lastMoving)
      for (const path of paths) this.#settled.set(path, this.blobOf(path));
    this.#lastMoving = sign;
  }

  /** P2 found paths a rule or a module held at other bytes after a lint call. */
  stuck(paths: readonly RelativePath[]): void {
    for (const path of paths) this.#stuck.add(path);
  }

  /**
   * A lint report's environment is the one the next keys hold, its reads in
   * the closure (P3). The closure paths it adds were read first by a lint
   * call (row 017-29); a closure that lost a path is another thread's,
   * whose reads start again.
   */
  observe(environment: LintEnvironment): LintEnvironment {
    if (this.#snapshot === null) return environment;
    const before = this.#snapshot.closure;
    this.#snapshot = this.#extend({ ...this.#snapshot, ...environmentOf(environment) });
    const after = new Set(this.#snapshot.closure);
    if (before.some((path) => !after.has(path))) this.#readByLint.clear();
    for (const path of before) after.delete(path);
    for (const path of after) this.#readByLint.add(path);
    return this.#snapshot;
  }

  /**
   * Row 017-29: the closure paths a lint call of this thread read first. A
   * keying adds them to the keys without moving the keys of the checks
   * judged before them (`rekey.ts`). A new thread empties it.
   */
  get readByLint(): ReadonlySet<RelativePath> {
    return this.#readByLint;
  }

  /** The provider turned itself off at `latest` (D9): it is closed, and the reason kept. */
  async turnOff(reason: string, latest: RevisionNumber): Promise<LintOff> {
    this.#off = { reason, revision: latest };
    await this.close();
    return { off: reason };
  }

  /** Closes the provider; the next `ready` opens a new one. */
  async close(): Promise<void> {
    const provider = this.#provider;
    this.#provider = null;
    this.#snapshot = null;
    await provider?.close();
  }

  /** A new provider: a new thread, which holds nothing yet. `null` once open. */
  async #open(latest: RevisionNumber): Promise<LintOff | null> {
    const provider = this.factory();
    this.#provider = provider;
    this.#off = null;
    this.#due = null;
    this.#stuck.clear();
    this.#settled.clear();
    this.#readByLint.clear();
    this.#seeded.clear();
    this.#lastMoving = null;
    const opened = await provider.open(this.format);
    if ("off" in opened) return this.turnOff(opened.off, latest);
    return this.#refresh("none", latest, true);
  }

  /** The install fingerprint is read again when the provider opens and at a thread refresh. */
  async #refresh(
    level: LintRefresh,
    latest: RevisionNumber,
    opened = false,
  ): Promise<LintOff | null> {
    const provider = this.#provider as LintProvider;
    const snapshot = await provider.refresh(level);
    if ("off" in snapshot) return this.turnOff(snapshot.off, latest);
    if (level !== "none") this.#seeded.clear();
    if (level === "thread") this.#readByLint.clear();
    this.#snapshot = this.#extend(snapshot);
    if (opened || level === "thread") this.#installed = await this.installed();
    return null;
  }

  /** `snapshot` with the files the worker used that no key holds, and the seeded ones, in its closure (P3). */
  #extend(snapshot: LintSnapshot): LintSnapshot {
    const joined = [...readClosure(snapshot, this.#listing.segment()), ...this.#seeded];
    if (joined.length === 0) return snapshot;
    return { ...snapshot, closure: [...new Set([...snapshot.closure, ...joined])].sort() };
  }

  #ready(): Omit<Ready, "feed"> {
    return {
      provider: this.#provider as LintProvider,
      snapshot: this.#snapshot as LintSnapshot,
      installed: this.#installed,
    };
  }
}

/** A report's environment alone, without its results. */
function environmentOf(report: LintEnvironment): LintEnvironment {
  const { closure, packages, program, env, held, walked, lookups } = report;
  return {
    closure,
    packages,
    program,
    env,
    ...(held === undefined ? {} : { held }),
    ...(walked === undefined ? {} : { walked }),
    ...(lookups === undefined ? {} : { lookups }),
  };
}

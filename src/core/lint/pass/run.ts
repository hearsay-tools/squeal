import type { EpochMs, RelativePath, RevisionNumber } from "../../types/common.js";
import type { FileHash } from "../../types/keys.js";
import type { LintTool } from "../../types/lint.js";
import type { Policy } from "../../types/policy.js";
import type { LintStore } from "../store/types.js";
import { type MomentHold, momentHold } from "./commit-entry.js";
import { Keyer } from "./keyer.js";
import { holdsBlob, type KeyInputs } from "./keys.js";
import { failLoad, type LoadContext, waitLoad } from "./load.js";
import { lintParts, type PartsEnd } from "./parts.js";
import type { LintOff } from "./provider.js";
import {
  type LintCursor,
  lintScope,
  readCursor,
  readInputs,
  readProgram,
  writeOff,
} from "./records.js";
import { type Rekeyed, rekey } from "./rekey.js";
import type { Hung, Listing, ProviderSession, Reloading } from "./session.js";
import type { LintPassOptions, LintPassReport, LintSource, LintSourceFile } from "./types.js";
import type { Unlisted } from "./unlisted.js";

/**
 * Inputs the worker still held at other bytes, through a pass's refreshes
 * or after a lint call, are compared again after this.
 */
const MOVING_RECHECK_MS = 1_000;

/**
 * Key inputs looked up in the listing one by one before it is read whole
 * instead. Each lookup costs about 5 µs, the whole listing of 2300 files
 * about 4 ms (017-04's notes, wave 1.6).
 */
const POINT_LOOKUPS = 64;

/** What one pass works with beside the daemon's options. */
export interface PassState {
  /** The pass's tool (D11). */
  readonly tool: LintTool;
  readonly store: LintStore;
  readonly policy: Policy;
  readonly session: ProviderSession;
  /** The key inputs outside the listing, read on disk at each pass (wave 1.6). */
  readonly unlisted: Unlisted;
  readonly nodeMajor: number;
  /** Changed program files not yet fed to the worker (D5). */
  readonly feed: Set<RelativePath>;
  readonly now: () => EpochMs;
  readonly interrupted: () => boolean;
  /** Row 019-35: called after each record the pass stores (`LintPassOptions.onRecorded`). */
  readonly recorded: () => void;
}

/** When the pass should look again, and whether a report grew the closure or the program. */
export interface PassEnd {
  readonly wakeAt: EpochMs | null;
  readonly grew: boolean;
}

/**
 * Spec 017 D7, one pass at the latest revision: the provider made ready
 * (D4) with the unlisted inputs read on disk, the keys of what changed
 * looked up (steps 1 to 3), then the pending files linted in parts (step
 * 4). The provider's off reason is kept for status (D9).
 */
export async function runLintPass(options: LintPassOptions, state: PassState): Promise<PassEnd> {
  const { worktreeId } = options;
  const { store, session, now, tool, recorded } = state;
  const scope = lintScope(worktreeId, tool);
  const { source, blobOf } = onePass(options.source);
  const latest = source.latestRevision();
  const cursor = readCursor(store.meta, scope);
  const since = cursor?.revision ?? latest;
  const changed = (after: number) => (after >= latest ? [] : source.changedPaths(after, latest));
  const listing: Listing = {
    blobOf,
    segment: () => {
      const record = readProgram(store.meta, scope);
      if (record.files.length === 0) return null;
      const extensions = new Set(record.extensions);
      return (path) => blobOf(path) !== null && holdsBlob(path, extensions);
    },
  };
  const ready = await session.ready(changed, since, latest, listing, seedOf(store, scope, cursor));
  writeOff(store.meta, scope, "off" in ready ? ready.off : null, tool);
  if (keysNothing(ready)) return unready({ worktreeId, ...state }, ready, latest, changed(since));
  for (const path of ready.feed) state.feed.add(path);
  if ("moving" in ready) return { wakeAt: now() + MOVING_RECHECK_MS, grew: false };
  const basis = {
    snapshot: ready.snapshot,
    installed: ready.installed,
    nodeMajor: state.nodeMajor,
  };
  const extensions = new Set(readProgram(store.meta, scope).extensions);
  const keyer = new Keyer(basis, ready.provider, source, state.unlisted, extensions);
  const lint = state.policy.lint;
  const readByLint = session.readByLint;
  const { onKeying } = options;
  const keying = { worktreeId, tool, store, source, lint, now, recorded, readByLint, onKeying };
  const keyed = await rekey(keying, keyer, latest);
  for (const path of keyed?.feed ?? []) state.feed.add(path);
  // Spec 019 D1, D5 step 1 (rows 019-22, 019-45): a lint group at `pause`, `stop` or `commit`
  // lints what its moment or a request released only.
  const hold = momentHold(store, worktreeId, tool, state.policy, blobOf, options.pauseIn, now);
  const parts = await lintParts(
    {
      worktreeId,
      tool,
      held: hold.held,
      root: options.root,
      format: options.format,
      store,
      source,
      session,
      latest,
      now,
      capacity: options.capacity ?? (() => null),
      idleIn: options.idleIn ?? (() => 0),
      interrupted: state.interrupted,
      first: keyed?.first ?? new Set(),
      feed: state.feed,
      recorded,
    },
    keyer,
  );
  if (parts.off !== null) writeOff(store.meta, scope, parts.off, tool);
  if (keyed !== null || parts.linted > 0 || parts.hits > 0) {
    options.onPass?.(reportOf(latest, keyed, parts));
  }
  return { wakeAt: wakeOf(parts, hold, now()), grew: parts.grew };
}

/** The provider is off (D9), or its load timed out (row 017-41): the pass keys nothing. */
const keysNothing = (ready: Awaited<ReturnType<ProviderSession["ready"]>>): ready is Unready =>
  "off" in ready || "reloading" in ready || "hung" in ready;

type Unready = LintOff | Reloading | Hung;

/**
 * A pass that keys nothing. Off, it waits for a path that may turn it on.
 * Row 017-41: a load that timed out once leaves the files pending and is
 * tried again soon; twice in a row, they read unknown and a config or
 * package change tries again.
 */
function unready(
  ctx: LoadContext,
  ready: Unready,
  latest: RevisionNumber,
  changed: readonly RelativePath[],
): PassEnd {
  if ("reloading" in ready) {
    waitLoad(ctx, latest, changed);
    return { wakeAt: ctx.now() + MOVING_RECHECK_MS, grew: false };
  }
  if ("hung" in ready) failLoad(ctx, latest, ready.hung);
  return { wakeAt: null, grew: false };
}

/** Row 017-31: the inputs the cursor's keys hold, which a new provider's closure joins while they stand. */
function seedOf(
  store: LintStore,
  scope: string,
  cursor: LintCursor | null,
): KeyInputs["files"] | null {
  const inputs = readInputs(store.meta, scope);
  return inputs !== null && inputs.environment === cursor?.environment ? inputs.files : null;
}

/**
 * When the pass looks again: soon after a lint call whose worker held other
 * bytes than its keys, which stored nothing for them; else at the parts'
 * wake or, while a path waits for the agent's pause (row 019-45), when that
 * may come, whichever is sooner.
 */
function wakeOf(parts: PartsEnd, hold: MomentHold, now: EpochMs): EpochMs | null {
  if (parts.spoiled) return now + MOVING_RECHECK_MS;
  const pause = hold.pauseIn === null ? null : now + hold.pauseIn;
  if (pause === null || parts.wakeAt === null) return pause ?? parts.wakeAt;
  return Math.min(pause, parts.wakeAt);
}

/**
 * `source` with its listing read at most once in the pass, shared by the
 * unlisted inputs' check and the keys, and a listed path's blob: a
 * config's few inputs are looked up one by one, a program's many in the
 * listing, which the program segment reads anyway.
 */
function onePass(source: LintSource): {
  readonly source: LintSource;
  readonly blobOf: (path: RelativePath) => FileHash | null;
} {
  let files: readonly LintSourceFile[] | null = null;
  let blobs: ReadonlyMap<RelativePath, FileHash> | null = null;
  let lookups = 0;
  const list = () => {
    files ??= source.files();
    return files;
  };
  return {
    source: {
      latestRevision: () => source.latestRevision(),
      changedPaths: (after, upTo) => source.changedPaths(after, upTo),
      file: (path) => source.file(path),
      files: list,
      ignored: () => source.ignored(),
    },
    blobOf: (path) => {
      if (blobs === null && ++lookups <= POINT_LOOKUPS) return source.file(path)?.hash ?? null;
      blobs ??= new Map(list().map((f) => [f.path, f.hash]));
      return blobs.get(path) ?? null;
    },
  };
}

/** What the pass did: its keying's counts and its parts'. */
function reportOf(latest: RevisionNumber, keyed: Rekeyed | null, parts: PartsEnd): LintPassReport {
  return {
    revision: latest,
    mode: keyed?.mode ?? "edit",
    keyed: keyed?.keyed ?? 0,
    hits: (keyed?.hits ?? 0) + parts.hits,
    linted: parts.linted,
    stale: keyed?.stale ?? 0,
    transitions: (keyed?.transitions ?? 0) + parts.transitions,
  };
}

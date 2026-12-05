import { testFileId } from "../keys/reverse-index.js";
import type { CommitAskState } from "../types/commit-ask.js";
import type { RelativePath, WorktreeId } from "../types/common.js";
import type { Store } from "../types/store.js";
import type { TestFileKeyRecord } from "../types/store-records.js";
import type { DaemonFacts } from "./daemon.js";
import {
  type DaemonListing,
  listingOf,
  type OutageOf,
  recordsOf,
  refusalMap,
  unlistedOf,
} from "./daemon-store.js";
import type { FileAskError, FileFacts, SideFacts, SideRecord, SideSetup } from "./facts.js";

/*
 * Spec 023 (card 3, row 023-100): commit-daemon fact gatherers for proof's
 * green side. Split into two typed entry points by read moment so no caller
 * builds a stand-in `DaemonAsked` or passes a mode switch:
 * - `daemonOpenFacts`: setup, Moment-2 open listing (`DaemonListing`), D4.9
 *   needs, and Moment-6 incomplete-listing diagnostics.
 * - `daemonWaitedFacts`: Moment-5 post-wait live rows, the ask as it stands
 *   (or a terminal ask / budget), and post-wait pending/kept facts.
 */

/** Listing snapshot accepted by `daemonOpenFacts` (`DaemonListing` satisfies this). */
export interface OpenListingSnapshot {
  readonly rows: readonly TestFileKeyRecord[];
  readonly closureNotStored?: ReadonlySet<string>;
  readonly records?: ReadonlyMap<string, readonly SideRecord[]>;
}

export interface DaemonOpenFactsInput {
  readonly commit: string;
  readonly treeId: WorktreeId | null;
  /** Moment-2 listing snapshot (`DaemonListing`); omit before listing (pass `rows` instead). */
  readonly listing?: OpenListingSnapshot;
  /** Fallback row snapshot when `listing` was not read (e.g. setup failed before open). */
  readonly rows?: readonly TestFileKeyRecord[];
  /** Setup as `readyTree` or `greenNeeds` read it; defaults to `{ phase: "ready" }`. */
  readonly setup?: SideSetup;
  /** Call's own D4.9 needs check (`testFileId` -> path git does not hold). */
  readonly needs?: ReadonlyMap<string, RelativePath>;
  /**
   * Row 023-108 (row 023-70): the files whose closure lists a folder (`testFileId` -> the
   * daemon's reason), which hold only the commit worktree's result (`FileFacts.ownOnly`).
   */
  readonly ownOnly?: ReadonlyMap<string, string>;
  /** Moment-6 open-runner failure from `commitRead`, for an incomplete listing. */
  readonly openFailed?: string;
  /** Remote-outage reader for an incomplete listing (`listingOutage` from `src/cli`). */
  readonly outageOf?: OutageOf;
}

export interface DaemonWaitedFactsInput {
  readonly commit: string;
  readonly treeId: WorktreeId;
  /** Moment-5 live row snapshot read after the wait. */
  readonly rows: readonly TestFileKeyRecord[];
  /** The ask as it stands after the wait, when `askGreen` did not end terminally. */
  readonly own?: CommitAskState;
  /** Terminal pre-ask budget (`askGreen` saw the deadline passed). */
  readonly terminalBudget?: boolean;
  /** Terminal ask refusal, failure, or missing ask (`askGreen`). */
  readonly terminalAsk?: FileAskError;
}

export type { DaemonListing };

/**
 * Gather proof's green-side facts at setup, open listing, needs, or blocked
 * diagnostics. States `setupCovers: "every file"` and `stored: "any"` itself;
 * never drops rows or records to force precedence.
 */
export function daemonOpenFacts(main: Store | null, input: DaemonOpenFactsInput): DaemonFacts {
  const { treeId } = input;
  const rows = input.listing?.rows ?? input.rows ?? [];
  const byId = new Map(rows.map((row) => [testFileId(row.testFile), row]));
  const lateRows = main === null || treeId === null ? [] : main.testFileKeys.list(treeId);
  const unlisted =
    main === null || treeId === null
      ? undefined
      : unlistedOf(main, treeId, lateRows, input.openFailed, input.outageOf);
  const side: SideFacts = {
    source: "daemon",
    commit: input.commit,
    setup: input.setup ?? { phase: "ready" },
    setupCovers: "every file",
    ...(unlisted === undefined ? {} : { unlisted }),
    selection: false,
    stored: "any",
  };
  return {
    side,
    file: (ref): FileFacts => {
      const fileId = testFileId(ref);
      const row = byId.get(fileId);
      const closureMissing = input.listing?.closureNotStored?.has(fileId) === true;
      const needs = input.needs?.get(fileId);
      const only = input.ownOnly?.get(fileId);
      const records =
        input.listing?.records !== undefined
          ? row?.key != null
            ? (input.listing.records.get(fileId) ?? [])
            : undefined
          : recordsOf(main, treeId, ref, row);
      return {
        inCommit: true,
        listing: listingOf(row, "open", false),
        ...(closureMissing ? { closureNotStored: true } : {}),
        ...(needs === undefined ? {} : { needs }),
        ...(only === undefined ? {} : { ownOnly: only }),
        ...(records === undefined ? {} : { records }),
        queued: false,
      };
    },
  };
}

/**
 * Gather proof's green-side facts after the ask and wait (`runGreen`). Always
 * gathers live rows and records beside any terminal ask or budget so `decide`
 * orders terminal failures first (review 0.1.682 B2).
 */
export function daemonWaitedFacts(main: Store | null, input: DaemonWaitedFactsInput): DaemonFacts {
  const { treeId, own } = input;
  const byId = new Map(input.rows.map((row) => [testFileId(row.testFile), row]));
  const asks = own === undefined ? [] : [own];
  const queued = new Set((own?.files ?? []).map(testFileId));
  const refused = refusalMap(asks, (a) => a.refused);
  const ownOnly = refusalMap(asks, (a) => a.ownOnly);
  const askNotQueued = own !== undefined && own.phase !== "queued";
  const side: SideFacts = {
    source: "daemon",
    commit: input.commit,
    setup: { phase: "ready" },
    setupCovers: "every file",
    selection: false,
    stored: "any",
  };
  return {
    side,
    file: (ref): FileFacts => {
      const fileId = testFileId(ref);
      const row = byId.get(fileId);
      const daemonRefused = refused.get(fileId);
      const only = ownOnly.get(fileId);
      const records = recordsOf(main, treeId, ref, row);
      const pending = askNotQueued ? "queued" : (row?.pending ?? undefined);
      const kept = row?.key != null ? ({ kind: "no result", key: row.key } as const) : undefined;
      return {
        inCommit: true,
        listing: listingOf(row, "read", true),
        ...(daemonRefused === undefined ? {} : { daemonRefused }),
        ...(only === undefined ? {} : { ownOnly: only }),
        ...(records === undefined ? {} : { records }),
        ...(input.terminalBudget === true ? { terminalBudget: true } : {}),
        ...(input.terminalAsk === undefined ? {} : { terminalAsk: input.terminalAsk }),
        ...(pending === undefined ? {} : { pending }),
        ...(kept === undefined ? {} : { kept }),
        queued: queued.has(fileId),
      };
    },
  };
}

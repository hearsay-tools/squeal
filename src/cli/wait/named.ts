import { selects } from "../../core/commit/at-keys-narrow.js";
import { worktreeIdFor } from "../../core/fs/git-layout.js";
import { testFileId } from "../../core/keys/reverse-index.js";
import { daemonLiveness } from "../../core/presence/heartbeat.js";
import type { DownReason, WaitLiveness } from "../../core/presence/wait.js";
import { buildSnapshotWithReads } from "../../core/status/snapshot.js";
import { pauseOnlyIds, readNamedFiles } from "../../core/status/standing.js";
import type { AbsolutePath, EpochMs, RelativePath } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import type { FileClasses } from "../../core/types/verdict.js";
import { answersOf, countsOf, resultOf } from "../../core/verdict/decide.js";
import { readingOf, readSelected } from "../../core/verdict/reads.js";
import { unlistedHolds, withUnlisted } from "../named-listing.js";
import {
  folderPath,
  type NamedSelection,
  selectNamedFiles,
  sourcePaths,
  worktreePath,
} from "../named-selection.js";
import { unseenEdits } from "../status-stale.js";
import { type DaemonSync, SYNC_POLL_MS, type SyncState, syncedReaders } from "../status-sync.js";
import { unseenField, unseenReaders } from "../status-unseen.js";
import { heldOutcome, WaitAsks } from "../status-wait-ask.js";
import { askNamedRuns } from "../status-wait-ask-store.js";
import {
  CheckUsageError,
  checkUsage,
  focusOf,
  focusOutcome,
  wholeFileReasons,
} from "../status-wait-focus.js";
import { leftGroupsOf } from "../status-wait-groups.js";
import { endOf } from "../status-wait-paths.js";
import { type FocusReply, focusNamed, promoteNamed } from "../status-wait-promote.js";
import { StoredClosures } from "../stored-closures.js";
import { fixedSelection, holdOfWait, withPartial } from "../verdict.js";
import { type DaemonWatch, lockedOf } from "../wait-liveness.js";
import { decideStatusWait } from "./decide.js";
import { KeptSelected } from "./kept-selected.js";
import { lintDecided, lintField, namedLintReads } from "./named-lint.js";
import type { NamedWaitEnded, NamedWaitOptions } from "./named-types.js";
import { judgeWait } from "./presence.js";
import {
  currentIds,
  type DirectImporters,
  directImportersOf,
  directPromotion,
  type PromotedWaitFiles,
  promotionField,
} from "./promotion.js";
import { watchOf } from "./socket.js";
import { type Decided, STATUS_WAITS, type StatusRecord } from "./status-table.js";
import { fallbackOf, selectionReady } from "./synced.js";
import { heldByUnboundStack } from "./unbound.js";
import type { PollStep, StatusPoll } from "./wait.js";

/*
 * Row 011-331: the reads of the named wait (`status <path> --wait`), moved
 * from `status-wait-paths.ts` as they were; its row of `STATUS_WAITS`
 * decides each read, and `pollStatus` polls.
 */

const ROW = STATUS_WAITS.named;

/**
 * The outcome of a read whose selection is decided, `null` while a file it
 * holds for is pending. Row 011-63 (gh-59, the human 2026-10-21): a path that
 * selects nothing ends the wait only when no path selects a file, so the
 * files the others select keep their promotion and give their verdict.
 */
export function decidedOutcome(
  selection: NamedSelection,
  held: readonly TestFileRef[],
  classes: FileClasses,
): "settled" | "unmatched" | "slow" | null {
  if (selection.files.length === 0) return "unmatched";
  if (held.length === 0) return "slow";
  return classes.byClass.pending === 0 && !classes.unlisted ? "settled" : null;
}

/**
 * The named wait's poll (its contract is `waitForNamed`'s): each read in
 * the store's transaction as before the move; the row decides, and the hold
 * is read only when its chain reaches it. Asking runs and a usage error
 * are acts the loop runs after the read's transaction.
 */
export function namedPoll(
  cwd: AbsolutePath,
  paths: readonly string[],
  options: NamedWaitOptions,
): StatusPoll<NamedWaitEnded> {
  // The deadline on the store's clock, for the promotion's lifetime and the last read (row 011-63).
  const deadline = options.now() + options.timeoutMs;
  let sync: DaemonSync | undefined;
  let watch: DaemonWatch | undefined;
  let promoted = false;
  let sent: PromotedWaitFiles | undefined;
  let reply: FocusReply | undefined;
  let whole: ReadonlyMap<string, string> | undefined;
  const checks = options.checks ?? [];
  // Row 005-158 (review wave 42 B1): container consent reads the invocation's environment.
  const env = options.env ?? process.env;
  // Row 011-207 (C15): the runs it asked; a focused wait asks none.
  const asks = new WaitAsks(checks.length === 0, options.outageAckMs);
  const promote = options.promote ?? promoteNamed;
  const paused = new Set<string>();
  // Row 011-44: the stored closures, read again only after a closure was written.
  const stored = new StoredClosures();
  // Row 025-48: the selected files' states and key rows, read again only after a state write.
  const keptSelected = new KeptSelected();
  // Row 017-37 (gh-238): the named paths' lint, read once the test files are decided.
  const lintOf = namedLintReads(cwd, paths, deadline, options.now);
  return {
    name: "named",
    sync: () => sync,
    stop: () => watch?.stop?.(),
    read: ({ store, root, commonDir }, final, elapsed): PollStep<NamedWaitEnded> => {
      const id = worktreeIdFor(root);
      const pollMs = Math.min(options.pollMs, SYNC_POLL_MS);
      sync ??= options.sync(root, pollMs, sourcePaths(store, id, root, cwd, paths));
      // Row 011-234: one read of the sync in this transaction, for the selection and the verdict.
      const current = sync.current();
      const readers = syncedReaders(current);
      const selection = selectNamedFiles(store, id, root, cwd, paths, readers, stored, env);
      // Row 011-398 (gh-232): a listing does not hold named test files it cannot change.
      const fixed = fixedSelection(selection.paths);
      // Task 011-42: a poll reads the selected files' states only; the verdict, once it ends.
      const reading = keptSelected.read(store, id, selection.files, fixed);
      const all = countsOf(reading);
      const settled = final || elapsed() >= options.settleMs;
      watch ??= watchOf(id, commonDir, options.downMs);
      const { view: daemon, worktree, at: readAt } = judgeWait(watch, store, id, options.now);
      const record = worktree?.daemon ?? null;
      const judged = readiness(daemon, current, all, settled, checks.length > 0);
      // Row 011-444 (#336): a named path edited on disk since Squeal recorded it decides nothing.
      // Review 0.1.678 B1: with the readers the selection associates with each edited path.
      const unseen = unseenReaders(
        unseenEdits({ store, root, commonDir }, cwd, paths, daemon.state, record),
        selection.files,
        (path) => selectNamedFiles(store, id, root, root, [path], readers, stored, env),
      );
      // Row 023-26 (Q7): a path that selects nothing before the listing is done decides nothing.
      // Spec 026 D14.6 (repair wave 19.5): a dormant listing this wait did not wake decides it.
      const ready =
        judged.ready &&
        unseen.length === 0 &&
        !unlistedHolds(selection.unlisted, current.state === "synced");
      const { covered } = judged;
      if (ready) {
        const open = selection.files.filter((f) => !paused.has(testFileId(f)));
        const liveness = daemonLiveness(record, options.now());
        for (const pid of pauseOnlyIds(store, id, root, open, liveness, options.now())) {
          paused.add(pid);
        }
      }
      const leftForPause = selection.files.filter((f) => paused.has(testFileId(f)));
      const held = selection.files.filter((f) => !paused.has(testFileId(f)));
      const classes =
        leftForPause.length === 0 ? all : countsOf(readSelected(store, id, held, fixed));
      // The files named by their own paths, read once the selection is decided: to promote, or to focus.
      const own =
        ready && (checks.length > 0 || !promoted) ? ownNamedFiles(root, cwd, paths, selection) : [];
      // Row 011-146 (C15): a source path selects no focus (review 0.1.286 B4).
      const usage = checkUsage(checks, ready, own);
      if (usage !== null) {
        return {
          act: async () => {
            throw new CheckUsageError(usage.usage);
          },
        };
      }
      // Row 011-207 (C15): at the first decided read, one run of each named file nothing queues.
      if (ready && !final) {
        const toAsk = asks.toAsk(store, id, own, readAt);
        if (toAsk.length > 0) {
          return {
            act: async () => {
              const ask = options.ask ?? askNamedRuns;
              const within = deadline - options.now();
              // Row 026-58: before the ask, so an outage attempt it starts is later.
              const at = Date.now();
              asks.asked(await ask(root, toAsk, options.asker ?? "", within, options.now), at);
            },
          };
        }
      }
      const untaken = asks.untaken(store, id);
      // Row 026-58 (#333): an outage-held run holds the wait until the daemon asked the remote once.
      const holding = asks.holding(store, id);
      const classed = ready ? decidedOutcome(selection, held, classes) : null;
      // Spec 026 D21.4, D29.2 (row 026-70): files queued behind a stack bound to no pool decide it.
      const unbound =
        ready && classed === null && heldByUnboundStack(store, id, held, classes.byClass.pending);
      const named = heldOutcome(unbound ? "settled" : classed, holding);
      if (checks.length > 0 && ready) whole ??= wholeFileReasons(root, own);
      const focus =
        whole === undefined ? undefined : focusOf(store, id, own, checks, whole, reply, record);
      // Row 011-146 (C15): with `--check`, the focused answers decide too.
      const tested: Decided | null = focusOutcome(named, focus, reply);
      // Row 017-37: a decided read waits on while the pass lints a named path, until the deadline.
      const readLint = () => lintOf(root, commonDir, store);
      const { decided, lint } = lintDecided(tested, final, daemon.state === "alive", readLint);
      const read: StatusRecord = {
        store: "read",
        late: final,
        settled,
        daemon: daemon.state,
        decided,
      };
      let hold: ReturnType<typeof holdOfWait> = null;
      let step = decideStatusWait(ROW, read);
      if (step.kind === "read") {
        // Row 011-73 (C6 as amended 2026-10-21): a held file queued on hold waits for its end.
        hold =
          ready && decided === null
            ? holdOfWait(store, id, () => store.testFileKeys.list(id, held), readAt)
            : null;
        step = decideStatusWait(ROW, { ...read, hold });
      }
      if (step.kind !== "end") {
        // Spec 011 C15: once, at the first read whose selection is decided, beside it.
        if (ready && !promoted) {
          promoted = true;
          // On the clock the daemon adds it to, so the promotion lasts at least to `deadline`. The
          // daemon keeps it until then, so an asked file it queues later joins (row 011-283).
          // Row 024-01 (spec 024 D1): with the files its source paths select, up to a cap.
          const importers = directImportersOf(store, id, stored.walks);
          const current = currentIds(reading);
          const promotion = promotedWaitFiles(root, cwd, paths, selection, importers, current);
          sent = promotion;
          promote(root, promotion.files, deadline - options.now(), {
            wakeCatchUp: promotion.wakeCatchUp,
            selected: promotion.selected,
          });
          const focusing = (focus?.files ?? []).filter((f) => f.whole === undefined);
          if (focus !== undefined && focusing.length > 0) {
            const send = options.focus ?? focusNamed;
            const files = focusing.map((f) => f.testFile);
            void send(root, files, focus.texts, deadline - options.now()).then((answer) => {
              reply = answer;
            });
          }
        }
        return null;
      }
      // Row 011-421 (011-411 follow-up): the verdict and the named files read the snapshot's rows.
      const now = options.now();
      const { snapshot: result, reads } = buildSnapshotWithReads(store, root, now, {
        imports: options.imports ?? "none",
      });
      const answers = answersOf(
        readingOf(store, id, reads, selection.files, fixed, paused),
        new Set(untaken.map((e) => testFileId(e.testFile))),
      );
      // Row 011-63 (gh-51 3): a read at the deadline names what held each file as of
      // its last millisecond, while the promotion this wait sent still held it.
      const standingAt = Math.min(now, deadline - 1) as EpochMs;
      // Review 0.1.578 B3: the snapshot read its holds and slow slot at `now`; a read
      // at `standingAt` before it takes only the rows that do not depend on the time.
      const namedReads =
        standingAt === now
          ? reads
          : { states: reads.states, keys: reads.keys, header: reads.header, runs: reads.runs };
      const files = readNamedFiles(
        store,
        id,
        root,
        selection.files,
        result.daemon,
        standingAt,
        undefined,
        namedReads,
        answers.files,
      );
      const lapse = watch.lapse();
      const outcome = step.outcome as NamedWaitEnded["outcome"];
      // Row 011-401 (gh-242): whether the list may still grow; row 023-26, how long it is unlisted.
      const selected = withUnlisted(
        withPartial(selection, answers.counts, current),
        daemon.state === "down"
          ? undefined
          : { store, worktreeId: id, record, now: options.now(), elapsed },
      );
      const lapseCovered = covered && outcome === "settled";
      return {
        end: {
          outcome,
          selection: selected,
          leftForPause,
          ...leftGroupsOf(root, leftForPause),
          verdict: answers.counts,
          ...(answers.setups.length === 0 ? {} : { setups: answers.setups }),
          answer: resultOf(
            answers.counts,
            endOf({
              outcome,
              revision: answers.counts.revision,
              sync: current,
              selection: selected,
              ...(daemon.state === "lapsed" ? { lapsed: true } : {}),
              ...(lapseCovered ? { lapseCovered: true } : {}),
              ...(focus === undefined ? {} : { focus }),
            }),
          ),
          files,
          result,
          sync: current,
          ...livenessOf(daemon),
          ...(lapseCovered ? { lapseCovered: true as const } : {}),
          ...(lapse === null ? {} : { lapse }),
          ...(hold === null ? {} : { hold }),
          ...(focus === undefined ? {} : { focus }),
          ...lintField(lint, readLint),
          ...asks.ends(store, id),
          ...unseenField(unseen),
          ...promotionField(sent),
        },
      };
    },
  };
}

/**
 * Whether a read decides the selection: the daemon alive, and its pass over
 * the edits made before the wait stored at the results' revision with that
 * revision listed, or, a daemon that cannot sync, the settle time (lessons
 * defect 30; `selectionReady`). A lapsed heartbeat decides nothing: the
 * daemon may be mid-run (004-66). Row 011-286 (gh-130 option A, the human
 * 2026-10-31): unless the wait's own pass is stored and every selected file
 * has a current result (`covered`), which then holds every edit made before
 * the wait. A socket that only accepts stores no pass. A `--check` wait is
 * left as it was: its focused answer needs a run.
 */
function readiness(
  daemon: WaitLiveness,
  current: SyncState,
  all: FileClasses,
  settled: boolean,
  focusing: boolean,
): { readonly ready: boolean; readonly covered: boolean } {
  const synced = current.state === "synced" && selectionReady(current, all, false);
  const covered =
    daemon.state === "lapsed" &&
    !focusing &&
    synced &&
    all.testFiles > 0 &&
    all.byClass.current === all.testFiles;
  if (daemon.state !== "alive") return { ready: covered, covered };
  const ready = selectionReady(current, all, fallbackOf(ROW, settled));
  return { ready, covered: false };
}

/**
 * Why the wait found no daemon (task 004-66), or, row 011-206, that its
 * last read found the heartbeat lapsed or a handoff under way; row 011-250,
 * or no record while a daemon held the worktree's lock.
 */
function livenessOf(daemon: WaitLiveness): {
  readonly down?: DownReason;
  readonly lapsed?: true;
  readonly locked?: true;
} {
  if (daemon.state === "down") return { down: daemon.reason };
  return daemon.state === "lapsed" ? { lapsed: true, ...lockedOf(daemon) } : {};
}

/**
 * The selected test files named by their own paths, as the worktree names
 * them: the ones a wait focuses (spec 011 C15) and asks runs of (row
 * 011-207). A source path selects the files whose closure holds it, which
 * `promotedWaitFiles` adds to the promotion only.
 */
export function ownNamedFiles(
  root: AbsolutePath,
  cwd: AbsolutePath,
  paths: readonly string[],
  selection: NamedSelection,
): TestFileRef[] {
  const named = new Set(paths.map((p) => worktreePath(root, cwd, p)));
  return selection.files.filter((file) => named.has(file.path));
}

/**
 * The most test files a named wait promotes with the files its source paths
 * select (row 024-01, spec 024 D1). Past it, the wait would put more files
 * ahead of other edits than one tier plan runs soon.
 */
export const SOURCE_PROMOTE_CAP = 50;

/**
 * Row 011-446: past `SOURCE_PROMOTE_CAP`, the most direct importers of the
 * named source paths a wait still promotes: the same bound, as it puts no
 * more files ahead of other edits than a promotion under the cap does.
 */
export const DIRECT_PROMOTE_CAP = SOURCE_PROMOTE_CAP;

/**
 * Row 024-01 (spec 024 D1): the files a named wait promotes. The files named
 * by their own paths, and the files its `source` paths select, at most
 * `SOURCE_PROMOTE_CAP` in all; past the cap, its own files and (row
 * 011-446) at most `DIRECT_PROMOTE_CAP` of the selected files that directly
 * import a named source path (`importers`), with `wakeCatchUp`, so the
 * other selected files leave catch-up's 120 s wait without going ahead of
 * other edits. A direct importer in `current` (`testFileId`s with a current
 * result) takes no place under that cap (row 011-491). A folder promotes nothing (row 011-406): a file under a
 * named folder is never promoted for a source path. The selection keeps no
 * list per path, so the files a `not-run` path selects beside a source path
 * count as the source path's.
 */
export function promotedWaitFiles(
  root: AbsolutePath,
  cwd: AbsolutePath,
  paths: readonly string[],
  selection: NamedSelection,
  importers: DirectImporters = () => [],
  current: ReadonlySet<string> = new Set(),
): PromotedWaitFiles {
  const own = ownNamedFiles(root, cwd, paths, selection);
  const limit = SOURCE_PROMOTE_CAP;
  const sources = selection.paths.filter((p) => p.kind === "source");
  if (sources.length === 0) {
    return { files: own, wakeCatchUp: false, selected: own.length, limit, direct: 0 };
  }
  const folders = paths.flatMap((p) => {
    const folder = folderPath(root, cwd, p);
    return folder === null ? [] : [folder];
  });
  const ownIds = new Set(own.map(testFileId));
  const fromSources = selection.files.filter(
    (file) => !ownIds.has(testFileId(file)) && !selects(folders, file.path),
  );
  const files = [...own, ...fromSources];
  const selected = files.length;
  if (fromSources.length === 0 || selected <= SOURCE_PROMOTE_CAP) {
    return { files, wakeCatchUp: false, selected, limit, direct: 0 };
  }
  const changed = sources.map((p) => p.path as RelativePath);
  const waiting = fromSources.filter((file) => !current.has(testFileId(file)));
  const direct = directPromotion(changed, waiting, importers, DIRECT_PROMOTE_CAP);
  return { files: [...own, ...direct], wakeCatchUp: true, selected, limit, direct: direct.length };
}

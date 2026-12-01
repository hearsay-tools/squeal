import { describe, expect, it } from "vitest";
import { main } from "../../src/cli/main.js";
import { timeoutText } from "../../src/cli/no-verdict-lines.js";
import { proofWords } from "../../src/cli/proof-side-words.js";
import {
  fileOutage,
  listingOutage,
  outageOf,
  outageText,
  storeOutage,
} from "../../src/cli/remote-outage-text.js";
import { statusSnapshotJson } from "../../src/cli/status-json.js";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { namedText } from "../../src/cli/status-wait-lines.js";
import { waitForNamed } from "../../src/cli/status-wait-paths.js";
import { daemonOpenFacts } from "../../src/core/commit-side/daemon-proof.js";
import { decide } from "../../src/core/commit-side/side.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { appendNote } from "../../src/core/notes.js";
import { RemoteRefusal } from "../../src/core/runner-host/remote/connect.js";
import { withRemoteLane } from "../../src/core/runner-host/remote/lane.js";
import {
  baseFacts,
  laneFacts,
  type RemoteFacts,
} from "../../src/core/runner-host/remote/summary.js";
import {
  readUnknownFiles,
  recordUnknownFiles,
  UNKNOWN_FILES_KEPT,
} from "../../src/core/scheduler/unknown-files.js";
import { readStatusDaemonNotes, writeRemoteSummary } from "../../src/core/status/remote-status.js";
import { readStatus } from "../../src/core/status/snapshot.js";
import type { AbsolutePath, EpochMs, RevisionNumber } from "../../src/core/types/common.js";
import type { CheckKey } from "../../src/core/types/keys.js";
import type { NotRunReason } from "../../src/core/types/not-run.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import type { LaneDown } from "../../src/core/types/scheduler.js";
import type { Store } from "../../src/core/types/store.js";
import type { TestFileKeyRecord } from "../../src/core/types/store-records.js";
import { check, state } from "../status/helpers.js";
import { key, NOW, ref, repoWith } from "./status-wait-fixture.js";

/*
 * Row 026-31 (gh-278), row 026-74: a recorded remote outage under `whenLost:
 * "not-run"` is named, with its reason, time, policy and recovery, by a named
 * wait's text and its no-verdict clause, and by proof's unknown side; with
 * none recorded, or under `whenLost: "local"`, or with the selected files
 * current, every text stays as before. `retry` is
 * `remote-outage-retry.test.ts`'s.
 */

const U = "src/u.test.ts";
const C = "src/c.test.ts";
const SINCE = "2026-11-24T20:06:21.678Z";
const UNREACHABLE_NOTE = `remote cmd:lan-1 unreachable since ${SINCE} (the host ended); 3 files not run`;
const UNREACHABLE_SUMMARY =
  "command cmd:lan-1: unreachable (the host ended); background and edit runs of vitest; planning remote; environment match-local";
const REFUSED_RUN =
  'remote cmd:lan-1 refused (degraded disk: 12 MB/s); not run here (whenLost "not-run")';
const REFUSED_NOT_RUN: NotRunReason = {
  kind: "remote-refused",
  remote: "cmd:lan-1",
  why: "degraded disk: 12 MB/s",
};
const REFUSED_SUMMARY =
  "command cmd:lan-1: refused (degraded disk: 12 MB/s); background and edit runs of vitest; planning remote; environment match-local";
const MISSING_PNPM = `remote cmd:lan-1 unreachable since ${SINCE} (missing pnpm); not planned here (whenLost "not-run")`;
const MISSING_PNPM_NOT_RUN: NotRunReason = {
  kind: "not-planned",
  remote: "cmd:lan-1",
  state: "unreachable",
  why: "missing pnpm",
  since: SINCE,
};
/** `lane.ts`'s `lostReport` under `whenLost: "not-run"` (row 026-30). */
const lost = (target: string, why: string) =>
  `remote ${target} unreachable during the run of 1 files (${why}); not run here (whenLost "not-run"); waits retry once ${target} reconnects or run squeal retry`;
const lostReason = (remote: string, why: string): NotRunReason => ({
  kind: "remote-lost",
  remote,
  files: 1,
  why,
  whenLost: "not-run",
});
const SIGKILL = "the vitest runner host exited (signal SIGKILL)";

const synced = (): SyncState => ({
  state: "synced",
  revision: 4 as RevisionNumber,
  incarnation: null,
});
const sync = () => (): DaemonSync => ({ current: synced, stop: () => {} });

/** A worktree at revision 4: `U` keyed with no result (unknown), `C` current. */
function worktree() {
  const { repo, store } = repoWith([], [C]);
  key(store, repo.mainId, U, null);
  return { root: repo.main, id: repo.mainId, store };
}

async function timedOut(root: string, paths: readonly string[]) {
  const wait = await waitForNamed(root, paths, {
    timeoutMs: 60,
    pollMs: 20,
    settleMs: 0,
    now: () => NOW,
    sync: sync(),
    ask: async () => [],
  });
  if (wait.outcome === "unavailable") throw new Error("unavailable");
  return { wait, text: namedText(wait, NOW) };
}

function note(
  store: Store,
  id: string,
  text: string,
  topic = "remote-lane",
  notRun?: NotRunReason,
) {
  appendNote(store, id as never, {
    at: NOW as EpochMs,
    revision: 4 as RevisionNumber,
    text,
    ...(topic === "" ? {} : { topic }),
    ...(notRun === undefined ? {} : { notRun }),
  });
}

function unknownReason(
  store: Store,
  id: string,
  path: string,
  reason: string,
  notRun?: NotRunReason,
  cause?: "runner",
) {
  store.transaction(() =>
    recordUnknownFiles(
      store,
      id as never,
      [
        {
          testFile: ref(path),
          key: `key-${path}-done` as CheckKey,
          reason,
          ran: false,
          samples: [],
          revision: 4 as RevisionNumber,
          at: NOW as EpochMs,
          ...(cause === undefined ? {} : { cause }),
          ...(notRun === undefined ? {} : { notRun }),
        },
      ],
      () => true,
    ),
  );
}

const lines = (text: string) => text.trimEnd().split("\n");

describe("a named wait names the recorded remote outage that holds its files (row 026-31)", () => {
  it("unreachable: a Remote line under the revision, with reason, time, policy and recovery", async () => {
    const w = worktree();
    // The file's own reason names the outage; the lane's note adds its time.
    unknownReason(
      w.store,
      w.id,
      U,
      lost("cmd:lan-1", "the host ended"),
      lostReason("cmd:lan-1", "the host ended"),
    );
    const before = (await timedOut(w.root, [U])).text;
    writeRemoteSummary(w.store, w.id as never, UNREACHABLE_SUMMARY);
    note(w.store, w.id, UNREACHABLE_NOTE);

    const { text, wait } = await timedOut(w.root, [U]);

    expect(lines(text)[1]).toBe(
      `Remote: remote cmd:lan-1 unreachable since ${SINCE} (the host ended); nothing runs here in its place (whenLost "not-run"); ` +
        `check \`squeal status\`; when the remote is ready again is not known; once it is ready, \`squeal retry ${U}\` runs them again and \`squeal status --wait 60000 ${U}\` waits for the result.`,
    );
    // Only that line changes (the note adds the time); every other line is as before.
    const others = (t: string) => lines(t).filter((l) => !l.startsWith("Remote: "));
    expect(others(text)).toEqual(others(before));
    expect(lines(before)[1]).toMatch(/^Remote: remote cmd:lan-1 unreachable \(the host ended\); /);
    // The file stays unknown: the outage never reads as a pass.
    expect(wait.files.map((f) => f.state)).toEqual(["unknown"]);
    expect(text).not.toMatch(/\bpass\b/);
  });

  it("refused: the selected file's own recorded reason names the remote and the refusal", async () => {
    const w = worktree();
    writeRemoteSummary(w.store, w.id as never, REFUSED_SUMMARY);
    unknownReason(w.store, w.id, U, REFUSED_RUN, REFUSED_NOT_RUN);

    const { text, wait } = await timedOut(w.root, [U]);

    expect(lines(text)[1]).toMatch(
      /^Remote: remote cmd:lan-1 refused \(degraded disk: 12 MB\/s\); nothing runs here in its place \(whenLost "not-run"\); check `squeal status`/,
    );
    // The lapsed clause keeps the heartbeat and names the outage beside it.
    expect(timeoutText(wait, { result: "none", reason: "lapsed" }, "squeal")).toBe(
      "the daemon's heartbeat had lapsed at the last read; results are as of revision 4; " +
        'remote cmd:lan-1 refused (degraded disk: 12 MB/s); nothing runs here in its place (whenLost "not-run"); ' +
        `once the remote is ready, \`squeal retry ${U}\` runs them again`,
    );
    // So does the default no-verdict clause, after its reason groups.
    const clause = timeoutText(wait, { result: "none", reason: "unknown" } as never, "squeal");
    expect(clause).toMatch(/^1 test file without a current result at revision 4 \(1 unknown\): /);
    expect(clause).toMatch(
      /; remote cmd:lan-1 refused \(degraded disk: 12 MB\/s\); .*`squeal retry/,
    );
  });

  it("an unlisted revision whose listing the remote failed names it, and that it lists once ready", async () => {
    const w = worktree();
    const { wait } = await timedOut(w.root, [U]);
    const unlisted = {
      ...wait,
      result: {
        ...wait.result,
        testFilesListed: false,
        listingFailed: MISSING_PNPM,
        listingFailedNotRun: MISSING_PNPM_NOT_RUN,
      },
    } as typeof wait;
    const plain = {
      ...wait,
      result: { ...wait.result, testFilesListed: false },
    } as typeof wait;

    const text = timeoutText(unlisted, { result: "none", reason: "unlisted" }, "squeal");

    expect(text).toContain(
      `revision 4 is not listed: remote cmd:lan-1 unreachable since ${SINCE} (missing pnpm); nothing runs here in its place (whenLost "not-run"); it is listed once the remote is ready`,
    );
    expect(timeoutText(plain, { result: "none", reason: "unlisted" }, "squeal")).toContain(
      "revision 4 is not listed yet",
    );
    expect(namedText(unlisted, NOW).split("\n")[1]).toContain(
      `\`squeal status --wait 60000 ${U}\` waits for the listing and the result.`,
    );
  });

  it("stays byte-identical with no outage, a healthy remote, whenLost local, or current files", async () => {
    const w = worktree();
    const base = await timedOut(w.root, [U]);
    const lapsed = timeoutText(base.wait, { result: "none", reason: "lapsed" }, "squeal");
    expect(lapsed).toBe(
      "the daemon's heartbeat had lapsed at the last read; results are as of revision 4",
    );

    // Under whenLost "local" the lane runs the files here: no outage holds them.
    writeRemoteSummary(w.store, w.id as never, UNREACHABLE_SUMMARY);
    note(
      w.store,
      w.id,
      `remote cmd:lan-1 unreachable since ${SINCE} (the host ended); running here`,
    );
    expect((await timedOut(w.root, [U])).text).toBe(base.text);

    // A remote awake again ends the outage its older notes and reasons record.
    note(w.store, w.id, UNREACHABLE_NOTE);
    writeRemoteSummary(
      w.store,
      w.id as never,
      "command cmd:lan-1: awake; background and edit runs of vitest; planning remote; environment match-local",
    );
    const awake = await timedOut(w.root, [U]);
    expect(awake.text).toBe(base.text);
    expect(timeoutText(awake.wait, { result: "none", reason: "lapsed" }, "squeal")).toBe(lapsed);

    // A current file: no line even while the remote is down.
    writeRemoteSummary(w.store, w.id as never, UNREACHABLE_SUMMARY);
    const current = await timedOut(w.root, [C]);
    expect(current.text).not.toContain("Remote:");
  });

  it("a record of a release before 0.1.684 (a sentence, no value) names its outage as one with the value does (review 0.1.684 B1)", async () => {
    const old = worktree();
    writeRemoteSummary(old.store, old.id as never, REFUSED_SUMMARY);
    // No `notRun` member, as 0.1.680 wrote the record.
    unknownReason(old.store, old.id, U, REFUSED_RUN);
    const valued = worktree();
    writeRemoteSummary(valued.store, valued.id as never, REFUSED_SUMMARY);
    unknownReason(valued.store, valued.id, U, REFUSED_RUN, {
      kind: "remote-refused",
      remote: "cmd:lan-1",
      why: "degraded disk: 12 MB/s",
    });

    const before = await timedOut(old.root, [U]);
    const after = await timedOut(valued.root, [U]);

    expect(lines(before.text).filter((l) => l.startsWith("Remote: "))).toHaveLength(1);
    expect(lines(before.text).filter((l) => l.startsWith("Remote: "))).toEqual(
      lines(after.text).filter((l) => l.startsWith("Remote: ")),
    );
    const clause = (w: typeof before) =>
      timeoutText(w.wait, { result: "none", reason: "lapsed" }, "squeal");
    expect(clause(before)).toBe(clause(after));
    expect(clause(before)).toContain("remote cmd:lan-1 refused (degraded disk: 12 MB/s)");
  });

  it("a stored value of a kind this reader does not know leaves the record its sentence and no reason (review 0.1.684 B3)", () => {
    for (const kind of ["constructor", "toString", "valueOf", "future-kind"]) {
      const w = worktree();
      unknownReason(
        w.store,
        w.id,
        U,
        "timed out after 60 s",
        { kind, remote: "box" } as never,
        "runner",
      );
      const snap = readStatus(w.root, { now: () => NOW });
      expect(snap.available, kind).toBe(true);
      if (!snap.available) continue;
      expect(snap.unknownTestFiles?.files[0], kind).toMatchObject({
        reason: "timed out after 60 s",
      });
      expect(snap.unknownTestFiles?.files[0]?.notRun, kind).toBeUndefined();
      expect(JSON.stringify(snap), kind).not.toContain("notRun");
    }
  });

  it("a named file past the 256-file sample still names its outage from unknownRuns (decision 8)", async () => {
    const w = worktree();
    const oldest = U;
    const oldestReason = lost("cmd:lan-1", "the host ended");
    const oldestNotRun = lostReason("cmd:lan-1", "the host ended");
    // Seed a known check state for `oldest` whose summary is `oldestReason`, plus its unknown-run record.
    const oldestCheck = check(oldest, "works");
    w.store.transaction(() => {
      w.store.knownStates.upsertMany([
        state(w.id, oldestCheck, {
          outcome: "unknown",
          validity: "unknown",
          observedAt: 4 as RevisionNumber,
          summary: oldestReason,
        }),
      ]);
      w.store.failures.recordUnknownRuns(
        w.id as never,
        4 as RevisionNumber,
        [{ testFiles: [ref(oldest)], reason: oldestReason, runId: null, notRun: oldestNotRun }],
        NOW as EpochMs,
      );
      // Push UNKNOWN_FILES_KEPT + 2 newer entries so `oldest` is evicted from the 256-file sample.
      const entries = [
        {
          testFile: ref(oldest),
          key: `key-${oldest}-done` as CheckKey,
          reason: oldestReason,
          notRun: oldestNotRun,
          ran: false,
          samples: [],
          revision: 4 as RevisionNumber,
          at: NOW as EpochMs,
        },
        ...Array.from({ length: UNKNOWN_FILES_KEPT + 2 }, (_, i) => ({
          testFile: ref(`src/other-${i}.test.ts`),
          key: `key-other-${i}-done` as CheckKey,
          reason: "timed out after 60 s",
          ran: false,
          samples: [],
          revision: 4 as RevisionNumber,
          at: NOW as EpochMs,
        })),
      ];
      recordUnknownFiles(w.store, w.id as never, entries, () => true);
    });
    // Confirm `oldest` was evicted from the 256-file unknown-files sample.
    expect(readUnknownFiles(w.store, w.id as never).size).toBe(UNKNOWN_FILES_KEPT);
    expect(
      [...readUnknownFiles(w.store, w.id as never).values()].some(
        (e) => e.testFile.path === oldest,
      ),
    ).toBe(false);

    writeRemoteSummary(w.store, w.id as never, UNREACHABLE_SUMMARY);
    note(w.store, w.id, UNREACHABLE_NOTE);

    const { text } = await timedOut(w.root, [oldest]);
    expect(lines(text)[1]).toBe(
      `Remote: remote cmd:lan-1 unreachable since ${SINCE} (the host ended); nothing runs here in its place (whenLost "not-run"); ` +
        `check \`squeal status\`; when the remote is ready again is not known; once it is ready, \`squeal retry ${oldest}\` runs them again and \`squeal status --wait 60000 ${oldest}\` waits for the result.`,
    );
  });
});

describe("the recorded evidence (row 026-31)", () => {
  it("never makes an outage from a summary alone, from notes with no summary, nor from notes for listed files", () => {
    expect(
      outageOf({ summary: UNREACHABLE_SUMMARY, notes: [], reasons: [], unlisted: true }),
    ).toBeNull();
    const notes = [
      { at: NOW as EpochMs, revision: null, text: UNREACHABLE_NOTE, topic: "remote-lane" },
    ];
    expect(outageOf({ notes, reasons: [], unlisted: true })).toBeNull();
    // Review 0.1.637 B4: a note alone explains only a listing the remote plans.
    expect(outageOf({ summary: UNREACHABLE_SUMMARY, notes, reasons: [] })).toBeNull();
    expect(outageOf({ summary: UNREACHABLE_SUMMARY, notes, reasons: [], unlisted: true })).toEqual({
      remote: "cmd:lan-1",
      state: "unreachable",
      reason: "the host ended",
      since: SINCE,
    });
    const local = UNREACHABLE_SUMMARY.replace("planning remote", "planning local");
    expect(outageOf({ summary: local, notes, reasons: [], unlisted: true })).toBeNull();
  });

  it("ends with a summary that says the remote is healthy, whatever older reasons record", () => {
    const awake =
      "command cmd:lan-1: awake; background and edit runs of vitest; planning remote; environment match-local";
    expect(outageOf({ summary: awake, notes: [], reasons: [REFUSED_NOT_RUN] })).toBeNull();
    expect(
      outageOf({ summary: awake, notes: [], listingFailed: MISSING_PNPM_NOT_RUN, reasons: [] }),
    ).toBeNull();
    expect(outageOf({ notes: [], listingFailed: MISSING_PNPM_NOT_RUN, reasons: [] })?.reason).toBe(
      "missing pnpm",
    );
  });
});

function proofReasons(
  store: Store | null,
  id: string,
  items: readonly { ref: ReturnType<typeof ref>; closureNotStored?: boolean }[],
  rows: readonly TestFileKeyRecord[] = store === null ? [] : store.testFileKeys.list(id as never),
): string[] {
  const worktreeId = id as never;
  const closureNotStored = new Set(
    items.filter((i) => i.closureNotStored === true).map((i) => testFileId(i.ref)),
  );
  const facts = daemonOpenFacts(store, {
    commit: "0123abcde",
    treeId: worktreeId,
    listing: { rows, closureNotStored },
    outageOf: listingOutage,
  });
  const treeRoot = store?.worktrees.get(worktreeId)?.root;
  return items.map((item) => {
    const state = decide(facts.side, facts.file(item.ref));
    const outage =
      store === null || state.state !== "not determined"
        ? null
        : state.why.kind === "no runner lists it"
          ? listingOutage(store, worktreeId, rows, [item.ref.path])
          : state.why.kind === "unkeyed" || state.why.kind === "closure not stored"
            ? storeOutage(store, worktreeId, [item.ref.path])
            : null;
    const side = proofWords(state, {
      commit: "0123abcde",
      outage,
      ...(treeRoot === undefined ? {} : { treeRoot }),
    });
    return side.end.end === "unknown" ? side.end.reason : "";
  });
}

describe("proof names the recorded remote outage on an unknown side (row 026-31)", () => {
  it("the commit daemon's outage explains a file it does not list or could not key; never a pass", () => {
    const w = worktree();
    w.store.testFileKeys.upsertMany([
      {
        worktreeId: w.id as never,
        testFile: ref(U),
        key: null,
        revision: 4 as RevisionNumber,
        pending: null,
      },
    ]);
    const blocked = [{ ref: ref("src/new.test.ts") }, { ref: ref(U) }];
    const rows = w.store.testFileKeys.list(w.id as never);
    const base = [
      "no runner lists it at 0123abcde",
      "its commit daemon could not key it (a runner call failed there)",
    ];
    // Nothing recorded: the texts are as before.
    expect(proofReasons(w.store, w.id, blocked, rows)).toEqual(base);
    expect(proofReasons(null, w.id, blocked, rows)).toEqual(base);

    writeRemoteSummary(w.store, w.id as never, REFUSED_SUMMARY);
    note(w.store, w.id, "remote cmd:lan-1 refused: degraded disk: 12 MB/s; 2 files not run");
    // The worktree lists its files (a key is stored): a missing row is no outage's, and
    // review 0.1.637 B4: a lane note alone does not explain a file it could not key.
    expect(proofReasons(w.store, w.id, blocked, rows)).toEqual(base);

    // The file's own recorded reason names the outage.
    unknownReason(w.store, w.id, U, REFUSED_RUN, REFUSED_NOT_RUN);
    const [listed, keyed] = proofReasons(w.store, w.id, blocked, rows);
    expect(listed).toBe("no runner lists it at 0123abcde");
    expect(keyed).toBe(
      "its commit daemon could not key it (a runner call failed there): " +
        'remote cmd:lan-1 refused (degraded disk: 12 MB/s); nothing runs here in its place (whenLost "not-run"); ' +
        "the side stays unknown; run the proof again once the remote is ready",
    );

    // A commit daemon that keyed nothing: the missing row is the outage's too. Row 023-94
    // (review 0.1.675 B1): its listing never completed, so the file reads that, with the retry
    // that wakes it, not `no runner lists it`, which stays for a completed listing.
    const { repo, store } = repoWith([], []);
    writeRemoteSummary(store, repo.mainId as never, UNREACHABLE_SUMMARY);
    note(store, repo.mainId, UNREACHABLE_NOTE);
    expect(proofReasons(store, repo.mainId, blocked.slice(0, 1))).toEqual([
      `its commit daemon at 0123abcde: tests not listed: remote cmd:lan-1 unreachable since ${SINCE} (the host ended); ` +
        'nothing runs here in its place (whenLost "not-run"); run the same squeal proof again to wake it',
    ]);
  });
});

describe("an outage names only the files it explains (review 0.1.637 B3, B4)", () => {
  const BOX_SUMMARY =
    "command box: unreachable (the host ended); background runs of node-test; planning remote; environment match-local";
  const BOX_NOTE = {
    at: 1 as EpochMs,
    revision: 1 as RevisionNumber,
    topic: "remote-lane:node-test",
    text: "remote box unreachable since 2026-11-26T00:00:00.000Z (the host ended); 3 files not run",
  };

  it("the lost run's message alone names the remote, its cause, the policy and the recovery", async () => {
    const w = worktree();
    unknownReason(w.store, w.id, U, lost("box", SIGKILL), lostReason("box", SIGKILL));
    const { text, wait } = await timedOut(w.root, [U]);
    const named = `remote box unreachable (${SIGKILL}); nothing runs here in its place (whenLost "not-run")`;

    expect(lines(text)[1]).toBe(
      `Remote: ${named}; check \`squeal status\`; when the remote is ready again is not known; once it is ready, ` +
        `\`squeal retry ${U}\` runs them again and \`squeal status --wait 60000 ${U}\` waits for the result.`,
    );
    expect(timeoutText(wait, { result: "none", reason: "lapsed" }, "squeal")).toBe(
      "the daemon's heartbeat had lapsed at the last read; results are as of revision 4; " +
        `${named}; once the remote is ready, \`squeal retry ${U}\` runs them again`,
    );
    expect(wait.files.map((f) => f.state)).toEqual(["unknown"]);
    expect(text).not.toMatch(/\bpass\b/);
  });

  it("a local timeout beside another runner's outage keeps its local words", async () => {
    expect(outageOf({ summary: BOX_SUMMARY, notes: [BOX_NOTE], reasons: [] })).toBeNull();

    const w = worktree();
    unknownReason(w.store, w.id, U, "timed out after 60 s");
    const before = await timedOut(w.root, [U]);
    writeRemoteSummary(w.store, w.id as never, BOX_SUMMARY);
    note(w.store, w.id, BOX_NOTE.text, BOX_NOTE.topic);
    const after = await timedOut(w.root, [U]);

    expect(after.wait.result.testFilesListed).not.toBe(false);
    expect(after.text).toBe(before.text);
    for (const reason of ["lapsed", "unknown"] as const) {
      const clause = timeoutText(after.wait, { result: "none", reason } as never, "squeal");
      expect(clause).toBe(timeoutText(before.wait, { result: "none", reason } as never, "squeal"));
      expect(clause).not.toContain("box");
    }
  });

  it("proof reads each blocked file's own cause; neither side reads as a pass", () => {
    const w = worktree();
    writeRemoteSummary(w.store, w.id as never, BOX_SUMMARY);
    note(w.store, w.id, BOX_NOTE.text, BOX_NOTE.topic);
    unknownReason(w.store, w.id, U, lost("box", SIGKILL), lostReason("box", SIGKILL));
    w.store.testFileKeys.upsertMany([
      {
        worktreeId: w.id as never,
        testFile: ref(U),
        key: null,
        revision: 4 as RevisionNumber,
        pending: null,
      },
    ]);
    const texts = proofReasons(w.store, w.id, [
      { ref: ref(U) },
      { ref: ref(C), closureNotStored: true },
      { ref: ref("src/new.test.ts") },
    ]);

    expect(texts).toEqual([
      "its commit daemon could not key it (a runner call failed there): " +
        `remote box unreachable since 2026-11-26T00:00:00.000Z (${SIGKILL}); nothing runs here in its place (whenLost "not-run"); ` +
        "the side stays unknown; run the proof again once the remote is ready",
      "its closure at the commit is not stored for its key",
      "no runner lists it at 0123abcde",
    ]);
    for (const text of texts) expect(text).not.toMatch(/\b(pass|proven)\b/);
  });
});

describe("status JSON leaves every notRun member out byte for byte (row 026-74, decision 6)", () => {
  it("status --json, status --wait --json and status <path> --json match pre-026-74 output byte for byte", async () => {
    const w = worktree();
    const runReason = lost("cmd:lan-1", "the host ended");
    const runNotRun = lostReason("cmd:lan-1", "the host ended");
    writeRemoteSummary(w.store, w.id as never, UNREACHABLE_SUMMARY);
    note(w.store, w.id, `runner testFiles failed: ${MISSING_PNPM}`, "", MISSING_PNPM_NOT_RUN);
    unknownReason(w.store, w.id, U, runReason, runNotRun, "runner");

    // In-memory snapshot carries `notRun` on the unknown file, its `runner` standing, and the daemon note.
    const snap = readStatus(w.root, { now: () => NOW });
    expect(snap.available).toBe(true);
    if (!snap.available) throw new Error("unavailable");
    expect(snap.unknownTestFiles?.files[0]?.notRun).toEqual(runNotRun);
    expect(snap.daemonNotes[0]?.notRun).toEqual(MISSING_PNPM_NOT_RUN);
    const runnerGroup = snap.outstanding?.find((g) => g.standing.kind === "runner");
    expect(runnerGroup?.standing).toMatchObject({ kind: "runner", notRun: runNotRun });

    // Build the exact pre-026-74 snapshot (every key in order, without any `notRun` member).
    const pre02674Base = {
      schemaVersion: 1,
      available: true,
      worktreeId: w.id,
      worktreeRoot: w.root,
      revision: 4,
      counts: { current: 1, pending: 0, stale: 0, unknown: 0 },
      fileLevelCounts: { current: 0, pending: 0, stale: 0, unknown: 0 },
      testFilesWithoutChecks: { pending: 0, unknown: 1 },
      testFileCounts: { current: 1, pending: 0, stale: 0, unknown: 1 },
      testFilesByPhase: { running: 0, queued: 0 },
      testsByPhase: { running: 0, queued: 0 },
      fullSuite: { atCurrentRevision: false, lastCompletedRevision: null },
      testFilesListed: true,
      inheritedCount: 0,
      inheritedFileLevelCount: 0,
      refinedRevision: null,
      runnerPartPending: false,
      head: null,
      dirty: false,
      dirtyObservedAt: 4,
      daemon: { state: "alive", lastHeartbeatAt: NOW - 1_000 },
      knownFailures: [],
      knownFailureCounts: { current: 0, pending: 0, stale: 0 },
      inherited: { count: 0, sources: [] },
      breakdown: {
        currentByOutcome: { pass: 1, fail: 0, skip: 0, unknown: 0 },
        pendingByPhase: { queued: 0, running: 0 },
        fileLevelByOutcome: { pass: 0, fail: 0, skip: 0, unknown: 0 },
        fileLevelByPhase: { queued: 0, running: 0 },
        testFiles: 2,
        testFilesWithoutChecks: 1,
        testFilesWithoutChecksRunning: 0,
      },
      closureMethod: "static imports plus declared inputs",
      storeSchemaVersion: 1,
      notes: [],
      daemonNotes: [{ at: NOW, revision: 4, text: `runner testFiles failed: ${MISSING_PNPM}` }],
      remote: UNREACHABLE_SUMMARY,
      unknownTestFiles: {
        total: 1,
        files: [
          {
            testFile: { project: "", path: U },
            ran: false,
            reason: runReason,
            samples: [],
            cause: "runner",
          },
        ],
      },
      runsOpen: 0,
      outstanding: [
        {
          standing: { kind: "runner", reason: runReason },
          files: [{ project: "", path: U }],
        },
      ],
      pendingTestFiles: {
        running: { files: [], omitted: 0 },
        queued: { files: [], omitted: 0 },
      },
      code: {
        v: 1,
        threshold: 20,
        over: 0,
        sinceRegistration: 0,
        since: null,
        pending: 0,
        files: 0,
        unknown: 0,
      },
    };

    const run = async (argv: readonly string[]) => {
      let stdout = "";
      let stderr = "";
      await main(argv, {
        cwd: w.root,
        now: () => NOW,
        env: {},
        stdout: (t) => {
          stdout += t;
        },
        stderr: (t) => {
          stderr += t;
        },
      });
      return { stdout, stderr };
    };

    // 1. `status --json`
    const plain = await run(["status", "--json"]);
    expect(plain.stdout).toBe(`${JSON.stringify(pre02674Base, null, 2)}\n`);
    expect(plain.stdout).not.toContain("notRun");

    // 2. `status --wait 10 --json`
    const waited = await run(["status", "--wait", "10", "--json"]);
    const waitedParsed = JSON.parse(waited.stdout);
    // The wait's own payload is not this test's subject and its outcome depends on the 10 ms
    // bound under load (quiet, or the deadline first): the snapshot beside it is compared whole.
    expect(["quiet", "timeout"]).toContain(waitedParsed.wait.outcome);
    const expectedWaited = { ...pre02674Base, wait: waitedParsed.wait };
    expect(waited.stdout).toBe(`${JSON.stringify(expectedWaited, null, 2)}\n`);
    expect(waited.stdout).not.toContain("notRun");

    // 3. `status <path> --json`
    const named = await run(["status", U, "--json"]);
    const namedParsed = JSON.parse(named.stdout);
    const expectedNamedPayload = {
      outcome: "snapshot",
      waitedMs: namedParsed.named.waitedMs,
      code: 3,
      result: "none",
      reason: "unsynced",
      testFiles: [
        {
          project: "",
          path: U,
          state: "unknown",
          reason: `no result: ${runReason}`,
          next: `\`squeal retry ${U}\` runs it once, asking the remote again: while it is lost nothing runs`,
          command: `squeal retry ${U}`,
        },
      ],
      unmatched: [],
      paths: [{ path: U, kind: "test-file", selects: 1 }],
      complete: true,
      leftForPause: [],
      verdict: {
        revision: 4,
        testFiles: 1,
        byClass: { current: 0, pending: 0, stale: 0, unknown: 1 },
        unlisted: false,
        failures: { tests: 0, testFiles: 0 },
      },
    };
    const expectedNamed = {
      ...pre02674Base,
      named: expectedNamedPayload,
      selection: expectedNamedPayload,
    };
    expect(named.stdout).toBe(`${JSON.stringify(expectedNamed, null, 2)}\n`);
    expect(named.stdout).not.toContain("notRun");

    // 4. An unlisted worktree with a failed listing note: snapshot carries `listingFailedNotRun`, JSON leaves it out.
    const unlisted = repoWith([], []);
    note(
      unlisted.store,
      unlisted.repo.mainId,
      `runner testFiles failed: ${MISSING_PNPM}`,
      "",
      MISSING_PNPM_NOT_RUN,
    );
    const unlistedSnap = readStatus(unlisted.repo.main, { now: () => NOW });
    expect(unlistedSnap.available).toBe(true);
    if (!unlistedSnap.available) throw new Error("unavailable");
    expect(unlistedSnap.listingFailed).toBe(MISSING_PNPM);
    expect(unlistedSnap.listingFailedNotRun).toEqual(MISSING_PNPM_NOT_RUN);
    let unlistedJson = "";
    await main(["status", "--json"], {
      cwd: unlisted.repo.main,
      now: () => NOW,
      env: {},
      stdout: (t) => {
        unlistedJson += t;
      },
      stderr: () => {},
    });
    expect(JSON.parse(unlistedJson).listingFailed).toBe(MISSING_PNPM);
    expect(unlistedJson).not.toContain("listingFailedNotRun");
    expect(unlistedJson).not.toContain("notRun");
  });

  it("leaves explicit notRun: null out of status --json and statusSnapshotJson byte for byte (row 026-79)", async () => {
    const quotedRun = `crash quoting: ${REFUSED_RUN}`;
    const quotedListing = `runner testFiles failed: crash quoting: ${MISSING_PNPM}`;
    const seed = (withNull: boolean) => {
      const w = worktree();
      appendNote(w.store, w.id as never, {
        at: NOW as EpochMs,
        revision: 4 as RevisionNumber,
        text: quotedListing,
        ...(withNull ? { notRun: null } : {}),
      });
      w.store.transaction(() => {
        w.store.knownStates.upsertMany([
          state(w.id, check(U, "works"), {
            outcome: "unknown",
            validity: "unknown",
            observedAt: 4 as RevisionNumber,
            summary: quotedRun,
          }),
        ]);
        w.store.failures.recordUnknownRuns(
          w.id as never,
          4 as RevisionNumber,
          [
            {
              testFiles: [ref(U)],
              reason: quotedRun,
              runId: null,
              ...(withNull ? { notRun: null } : {}),
            },
          ],
          NOW as EpochMs,
        );
        recordUnknownFiles(
          w.store,
          w.id as never,
          [
            {
              testFile: ref(U),
              key: `key-${U}-done` as CheckKey,
              reason: quotedRun,
              ran: false,
              samples: [],
              revision: 4 as RevisionNumber,
              at: NOW as EpochMs,
              cause: "runner",
              ...(withNull ? { notRun: null } : {}),
            },
          ],
          () => true,
        );
      });
      return w;
    };

    const withNull = seed(true);
    const baseline = seed(false);
    // Normalize per-worktree id and root so the JSON strings can be compared byte for byte.
    const jsonOf = async (w: ReturnType<typeof seed>) => {
      let stdout = "";
      await main(["status", "--json"], {
        cwd: w.root,
        now: () => NOW,
        env: {},
        stdout: (t) => {
          stdout += t;
        },
        stderr: () => {},
      });
      return stdout.replaceAll(w.id, "<WT>").replaceAll(w.root, "<ROOT>");
    };

    const nullOut = await jsonOf(withNull);
    const baseOut = await jsonOf(baseline);
    expect(nullOut).toBe(baseOut);
    expect(nullOut).not.toContain("notRun");

    // Direct check of `statusSnapshotJson` when a `DaemonNote` itself carries `notRun: null`.
    const snap = readStatus(withNull.root, { now: () => NOW });
    expect(snap.available).toBe(true);
    if (!snap.available) throw new Error("unavailable");
    const withNullNote = {
      ...snap,
      daemonNotes: snap.daemonNotes.map((n) => ({ ...n, notRun: null })),
    };
    const cleaned = JSON.stringify(statusSnapshotJson(withNullNote), null, 2);
    expect(cleaned).toBe(JSON.stringify(statusSnapshotJson(snap), null, 2));
    expect(cleaned).not.toContain("notRun");
  });
});

describe("outage text reads RemoteFacts and laneDown values without re-parsing text (row 026-82)", () => {
  it("reads RemoteFacts and laneDown when the text alone would not match any pattern", async () => {
    const w = repoWith([], []);
    const id = w.repo.mainId;
    const opaqueSummary = "opaque summary text";
    const facts: RemoteFacts = {
      ...baseFacts(opaqueSummary),
      remote: "command cmd:lan-1",
      state: "unreachable",
      reason: "the host ended",
      planningRemote: true,
    };
    const laneDown: LaneDown = {
      remote: "cmd:lan-1",
      state: "unreachable",
      why: "the host ended",
      since: SINCE,
      whenLost: "not-run",
    };
    writeRemoteSummary(w.store, id as never, opaqueSummary, facts);
    appendNote(w.store, id as never, {
      at: NOW as EpochMs,
      revision: 4 as RevisionNumber,
      text: "opaque lane note text",
      topic: "remote-lane",
      laneDown,
    });

    // readStatusDaemonNotes restores laneDown from the store; storeOutage and named wait use both values.
    const notes = readStatusDaemonNotes(w.store, id as never);
    expect(notes[0]?.laneDown).toEqual(laneDown);
    expect(storeOutage(w.store, id as never, [], true)).toEqual({
      remote: "cmd:lan-1",
      state: "unreachable",
      reason: "the host ended",
      since: SINCE,
    });

    const { text } = await timedOut(w.repo.main, [U]);
    expect(lines(text)[1]).toBe(
      `Remote: remote cmd:lan-1 unreachable since ${SINCE} (the host ended); nothing runs here in its place (whenLost "not-run"); ` +
        `check \`squeal status\`; when the remote is ready again is not known; once it is ready, \`squeal status --wait 60000 ${U}\` waits for the listing and the result.`,
    );

    // fileOutage and healedLines read healthy state from RemoteFacts even when summary text has no state pattern.
    const w2 = worktree();
    const awakeOpaque = "opaque awake text";
    const awakeFacts: RemoteFacts = {
      ...baseFacts(awakeOpaque),
      remote: "command cmd:lan-1",
      state: "awake",
    };
    writeRemoteSummary(w2.store, w2.id as never, awakeOpaque, awakeFacts);
    unknownReason(w2.store, w2.id, U, REFUSED_RUN, REFUSED_NOT_RUN);
    expect(fileOutage(w2.store, w2.id as never, REFUSED_NOT_RUN)).toEqual({
      outage: {
        remote: "cmd:lan-1",
        state: "refused",
        reason: "degraded disk: 12 MB/s",
        since: null,
      },
      now: "awake",
    });
    expect(lines((await timedOut(w2.root, [U])).text)[1]).toContain("it reads awake now:");
  });

  it("laneNoteOutage uses laneDown when present (never its regex) and falls back to its regex only without laneDown", () => {
    const facts = laneFacts({
      provider: "command",
      machine: "cmd:lan-1",
      lanes: ["background", "edit"],
      runners: ["vitest"],
      planning: "remote",
      environmentMode: "match-local",
      reports: [{ state: "unreachable", reason: "the host ended" }],
      degradedDisk: null,
      released: false,
    });
    // With laneDown.whenLost === "local", even a text matching "3 files not run" is treated as local (no outage).
    expect(
      outageOf({
        summary: facts,
        notes: [
          {
            at: NOW as EpochMs,
            revision: 4 as RevisionNumber,
            topic: "remote-lane",
            text: UNREACHABLE_NOTE,
            laneDown: {
              remote: "cmd:lan-1",
              state: "unreachable",
              why: "the host ended",
              since: SINCE,
              whenLost: "local",
            },
          },
        ],
        reasons: [],
        unlisted: true,
      }),
    ).toBeNull();

    // With laneDown.whenLost === "not-run", even a text matching "running here" produces the value's outage.
    expect(
      outageOf({
        summary: facts,
        notes: [
          {
            at: NOW as EpochMs,
            revision: 4 as RevisionNumber,
            topic: "remote-lane",
            text: `remote cmd:lan-1 unreachable since ${SINCE} (the host ended); running here`,
            laneDown: {
              remote: "cmd:lan-1",
              state: "unreachable",
              why: "from value",
              since: SINCE,
              whenLost: "not-run",
            },
          },
        ],
        reasons: [],
        unlisted: true,
      }),
    ).toEqual({
      remote: "cmd:lan-1",
      state: "unreachable",
      reason: "from value",
      since: SINCE,
    });

    // Without laneDown (pre-026-82 note), the regex reads the text.
    expect(
      outageOf({
        summary: facts,
        notes: [
          {
            at: NOW as EpochMs,
            revision: 4 as RevisionNumber,
            topic: "remote-lane",
            text: UNREACHABLE_NOTE,
          },
        ],
        reasons: [],
        unlisted: true,
      }),
    ).toEqual({
      remote: "cmd:lan-1",
      state: "unreachable",
      reason: "the host ended",
      since: SINCE,
    });
  });

  it("prints a reason containing ');' whole from RemoteFacts where the text pattern cuts it (row 026-82 one output difference)", async () => {
    const fullReason = "its tree stayed different at a (x); b.ts";
    const cutReason = "its tree stayed different at a (x";
    const facts = laneFacts({
      provider: "agent37",
      machine: "box",
      lanes: ["background"],
      runners: ["vitest"],
      planning: "remote",
      environmentMode: "match-local",
      reports: [{ state: "refused", reason: fullReason }],
      degradedDisk: null,
      released: false,
    });
    expect(facts.line).toBe(
      `agent37 box: refused (${fullReason}); background runs of vitest; planning remote; environment match-local`,
    );

    const directNoReason: NotRunReason = { kind: "remote-unreachable", remote: "box" };
    // Without a stored value (line only): the fallback text pattern cuts the reason at the first `);`.
    const fromPattern = outageOf({
      summary: facts.line,
      notes: [],
      reasons: [directNoReason],
    });
    // With the stored RemoteFacts value: the whole reason is preserved.
    const fromValue = outageOf({
      summary: facts,
      notes: [],
      reasons: [directNoReason],
    });
    expect(fromPattern?.reason).toBe(cutReason);
    expect(fromValue?.reason).toBe(fullReason);
    if (fromPattern === null || fromValue === null) throw new Error("expected outage");
    expect(outageText(fromPattern)).toBe(
      `remote box unreachable (${cutReason}); nothing runs here in its place (whenLost "not-run")`,
    );
    expect(outageText(fromValue)).toBe(
      `remote box unreachable (${fullReason}); nothing runs here in its place (whenLost "not-run")`,
    );

    // Through the store (`storeOutage`) and a named wait (`timedOut`):
    const wPattern = worktree();
    writeRemoteSummary(wPattern.store, wPattern.id as never, facts.line);
    unknownReason(wPattern.store, wPattern.id, U, "unreachable", directNoReason);
    const wValue = worktree();
    writeRemoteSummary(wValue.store, wValue.id as never, facts.line, facts);
    unknownReason(wValue.store, wValue.id, U, "unreachable", directNoReason);

    expect(storeOutage(wPattern.store, wPattern.id as never, [U])?.reason).toBe(cutReason);
    expect(storeOutage(wValue.store, wValue.id as never, [U])?.reason).toBe(fullReason);
    expect(lines((await timedOut(wPattern.root, [U])).text)[1]).toContain(`(${cutReason})`);
    expect(lines((await timedOut(wValue.root, [U])).text)[1]).toContain(`(${fullReason})`);
  });

  it("withRemoteLane emits laneDown beside byte-equal status text, and readStatusDaemonNotes ignores malformed values", async () => {
    const at = Date.parse(SINCE);
    const seen: { readonly text: string; readonly laneDown: LaneDown | undefined }[] = [];
    const local = {
      name: "vitest",
      adapterVersion: "1",
      close: async () => {},
    } as unknown as RunnerAdapter;
    const lane = withRemoteLane({
      target: "cmd:lan-1",
      whenLost: "not-run",
      root: "/repo" as AbsolutePath,
      version: "0.0.0-test",
      local,
      eager: true,
      now: () => at,
      connect: async () => {
        throw new Error("the host ended");
      },
      allowlist: () => [],
      status: (text, laneDown) => {
        seen.push({ text, laneDown });
      },
      log: () => {},
    });
    await lane.firstConnect();
    await lane.close();

    expect(seen).toEqual([
      {
        text: `remote cmd:lan-1 unreachable since ${SINCE} (the host ended); 0 files not run`,
        laneDown: {
          remote: "cmd:lan-1",
          state: "unreachable",
          why: "the host ended",
          since: SINCE,
          whenLost: "not-run",
        },
      },
    ]);

    const refusedSeen: { readonly text: string; readonly laneDown: LaneDown | undefined }[] = [];
    const refusedLane = withRemoteLane({
      target: "cmd:lan-1",
      whenLost: "local",
      root: "/repo" as AbsolutePath,
      version: "0.0.0-test",
      local,
      eager: true,
      now: () => at,
      connect: async () => {
        throw new RemoteRefusal("degraded disk: 12 MB/s");
      },
      allowlist: () => [],
      status: (text, laneDown) => {
        refusedSeen.push({ text, laneDown });
      },
      log: () => {},
    });
    await refusedLane.firstConnect();
    await refusedLane.close();

    expect(refusedSeen).toEqual([
      {
        text: "remote cmd:lan-1 refused: degraded disk: 12 MB/s; running here",
        laneDown: {
          remote: "cmd:lan-1",
          state: "refused",
          why: "degraded disk: 12 MB/s",
          since: null,
          whenLost: "local",
        },
      },
    ]);

    // Malformed laneDown stored in meta is ignored by readStatusDaemonNotes.
    const w = worktree();
    appendNote(w.store, w.id as never, {
      at: NOW as EpochMs,
      revision: 4 as RevisionNumber,
      text: UNREACHABLE_NOTE,
      topic: "remote-lane",
      laneDown: { remote: "cmd:lan-1", state: "future-state" } as unknown as LaneDown,
    });
    expect(readStatusDaemonNotes(w.store, w.id as never)[0]?.laneDown).toBeUndefined();
  });

  it("omits laneDown and remoteFacts from status --json, status --wait --json and status <path> --json byte for byte", async () => {
    const seed = (withValues: boolean) => {
      const w = worktree();
      const facts = laneFacts({
        provider: "command",
        machine: "cmd:lan-1",
        lanes: ["background", "edit"],
        runners: ["vitest"],
        planning: "remote",
        environmentMode: "match-local",
        reports: [{ state: "unreachable", reason: "the host ended" }],
        degradedDisk: null,
        released: false,
      });
      if (withValues) writeRemoteSummary(w.store, w.id as never, facts.line, facts);
      else writeRemoteSummary(w.store, w.id as never, facts.line);
      appendNote(w.store, w.id as never, {
        at: NOW as EpochMs,
        revision: 4 as RevisionNumber,
        text: UNREACHABLE_NOTE,
        topic: "remote-lane",
        ...(withValues
          ? {
              laneDown: {
                remote: "cmd:lan-1",
                state: "unreachable" as const,
                why: "the host ended",
                since: SINCE,
                whenLost: "not-run" as const,
              },
            }
          : {}),
      });
      return w;
    };

    const valued = seed(true);
    const plain = seed(false);
    const run = async (w: ReturnType<typeof seed>, argv: readonly string[]) => {
      let stdout = "";
      await main(argv, {
        cwd: w.root,
        now: () => NOW,
        env: {},
        stdout: (t) => {
          stdout += t;
        },
        stderr: () => {},
      });
      return stdout
        .replaceAll(w.id, "<WT>")
        .replaceAll(w.root, "<ROOT>")
        .replaceAll(/"waitedMs": \d+/g, '"waitedMs": 0');
    };

    for (const argv of [
      ["status", "--json"],
      ["status", U, "--json"],
    ] as const) {
      const a = await run(valued, argv);
      const b = await run(plain, argv);
      expect(a).toBe(b);
      expect(a).not.toContain("laneDown");
      expect(a).not.toContain("remoteFacts");
    }

    const snap = readStatus(valued.root, { now: () => NOW });
    expect(snap.available).toBe(true);
    if (!snap.available) throw new Error("unavailable");
    expect(snap.daemonNotes[0]?.laneDown).toBeDefined();
    const cleaned = JSON.stringify(statusSnapshotJson(snap), null, 2);
    expect(cleaned).not.toContain("laneDown");
    expect(cleaned).not.toContain("remoteFacts");
  });
});

import { describe, expect, it } from "vitest";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { type AskNamed, askNamedRuns } from "../../src/cli/status-wait-ask-store.js";
import { namedText } from "../../src/cli/status-wait-lines.js";
import { waitForNamed } from "../../src/cli/status-wait-paths.js";
import { OutageWork } from "../../src/core/retry/outage-work.js";
import { askNoResultRun, markOutageTried, readRetries } from "../../src/core/retry/records.js";
import { recordUnknownFiles } from "../../src/core/scheduler/unknown-files.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { EpochMs, RevisionNumber, WorktreeId } from "../../src/core/types/common.js";
import type { CheckKey } from "../../src/core/types/keys.js";
import type { NotRunReason } from "../../src/core/types/not-run.js";
import type { Store } from "../../src/core/types/store.js";
import { INCARNATION, key, NOW, ref, repoWith } from "./status-wait-fixture.js";

/*
 * Row 026-108 S3 (#343: 103 s; #351: to the deadline): a named wait whose
 * file a recorded remote outage holds, its run asked and stored, waited
 * for the daemon to ask the remote once more until its deadline, also when
 * nothing would: no daemon acted on the ask and nothing was reaching the
 * remote. Now it ends once the daemon had `outageAckMs` to act and the
 * remote's summary shows no connect in flight, with the blocker and the
 * command; the file stays UNKNOWN. While a connect is in flight it waits.
 */

const U = "src/u.test.ts";
const SINCE = "2026-12-02T18:03:52.904Z";
const TAIL = "background and edit runs of vitest; planning remote; environment match-local";
const DOWN = `agent37: unreachable (the host ended); ${TAIL}`;
const CONNECTING = `agent37: connecting; ${TAIL}`;
const AWAKE = `agent37: awake; ${TAIL}`;
const PLAN_LOST_NOT_RUN: NotRunReason = {
  kind: "not-planned",
  remote: "agent37",
  state: "unreachable",
  why: "the host ended",
  since: SINCE,
};
const PLAN_LOST = `runner environment failed: remote agent37 unreachable since ${SINCE} (the host ended); not planned here (whenLost "not-run")`;
/** #351's fixture: the reason its successor daemon's file kept. */
const EXIT_NOT_RUN: NotRunReason = {
  kind: "not-planned",
  remote: "agent37",
  state: "unreachable",
  why: "Agent37 acquire stopped: the daemon's exit began",
  since: SINCE,
};
const EXIT_LOST = `runner environment failed: remote agent37 unreachable since ${SINCE} (Agent37 acquire stopped: the daemon's exit began); not planned here (whenLost "not-run")`;
const IDLE =
  "the daemon has not acted on this wait's request and nothing is reaching the remote now, so this wait ends here instead of at its deadline";
const ACK_MS = 150;

const synced = (): SyncState => ({
  state: "synced",
  revision: 4 as RevisionNumber,
  incarnation: null,
});

/** `U` keyed with no result, unknown for `reason` (`notRun`); the remote's summary `summary`. */
function worktree(summary: string, reason = PLAN_LOST, notRun = PLAN_LOST_NOT_RUN) {
  const { repo, store } = repoWith([], []);
  key(store, repo.mainId, U, null);
  store.transaction(() =>
    recordUnknownFiles(
      store,
      repo.mainId as never,
      [
        {
          testFile: ref(U),
          key: `key-${U}-done` as CheckKey,
          reason,
          cause: "runner",
          notRun,
          ran: false,
          samples: [],
          revision: 4 as RevisionNumber,
          at: NOW as EpochMs,
        },
      ],
      () => true,
    ),
  );
  writeRemoteSummary(store, repo.mainId as never, summary);
  return { root: repo.main, store, id: repo.mainId as WorktreeId };
}

async function wait(root: string, ask: AskNamed = askNamedRuns, timeoutMs = 10_000) {
  const started = Date.now();
  const ended = await waitForNamed(root, [U], {
    timeoutMs,
    pollMs: 20,
    settleMs: 0,
    now: () => NOW,
    sync: (): DaemonSync => ({ current: synced, stop: () => {} }),
    ask,
    outageAckMs: ACK_MS,
  });
  if (ended.outcome === "unavailable") throw new Error("unavailable");
  return { ended, text: namedText(ended, NOW), ms: Date.now() - started };
}

const pending = (store: Store) => readRetries(store).filter((r) => r.end === null);

describe("a named wait nothing can give a verdict (row 026-108 S3)", () => {
  it("ends once the daemon did not act and the remote is unreachable, the file unknown (#343)", async () => {
    const w = worktree(DOWN);
    const first = await wait(w.root);
    expect(first.ended.outcome).toBe("settled");
    expect(first.ms).toBeLessThan(5_000);
    expect(first.ended.files.map((f) => f.state)).toEqual(["unknown"]);
    expect(first.text).toContain(`; ${IDLE}.`);
    // The blocker and the supported command, as the Remote line names them.
    expect(first.text).toContain(`\`squeal retry ${U}\` runs them again`);
    expect(first.text).not.toContain("the deadline passed");
    expect(pending(w.store)).toHaveLength(1);
    // A second wait joins the same request and ends as soon.
    const second = await wait(w.root);
    expect(second.ended.outcome).toBe("settled");
    expect(second.text).toContain(`Run held: ${U} has a run asked at its inputs before this wait`);
    expect(second.text).toContain(`; ${IDLE}.`);
    expect(pending(w.store)).toHaveLength(1);
  });

  it("ends with #351's fixture: an awake summary and a request tried before this wait", async () => {
    const w = worktree(AWAKE, EXIT_LOST, EXIT_NOT_RUN);
    const row = w.store.testFileKeys.list(w.id).find((r) => r.testFile.path === U);
    const asked = askNoResultRun(w.store, {
      testFile: ref(U),
      key: row?.key as CheckKey,
      session: "earlier",
      reason: "environment",
      at: 1,
      worktreeId: w.id,
    });
    expect(asked.kind).toBe("queued");
    // The predecessor's recovery tried it once, long before this wait.
    markOutageTried(w.store, new Set(pending(w.store).map((r) => r.id)), 100 as EpochMs);
    const ended = await wait(w.root);
    expect(ended.ended.outcome).toBe("settled");
    expect(ended.ms).toBeLessThan(5_000);
    expect(ended.ended.files.map((f) => f.state)).toEqual(["unknown"]);
    expect(ended.text).toContain(`; ${IDLE}.`);
  });

  it("keeps waiting while a connect of the remote is in flight", async () => {
    const w = worktree(CONNECTING);
    const ended = await wait(w.root, askNamedRuns, 600);
    expect(ended.ended.outcome).toBe("timeout");
    expect(ended.text).toContain("the daemon has not asked the remote again yet");
    expect(ended.text).not.toContain(IDLE);
  });

  it("keeps waiting within the time the daemon has to act; ends as before once it asked", async () => {
    const w = worktree(DOWN);
    // The daemon acts after `ACK_MS / 3`: its recovery, refused again, stamps the request.
    const ask: AskNamed = async (...args) => {
      const runs = await askNamedRuns(...args);
      setTimeout(() => {
        markOutageTried(w.store, new Set(pending(w.store).map((r) => r.id)), Date.now() as EpochMs);
      }, ACK_MS / 3);
      return runs;
    };
    const ended = await wait(w.root, ask);
    expect(ended.ended.outcome).toBe("settled");
    expect(ended.text).toContain(
      "the daemon asked the remote once more for this wait, and it is still lost",
    );
    expect(ended.text).not.toContain(IDLE);
  });

  it("keeps waiting while the daemon records a retry or recovery in flight; ends once it ended (R2)", async () => {
    const w = worktree(DOWN);
    const work = new OutageWork(
      w.store,
      w.id,
      () => Date.now() as EpochMs,
      () => {},
    );
    let end = () => {};
    const inFlight = work.track(() => new Promise<void>((r) => (end = r)));
    const held = await wait(w.root, askNamedRuns, 600);
    expect(held.ended.outcome).toBe("timeout");
    expect(held.text).not.toContain(IDLE);
    end();
    await inFlight;
    const ended = await wait(w.root);
    expect(ended.ended.outcome).toBe("settled");
    expect(ended.text).toContain(`; ${IDLE}.`);
  });

  it("holds for work the daemon serving now records, not for a dead predecessor's (R3)", async () => {
    const w = worktree(DOWN);
    const track = (incarnation: string) => {
      const work = new OutageWork(
        w.store,
        w.id,
        () => Date.now() as EpochMs,
        () => {},
        incarnation,
      );
      let end = () => {};
      const inFlight = work.track(() => new Promise<void>((r) => (end = r)));
      return { end, inFlight };
    };
    // Begun by the daemon registered on the worktree: the wait holds.
    const live = track(INCARNATION as string);
    const held = await wait(w.root, askNamedRuns, 600);
    expect(held.ended.outcome).toBe("timeout");
    live.end();
    await live.inFlight;
    // Begun by a daemon that died in flight: its record never ends, and the wait does not hold for it.
    track("0.0.0-test@1#dead");
    const ended = await wait(w.root);
    expect(ended.ended.outcome).toBe("settled");
    expect(ended.ms).toBeLessThan(5_000);
    expect(ended.ended.files.map((f) => f.state)).toEqual(["unknown"]);
    expect(ended.text).toContain(`; ${IDLE}.`);
  });
});

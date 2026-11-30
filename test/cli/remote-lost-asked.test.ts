import { describe, expect, it } from "vitest";
import type { CliIo } from "../../src/cli/main.js";
import { retryCommand } from "../../src/cli/retry.js";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import {
  type AskNamed,
  askNamedRuns,
  askNamedRunsTelling,
} from "../../src/cli/status-wait-ask-store.js";
import { namedText } from "../../src/cli/status-wait-lines.js";
import { waitForNamed } from "../../src/cli/status-wait-paths.js";
import { markOutageTried, readRetries } from "../../src/core/retry/records.js";
import { recordUnknownFiles } from "../../src/core/scheduler/unknown-files.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { EpochMs, RevisionNumber } from "../../src/core/types/common.js";
import type { CheckKey } from "../../src/core/types/keys.js";
import type { NotRunReason } from "../../src/core/types/not-run.js";
import type { Store } from "../../src/core/types/store.js";
import { key, NOW, ref, repoWith } from "./status-wait-fixture.js";

/*
 * Row 026-58 (#333): a keyed file a lost remote left unknown, its planning
 * refused under `whenLost: "not-run"`. A named wait asks its one run, which
 * no runner can start; the wait and a repeated one, and `squeal retry`
 * joining that request, name the remote, the loss reason and time, the
 * policy, that the time it is back is not known, and the recovery, never
 * only "pending" or "no key, a runner call failed". A summary of the same
 * remote that reads healthy again says so and names `retry`. A reason that
 * names no outage reads as before.
 */

const U = "src/u.test.ts";
const SINCE = "2026-11-29T22:26:56.929Z";
const PLAN_LOST_NOT_RUN: NotRunReason = {
  kind: "not-planned",
  remote: "agent37",
  state: "unreachable",
  why: "the host ended",
  since: SINCE,
};
const PLAN_LOST = `runner environment failed: remote agent37 unreachable since ${SINCE} (the host ended); not planned here (whenLost "not-run")`;
const TAIL = "background and edit runs of vitest; planning remote; environment match-local";
const DOWN = `agent37: unreachable (the host ended); ${TAIL}`;
const SLEEPING = `agent37: sleeping; ${TAIL}`;
const OUTAGE = `remote agent37 unreachable since ${SINCE} (the host ended); nothing runs here in its place (whenLost "not-run")`;
const NOT_KNOWN = "when the remote is ready again is not known";
/** A file really queued beside it (`repoWith`'s pending file). */
const Q = "src/a.test.ts";
const REMOTE =
  `Remote: ${OUTAGE}; check \`squeal status\`; ${NOT_KNOWN}; once it is ready, ` +
  `\`squeal retry ${U}\` runs them again and \`squeal status --wait 60000 ${U}\` waits for the result.`;
const HELD =
  "the request is stored, not started: the recorded remote outage holds it and no runner has queued it, so the file stays unknown";
const UNKNOWN_LINE = `  1 ${PLAN_LOST}: ${U}; \`squeal retry ${U}\` runs it once, asking the remote again: while it is lost nothing runs`;
const VERDICT_TAIL =
  `1 left unknown by a lost remote (whenLost "not-run"): \`squeal retry ${U}\`; ${OUTAGE}; ` +
  `once the remote is ready, \`squeal retry ${U}\` runs them again. Worktree: known failures 0; not current: 1 of 1 test file (1 unknown)`;

/** `text` with the wait's measured time as `T`. */
const timed = (text: string) => text.replace(/after \d+(?:\.\d+)? s/g, "after T");

const synced = (): SyncState => ({
  state: "synced",
  revision: 4 as RevisionNumber,
  incarnation: null,
});

/** `U` keyed at revision 4 with no result, unknown for `reason`; the remote's summary `summary`. */
function worktree(
  reason: string,
  summary?: string,
  queued: readonly string[] = [],
  /** `null`: a record of a release before 0.1.684, which stored the sentence alone. */
  notRun: NotRunReason | null | undefined = reason === PLAN_LOST ? PLAN_LOST_NOT_RUN : undefined,
) {
  const { repo, store } = repoWith(queued, []);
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
          ...(notRun == null ? {} : { notRun }),
          ran: false,
          samples: [],
          revision: 4 as RevisionNumber,
          at: NOW as EpochMs,
        },
      ],
      () => true,
    ),
  );
  if (summary !== undefined) writeRemoteSummary(store, repo.mainId as never, summary);
  return { root: repo.main, store };
}

async function wait(root: string, ask: AskNamed = askNamedRuns, timeoutMs = 80, paths = [U]) {
  const ended = await waitForNamed(root, paths, {
    timeoutMs,
    pollMs: 20,
    settleMs: 0,
    now: () => NOW,
    sync: (): DaemonSync => ({ current: synced, stop: () => {} }),
    ask,
  });
  if (ended.outcome === "unavailable") throw new Error("unavailable");
  return { ended, text: namedText(ended, NOW) };
}

async function retry(root: string) {
  let stdout = "";
  const io: CliIo = {
    stdout: (text) => {
      stdout += text;
    },
    stderr: () => {},
    cwd: root,
    env: { CLAUDE_CODE_SESSION_ID: "s1" },
  };
  const code = await retryCommand([U], io, { hostLoad: () => ({ oneMinute: 1, cpus: 8 }) });
  return { code, first: stdout.split("\n")[0] ?? "" };
}

const pending = (store: Store) => readRetries(store).filter((r) => r.end === null);
const remoteLine = (text: string) => text.split("\n").find((l) => l.startsWith("Remote: "));

describe("a run asked of a file a lost remote holds (row 026-58, #333)", () => {
  it("the wait that asks it, and the next, read it stored and not started, the file unknown, never pending", async () => {
    const w = worktree(PLAN_LOST, DOWN);
    const first = await wait(w.root);
    // The wait asked its one run, which stays in the store: no runner starts it.
    expect(pending(w.store)).toHaveLength(1);
    expect(first.ended.files.map((f) => f.state)).toEqual(["unknown"]);
    // No daemon here asks the remote again, so the wait held for that until its bound.
    expect(timed(first.text)).toBe(
      [
        "Revision: 4",
        REMOTE,
        `Selected: ${U}`,
        `Run asked: ${U} was unknown with nothing queued, so this wait asked its one run at these inputs, as \`squeal retry ${U}\` does; ${HELD}; the daemon has not asked the remote again yet.`,
        "Unknown (1):",
        UNKNOWN_LINE,
        `Named test files have no verdict: the deadline passed after T: 1 test file without a current result at revision 4 (1 unknown): ${VERDICT_TAIL}`,
        "",
      ].join("\n"),
    );

    const second = await wait(w.root);
    expect(pending(w.store)).toHaveLength(1);
    expect(second.ended.files.map((f) => f.state)).toEqual(["unknown"]);
    expect(timed(second.text)).toBe(
      timed(first.text).replace(
        /^Run asked: .*$/m,
        `Run held: ${U} has a run asked at its inputs before this wait; ${HELD}; the daemon has not asked the remote again yet.`,
      ),
    );
    for (const text of [first.text, second.text]) {
      expect(text).not.toContain("pending");
      expect(text).not.toContain("a runner call failed");
      expect(text).not.toContain("run --all");
    }
  });

  // Review 0.1.684 B1: a record 0.1.680 wrote (the sentence, no value) joins and is acknowledged
  // as one with its value is: two waits, two tells, both settled.
  it.each([
    ["a record with its reason's value", undefined],
    ["a record of a release before 0.1.684, the sentence alone", null],
  ] as const)(
    "a wait whose daemon asked the remote once ends then, unknown, and says so: %s",
    async (_name, stored) => {
      const w = worktree(PLAN_LOST, DOWN, [], stored);
      let tells = 0;
      // The daemon's recovery, refused again, stamps the request it could not free.
      const ask = askNamedRunsTelling(async () => {
        tells += 1;
        const ids = new Set(pending(w.store).map((r) => r.id));
        markOutageTried(w.store, ids, Date.now() as EpochMs);
      });
      const first = await wait(w.root, ask, 3_000);
      expect(first.ended.outcome).toBe("settled");
      expect(first.text).toContain(
        `; ${HELD}; the daemon asked the remote once more for this wait, and it is still lost.`,
      );
      // Settled, not timed out: the Remote line above names the outage.
      expect(first.text.split("\n")).toContain(REMOTE);
      expect(first.text).toContain(
        "Named test files have no verdict: 1 test file without a current result at revision 4 (1 unknown): " +
          `1 left unknown by a lost remote (whenLost "not-run"): \`squeal retry ${U}\`. Worktree: known failures 0; not current: 1 of 1 test file (1 unknown)`,
      );
      expect(first.text).not.toContain("pending");
      const second = await wait(w.root, ask, 3_000);
      expect(second.ended.outcome).toBe("settled");
      expect(second.text).toContain(
        `Run held: ${U} has a run asked at its inputs before this wait; ${HELD}; the daemon asked the remote once more for this wait, and it is still lost.`,
      );
      expect(tells).toBe(2);
      expect(pending(w.store)).toHaveLength(1);
    },
  );

  it("beside a file really queued: that one stays pending as before, the held one unknown", async () => {
    const w = worktree(PLAN_LOST, DOWN, [Q]);
    const first = await wait(w.root, askNamedRuns, 80, [U, Q]);
    expect(first.ended.files.map((f) => [f.testFile.path, f.state])).toEqual([
      [U, "unknown"],
      [Q, "pending"],
    ]);
    const lines = timed(first.text).split("\n");
    expect(lines).toContain(
      `Run asked: ${U} was unknown with nothing queued, so this wait asked its one run at these inputs, as \`squeal retry ${U}\` does; ${HELD}; the daemon has not asked the remote again yet.`,
    );
    expect(lines).toContain("Pending (1):");
    expect(lines).toContain(
      `  1 queued; no run is open and nothing recorded holds it: ${Q}; the store records no reason the daemon has not taken it (\`squeal status --json\` lists each file's state)`,
    );
    expect(lines).toContain("Unknown (1):");
    expect(lines).toContain(UNKNOWN_LINE);
    expect(lines.at(-2)).toMatch(
      /^Named test files have no verdict: the deadline passed after T: 1 test file still pending at revision 4: 1 queued, nothing recorded holds it; remote agent37 unreachable/,
    );
    const second = await wait(w.root, askNamedRuns, 80, [U, Q]);
    expect(timed(second.text).split("\n")).toContain(
      `Run held: ${U} has a run asked at its inputs before this wait; ${HELD}; the daemon has not asked the remote again yet.`,
    );
    expect(first.text).not.toContain(`${U}; the run is pending`);
  });

  it("retry joining it names the outage and that its time back is not known, never pending", async () => {
    const w = worktree(PLAN_LOST, DOWN);
    await wait(w.root);
    const out = await retry(w.root);
    expect(out.code).toBe(0);
    expect(out.first).toBe(
      `${U} has a run asked at its inputs already, not started: ${OUTAGE}; when it is ready again is not known. ` +
        "This request asks the daemon to try the remote once more now; nothing tries it again on its own: " +
        "the stored run starts once a later retry, named wait or edit reaches the remote while it is ready. " +
        `squeal status --wait 60000 ${U} waits for its result and moves it ahead in the queue.`,
    );
    expect(out.first).not.toContain("pending");
    // A second retry says the same; still one request.
    expect((await retry(w.root)).first).toBe(out.first);
    expect(pending(w.store)).toHaveLength(1);
  });

  it("retry with no request yet queues one and names the outage that holds it", async () => {
    const w = worktree(PLAN_LOST, DOWN);
    const out = await retry(w.root);
    expect(out.code).toBe(0);
    expect(out.first).toMatch(
      new RegExp(
        `^Run queued: ${escaped(U)} has no result at its inputs \\(unknown: runner environment failed: .*\\), not started: ${escaped(OUTAGE)}; when it is ready again is not known\\.`,
      ),
    );
    expect(out.first).not.toContain("It runs once in its turn");
    expect(pending(w.store)).toHaveLength(1);
  });

  it("a summary of the same remote reading healthy again: the loss, the state now and retry", async () => {
    const w = worktree(PLAN_LOST, SLEEPING);
    const first = await wait(w.root);
    expect(remoteLine(first.text)).toBe(
      `Remote: remote agent37 was unreachable since ${SINCE} (the host ended), and nothing ran here in its place (whenLost "not-run"); ` +
        `it reads sleeping now: \`squeal retry ${U}\` asks it again and \`squeal status --wait 60000 ${U}\` waits for the result.`,
    );
    expect((await retry(w.root)).first).toBe(
      `${U} has a run asked at its inputs already, not started: it has no result because remote agent37 was unreachable since ${SINCE} (the host ended) ` +
        `and nothing ran here in its place (whenLost "not-run"); the remote reads sleeping now, so this request asks the daemon to call it again, ` +
        `and the asked run starts once it answers. squeal status --wait 60000 ${U} waits for its result and moves it ahead in the queue.`,
    );
  });

  it("a reason that names no outage reads as before: no Remote line, pending", async () => {
    const w = worktree("runner environment failed: Cannot find module 'vite'", SLEEPING);
    const first = await wait(w.root);
    expect(remoteLine(first.text)).toBeUndefined();
    const second = await wait(w.root);
    expect(second.text).toContain("1 no key, a runner call failed: `squeal run --all --wait`");
    expect((await retry(w.root)).first).toBe(
      `${U} has a run asked at its inputs already, pending, so nothing more is queued. ` +
        `squeal status --wait 60000 ${U} waits for its result and moves it ahead in the queue.`,
    );
  });
});

function escaped(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

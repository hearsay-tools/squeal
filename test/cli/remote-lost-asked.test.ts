import { describe, expect, it } from "vitest";
import type { CliIo } from "../../src/cli/main.js";
import { retryCommand } from "../../src/cli/retry.js";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { askNamedRuns } from "../../src/cli/status-wait-ask-store.js";
import { namedText } from "../../src/cli/status-wait-lines.js";
import { waitForNamed } from "../../src/cli/status-wait-paths.js";
import { readRetries } from "../../src/core/retry/records.js";
import { recordUnknownFiles } from "../../src/core/scheduler/unknown-files.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { EpochMs, RevisionNumber } from "../../src/core/types/common.js";
import type { CheckKey } from "../../src/core/types/keys.js";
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
const PLAN_LOST = `runner environment failed: remote agent37 unreachable since ${SINCE} (the host ended); not planned here (whenLost "not-run")`;
const TAIL = "background and edit runs of vitest; planning remote; environment match-local";
const DOWN = `agent37: unreachable (the host ended); ${TAIL}`;
const SLEEPING = `agent37: sleeping; ${TAIL}`;
const OUTAGE = `remote agent37 unreachable since ${SINCE} (the host ended); nothing runs here in its place (whenLost "not-run")`;
const NOT_KNOWN = "when the remote is ready again is not known";

const synced = (): SyncState => ({
  state: "synced",
  revision: 4 as RevisionNumber,
  incarnation: null,
});

/** `U` keyed at revision 4 with no result, unknown for `reason`; the remote's summary `summary`. */
function worktree(reason: string, summary?: string) {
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

async function wait(root: string) {
  const ended = await waitForNamed(root, [U], {
    timeoutMs: 80,
    pollMs: 20,
    settleMs: 0,
    now: () => NOW,
    sync: (): DaemonSync => ({ current: synced, stop: () => {} }),
    ask: askNamedRuns,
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
  it("the wait that asks it, and the next, name the remote, the policy and the recovery", async () => {
    const w = worktree(PLAN_LOST, DOWN);
    const first = await wait(w.root);
    // The wait asked its one run, which stays pending in the store: no runner starts it.
    expect(pending(w.store)).toHaveLength(1);
    expect(remoteLine(first.text)).toBe(
      `Remote: ${OUTAGE}; check \`squeal status\`; ${NOT_KNOWN}; once it is ready, ` +
        `\`squeal retry ${U}\` runs them again and \`squeal status --wait 60000 ${U}\` waits for the result.`,
    );
    expect(first.text).toMatch(new RegExp(`the deadline passed .*; ${escaped(OUTAGE)}`));

    const second = await wait(w.root);
    expect(pending(w.store)).toHaveLength(1);
    expect(remoteLine(second.text)).toBe(remoteLine(first.text));
    expect(second.text).toContain(
      `1 left unknown by a lost remote (whenLost "not-run"): \`squeal retry ${U}\``,
    );
    expect(second.text).not.toContain("a runner call failed");
    expect(second.text).not.toContain("run --all");
    expect(second.ended.files.map((f) => f.state)).toEqual(["unknown"]);
  });

  it("retry joining it names the outage and that its time back is not known, never pending", async () => {
    const w = worktree(PLAN_LOST, DOWN);
    await wait(w.root);
    const out = await retry(w.root);
    expect(out.code).toBe(0);
    expect(out.first).toBe(
      `${U} has a run asked at its inputs already, not started: ${OUTAGE}; when it is ready again is not known. ` +
        "This request asks the daemon to try the remote once more now; once it is ready, the asked run starts with no new request. " +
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

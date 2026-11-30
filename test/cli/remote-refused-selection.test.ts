import { describe, expect, it } from "vitest";
import { printNamed } from "../../src/cli/named-print.js";
import { heldRunText, outageOf } from "../../src/cli/remote-outage-text.js";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { namedText } from "../../src/cli/status-wait-lines.js";
import { waitForNamed } from "../../src/cli/status-wait-paths.js";
import { namedSnapshot } from "../../src/cli/wait/snapshot.js";
import { appendNote } from "../../src/core/notes.js";
import { nextCheckText } from "../../src/core/runner-host/remote/summary.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { EpochMs, RevisionNumber } from "../../src/core/types/common.js";
import type { Store } from "../../src/core/types/store.js";
import { NOW, repoWith } from "./status-wait-fixture.js";

/*
 * Row 026-59 (#330; spec 026 D8.3, D12.1, 021 D13): a worktree whose test
 * files are not listed because its remote is refused or unreachable under
 * `whenLost: "not-run"`. The named selection reads unknown, never empty, in
 * the text and in the JSON (`selection.unknown`, with the reason), and a
 * refused disk's next check and the command that forces it are named.
 * Without an outage, or under `whenLost: "local"`, the text is as before.
 */

const SOURCE = "src/a.ts";
const DISK = "degraded disk: 22 ms/sync, limit 10 ms";
const CHECK = NOW + 300_000;
const CHECK_ISO = new Date(CHECK).toISOString();
const SINCE = "2026-11-30T11:48:45.677Z";
const TAIL = "background runs of vitest; planning remote; environment match-local";
const REFUSED = `command cmd:lan-1: refused (${DISK}); ${nextCheckText(CHECK, true)}; ${TAIL}`;
const UNREACHABLE = `command cmd:lan-1: unreachable (HTTP 502); ${TAIL}`;

/** A worktree at revision 4 that has listed no test file; its remote's summary and lane note. */
function unlisted(summary: string | null, laneNote: string | null) {
  const { repo, store } = repoWith([], []);
  const id = repo.mainId;
  if (summary !== null) writeRemoteSummary(store, id as never, summary);
  if (laneNote !== null) note(store, id, laneNote);
  return repo.main;
}

function note(store: Store, id: string, text: string) {
  appendNote(store, id as never, {
    at: NOW as EpochMs,
    revision: 4 as RevisionNumber,
    text,
    topic: "remote-lane",
  });
}

const synced = (): DaemonSync => ({
  current: (): SyncState => ({ state: "synced", revision: 4 as RevisionNumber, incarnation: null }),
  stop: () => {},
});

async function named(root: string) {
  const got = await waitForNamed(root as never, [SOURCE], {
    timeoutMs: 120,
    pollMs: 20,
    settleMs: 0,
    now: () => NOW,
    sync: synced,
    ask: async () => [],
  });
  if (got.outcome === "unavailable") throw new Error("unavailable");
  let out = "";
  let err = "";
  const io = { stdout: (t: string) => (out += t), stderr: (t: string) => (err += t), env: {} };
  await printNamed(Promise.resolve(got), { json: true }, io, () => NOW);
  return { got, text: namedText(got, NOW), selection: JSON.parse(out).selection, err };
}

describe("an unlisted selection under a refused or lost remote (row 026-59, #330)", () => {
  it("reads unknown with the refusal, its next disk check and the command that forces it", async () => {
    const root = unlisted(REFUSED, `remote cmd:lan-1 refused: ${DISK}; 0 files not run`);
    const { text, selection, err } = await named(root);

    const unknown = `Selection: unknown, not empty: the test files here are not listed while remote cmd:lan-1 is refused (${DISK}); which test files read these paths is not known yet`;
    expect(text).toContain(`${unknown}\n`);
    expect(err).toContain(`${unknown}\n`);
    expect(text).toContain(
      `Remote: remote cmd:lan-1 refused (${DISK}); nothing runs here in its place (whenLost "not-run"); ` +
        `its disk is measured again at the first run or wait from ${CHECK_ISO}, or at once by a wait after \`squeal remote sleep\`; ` +
        `once a check finds the disk healthy, \`squeal status --wait 60000 ${SOURCE}\` waits for the listing and the result.`,
    );
    expect(text).not.toContain("no test file yet");
    expect(text).not.toContain("still starting");
    expect(text).toContain(
      "Squeal cannot list the test files here while remote cmd:lan-1 is refused",
    );
    expect(selection).toMatchObject({
      result: "none",
      complete: false,
      testFiles: [],
      unknown: {
        reason: "remote-refused",
        remote: "cmd:lan-1",
        detail: DISK,
        since: null,
        nextCheck: { at: CHECK_ISO, force: true },
      },
    });
  });

  it("reads unknown under an unreachable remote, whose return time is not known", async () => {
    const root = unlisted(
      UNREACHABLE,
      `remote cmd:lan-1 unreachable since ${SINCE} (HTTP 502); 0 files not run`,
    );
    const { text, selection } = await named(root);

    expect(text).toContain(
      "Selection: unknown, not empty: the test files here are not listed while remote cmd:lan-1 is unreachable (HTTP 502)",
    );
    expect(text).toContain("when the remote is ready again is not known");
    expect(text).not.toContain("measured again");
    expect(selection.unknown).toEqual({
      reason: "remote-unreachable",
      remote: "cmd:lan-1",
      detail: "HTTP 502",
      since: SINCE,
      nextCheck: null,
    });
  });

  it("reads unknown in a snapshot too", async () => {
    const root = unlisted(REFUSED, `remote cmd:lan-1 refused: ${DISK}; 0 files not run`);
    const got = await namedSnapshot(root as never, [SOURCE], {
      now: () => NOW,
      settleMs: 0,
      sync: synced,
    });
    if (got.outcome === "unavailable") throw new Error("unavailable");
    expect(got.selection.unlisted?.outage).toMatchObject({ state: "refused", reason: DISK });
    const text = namedText(got, NOW);
    expect(text).toContain(
      "No verdict: Squeal cannot list the test files here while remote cmd:lan-1 is refused; they are listed once it is ready.",
    );
    expect(text).not.toContain("no test file yet");
  });

  it("stays as before with no outage, a healthy remote, or whenLost local", async () => {
    const before = "Selection: no test file yet; the list is partial while Squeal catches up with";
    for (const [summary, laneNote] of [
      [null, null],
      [`command cmd:lan-1: awake; ${TAIL}`, null],
      [UNREACHABLE, `remote cmd:lan-1 unreachable since ${SINCE} (HTTP 502); running here`],
    ] as const) {
      const { text, selection } = await named(unlisted(summary, laneNote));
      expect(text).toContain(before);
      // Row 011-443: with no outage, the paths are pending discovery, never a remote's.
      expect(selection.unknown?.reason).toBe("pending-discovery");
      expect(selection.unknown?.remote).toBeNull();
    }
  });
});

describe("a refused disk's next check in the outage texts (row 026-59)", () => {
  const refused = outageOf({
    summary: REFUSED,
    notes: [],
    reasons: [`remote cmd:lan-1 refused (${DISK}); not run here (whenLost "not-run")`],
  });

  it("is read from the summary for the refused remote", () => {
    expect(refused).toEqual({
      remote: "cmd:lan-1",
      state: "refused",
      reason: DISK,
      since: null,
      nextCheck: { at: CHECK_ISO, force: true },
    });
  });

  it("replaces the 'not known' of a held run's text", () => {
    if (refused === null) throw new Error("no outage");
    const text = heldRunText({ outage: refused, now: null });
    expect(text).toContain(`its disk is measured again at the first run or wait from ${CHECK_ISO}`);
    expect(text).not.toContain("when it is ready again is not known");
  });

  it("names no forcing command on a machine that does not sleep on idle", () => {
    const always = outageOf({
      summary: `command cmd:lan-1: refused (${DISK}); ${nextCheckText(CHECK, false)}; ${TAIL}`,
      notes: [],
      reasons: [`remote cmd:lan-1 refused (${DISK}); not run here (whenLost "not-run")`],
    });
    expect(always?.nextCheck).toEqual({ at: CHECK_ISO, force: false });
    if (always === null) throw new Error("no outage");
    expect(heldRunText({ outage: always, now: null })).not.toContain("remote sleep");
  });
});

import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { type CliIo, main } from "../../src/cli/main.js";
import { socketPathFor } from "../../src/core/daemon/paths.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { DORMANT_TEXT } from "../../src/core/runner-host/remote/daemon-lane.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { DaemonRecord } from "../../src/core/types/store-records.js";
import { appendRevisions, fakeRepo, seedStore } from "../status/helpers.js";
import { type Answer, closeFakeDaemons, fakeDaemon } from "./fake-daemon.js";
import { INCARNATION, NOW } from "./status-wait-fixture.js";

/*
 * Row 011-443 (the human, 2026-11-30, task d9b276fa): `squeal status <path>`
 * while the worktree's remote is dormant has no listing to select from, and
 * a snapshot never wakes the remote (spec 026 D14.5). Text and JSON say the
 * selection is unknown and name the command that wakes it; exit 3, never an
 * empty selection read as "selected by nothing".
 */

const FILE = "src/a.test.ts";
const WAKE = `squeal status --wait 60000 ${FILE}`;
const UNKNOWN = `Selection: unknown, not empty: tests not listed: remote dormant (starts on first code edit or squeal run); \`${WAKE}\` wakes it and waits for the test files these paths select`;

afterEach(closeFakeDaemons);

const synced: Answer = {
  ok: true,
  type: "sync",
  requestId: "y1",
  revision: 1,
  error: null,
  moves: true,
  incarnation: INCARNATION,
};

/** A worktree at revision 1 with no listing, its remote dormant, `FILE` on disk; a daemon when `live`. */
async function dormantRepo(live: boolean) {
  const repo = fakeRepo();
  const store = seedStore(repo);
  const socketPath = socketPathFor(worktreeIdFor(repo.main));
  const daemon: DaemonRecord = {
    socketPath,
    startedAt: NOW - 60_000,
    heartbeatAt: NOW - 1_000,
    heartbeatIntervalMs: 5_000,
    squealVersion: "0.0.0-test",
    token: "live",
  } as DaemonRecord;
  store.worktrees.upsert({
    id: repo.mainId,
    root: repo.main,
    commonDir: repo.commonDir,
    isMain: true,
    registeredAt: 1,
    daemon: live ? daemon : null,
  });
  appendRevisions(store, repo.mainId, 1, { head: null, dirty: true });
  writeRemoteSummary(store, repo.mainId, `agent37 ${DORMANT_TEXT}`);
  mkdirSync(join(repo.main, "src"), { recursive: true });
  writeFileSync(join(repo.main, FILE), "");
  if (live) await fakeDaemon(socketPath, { sync: [synced], "sync-status": [synced] });
  return repo.main;
}

async function status(args: string[], cwd: string) {
  let stdout = "";
  let stderr = "";
  const io: CliIo = {
    stdout: (t) => {
      stdout += t;
    },
    stderr: (t) => {
      stderr += t;
    },
    cwd,
    now: () => NOW,
    env: {},
  };
  const code = await main(args, io);
  return { code, stdout, stderr };
}

describe("status <path> on a dormant remote reads an unknown selection (row 011-443)", () => {
  it.each([
    ["a live daemon", true],
    ["no daemon", false],
  ])("with %s: text and JSON say unknown, name the wake, exit 3", async (_, live) => {
    const root = await dormantRepo(live);

    const text = await status(["status", FILE], root);
    const json = await status(["status", "--json", FILE], root);

    expect(text.code).toBe(3);
    expect(text.stdout).toContain(UNKNOWN);
    expect(json.code).toBe(3);
    const { selection } = JSON.parse(json.stdout);
    expect(selection).toMatchObject({ result: "none", testFiles: [], complete: false });
    expect(selection.reason).not.toBe("unmatched");
    expect(selection.unknown).toEqual({
      reason: "remote-dormant",
      remote: null,
      detail: "tests not listed: remote dormant (starts on first code edit or squeal run)",
      since: null,
      nextCheck: null,
      pending: [FILE],
      wake: WAKE,
    });
    expect(json.stderr).toContain(UNKNOWN);
  });
});

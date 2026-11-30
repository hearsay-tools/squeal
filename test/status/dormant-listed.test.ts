import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { type CliIo, main } from "../../src/cli/main.js";
import { listingSettled } from "../../src/cli/wait/listing.js";
import { headerLines } from "../../src/core/delivery/header.js";
import { DORMANT_TEXT } from "../../src/core/runner-host/remote/daemon-lane.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import { readHeader } from "../../src/core/state/header.js";
import { notCurrentText } from "../../src/core/status/checks.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import type { CheckKey } from "../../src/core/types/keys.js";
import type { DaemonRecord } from "../../src/core/types/store-records.js";
import { CODE_OFF } from "../helpers/policy.js";
import { appendRevisions, check, fakeRepo, fileCheck, seedStore, state } from "./helpers.js";

/*
 * Spec 026 D14.6 and D29.3 (row 026-70): a dormant worktree that listed and
 * keyed its tests (D28) shows its counts and keeps the dormant state: the
 * header's `remoteState`, the dormant clause in hook headers and Stop's
 * counts, `squeal status` and its `--json`, and each unknown file's reason.
 * A listing wait still settles at once. Before this row the header dropped
 * the dormant state at the first `test_file_keys` row.
 */

const NOW = Date.UTC(2026, 10, 30, 12, 0, 0);
const LIVE: DaemonRecord = {
  socketPath: "/tmp/squeal-dormant-listed.sock",
  startedAt: NOW - 60_000,
  heartbeatAt: NOW - 2_000,
  heartbeatIntervalMs: 5_000,
  squealVersion: "0.0.0-test",
  token: "live",
};
const A = "test/a.test.ts";
const B = "test/b.test.ts";
const LEGACY = `agent37 ${DORMANT_TEXT}`;
const STACK = "stack dormant: starts on first code edit or squeal run (local, lan-1, cloud)";
const WAITING = "stack dormant: waiting for lease: local 2/2, cloud 6/6";
/** D23.1: a stack bound to no pool under `whenFull: "not-run"`. */
const NO_POOL =
  'stack dormant: no pool free (local full 2/2; cloud full 6/6); not run until the next code edit or squeal run (whenFull "not-run")';
/** Row 026-71: a stack under `"remote-key"` with a machine record. */
const STACK_NAMED =
  "stack (linux/x64, Node v26.13.0, dormant): starts on first code edit or squeal run (lan-1, cloud)";
/** Under `"remote-key"` with a machine record (`dormantLine`). */
const NAMED =
  "agent37 (linux/x64, Node v26.13.0, dormant): starts on first code edit or squeal run";

/** A listed worktree: `A` passed from the store, `B` keyed with no result; its remote summary `summary`. */
function listed(summary: string) {
  const repo = fakeRepo();
  const store = seedStore(repo);
  const id = repo.mainId;
  writeFileSync(join(repo.main, "squeal.config.json"), JSON.stringify(CODE_OFF));
  store.worktrees.upsert({
    id,
    root: repo.main,
    commonDir: repo.commonDir,
    isMain: true,
    registeredAt: 1,
    daemon: LIVE,
  });
  appendRevisions(store, id, 1, { head: null, dirty: false });
  recordRefinedApplied(store, id, 1);
  store.testFileKeys.upsertMany(
    [A, B].map((path) => ({
      worktreeId: id,
      testFile: { project: "", path: path as never },
      key: `k-${path}` as CheckKey,
      revision: 1,
      pending: null,
    })),
  );
  store.knownStates.upsertMany([state(id, check(A, "a")), state(id, fileCheck(A))]);
  writeRemoteSummary(store, id, summary);
  return { store, id, root: repo.main as AbsolutePath };
}

async function cli(cwd: string, args: readonly string[]) {
  let out = "";
  const io: CliIo = {
    stdout: (t) => {
      out += t;
    },
    stderr: () => {},
    cwd,
    now: () => NOW,
    env: {},
  };
  const code = await main([...args], io);
  return { code, out };
}

describe("a listed dormant worktree keeps its dormant state (spec 026 D29.3)", () => {
  it("the header keeps remoteState beside the listing, for a legacy entry and a stack", () => {
    for (const summary of [LEGACY, STACK, NAMED, STACK_NAMED]) {
      const w = listed(summary);
      const header = readHeader(w.store, w.id);
      expect(header.testFilesListed).toBe(true);
      expect(header.remoteState, summary).toBe("dormant");
      expect(header.remoteLeaseWait).toBeUndefined();
      expect(header.testFileCounts).toEqual({ current: 1, pending: 0, stale: 0, unknown: 1 });
    }
    const lease = listed(WAITING);
    const waiting = readHeader(lease.store, lease.id);
    expect([waiting.remoteState, waiting.remoteLeaseWait]).toEqual([
      "dormant",
      "local 2/2, cloud 6/6",
    ]);
    const woken = listed("agent37 agent37:eu:vm:i1: connecting");
    expect(readHeader(woken.store, woken.id).remoteState).toBeUndefined();
  });

  it("hook headers and Stop's counts say the remote is dormant beside the counts", () => {
    const w = listed(LEGACY);
    const header = readHeader(w.store, w.id);
    const dormant = "The remote is dormant: `squeal run` or a code edit starts it.";
    expect(headerLines(header, "squeal", "full").join("\n")).toContain(dormant);
    expect(
      headerLines(header, "squeal", "news", { countsOwed: { lookupOnly: false } }).join("\n"),
    ).toContain(dormant);
    expect(notCurrentText(header)).toBe(
      "; not current: 1 of 2 test files (1 unknown); remote dormant (starts on first code edit or squeal run)",
    );

    const s = listed(STACK);
    const stack = readHeader(s.store, s.id);
    expect(headerLines(stack, "squeal", "full").join("\n")).toContain(dormant);

    const l = listed(WAITING);
    const waiting = readHeader(l.store, l.id);
    const lease =
      "The remote is dormant, waiting for a lease (local 2/2, cloud 6/6); runs start once one is free.";
    expect(headerLines(waiting, "squeal", "full").join("\n")).toContain(lease);
    expect(notCurrentText(waiting)).toBe(
      "; not current: 1 of 2 test files (1 unknown); remote dormant, waiting for a lease (local 2/2, cloud 6/6)",
    );

    const woken = listed("agent37 agent37:eu:vm:i1: connecting");
    const text = headerLines(readHeader(woken.store, woken.id), "squeal", "full").join("\n");
    expect(text).not.toContain("dormant");
  });

  it("squeal status and --json keep the counts and the dormant state", async () => {
    const w = listed(LEGACY);
    const { code, out } = await cli(w.root, ["status"]);
    expect(code).toBe(0);
    expect(out).toContain("Known failures: 0; not current: 1 of 2 test files (1 unknown)");
    expect(out).toContain(`Remote: ${LEGACY}`);
    expect(out).not.toContain("tests not listed");

    const json = JSON.parse((await cli(w.root, ["status", "--json"])).out) as Record<
      string,
      unknown
    >;
    expect(json.remote).toBe(LEGACY);
    expect(json.remoteState).toBe("dormant");
    expect(json.testFilesListed).toBe(true);

    const named = listed(NAMED);
    const text = (await cli(named.root, ["status"])).out;
    expect(text).toContain(
      "Remote: agent37 (linux/x64, Node v26.13.0, dormant): starts on first code edit or squeal run",
    );
    expect(text).toContain("remote dormant (starts on first code edit or squeal run)");
    const parsed = JSON.parse((await cli(named.root, ["status", "--json"])).out) as Record<
      string,
      unknown
    >;
    expect([parsed.remote, parsed.remoteState]).toEqual([NAMED, "dormant"]);
  });

  it("an unknown file says it is not run because the remote is dormant, and what starts it", async () => {
    const w = listed(LEGACY);
    const json = JSON.parse((await cli(w.root, ["status", "--json"])).out) as {
      unknownTestFiles: { files: { testFile: { path: string }; reason: string }[] };
    };
    expect(json.unknownTestFiles.files.map((f) => [f.testFile.path, f.reason])).toEqual([
      [B, "not run: the remote is dormant; a code edit or `squeal run` starts it"],
    ]);
    const waiting = listed(WAITING);
    const lease = JSON.parse((await cli(waiting.root, ["status", "--json"])).out) as {
      unknownTestFiles: { files: { reason: string }[] };
    };
    expect(lease.unknownTestFiles.files[0]?.reason).toBe(
      "not run: the remote is dormant, waiting for a lease (local 2/2, cloud 6/6); it runs once a lease is claimed",
    );
  });

  it("squeal retry of a listed file stores its run, exits 0, and says why it is not started in each mode", async () => {
    const cases = [
      [
        WAITING,
        "not started: the remote is dormant, waiting for a lease (local 2/2, cloud 6/6); it runs once a lease is claimed",
      ],
      [
        NO_POOL,
        "not started: no pool is free (local full 2/2; cloud full 6/6); it is not run until the next code edit or squeal run",
      ],
    ] as const;
    for (const [summary, why] of cases) {
      const w = listed(summary);
      const first = await cli(w.root, ["retry", B]);
      expect(first.code, summary).toBe(0);
      expect(first.out).toContain(
        `Run queued: ${B} has no result at its inputs, ${why}; that is its one run at these inputs`,
      );
      expect(first.out).not.toMatch(/runs once in its turn|runs once one is free/);
      const again = await cli(w.root, ["retry", B]);
      expect(again.code).toBe(0);
      expect(again.out).toContain(`${B} has a run asked at its inputs already, ${why}.`);

      w.store.knownStates.upsertMany([
        state(w.id, check(B, "b"), { outcome: "fail", summary: "boom", fingerprint: "f" }),
      ]);
      const failed = await cli(w.root, ["retry", B, "--reason", "load"]);
      expect(failed.code).toBe(0);
      expect(failed.out).toContain(`Retry queued (reason: load): ${B} is ${why}.`);
    }
    const reason = JSON.parse((await cli(listed(NO_POOL).root, ["status", "--json"])).out) as {
      unknownTestFiles: { files: { reason: string }[] };
    };
    expect(reason.unknownTestFiles.files[0]?.reason).toBe(
      "not run: no pool is free (local full 2/2; cloud full 6/6); it is not run until the next code edit or squeal run",
    );

    // A plain dormant remote keeps today's line: the retry is the wake.
    const plain = await cli(listed(LEGACY).root, ["retry", B]);
    expect(plain.out).toContain("It runs once in its turn");
  });

  it("a listing wait on a listed dormant worktree settles at once", () => {
    for (const summary of [LEGACY, NAMED, STACK_NAMED, WAITING, NO_POOL]) {
      const w = listed(summary);
      expect(listingSettled(w.store, w.id, w.root, readHeader(w.store, w.id)), summary).toBe(true);
    }
  });
});

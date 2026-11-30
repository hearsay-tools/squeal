import { describe, expect, it, vi } from "vitest";
import { fixture, git, linkInstall, ref } from "../commit/at-keys-fixture.js";
import { SLOW } from "../scheduler/cleanup.js";
import { control, remotes, resetRemotes } from "./proof-dormant-kit.js";
import { run, testOf } from "./status-at-kit.js";
import { realCommitDaemon } from "./status-at-real-daemon.js";

vi.mock("../../src/core/runner-host/remote/daemon-lane.js", async (importActual) => {
  const actual =
    await importActual<typeof import("../../src/core/runner-host/remote/daemon-lane.js")>();
  const { fakeDaemonRemote } = await import("./proof-dormant-kit.js");
  return { ...actual, createDaemonRemote: fakeDaemonRemote };
});

/*
 * Row 023-94 (issue #329; spec 023 D7.3, spec 026 D14.5, D14.6, D21.4):
 * `status --at --run` on a commit daemon whose start's wake listed nothing,
 * a stack that found no pool free, reads that with the retry, the call
 * itself; the retry wakes the reused daemon again and reads a result once
 * a remote serves. `--wait` wakes it too; a plain `status --at` read never
 * does.
 */

const A = ref("test/a.test.ts");
const LEASE =
  "tests not listed: remote dormant, waiting for a lease (local 2/2); they run once one is free; " +
  "run the same squeal status --at --run again to wake it";

type Side = { state: string; reason?: string; origin?: { kind: string } };
const atOf = (out: string, path: string) =>
  (JSON.parse(out).files as { path: string; at: Side }[]).find((x) => x.path === path)?.at;

function leaseWaiting() {
  resetRemotes();
  control.lease = true;
  const f = fixture({ "src/a.ts": "export const value = 1;\n", [A.path]: testOf("a", 1) });
  const a = git(f.root, "rev-parse", "HEAD").trim();
  f.commit({ "src/a.ts": "export const value = 2;\n" });
  const commit = realCommitDaemon(f.root);
  const options = {
    cacheRoot: f.cacheRoot,
    install: linkInstall().install,
    daemons: commit.daemons,
  };
  const at = (more: object) => run(f, { commit: a, paths: [A.path], json: true, ...more }, options);
  return { a, at, started: commit.started };
}

const RUN = { run: { allMissing: false }, waitMs: Infinity };

describe("status --at on a commit daemon whose wake listed nothing (row 023-94)", SLOW, () => {
  it("--run names the lease wait with the retry; the retry wakes it and reads a result", {
    timeout: 300_000,
  }, async () => {
    const { a, at, started } = leaseWaiting();
    const first = await at(RUN);
    expect(atOf(first.out, A.path), first.err + first.out).toEqual({
      state: "not determined",
      reason: `its commit daemon at ${a.slice(0, 9)}: ${LEASE}`,
    });
    const text = await at({ ...RUN, json: false });
    expect(text.out).toContain(LEASE);
    expect(remotes[0]?.wakes, "the start's wake and each --run's").toBe(3);

    control.lease = false;
    const retried = await at(RUN);
    expect(atOf(retried.out, A.path), retried.err + retried.out).toMatchObject({
      state: "pass",
      origin: { kind: "commit" },
    });
    expect(started).toHaveLength(1);
    expect(remotes[0]?.wakes).toBe(4);
  });

  it("a plain read wakes nothing; --wait wakes it", { timeout: 300_000 }, async () => {
    const { at } = leaseWaiting();
    await at(RUN);
    expect(remotes[0]?.wakes).toBe(2);

    control.lease = false;
    await at({});
    expect(remotes[0]?.wakes, "a plain status --at read never wakes").toBe(2);

    const waited = await at({ waitMs: 20_000 });
    expect(remotes[0]?.wakes, "--wait wakes it").toBe(3);
    // Listed and keyed now; --wait queues nothing, so it has no result yet.
    expect(atOf(waited.out, A.path), waited.err + waited.out).toMatchObject({
      state: "no result",
      key: expect.stringMatching(/^[0-9a-f]{64}$/),
    });
  });

  it("--wait with no paths wakes it too, and names the lease wait with a retry that works", {
    timeout: 300_000,
  }, async () => {
    const { at } = leaseWaiting();
    await at(RUN);
    expect(remotes[0]?.wakes).toBe(2);

    const all = { paths: [], waitMs: 5_000 };
    const waiting = await at(all);
    expect(remotes[0]?.wakes, "--wait with no paths wakes it").toBe(3);
    expect(atOf(waiting.out, A.path), waiting.err + waiting.out).toEqual({
      state: "not determined",
      reason: expect.stringContaining(LEASE),
    });
    const text = await at({ ...all, json: false });
    expect(text.out).toContain(LEASE);
    expect(text.out).not.toContain("lists no such test file");

    control.lease = false;
    const listed = await at(all);
    expect(remotes[0]?.wakes).toBe(5);
    expect(atOf(listed.out, A.path), listed.err + listed.out).toMatchObject({
      state: "no result",
      key: expect.stringMatching(/^[0-9a-f]{64}$/),
    });
  });
});

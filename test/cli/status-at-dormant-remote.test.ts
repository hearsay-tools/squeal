import { describe, expect, it, vi } from "vitest";
import { fixture, git, linkInstall, ref } from "../commit/at-keys-fixture.js";
import { SLOW } from "../scheduler/cleanup.js";
import { remotes, resetRemotes } from "./proof-dormant-kit.js";
import { run, testOf } from "./status-at-kit.js";
import { realCommitDaemon } from "./status-at-real-daemon.js";

vi.mock("../../src/core/runner-host/remote/daemon-lane.js", async (importActual) => {
  const actual =
    await importActual<typeof import("../../src/core/runner-host/remote/daemon-lane.js")>();
  const { fakeDaemonRemote } = await import("./proof-dormant-kit.js");
  return { ...actual, createDaemonRemote: fakeDaemonRemote };
});

/*
 * Row 023-94 (issue #329; spec 023 D7.3, spec 026 D1.2, D14.5): `status
 * --at --run` on a commit daemon whose remote starts on demand, or whose
 * policy has no test group at `edit` or `pause`. Its commit worktree is a
 * clean checkout with no watcher: a named listed test file is still
 * listed, keyed, queued and run there.
 */

const A = ref("test/a.test.ts");
const MANUAL = { checks: [{ name: "unit", runner: "vitest", at: "manual" }] };

type Side = { state: string; origin?: { kind: string } };
const atOf = (out: string, path: string) =>
  (JSON.parse(out).files as { path: string; at: Side }[]).find((x) => x.path === path)?.at;

async function runAtCommit(config: object) {
  resetRemotes();
  const f = fixture({
    "squeal.config.json": `${JSON.stringify(config)}\n`,
    "src/a.ts": "export const value = 1;\n",
    [A.path]: testOf("a", 1),
  });
  const a = git(f.root, "rev-parse", "HEAD").trim();
  f.commit({ "src/a.ts": "export const value = 2;\n" });
  const commit = realCommitDaemon(f.root);
  const options = {
    cacheRoot: f.cacheRoot,
    install: linkInstall().install,
    daemons: commit.daemons,
  };
  const called = await run(
    f,
    { commit: a, paths: [A.path], json: true, run: { allMissing: false }, waitMs: Infinity },
    options,
  );
  return { called, started: commit.started };
}

describe("status --at --run on a commit daemon that starts dormant (row 023-94)", SLOW, () => {
  it("lists, keys and runs the named file under an on-demand remote", {
    timeout: 300_000,
  }, async () => {
    const { called, started } = await runAtCommit({});
    expect(started).toHaveLength(1);
    expect(remotes.map((r) => r.root)).toContain(started[0]);
    expect(atOf(called.out, A.path), called.err + called.out).toMatchObject({
      state: "pass",
      origin: { kind: "commit" },
    });
    expect(JSON.parse(called.out).run.commit).toMatchObject({ files: 1, known: 1, running: 0 });
  });

  it("lists, keys and runs the named file under a policy with no test group at edit or pause", {
    timeout: 300_000,
  }, async () => {
    const { called, started } = await runAtCommit(MANUAL);
    expect(started).toHaveLength(1);
    expect(atOf(called.out, A.path), called.err + called.out).toMatchObject({
      state: "pass",
      origin: { kind: "commit" },
    });
    expect(JSON.parse(called.out).run.commit).toMatchObject({ files: 1, known: 1, running: 0 });
  });
});

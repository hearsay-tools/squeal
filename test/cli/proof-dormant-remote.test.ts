import { describe, expect, it, onTestFinished, vi } from "vitest";
import { fixture, git, linkInstall, ref } from "../commit/at-keys-fixture.js";
import { SLOW } from "../scheduler/cleanup.js";
import { remotes, resetRemotes } from "./proof-dormant-kit.js";
import { prove } from "./proof-kit.js";
import { clean, testOf } from "./status-at-kit.js";
import { inProcessCommitDaemons } from "./status-at-real-daemon.js";

vi.mock("../../src/core/runner-host/remote/daemon-lane.js", async (importActual) => {
  const actual =
    await importActual<typeof import("../../src/core/runner-host/remote/daemon-lane.js")>();
  const { fakeDaemonRemote } = await import("./proof-dormant-kit.js");
  return { ...actual, createDaemonRemote: fakeDaemonRemote };
});

/*
 * Row 023-94 (issue #329; spec 023 D7.6, spec 026 D1.2, D14.5): proof's
 * green side on a commit daemon whose remote starts on demand, or whose
 * policy has no test group at `edit` or `pause`. The commit worktree is a
 * clean checkout with no watcher, so nothing but the daemon's start can
 * open its runners: a named listed test file is listed, keyed and run
 * there, not read as `no runner lists it`.
 */

const TEST = ref("test/a.test.ts");
const MANUAL = { checks: [{ name: "unit", runner: "vitest", at: "manual" }] };

/** Commit A holds the bug (`value` 1); HEAD fixes it and adds the test that expects 2. */
function sourceFix(config: object) {
  const f = fixture({
    "squeal.config.json": `${JSON.stringify(config)}\n`,
    "src/a.ts": "export const value = 1;\n",
  });
  const a = git(f.root, "rev-parse", "HEAD").trim();
  f.commit({ "src/a.ts": "export const value = 2;\n", [TEST.path]: testOf("a", 2) });
  return { f, a };
}

async function proveOnCommitDaemon(config: object) {
  resetRemotes();
  const { f, a } = sourceFix(config);
  const kit = inProcessCommitDaemons({ install: linkInstall().install });
  onTestFinished(() => kit.stop());
  const options = { cacheRoot: f.cacheRoot, install: linkInstall().install, daemons: kit.daemons };
  const result = await prove(f, { files: [TEST.path], base: a }, options);
  return { f, kit, result };
}

describe("proof's green side on a commit daemon that starts dormant (row 023-94)", SLOW, () => {
  it("lists, keys and runs the named file under an on-demand remote", async () => {
    const { f, kit, result } = await proveOnCommitDaemon({});
    expect(kit.started).toHaveLength(1);
    expect(remotes.map((r) => r.root)).toContain(kit.started[0]);
    expect(result.files[0], result.why).toMatchObject({
      verdict: "proven",
      green: { end: "pass", from: "run" },
    });
    expect(result.code, result.why).toBe(0);
    await kit.stop();
    clean(f);
  });

  it("lists, keys and runs the named file under a policy with no test group at edit or pause", async () => {
    const { f, kit, result } = await proveOnCommitDaemon(MANUAL);
    expect(kit.started).toHaveLength(1);
    expect(result.files[0], result.why).toMatchObject({
      verdict: "proven",
      green: { end: "pass", from: "run" },
    });
    expect(result.code, result.why).toBe(0);
    await kit.stop();
    clean(f);
  });
});

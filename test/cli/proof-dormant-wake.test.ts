import { describe, expect, it, onTestFinished, vi } from "vitest";
import { fixture, git, linkInstall, ref } from "../commit/at-keys-fixture.js";
import { SLOW } from "../scheduler/cleanup.js";
import { control, remotes, resetRemotes } from "./proof-dormant-kit.js";
import { prove } from "./proof-kit.js";
import { testOf } from "./status-at-kit.js";
import { inProcessCommitDaemons } from "./status-at-real-daemon.js";

vi.mock("../../src/core/runner-host/remote/daemon-lane.js", async (importActual) => {
  const actual =
    await importActual<typeof import("../../src/core/runner-host/remote/daemon-lane.js")>();
  const { fakeDaemonRemote } = await import("./proof-dormant-kit.js");
  return { ...actual, createDaemonRemote: fakeDaemonRemote };
});

/*
 * Row 023-94 (issue #329; spec 023 D7.6, spec 026 D14.6, D21.3, D21.4):
 * proof's green side on a commit daemon whose start's wake listed nothing,
 * a stack that found no pool free: the file reads that, with the retry
 * (the call itself), in the text and the JSON, never `no runner lists it`.
 * The retry wakes the reused daemon again and gets a verdict once a remote
 * serves. A daemon that listed is not woken again; a completed listing
 * that leaves the named file out still reads `no runner lists it`. Proof
 * waits within `--timeout` while the start's wake connects.
 */

const TEST = ref("test/a.test.ts");
const LEASE =
  "tests not listed: remote dormant, waiting for a lease (local 2/2); they run once one is free; " +
  "run the same squeal proof again to wake it";

function sourceFix(more: Record<string, string> = {}) {
  resetRemotes();
  const f = fixture({ "squeal.config.json": "{}\n", "src/a.ts": "export const value = 1;\n" });
  const a = git(f.root, "rev-parse", "HEAD").trim();
  const head = f.commit({
    "src/a.ts": "export const value = 2;\n",
    [TEST.path]: testOf("a", 2),
    ...more,
  });
  const kit = inProcessCommitDaemons({ install: linkInstall().install });
  onTestFinished(() => kit.stop());
  const options = { cacheRoot: f.cacheRoot, install: linkInstall().install, daemons: kit.daemons };
  return { f, a, at: head.slice(0, 9), kit, options };
}

describe("proof on a commit daemon whose wake listed nothing (row 023-94)", SLOW, () => {
  it("names the lease wait with the retry, in text and JSON; the retry wakes it and proves", async () => {
    const { f, a, at, kit, options } = sourceFix();
    control.lease = true;

    const json = await prove(f, { files: [TEST.path], base: a }, options);
    expect(json.code, json.why).toBe(3);
    const reason = `its commit daemon at ${at}: ${LEASE}`;
    expect(json.files[0], json.why).toMatchObject({ verdict: "not comparable", reason });
    expect(json.out).not.toContain("no runner lists it");
    const text = await prove(f, { files: [TEST.path], base: a, json: false }, options);
    expect(text.out).toContain(`${TEST.path}: not comparable (${reason})`);
    expect(kit.started).toHaveLength(1);
    expect(remotes[0]?.wakes, "the start's wake and each call's").toBe(3);

    // A pool is free now: the same call wakes the reused daemon again and proves.
    control.lease = false;
    const retried = await prove(f, { files: [TEST.path], base: a }, options);
    expect(retried.files[0], retried.why).toMatchObject({
      verdict: "proven",
      green: { end: "pass", from: "run" },
    });
    expect(retried.code, retried.why).toBe(0);
    expect(kit.started).toHaveLength(1);
    expect(remotes).toHaveLength(1);
    expect(remotes[0]?.wakes).toBe(4);
  });

  it("does not wake a reused daemon that listed; a file the listing leaves out reads no runner lists it", async () => {
    const OUT = "test/a.check.ts";
    const { f, a, at, kit, options } = sourceFix({ [OUT]: testOf("a", 2) });
    const first = await prove(f, { files: [TEST.path], base: a }, options);
    expect(first.files[0], first.why).toMatchObject({ verdict: "proven" });
    expect(remotes[0]?.wakes).toBe(1);

    const out = await prove(f, { files: [OUT], base: a }, options);
    expect(out.files[0], out.why).toMatchObject({
      verdict: "not comparable",
      reason: `no runner lists it at ${at}`,
    });
    expect(remotes[0]?.wakes, "a daemon that listed is not woken again").toBe(1);
    expect(kit.started).toHaveLength(1);
  });

  it("waits within --timeout while the start's wake connects, then reads not run (budget)", async () => {
    const { f, a, kit, options } = sourceFix();
    let release = () => {};
    control.listing = new Promise((resolve) => {
      release = resolve;
    });
    // Released before the daemon stops, so its stop does not wait on the listing.
    onTestFinished(async () => {
      release();
      await kit.stop();
    });
    const started = Date.now();
    const result = await prove(f, { files: [TEST.path], base: a, timeoutSeconds: 6 }, options);
    expect(Date.now() - started).toBeGreaterThanOrEqual(5_000);
    expect(Date.now() - started).toBeLessThan(6_000 + 4_000);
    expect(result.code, result.why).toBe(3);
    expect(result.files[0]).toMatchObject({ verdict: "not comparable", reason: "budget" });
    expect(result.report.rerun).toContain("--timeout 60");
    expect(remotes[0]?.wakes).toBe(1);
  });
});

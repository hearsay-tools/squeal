import { describe, expect, it, onTestFinished, vi } from "vitest";
import { fixture, git, linkInstall, ref } from "../commit/at-keys-fixture.js";
import { SLOW } from "../scheduler/cleanup.js";
import { control, LOST_SINCE, remotes, resetRemotes } from "./proof-dormant-kit.js";
import { prove } from "./proof-kit.js";
import { run, testOf } from "./status-at-kit.js";
import { inProcessCommitDaemons, realCommitDaemon } from "./status-at-real-daemon.js";

vi.mock("../../src/core/runner-host/remote/daemon-lane.js", async (importActual) => {
  const actual =
    await importActual<typeof import("../../src/core/runner-host/remote/daemon-lane.js")>();
  const { fakeDaemonRemote } = await import("./proof-dormant-kit.js");
  return { ...actual, createDaemonRemote: fakeDaemonRemote };
});

/*
 * Row 023-94 (issue #329; spec 026 D8.3, D12, row 026-31): a commit
 * daemon whose start's wake reached a remote that refused or was lost
 * (`whenLost: "not-run"`) lists nothing. Proof and `status --at --run`
 * name the remote, its reason and the policy, with the retry, the same in
 * text and JSON; once the remote serves, the same call on the reused
 * daemon lists and gets a verdict.
 */

const TEST = ref("test/a.test.ts");
const NOT_RUN = 'nothing runs here in its place (whenLost "not-run")';
const OUTAGE = {
  refused: "remote agent37:eu:vm:i1 refused (degraded disk: 12 MB/s)",
  lost: `remote agent37:eu:vm:i1 unreachable since ${LOST_SINCE} (the host ended)`,
} as const;

type Side = { state: string; reason?: string; origin?: { kind: string } };
const atOf = (out: string, path: string) =>
  (JSON.parse(out).files as { path: string; at: Side }[]).find((x) => x.path === path)?.at;

describe.each(["refused", "lost"] as const)(
  "a commit daemon whose remote was %s at its start (row 023-94)",
  (outage) => {
    it(
      "proof names it with the retry, text and JSON alike; the retry proves once it serves",
      SLOW,
      async () => {
        resetRemotes();
        control.outage = outage;
        const f = fixture({
          "squeal.config.json": "{}\n",
          "src/a.ts": "export const value = 1;\n",
        });
        const a = git(f.root, "rev-parse", "HEAD").trim();
        const head = f.commit({
          "src/a.ts": "export const value = 2;\n",
          [TEST.path]: testOf("a", 2),
        });
        const kit = inProcessCommitDaemons({ install: linkInstall().install });
        onTestFinished(() => kit.stop());
        const options = {
          cacheRoot: f.cacheRoot,
          install: linkInstall().install,
          daemons: kit.daemons,
        };

        const json = await prove(f, { files: [TEST.path], base: a }, options);
        // Review 0.1.675 B1: a listing that never completed reads so, as status --at says it.
        const reason =
          `its commit daemon at ${head.slice(0, 9)}: tests not listed: ${OUTAGE[outage]}; ${NOT_RUN}; ` +
          "run the same squeal proof again to wake it";
        expect(json.files[0], json.why).toMatchObject({ verdict: "not comparable", reason });
        expect(json.code, json.why).toBe(3);
        const text = await prove(f, { files: [TEST.path], base: a, json: false }, options);
        expect(text.out).toContain(`${TEST.path}: not comparable (${reason})`);

        control.outage = null;
        const retried = await prove(f, { files: [TEST.path], base: a }, options);
        expect(retried.files[0], retried.why).toMatchObject({
          verdict: "proven",
          green: { end: "pass", from: "run" },
        });
        expect(kit.started).toHaveLength(1);
        expect(remotes).toHaveLength(1);
      },
    );

    it("status --at --run names it with the retry; the retry reads a result once it serves", {
      ...SLOW,
      timeout: 300_000,
    }, async () => {
      resetRemotes();
      control.outage = outage;
      const f = fixture({ "src/a.ts": "export const value = 1;\n", [TEST.path]: testOf("a", 1) });
      const a = git(f.root, "rev-parse", "HEAD").trim();
      f.commit({ "src/a.ts": "export const value = 2;\n" });
      const commit = realCommitDaemon(f.root);
      const options = {
        cacheRoot: f.cacheRoot,
        install: linkInstall().install,
        daemons: commit.daemons,
      };
      const at = (json: boolean) =>
        run(
          f,
          { commit: a, paths: [TEST.path], json, run: { allMissing: false }, waitMs: Infinity },
          options,
        );

      const first = await at(true);
      const reason =
        `its commit daemon at ${a.slice(0, 9)}: tests not listed: ${OUTAGE[outage]}; ${NOT_RUN}; ` +
        "run the same squeal status --at --run again to wake it";
      expect(atOf(first.out, TEST.path), first.err + first.out).toEqual({
        state: "not determined",
        reason,
      });
      expect((await at(false)).out).toContain(reason);

      control.outage = null;
      // --wait wakes it as --run does: it lists and keys the file, and queues nothing.
      const waited = await run(
        f,
        { commit: a, paths: [TEST.path], json: true, waitMs: 5_000 },
        options,
      );
      expect(atOf(waited.out, TEST.path), waited.err + waited.out).toMatchObject({
        state: "no result",
        key: expect.stringMatching(/^[0-9a-f]{64}$/),
      });
      const retried = await at(true);
      expect(atOf(retried.out, TEST.path), retried.err + retried.out).toMatchObject({
        state: "pass",
        origin: { kind: "commit" },
      });
      expect(commit.started).toHaveLength(1);
    });
  },
);

/*
 * Review 0.1.675 S1: a commit daemon whose try to open its runners failed
 * (`Scheduler.openRunners` rejected, at its start and at each wake) stays
 * `ready`, so a retry can wake it, and its unlisted file reads why, with
 * the retry; a later wake that succeeds clears it.
 */
describe("a commit daemon that could not open its runners (row 023-94, review 0.1.675 S1)", () => {
  const WHY = "provider API answered 500 (try later)";

  it("proof reads it with the retry; the retry proves once a wake succeeds", SLOW, async () => {
    resetRemotes();
    control.wakeThrows = WHY;
    const f = fixture({ "squeal.config.json": "{}\n", "src/a.ts": "export const value = 1;\n" });
    const a = git(f.root, "rev-parse", "HEAD").trim();
    const head = f.commit({
      "src/a.ts": "export const value = 2;\n",
      [TEST.path]: testOf("a", 2),
    });
    const kit = inProcessCommitDaemons({ install: linkInstall().install });
    onTestFinished(() => kit.stop());
    const options = {
      cacheRoot: f.cacheRoot,
      install: linkInstall().install,
      daemons: kit.daemons,
    };
    const reason =
      `its commit daemon at ${head.slice(0, 9)}: could not open its runners: ${WHY}; ` +
      "run the same squeal proof again to wake it";
    const json = await prove(f, { files: [TEST.path], base: a }, options);
    expect(json.files[0], json.why).toMatchObject({ verdict: "not comparable", reason });
    const text = await prove(f, { files: [TEST.path], base: a, json: false }, options);
    expect(text.out).toContain(`${TEST.path}: not comparable (${reason})`);

    control.wakeThrows = null;
    const retried = await prove(f, { files: [TEST.path], base: a }, options);
    expect(retried.files[0], retried.why).toMatchObject({ verdict: "proven" });
    expect(kit.started).toHaveLength(1);
  });

  it("status --at --run reads it with the retry; the retry reads a result once a wake succeeds", {
    ...SLOW,
    timeout: 300_000,
  }, async () => {
    resetRemotes();
    control.wakeThrows = WHY;
    const f = fixture({ "src/a.ts": "export const value = 1;\n", [TEST.path]: testOf("a", 1) });
    const a = git(f.root, "rev-parse", "HEAD").trim();
    f.commit({ "src/a.ts": "export const value = 2;\n" });
    const commit = realCommitDaemon(f.root);
    const options = {
      cacheRoot: f.cacheRoot,
      install: linkInstall().install,
      daemons: commit.daemons,
    };
    const at = () =>
      run(
        f,
        { commit: a, paths: [TEST.path], json: true, run: { allMissing: false }, waitMs: Infinity },
        options,
      );
    const first = await at();
    expect(atOf(first.out, TEST.path), first.err + first.out).toEqual({
      state: "not determined",
      reason:
        `its commit daemon at ${a.slice(0, 9)}: could not open its runners: ${WHY}; ` +
        "run the same squeal status --at --run again to wake it",
    });

    control.wakeThrows = null;
    const retried = await at();
    expect(atOf(retried.out, TEST.path), retried.err + retried.out).toMatchObject({
      state: "pass",
      origin: { kind: "commit" },
    });
  });
});

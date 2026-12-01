import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, afterEach, describe, expect, it, vi } from "vitest";
import type { SshResult, SshTarget } from "../../../../src/core/runner-host/remote/ssh.js";
import { fakeSshAt } from "./fake-ssh.js";

/*
 * Spec 029 D2.2: `waitForSsh` runs `true` over SSH with a connect timeout
 * until it answers, the deadline passes or the signal aborts. A fake `ssh`
 * fails (exit 255, as ssh does when it cannot connect) until a file exists.
 * Row 029-10: timing tests drive `Date.now` and `pause` on a virtual clock
 * while still running the real `sshRun` against the fake `ssh` subprocess, so
 * host scheduling load never decides attempt counts or late readiness.
 */

type SshModule = typeof import("../../../../src/core/runner-host/remote/ssh.js");
type TimingModule =
  typeof import("../../../../src/core/runner-host/remote/providers/bootstrap/timing.js");
type SshRunOptions = Parameters<SshModule["sshRun"]>[2];

let afterProbe: ((result: SshResult, options: SshRunOptions) => void) | undefined;
let pauseHook: TimingModule["pause"] | undefined;

vi.mock("../../../../src/core/runner-host/remote/ssh.js", async () => {
  const actual = await vi.importActual<SshModule>("../../../../src/core/runner-host/remote/ssh.js");
  return {
    ...actual,
    sshRun: async (
      target: SshTarget,
      command: string,
      options: SshRunOptions,
    ): Promise<SshResult> => {
      const result = await actual.sshRun(target, command, options);
      afterProbe?.(result, options);
      return result;
    },
  };
});

vi.mock("../../../../src/core/runner-host/remote/providers/bootstrap/timing.js", async () => {
  const actual = await vi.importActual<TimingModule>(
    "../../../../src/core/runner-host/remote/providers/bootstrap/timing.js",
  );
  return {
    ...actual,
    pause: (ms: number, signal?: AbortSignal) => (pauseHook ?? actual.pause)(ms, signal),
  };
});

const { waitForSsh } = await import(
  "../../../../src/core/runner-host/remote/providers/bootstrap/ssh-ready.js"
);

afterEach(() => {
  afterProbe = undefined;
  pauseHook = undefined;
  vi.restoreAllMocks();
});

/** Drives `Date.now` and `pause` on a virtual clock while `sshRun` still spawns the fake `ssh`. */
function useVirtualClock(options: {
  readonly probeCostMs: number;
  readonly onAdvance?: (now: number) => void;
}) {
  let now = 0;
  const timedOut: SshResult[] = [];
  vi.spyOn(Date, "now").mockImplementation(() => now);
  afterProbe = (result, runOptions) => {
    if (result.failure?.startsWith("no answer within") === true) {
      timedOut.push(result);
      now += runOptions.deadlineMs;
    } else {
      now += options.probeCostMs;
    }
    options.onAdvance?.(now);
  };
  pauseHook = async (ms, signal) => {
    signal?.throwIfAborted();
    now += ms;
    options.onAdvance?.(now);
  };
  return { timedOut };
}

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-ssh-ready-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

let n = 0;
/** A fake machine whose SSH answers once `up` exists, or after `failures` refused attempts. */
function machine(failures = Number.POSITIVE_INFINITY) {
  const dir = join(scratch, `m${++n}`);
  const fake = fakeSshAt(dir);
  const up = join(dir, "up");
  const count = join(dir, "count");
  const gate = join(dir, "gate");
  mkdirSync(gate, { recursive: true });
  // Logs as the fake does, then refuses until `up` exists or `failures` attempts were refused.
  writeFileSync(
    join(gate, "ssh"),
    [
      "#!/bin/sh",
      `c=$(cat ${JSON.stringify(count)} 2>/dev/null || echo 0)`,
      `echo $((c + 1)) > ${JSON.stringify(count)}`,
      `if [ ! -e ${JSON.stringify(up)} ] && [ "$c" -lt ${Number.isFinite(failures) ? failures : 1_000_000} ]; then`,
      `  ${JSON.stringify(join(fake.bin, "ssh"))} "$@" >/dev/null 2>&1`,
      "  echo 'ssh: connect to host guest port 22: Connection refused' >&2; exit 255",
      "fi",
      `exec ${JSON.stringify(join(fake.bin, "ssh"))} "$@"`,
      "",
    ].join("\n"),
  );
  chmodSync(join(gate, "ssh"), 0o755);
  const target: SshTarget = {
    destination: "user@guest",
    args: ["-i", "key"],
    env: { ...process.env, PATH: `${gate}:${process.env.PATH}` },
  };
  return { fake, up, target };
}

describe("waitForSsh (spec 029 D2.2)", { timeout: 30_000 }, () => {
  it("retries until SSH answers, with ConnectTimeout=5 before the target's own flags", async () => {
    const m = machine(2);
    await waitForSsh(m.target, { deadlineMs: 20_000, pauseMs: 10, maxPauseMs: 20 });
    const argv = m.fake.argv();
    expect(argv).toHaveLength(3);
    for (const call of argv) {
      expect(call).toEqual([
        "-T",
        "-o",
        "BatchMode=yes",
        "-o",
        "ConnectTimeout=5",
        "-i",
        "key",
        "user@guest",
        "true",
      ]);
    }
  });

  it("rejects naming the destination and ssh's last error once the deadline passed", async () => {
    const m = machine();
    // Attempt 1 (left 60 s) -> 15 s + 5 s pause -> attempt 2 (left 40 s) -> 35 s + 10 s pause -> attempt 3 (left 15 s) -> 60 s.
    useVirtualClock({ probeCostMs: 15_000 });
    const started = Date.now();
    await expect(
      waitForSsh(m.target, { deadlineMs: 60_000, pauseMs: 5_000, maxPauseMs: 10_000 }),
    ).rejects.toThrow(
      /SSH to user@guest did not answer within 60000 ms \(3 attempts\).*Connection refused/,
    );
    expect(Date.now() - started).toBe(60_000);
    expect(m.fake.argv()).toHaveLength(3);
  });

  it("observes readiness late in a deadline shorter than the first pause (review 0.1.698 B3)", async () => {
    const m = machine();
    // First pause (50 s) exceeds deadline (30 s). Attempt 1 (left 30 s) -> 2 s; clamped first pause
    // is 14 s -> 16 s, crossing 10 s inside that pause to mark SSH up; attempt 2 (left 14 s) sees it.
    let wroteUp = false;
    useVirtualClock({
      probeCostMs: 2_000,
      onAdvance: (now) => {
        if (!wroteUp && now >= 10_000) {
          writeFileSync(m.up, "ready");
          wroteUp = true;
        }
      },
    });
    await waitForSsh(m.target, { deadlineMs: 30_000, pauseMs: 50_000 });
    expect(Date.now()).toBeLessThan(30_000);
    expect(m.fake.argv()).toHaveLength(2);
  });

  it("consumes its full budget instead of rejecting early when the first pause exceeds deadlineMs (review 0.1.698 B3)", async () => {
    const m = machine();
    // First pause (50 s) exceeds deadline (36 s). Attempt 1 (left 36 s) -> 12 s; clamped first pause
    // is 12 s -> 24 s; attempt 2 (left 12 s) -> 36 s, exhausting the full budget.
    useVirtualClock({ probeCostMs: 12_000 });
    const started = Date.now();
    await expect(waitForSsh(m.target, { deadlineMs: 36_000, pauseMs: 50_000 })).rejects.toThrow(
      /SSH to user@guest did not answer within 36000 ms/,
    );
    expect(Date.now() - started).toBeGreaterThanOrEqual(36_000);
    expect(m.fake.argv()).toHaveLength(2);
  });

  it("preserves the last real SSH error when a later probe times out at the deadline (review 0.1.698-r2 B3)", async () => {
    const dir = join(scratch, `hang-${++n}`);
    mkdirSync(dir, { recursive: true });
    const count = join(dir, "count");
    const stub = join(dir, "ssh");
    writeFileSync(
      stub,
      [
        "#!/bin/sh",
        `c=$(cat ${JSON.stringify(count)} 2>/dev/null || echo 0)`,
        `echo $((c + 1)) > ${JSON.stringify(count)}`,
        'if [ "$c" -eq 0 ]; then',
        "  echo 'ssh: connect to host guest port 22: Connection refused: last real diagnostic' >&2",
        "  exit 255",
        "fi",
        "exec sleep 30",
        "",
      ].join("\n"),
    );
    chmodSync(stub, 0o755);
    const target: SshTarget = { destination: "user@guest", ssh: stub };
    // Attempt 1 (left 10 s) refuses -> 9.6 s + 200 ms pause -> attempt 2 gets a 200 ms real kill
    // window against `sleep 30`, times out, and advances the virtual clock by 200 ms to 10 s.
    const clock = useVirtualClock({ probeCostMs: 9_600 });
    const started = Date.now();
    const failed = await waitForSsh(target, { deadlineMs: 10_000, pauseMs: 200 }).catch(
      (e: unknown) => e,
    );
    expect(Date.now() - started).toBeGreaterThanOrEqual(10_000);
    expect(clock.timedOut).toHaveLength(1);
    expect(failed).toBeInstanceOf(Error);
    expect((failed as Error).message).toContain("(2 attempts)");
    expect((failed as Error).message).toContain("Connection refused: last real diagnostic");
    expect((failed as Error).message).not.toContain("no answer within");
  });

  it("rejects with the signal's reason at once when it aborts during a pause", async () => {
    const m = machine();
    const controller = new AbortController();
    const reason = new Error("daemon exit");
    const waiting = waitForSsh(m.target, {
      deadlineMs: 60_000,
      pauseMs: 30_000,
      signal: controller.signal,
    });
    // The first refused attempt has run once its argv is logged; the 30 s pause follows.
    while (m.fake.argv().length === 0) await new Promise((resolve) => setTimeout(resolve, 20));
    const started = Date.now();
    controller.abort(reason);
    await expect(waiting).rejects.toBe(reason);
    expect(Date.now() - started).toBeLessThan(5_000);
    expect(existsSync(m.up)).toBe(false);
  });
});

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
import { afterAll, describe, expect, it } from "vitest";
import { waitForSsh } from "../../../../src/core/runner-host/remote/providers/bootstrap/ssh-ready.js";
import type { SshTarget } from "../../../../src/core/runner-host/remote/ssh.js";
import { fakeSshAt } from "./fake-ssh.js";

/*
 * Spec 029 D2.2: `waitForSsh` runs `true` over SSH with a connect timeout
 * until it answers, the deadline passes or the signal aborts. A fake `ssh`
 * fails (exit 255, as ssh does when it cannot connect) until a file exists.
 */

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
    const started = Date.now();
    await expect(
      waitForSsh(m.target, { deadlineMs: 600, pauseMs: 50, maxPauseMs: 100 }),
    ).rejects.toThrow(/SSH to user@guest did not answer within 600 ms .*Connection refused/);
    expect(Date.now() - started).toBeLessThan(10_000);
    expect(m.fake.argv().length).toBeGreaterThan(1);
  });

  it("observes readiness late in a deadline shorter than the first pause (review 0.1.698 B3)", async () => {
    const m = machine();
    const timer = setTimeout(() => writeFileSync(m.up, "ready"), 100);
    try {
      await waitForSsh(m.target, { deadlineMs: 600, pauseMs: 500 });
    } finally {
      clearTimeout(timer);
    }
    expect(m.fake.argv().length).toBeGreaterThanOrEqual(2);
  });

  it("consumes its full budget instead of rejecting early when the first pause exceeds deadlineMs (review 0.1.698 B3)", async () => {
    const m = machine();
    const started = Date.now();
    await expect(waitForSsh(m.target, { deadlineMs: 350, pauseMs: 500 })).rejects.toThrow(
      /SSH to user@guest did not answer within 350 ms/,
    );
    expect(Date.now() - started).toBeGreaterThanOrEqual(350);
    expect(m.fake.argv().length).toBeGreaterThan(1);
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
        "sleep 5",
        "",
      ].join("\n"),
    );
    chmodSync(stub, 0o755);
    const target: SshTarget = { destination: "user@guest", ssh: stub };
    const started = Date.now();
    const failed = await waitForSsh(target, { deadlineMs: 250, pauseMs: 20 }).catch(
      (e: unknown) => e,
    );
    expect(Date.now() - started).toBeGreaterThanOrEqual(250);
    expect(failed).toBeInstanceOf(Error);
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

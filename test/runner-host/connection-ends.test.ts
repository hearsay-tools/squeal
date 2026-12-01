import { PassThrough } from "node:stream";
import { describe, expect, it, onTestFinished } from "vitest";
import type { HostChannel } from "../../src/core/runner-host/channel.js";
import { HostConnection, HostLost } from "../../src/core/runner-host/connection.js";
import { encodeLine, errorOf, HostEnds } from "../../src/core/runner-host/protocol.js";
import { runnerHostGone, startHostProxy } from "../../src/core/runner-host/proxy.js";
import { fakeAdapter, inProcessHost, POLICY } from "./fake-channel.js";

/*
 * Spec 026 row 026-96 (remote-tree-owner.md): a reply carrying `e.ends: true`
 * loses the host before the request settles: the channel is killed, that
 * request and every other open request reject with the same `HostLost`
 * (`timedOut: false`), `lost` fires once, and `runnerHostGone(adapter)` is
 * already true. A plain error reply leaves the connection alive.
 */

function fakeChannel() {
  const output = new PassThrough();
  output.setEncoding("utf8");
  const written: string[] = [];
  let kills = 0;
  let end: (how: string) => void = () => {};
  const ended = new Promise<string>((resolve) => {
    end = resolve;
  });
  const channel: HostChannel = {
    pid: null,
    write: (line) => {
      written.push(line);
    },
    output,
    ended,
    endInput: () => {},
    kill: () => {
      kills += 1;
      if (kills === 1) end("signal SIGKILL");
    },
    stderrTail: () => "",
  };
  return {
    channel,
    written,
    kills: () => kills,
    reply: (msg: Parameters<typeof encodeLine>[0]) => output.write(encodeLine(msg)),
  };
}

describe("HostConnection on e.ends replies (row 026-96)", () => {
  it("loses the host before settling, rejects all open requests with one HostLost, kills channel, calls lost once", async () => {
    const ch = fakeChannel();
    const lostCalls: HostLost[] = [];
    const connection = new HostConnection({
      channel: ch.channel,
      label: "the vitest runner host",
      event: () => {},
      lost: (error) => lostCalls.push(error),
    });

    let lostAtFirstCatch: HostLost | null = null;
    const first = connection.request("write", [], 10_000, 1).catch((error: unknown) => {
      lostAtFirstCatch = connection.lost;
      return error;
    });
    const second = connection.request("blobs", [[]], 10_000, 2).catch((error: unknown) => error);

    ch.reply({ id: 1, e: { message: "runner host: tree taken", ends: true } });

    const [err1, err2] = await Promise.all([first, second]);
    expect(err1).toBeInstanceOf(HostLost);
    expect((err1 as HostLost).timedOut).toBe(false);
    expect((err1 as HostLost).message).toBe("runner host: tree taken");
    expect(lostAtFirstCatch).toBe(err1);
    expect(connection.lost).toBe(err1);
    expect(err2).toBe(err1);
    expect(ch.kills()).toBe(1);
    expect(lostCalls).toEqual([err1]);
  });

  it("leaves the connection alive on a plain error reply", async () => {
    const ch = fakeChannel();
    const lostCalls: HostLost[] = [];
    const connection = new HostConnection({
      channel: ch.channel,
      label: "the vitest runner host",
      event: () => {},
      lost: (error) => lostCalls.push(error),
    });

    const first = connection.request("closure", [], 10_000, 1);
    ch.reply({ id: 1, e: { message: "ordinary failure" } });
    const caught = await first.catch((error: unknown) => error);
    expect(caught).toBeInstanceOf(Error);
    expect(caught).not.toBeInstanceOf(HostLost);
    expect((caught as Error).message).toBe("ordinary failure");
    expect(connection.lost).toBeNull();
    expect(ch.kills()).toBe(0);
    expect(lostCalls).toEqual([]);

    const next = connection.request("testFiles", [], 10_000, 2);
    ch.reply({ id: 2, r: [] });
    await expect(next).resolves.toEqual([]);
  });

  it("marks runnerHostGone(adapter) true before the proxy call's catch runs", async () => {
    const host = inProcessHost(async () =>
      fakeAdapter({
        closure: async () => {
          throw new HostEnds("runner host: tree taken");
        },
      }),
    );
    onTestFinished(() => host.channel.kill());
    const adapter = await startHostProxy({
      channel: host.channel,
      runner: "vitest",
      version: "0.0.0-test",
      options: { childEnv: {} },
      policy: () => POLICY,
      note: () => {},
    });
    expect(runnerHostGone(adapter)).toBe(false);

    let goneInCatch = false;
    const error = await adapter.closure({ project: "", path: "test/a.test.ts" }).catch((err) => {
      goneInCatch = runnerHostGone(adapter);
      return err as unknown;
    });
    expect(error).toBeInstanceOf(HostLost);
    expect((error as HostLost).timedOut).toBe(false);
    expect(goneInCatch).toBe(true);
    expect(runnerHostGone(adapter)).toBe(true);
    expect(host.killed()).toBe(true);
  });

  it("encodes ends: true in errorOf only for HostEnds", () => {
    expect(errorOf(new HostEnds("gone"))).toEqual({ message: "gone", ends: true });
    const plain = errorOf(new Error("ordinary"));
    expect(plain).toEqual({ message: "ordinary" });
    expect("ends" in plain).toBe(false);
  });
});

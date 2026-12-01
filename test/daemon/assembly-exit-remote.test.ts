import { existsSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { readMachines } from "../../src/core/runner-host/remote/machines-store.js";
import type { MockApi } from "../runner-host/remote/providers/agent37-api-mock.js";
import { dormantWorld } from "./dormant-daemon-fixture.js";
import { waitFor } from "./helpers.js";

/*
 * Review 0.1.623 B1 (row 011-481): the daemon's shutdown tells the remote
 * its exit began before waiting on `#starting` (`daemon.ts:1948`), and a
 * remote adopted after the exit began is told at adoption (`#adoptRemote`,
 * `daemon.ts:1930`).
 */

const calls = (api: MockApi) => api.calls.map((c) => `${c.method} ${c.path}`);

describe("an exit that reaches the remote during the start (row 011-481)", () => {
  it("deletes an instance whose create was in flight during the start", async () => {
    const world = await dormantWorld({}, false);
    world.lane({ start: "eager" });
    let releaseCreate = () => {};
    world.api.beforeCreate = () =>
      new Promise<void>((resolve) => {
        releaseCreate = resolve;
      });
    onTestFinished(() => releaseCreate());
    const second = world.worktree("second");
    const d = await world.start(second);
    let readySettled = false;
    void d.daemon.ready.then(() => {
      readySettled = true;
    });

    await waitFor(
      () => calls(world.api).includes("POST /v1/instances"),
      20_000,
      "POST /v1/instances",
    );
    expect(readySettled, "acquire is in flight before daemon.ready settles").toBe(false);

    const began = performance.now();
    const stopping = d.stop();
    await waitFor(
      () => d.logs.includes("daemon stopped: stop-requested"),
      5_000,
      "shutdown entered",
    );
    expect(readySettled, "daemon.ready is still pending when shutdown waits").toBe(false);
    // Agent37's create is never aborted in flight (agent37/index.ts:159); once it answers,
    // the already-aborted exit signal makes acquire delete the fresh instance at once.
    releaseCreate();
    await stopping;
    expect(performance.now() - began).toBeLessThan(5_000);

    expect(calls(world.api)).toHaveLength(2);
    expect(calls(world.api)[0]).toBe("POST /v1/instances");
    expect(calls(world.api)[1]).toMatch(/^DELETE \/v1\/instances\/mock\d{6}$/);
    expect(world.api.instances.size).toBe(0);
    expect(readMachines(second.env).machines).toEqual([]);
    expect(d.logs).toContainEqual(
      expect.stringMatching(
        /^Agent37 instance mock\d{6} created after the daemon's exit began; deleted$/,
      ),
    );
  }, 60_000);

  it("aborts a bootstrap in flight during the start without waiting for it", async () => {
    const world = await dormantWorld({}, false);
    const go = join(world.repo.runtimeDir, "go");
    const asked = join(world.repo.runtimeDir, "node-asked");
    const node = join(world.repo.runtimeDir, "hold-node");
    writeFileSync(
      node,
      [
        "#!/bin/sh",
        `touch '${asked}'`,
        "i=0",
        `while [ ! -e '${go}' ] && [ $i -lt 400 ]; do sleep 0.05; i=$((i+1)); done`,
        `exec '${process.execPath}' "$@"`,
        "",
      ].join("\n"),
      { mode: 0o755 },
    );
    onTestFinished(() => writeFileSync(go, ""));
    world.lane({
      start: "eager",
      providerConfig: { apiBaseUrl: world.api.url, node, bootstrap: "tree-sync" },
    });
    const second = world.worktree("second");
    const d = await world.start(second);
    let readySettled = false;
    void d.daemon.ready.then(() => {
      readySettled = true;
    });

    await waitFor(() => existsSync(asked), 20_000, "remote bootstrap started");
    expect(readySettled, "bootstrap is in flight before daemon.ready settles").toBe(false);

    const began = performance.now();
    await d.stop();
    expect(performance.now() - began, "abort ended bootstrap before its 20 s hold").toBeLessThan(
      5_000,
    );

    expect(calls(world.api)).toHaveLength(2);
    expect(calls(world.api)[0]).toBe("POST /v1/instances");
    expect(calls(world.api)[1]).toMatch(/^DELETE \/v1\/instances\/mock\d{6}$/);
    expect(world.api.instances.size).toBe(0);
    expect(readMachines(second.env).machines).toEqual([]);
    expect(d.logs).toContainEqual(
      expect.stringMatching(/^Agent37 instance mock\d{6}: the daemon's exit began; deleted$/),
    );
  }, 60_000);

  it("tells a remote adopted after the exit began so it starts no acquire", async () => {
    const world = await dormantWorld({}, false);
    world.lane({ start: "eager" });
    const second = world.worktree("second");
    const d = await world.start(second);
    await d.stop();

    const stoppedAt = d.logs.indexOf("daemon stopped: stop-requested");
    const remoteAt = d.logs.findIndex((line) => line.startsWith("remote agent37: connecting;"));
    expect(stoppedAt, "shutdown began before the remote was created").toBeGreaterThanOrEqual(0);
    expect(remoteAt, "the remote was created after shutdown began").toBeGreaterThan(stoppedAt);
    expect(calls(world.api)).toEqual([]);
    expect(world.api.instances.size).toBe(0);
    expect(readMachines(second.env).machines).toEqual([]);
  }, 60_000);
});

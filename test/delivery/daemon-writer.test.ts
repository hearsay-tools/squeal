import { mkdtempSync, rmSync } from "node:fs";
import { connect, createServer, type Server, type Socket } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { SMALL_REQUEST_TIMEOUT_MS } from "../../src/core/delivery/daemon-writer.js";
import type { AbsolutePath, EpochMs } from "../../src/core/types/common.js";
import { runHook } from "../../src/harness/claude-code/hooks.js";
import type { AdapterHookDeps } from "../../src/harness/shared/hook.js";
import { type ServedWrites, serveWrites } from "../harness/daemon-writes-helpers.js";
import { recorded, type SquealRepo, squealRepo } from "../harness/helpers.js";

/*
 * Row 011-439 (wave 132, option B+C): a daemon answer that comes late does
 * not silence a hook. A `write-status` poll with no answer in time is asked
 * again within the hook's bound; a lease answered after its client stopped
 * waiting is released by the token the client asked for, so the next write
 * is not refused under a lease that no one holds.
 */

const served: ServedWrites[] = [];
const stubs: Stub[] = [];
afterEach(async () => {
  for (const stub of stubs.splice(0)) await stub.close();
  for (const s of served.splice(0)) await s.close();
});

const deps: AdapterHookDeps = {
  env: {},
  ensureDaemon: async () => "alive",
  harnessProcess: () => null,
};
const hook = (r: SquealRepo, name: string) => runHook(name as never, recorded(name, r.root), deps);

interface Stub {
  /** Requests of each type the stub dropped or answered late. */
  readonly dropped: string[];
  readonly late: string[];
  /** Resolves once every late answer reached its connection (or found it closed). */
  lateDone(): Promise<void>;
  close(): Promise<void>;
}

/**
 * The fixture daemon behind a stub socket that, for the first request of
 * each type in `drop`, gives no answer, and for each in `late`, passes the
 * request on at once and its answer only after `lateMs`.
 */
async function stubbed(
  r: SquealRepo,
  { drop = [], late = [], lateMs = 0 }: { drop?: string[]; late?: string[]; lateMs?: number },
): Promise<Stub> {
  const daemon = await serveWrites(r);
  served.push(daemon);
  const upstream = r.store.worktrees.get(r.worktreeId)?.daemon?.socketPath;
  if (upstream === undefined) throw new Error("no daemon recorded");
  const dir = mkdtempSync(join(tmpdir(), "sq-stub-"));
  const socketPath = join(dir, "s.sock") as AbsolutePath;
  const dropped: string[] = [];
  const delayed: string[] = [];
  const waits: Promise<void>[] = [];
  const sockets = new Set<Socket>();
  const server: Server = createServer((client) => {
    sockets.add(client);
    let line = "";
    client.setEncoding("utf8");
    client.on("data", (chunk: string) => {
      line += chunk;
      const end = line.indexOf("\n");
      if (end < 0) return;
      const { type } = JSON.parse(line.slice(0, end)) as { type: string };
      if (drop.includes(type) && !dropped.includes(type)) {
        dropped.push(type);
        return;
      }
      const isLate = late.includes(type) && !delayed.includes(type);
      if (isLate) delayed.push(type);
      const daemonSide = connect(upstream);
      sockets.add(daemonSide);
      daemonSide.write(line);
      daemonSide.on("data", (answer) => {
        const pass = () => {
          if (!client.destroyed) client.end(answer);
        };
        if (!isLate) return pass();
        waits.push(new Promise((resolve) => setTimeout(() => resolve(pass()), lateMs)));
      });
    });
    client.on("error", () => {});
  });
  await new Promise<void>((resolve) => server.listen(socketPath, resolve));
  r.store.worktrees.setDaemon(r.worktreeId, {
    socketPath,
    startedAt: 1 as EpochMs,
    heartbeatAt: Date.now() as EpochMs,
    heartbeatIntervalMs: 3_600_000,
    squealVersion: "0.0.0-test",
  });
  const stub: Stub = {
    dropped,
    late: delayed,
    lateDone: async () => {
      await Promise.all(waits);
    },
    close: async () => {
      for (const socket of sockets) socket.destroy();
      await new Promise<void>((resolve) => server.close(() => resolve()));
      rmSync(dir, { recursive: true, force: true });
    },
  };
  stubs.push(stub);
  return stub;
}

function repo(): SquealRepo {
  const r = squealRepo();
  r.policy({});
  r.apply(r.pass());
  return r;
}

describe("a daemon answer that comes late (row 011-439)", () => {
  it("a status poll with no answer in time is asked again: session-start still prints its header", async () => {
    const r = repo();
    const stub = await stubbed(r, { drop: ["write-status"] });
    const started = await hook(r, "session-start");
    expect(stub.dropped).toEqual(["write-status"]);
    expect(started.stdout).toMatch(/SQUEAL · registered at revision \d+/);
    expect(r.store.consumers.get(r.consumer())).not.toBeNull();
  });

  it("a lease answered after its client stopped waiting is released: the next write proceeds", async () => {
    const r = repo();
    const stub = await stubbed(r, { late: ["lease"], lateMs: SMALL_REQUEST_TIMEOUT_MS * 2 });
    // The hook gives up on the lease and writes the store itself.
    const started = await hook(r, "session-start");
    expect(started.stdout).toMatch(/SQUEAL · registered at revision \d+/);
    await stub.lateDone();
    expect(stub.late).toEqual(["lease"]);
    r.apply(r.fail());
    const told = await hook(r, "post-tool-batch");
    expect(told.stdout).toContain("PASS -> FAIL");
  });
});

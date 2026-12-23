import { EventEmitter, once } from "node:events";
import type { Socket } from "node:net";
import { afterEach, expect, it, vi } from "vitest";
import { busy, checkpoint, fixture, server, settlePeers } from "./settle-fixture.js";

it("stages the socket client and rereads pinned Stats only, with the original expiry", async () => {
  const { ctx, control, requests, startup, stats, frame, clone, version, main } = await fixture();
  await ctx.bridge.stats();
  control.respond = (socket) => socket.end(frame(requests.length === 2 ? busy : stats()));
  await checkpoint(ctx);
  expect(control.calls).toEqual([
    ["/cli", main, "start"],
    ["/cli", main, "run", "--all", "--wait", "600000"],
    ["/cli", main, "status", "--json"],
  ]);
  expect(startup[0]).toMatchObject({ statsBusy: 1, settled: 0 });
  expect(requests).toHaveLength(3);
  expect(requests[1]).toEqual([7, 1, version, clone, server, expect.any(Number), null]);
  expect(requests[2]).toEqual(requests[1]);
});

// Pin only wt0. Return the peer CLIs together, then hold all five requests
// before refusing one. No timer or assumption about worktree dispatch order.
async function peers(count: number) {
  const f = await fixture(count);
  await checkpoint(f.ctx);
  for (const root of f.ctx.roots.slice(1)) await f.ctx.bridge.start(root, () => {});
  const gate = new EventEmitter();
  let arrivals = 0;
  f.control.completed = async () => {
    if (++arrivals === count) gate.emit("release");
    else await once(gate, "release");
  };
  f.control.calls.length = 0;
  f.requests.length = 0;
  return f;
}

it.each(["recover", "replace sibling"])("five aligned settle polls: %s", async (scenario) => {
  const { ctx, control, requests, startup, stats, rows, frame, sockets } = await peers(5);
  const pending: Socket[] = [];
  const pinned = new EventEmitter();
  const status = ctx.bridge.status;
  ctx.bridge.status = async (...args: unknown[]) => {
    const result = await status(...args);
    pinned.emit("ready", args[0]);
    return result;
  };
  control.respond = (socket) => {
    if (requests.length <= 5) {
      pending.push(socket);
      if (pending.length === 5) pending.shift()?.end(frame(busy));
      return;
    }
    // While A's second read is in flight, B learns all five peer pins.
    pinned.once("ready", (sibling: string) => {
      if (scenario === "replace sibling") {
        const index = ctx.roots.indexOf(sibling);
        const changed = rows.map((r, i) => (i === index ? { ...r, registration: server } : r));
        socket.end(frame(stats({ roots: changed })));
        return;
      }
      socket.end(frame(stats()));
    });
    for (const other of pending) other.end(frame(stats()));
  };
  const result = settlePeers(ctx);
  if (scenario === "recover") await expect(result).resolves.toEqual([3, 3, 3, 3, 3, 3]);
  else await expect(result).rejects.toThrow(/lost registration/);
  expect(control.calls).toEqual(
    ctx.roots.slice(1).map((root) => ["/cli", root, "status", "--json"]),
  );
  expect(requests).toHaveLength(6);
  expect(requests.every(([tag]) => tag === 7)).toBe(true);
  expect(requests[5]).toEqual(requests[0]);
  expect(startup.map((s) => s.statsBusy).sort()).toEqual([0, 0, 0, 0, 0, 1]);
  await expect.poll(() => sockets.size).toBe(0);
});

it("aborts a stalled second read before sibling failure reaches cleanup", async () => {
  const { ctx, control, requests, startup, frame, sockets } = await peers(2);
  let sibling: Socket;
  control.respond = (socket) => {
    if (requests.length === 1) sibling = socket;
    if (requests.length === 2) socket.end(frame(busy));
    if (requests.length === 3) sibling.end(frame([1, server, false, 1]));
  };
  await expect(settlePeers(ctx)).rejects.toThrow(/invalid clone Stats/);
  expect(requests).toHaveLength(3);
  expect(control.calls).toHaveLength(2);
  expect(startup).toContainEqual(expect.objectContaining({ statsBusy: 1 }));
  await expect.poll(() => sockets.size).toBe(0);
});

it.each([
  ["bootstrap", busy, 1],
  ["other refusal", [1, server, false, 1], 0],
  ["wrong server", [1, "b".repeat(32), false, 0], 0],
  ["extra field", [...busy, 0], 0],
  ["wrong type", [1, server, false, "0"], 0],
  ["malformed success", [1, server, true, {}], 0],
  ["noncanonical", null, 0],
  ["EOF", null, 0],
] as const)("never repeats %s", async (name, reply, count) => {
  const { ctx, control, requests, startup, frame } = await fixture();
  if (name !== "bootstrap") await ctx.bridge.stats();
  requests.length = 0;
  control.respond = (socket) => {
    if (name === "EOF") return socket.end();
    if (name === "noncanonical") {
      const bytes = frame(busy);
      bytes.writeUInt32BE(bytes.length - 3);
      return socket.end(Buffer.concat([bytes, Buffer.from(" ")]));
    }
    socket.end(frame(reply));
  };
  await expect(checkpoint(ctx)).rejects.toThrow(/invalid clone Stats/);
  expect(requests).toHaveLength(1);
  expect(startup[0]).toMatchObject({ statsBusy: count });
});

it.each([
  ["second Busy", {}],
  ["wrong Ready", {}],
  ["owner failure", { ownerFailures: 1 }],
  ["cleanup failure", { cleanupFailures: 1 }],
  ["missing owner count", { ownerFailures: undefined }],
  ["missing cleanup count", { cleanupFailures: undefined }],
  ["changed PID", { pid: 456 }],
  ["invalid PID", { pid: 0 }],
  ["wrong server", { server: "c".repeat(32) }],
  ["missing writers", { writers: undefined }],
  ["missing registration", { roots: [] }],
  ["duplicate registration", {}],
  ["missing trace", {}],
  ["missing hosts", {}],
  ["inactive", {}],
  ["invalid registration", {}],
] as const)("keeps refusal evidence and rejects %s on the follow-up", async (name, changes) => {
  const { ctx, control, requests, startup, stats, rows, frame, sockets } = await peers(1);
  control.respond = (socket) => {
    if (requests.length === 1) {
      if (name === "wrong Ready") control.greet[3] = "b".repeat(32);
      socket.end(frame(busy));
      return;
    }
    if (name === "duplicate registration") {
      changes = { roots: [...rows, { ...rows[0], registration: "c".repeat(32) }] };
    }
    if (name === "missing trace") changes = { roots: [rows[0], { ...rows[1], trace: null }] };
    if (name === "missing hosts") changes = { roots: [rows[0], { ...rows[1], hostPids: null }] };
    if (name === "inactive") changes = { roots: [rows[0], { ...rows[1], phase: "stopping" }] };
    if (name === "invalid registration")
      changes = { roots: [rows[0], { ...rows[1], registration: "" }] };
    socket.end(frame(name === "second Busy" ? busy : stats(changes)));
  };
  await expect(settlePeers(ctx)).rejects.toThrow(/Stats|owner|registration/);
  expect(control.calls).toHaveLength(1);
  expect(control.connections).toBe(3);
  expect(requests).toHaveLength(name === "wrong Ready" ? 1 : 2);
  expect(startup[1]).toMatchObject({ statsBusy: name === "second Busy" ? 2 : 1 });
  expect(startup[1]).not.toHaveProperty("settled");
  await expect.poll(() => sockets.size).toBe(0);
});

it("keeps direct snapshots and ordinary status strict", async () => {
  const { ctx, control, requests, frame, main } = await fixture();
  await checkpoint(ctx);
  control.respond = (socket) => socket.end(frame(busy));
  await expect(ctx.bridge.stats()).rejects.toThrow(/invalid clone Stats/);
  await expect(ctx.bridge.status(main)).rejects.toThrow(/invalid clone Stats/);
  expect(requests).toHaveLength(3);
});

afterEach(() => vi.restoreAllMocks());

it.each(["CLI", "Busy", "success"])("enforces remaining settle time at %s", async (cut) => {
  const { ctx, control, requests, startup, frame, stats } = await peers(1);
  const wall = Date.now();
  vi.spyOn(Date, "now").mockReturnValue(wall);
  control.completed = async () => {
    control.now = cut === "CLI" ? 300000 : 299000.25;
  };
  control.respond = (socket) => {
    const first = requests.length === 1;
    if (cut === "Busy" || !first) control.now = 300000;
    socket.end(frame(first ? busy : stats()));
  };
  await expect(settlePeers(ctx)).rejects.toThrow(/Stats|timeout/);
  expect(startup[1]).not.toHaveProperty("settled");
  expect(startup[1]).toMatchObject({ statsBusy: cut === "CLI" ? 0 : 1 });
  expect(requests).toHaveLength(cut === "CLI" ? 0 : cut === "Busy" ? 1 : 2);
  for (const request of requests) expect(request[5]).toBe(wall + 999);
});

it.each(["wall", "monotonic"])("does not refresh the 5 s %s deadline", async (clock) => {
  const { ctx, control, requests, startup, frame, stats } = await peers(1);
  const wall = Date.now();
  const mono = performance.now();
  let elapsed = 0;
  vi.spyOn(Date, "now").mockImplementation(() => wall + (clock === "wall" ? elapsed : 0));
  vi.spyOn(performance, "now").mockImplementation(
    () => mono + (clock === "monotonic" ? elapsed : 0),
  );
  control.respond = (socket) => {
    elapsed += 3000;
    socket.end(frame(requests.length === 1 ? busy : stats()));
  };
  await expect(settlePeers(ctx)).rejects.toThrow(/Stats/);
  expect(requests).toHaveLength(2);
  expect(requests[1]).toEqual(requests[0]);
  expect(requests[1]?.[5]).toBe(wall + 5000);
  expect(startup[1]).toMatchObject({ statsBusy: 1 });
});

import { once } from "node:events";
import {
  chmodSync,
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createRequire } from "node:module";
import { createServer, type Socket } from "node:net";
import { join } from "node:path";
import { afterAll, onTestFinished } from "vitest";

// Same flat layout as boat-run.sh. No adjacent checkout for the fallback import.
const dir = mkdtempSync(join(realpathSync("/tmp"), "sq-settle-"));
afterAll(() => rmSync(dir, { recursive: true, force: true }));
const repo = join(import.meta.dirname, "../..");
const stage = join(dir, "bench");
mkdirSync(stage);
for (const name of readdirSync(join(repo, "bench"))) {
  if (name.endsWith(".mjs")) copyFileSync(join(repo, "bench", name), join(stage, name));
}
copyFileSync(join(repo, "rust/shims/client/socket.mjs"), join(stage, "clone-socket.mjs"));
const load = createRequire(join(stage, "bridge.mjs"));
const { driver } = load("./bridge.mjs");
const { idOf } = load("./evidence.mjs");
export const { checkpoint, settlePeers } = load("./paired-start.mjs");
const { frame } = await import("../../rust/shims/client/fixture.mjs" as string);
const version = "fixture";
writeFileSync(join(dir, "package.json"), JSON.stringify({ version }));
export const server = "a".repeat(32);
export const busy = [1, server, false, 0];
const status = {
  revision: 3,
  testFilesListed: true,
  testFileCounts: { current: 1 },
  counts: { pending: 0 },
  code: { files: 1, pending: 0, unknown: 0, coverage: { waitingForRuns: 0, waitingForRecords: 0 } },
};

export async function fixture(peers = 0) {
  const runtime = mkdtempSync(join(dir, "u"));
  mkdirSync(join(runtime, "squeal"), { mode: 0o700 });
  const roots = Array.from({ length: peers + 1 }, (_, i) => join(runtime, `wt${i}`));
  const main = roots[0] as string;
  const clone = idOf(join(main, ".git"));
  const hello = [1, version, clone, server, "ready"];
  const endpoint = join(runtime, "squeal", `squeal-${clone}.sock`);
  const rows = roots.map((path) => ({
    worktree: idOf(path),
    registration: idOf(path).repeat(2),
    phase: "active",
    trace: {},
    hostPids: [],
  }));
  let active = 0;
  const stats = (changes = {}) => [
    1,
    server,
    true,
    {
      server,
      pid: 123,
      roots: rows.slice(0, active),
      writers: {},
      ownerFailures: 0,
      cleanupFailures: 0,
      ...changes,
    },
  ];
  const requests: unknown[][] = [];
  const sockets = new Set<Socket>();
  const control = {
    now: 0,
    calls: [] as string[][],
    connections: 0,
    greet: hello,
    respond: (socket: Socket): void => {
      socket.end(frame(stats()));
    },
    completed: async () => {},
  };
  const listener = createServer((socket) => {
    control.connections++;
    sockets.add(socket);
    socket.on("close", () => sockets.delete(socket));
    socket.write(frame(control.greet));
    let input = Buffer.alloc(0);
    socket.on("data", (part) => {
      input = Buffer.concat([input, part]);
      if (input.length < 4 || input.length < input.readUInt32BE() + 4) return;
      requests.push([input[4], ...JSON.parse(input.subarray(5).toString())]);
      control.respond(socket);
    });
  });
  listener.listen(endpoint);
  await once(listener, "listening");
  chmodSync(endpoint, 0o600);
  onTestFinished(async () => {
    for (const socket of sockets) socket.destroy();
    await new Promise<void>((resolve) => listener.close(() => resolve()));
  });
  const invoke = async (cmd: string, args: string[], { cwd }: { cwd: string }) => {
    control.calls.push([cmd, cwd, ...args]);
    if (args[0] === "start") active++;
    if (args[0] === "status") await control.completed();
    return { code: 0, stdout: JSON.stringify(status) };
  };
  const bridge = driver(
    { backend: "rust", plugin: dir, "squeal-bin": "/cli" },
    main,
    { XDG_RUNTIME_DIR: runtime },
    invoke,
  );
  const startup = roots.map(() => ({
    spawn: 0,
    publication: [0, 1],
    firstResult: [1, 2],
    statsBusy: undefined as number | undefined,
  }));
  const cell = { backend: "rust", files: 1, phases: {}, startup };
  const ctx = { cell, roots, bridge, now: () => control.now };
  await bridge.start(main, () => {});
  return { ctx, control, requests, startup, stats, rows, frame, sockets, clone, version, main };
}

/*
 * Row 025-54: does the front-desk thread hold enough garbage after a burst
 * to need the relay thread's idle GC too (more than 10 MiB)? The desk runs
 * in its worker thread from the sources, on a temporary socket, with main
 * thread events that take every write at once. A burst of hook-sized
 * writes and pings crosses it; the probe reads the thread's heap in use
 * (`Worker.getHeapStatistics`) before and after a full GC forced in that
 * thread by a heap snapshot. No store, no daemon, no host state.
 *
 * Run from the repository root:
 *   pnpm exec tsx docs/specifications/025-performance/research/probes/idle-daemon-ram/desk-garbage.ts [writes] [bytes]
 */
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { Worker } from "node:worker_threads";

const root = resolve(".");
const writes = Number(process.argv[2] ?? 2_000);
const bytes = Number(process.argv[3] ?? 16_384);

// The desk keeps its Worker to itself: the first one made is taken here.
const made: Worker[] = [];
const on = Worker.prototype.on;
Worker.prototype.on = function (this: Worker, ...args: Parameters<Worker["on"]>) {
  if (!made.includes(this)) made.push(this);
  return on.apply(this, args);
} as Worker["on"];

const { prepareFrontDesk } = await import(join(root, "src/core/daemon/desk.ts"));
const { requestDaemon } = await import(join(root, "src/core/daemon/client.ts"));

const dir = mkdtempSync(join(tmpdir(), "sq-desk-probe-"));
const socketPath = join(dir, "d.sock");
const worktreeId = "0123456789abcdef";
const nothing = async () => {
  throw new Error("not in this probe");
};
const prepared = prepareFrontDesk({
  script: join(root, "src/core/daemon/front-desk.ts"),
  execArgv: [
    "--disable-warning=ExperimentalWarning",
    "--import",
    join(root, "test/store/child/register-ts.mjs"),
  ],
});
const desk = await prepared.open(
  {
    socketPath,
    worktreeId,
    root: dir,
    squealVersion: "0.0.0-probe",
    startedAt: 1,
    token: "t",
    storeSchema: 1,
  },
  {
    onActivity: () => {},
    onNudge: () => {},
    requestFullSuite: nothing,
    requestSlowSuite: nothing,
    requestSync: nothing,
    onStop: () => {},
    onStepDown: () => {},
    onFailure: () => {},
    onError: (error: Error) => console.error(`desk: ${error.message}`),
    requestWrite: async () => {},
  },
);
desk.setPhase("ready");
const worker = made[0];
if (worker === undefined) throw new Error("no desk worker was made");

const mib = (n: number) => (n / 2 ** 20).toFixed(1);
const inUse = async () => (await worker.getHeapStatistics()).used_heap_size as number;
/** A heap snapshot runs a full GC in the thread first. */
const collect = async () => {
  const stream = await worker.getHeapSnapshot();
  for await (const _ of stream) {
    // Drained and dropped.
  }
};

await collect();
const idle = await inUse();
const value = "v".repeat(bytes);
for (let i = 0; i < writes; i++) {
  const answer = await requestDaemon(
    socketPath,
    {
      type: "write",
      worktreeId,
      storeSchema: 1,
      token: null,
      release: false,
      batch: { sqls: ["INSERT INTO t VALUES (?, ?)"], rows: [[0, i, value]] },
    },
    5_000,
  );
  if (!answer.ok) throw new Error(`write ${i}: ${JSON.stringify(answer)}`);
  await requestDaemon(socketPath, { type: "ping" }, 5_000);
}
const burst = await inUse();
await collect();
const after = await inUse();
console.log(
  `desk thread, ${writes} writes of ${bytes} bytes and ${writes} pings ` +
    `(${mib(writes * bytes)} MiB through): heap in use ${mib(idle)} MiB idle, ` +
    `${mib(burst)} MiB after the burst, ${mib(after)} MiB after a full GC: ` +
    `${mib(burst - after)} MiB of garbage`,
);
await desk.close();
rmSync(dir, { recursive: true, force: true });

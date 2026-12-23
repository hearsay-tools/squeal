import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const { pairedCell } = await import("../../bench/paired-cell.mjs" as string);
const { measureUsed } = await import("../../bench/used-cell.mjs" as string);
const schema = readFileSync(
  join(import.meta.dirname, "../contracts/store/schema.sql"),
  "utf8",
).split(/^-- database: .*$/m);
let dir = "";
let every: { fn: unknown; ms: number | undefined }[] = [];
beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "bench-sampling-"));
  every = [];
  const { setInterval: interval, setTimeout: timeout } = globalThis;
  vi.spyOn(globalThis, "setInterval").mockImplementation(((fn: () => void, ms?: number) => {
    every.push({ fn, ms });
    return interval(fn, ms);
  }) as typeof setInterval);
  // The cells' own pauses only; a child's time limit stays.
  vi.spyOn(globalThis, "setTimeout").mockImplementation(((fn: () => void, ms = 0) =>
    timeout(fn, ms <= 5000 ? 0 : ms)) as typeof setTimeout);
});
afterEach(() => {
  vi.restoreAllMocks();
  rmSync(dir, { recursive: true, force: true });
});

it("samples every 100 ms in an ordinary paired cell and records it as before", async () => {
  const roots = ["wt0", "wt1"].map((name) => join(dir, name));
  for (const root of roots) mkdirSync(join(root, ".git"), { recursive: true });
  writeFileSync(join(dir, "package.json"), '{"version":"1.0.0"}');
  const o = { plugin: dir, backend: "ts", profile: "default", load: "0", out: dir, idle: "0" };
  const cell = { name: "wt-3", files: 1, worktrees: 2, phases: {} };
  // There is no plugin to start: the cell fails after its sampler began.
  await expect(pairedCell(o, cell, roots, join(dir, "work"), {})).rejects.toThrow("start wt0");
  expect(every.map((e) => e.ms)).toEqual([100, 200]);
  expect(JSON.parse(readFileSync(join(dir, "samples.json"), "utf8")).intervalMs).toBe(100);
  expect(JSON.parse(readFileSync(join(dir, "cell.json"), "utf8"))).not.toHaveProperty("sampleMs");
});

it("samples every 500 ms in a used-store cell and names the interval", async () => {
  const made = join(dir, "made");
  mkdirSync(made);
  for (const [i, name] of ["store", "code"].entries()) {
    const db = new DatabaseSync(join(made, `${name}.sqlite`));
    db.exec(schema[i + 1] ?? "");
    db.close();
  }
  writeFileSync(join(made, "made.json"), "{}");
  const sample = () => {};
  const cell = { backend: "rust", phases: {}, errors: [] as string[], files: 1, worktrees: 1 };
  let at = 0;
  const none = () => Promise.reject(Error("no backend"));
  await measureUsed({
    cell,
    roots: [join(dir, "wt0")],
    dir: join(dir, "store"),
    o: { made, out: dir, idle: "0" },
    now: () => {
      at += 60_000;
      return at;
    },
    meter: { sample, cpu: () => 0, alive: () => [], samples: [] },
    bridge: { start: none, sessionStart: none, status: none, stats: none, telemetry: none },
    close: none,
  });
  expect(cell.errors[0]).toBe("start wt0: no backend");
  expect(every.filter((e) => e.fn === sample).map((e) => e.ms)).toEqual([500]);
  expect(cell).toMatchObject({ sampleMs: 500, used: { locks: { over250ms: 0 } } });
});

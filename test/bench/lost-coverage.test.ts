import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";
import { meta, pair } from "./paired-fixture.js";

const { broadEditAt, finalProof, lostSince } = await import(
  "../../bench/lost-coverage.mjs" as string
);
const { idOf } = await import("../../bench/evidence.mjs" as string);
const { summarize } = await import("../../bench/summarize.mjs" as string);
const { trend } = await import("../../bench/trend.mjs" as string);
const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});
function scratch() {
  const dir = mkdtempSync(join(tmpdir(), "bench-lost-"));
  dirs.push(dir);
  return dir;
}
const line = (at: string, text: string) => `${at} [44] squeal daemon: coverage: ${text}`;
const gone = (path: string) =>
  `${path}: Error: Error: ENOENT: no such file or directory, open '/tmp/squeal-1000/tmp/2c/coverage-12eQcI/.tmp/coverage-23dae070-315f-403d.json'`;
const BEFORE = "2026-12-23T13:02:09.067Z";
const AFTER = "2026-12-23T13:25:20.210Z";
const BROAD = Date.parse("2026-12-23T13:23:03.986Z");
const session = `${JSON.stringify({ kind: "step", type: "fix", t: 1 })}
${JSON.stringify({ kind: "step", type: "broad", t: BROAD, verdictMs: 1_000_000 })}
{"kind":"end"}
`;
const log = [
  line(BEFORE, gone("test/m9.test.ts")),
  line(AFTER, gone("test/m2.test.ts")),
  line(AFTER, `1471 completed test files got no record since: ${gone("test/m3.test.ts")}`),
  line(AFTER, "test/m4.test.ts: a child process's file was dropped: too big"),
  line(AFTER, "no result of run r for test/m5.test.ts"),
  line(AFTER, gone("test/m1.test.ts")),
].join("\n");

it("reads the lost files from the daemon's log, only that fault and only since the edit", () => {
  expect(broadEditAt(session)).toBe(BROAD - 1_000_000);
  expect(lostSince(log, broadEditAt(session))).toEqual(["test/m1.test.ts", "test/m2.test.ts"]);
  expect(lostSince(log, 0)).toHaveLength(3);
});

function proofOf(backend: string, missing: string[]) {
  const dir = scratch();
  const root = join(dir, "wt0");
  mkdirSync(join(dir, "logs"));
  writeFileSync(join(dir, "logs", `daemon-${idOf(root)}.log`), log);
  writeFileSync(join(dir, "session-wt0.jsonl"), session);
  let at = 0;
  const cell: { backend: string; lostCoverage?: Record<string, string[]> } = { backend };
  const ctx = { cell, dir, roots: [root], o: { out: dir }, now: () => at };
  const prove = () => {
    const named = cell.lostCoverage?.[idOf(root)] ?? [];
    if (JSON.stringify(named) !== JSON.stringify(missing)) throw Error("missing coverage");
    return "proof";
  };
  const wait = async (ms: number) => {
    at += ms;
  };
  return {
    cell,
    lost: () => cell.lostCoverage?.[idOf(root)],
    run: () => finalProof(ctx, [1], 60_000, prove, wait),
  };
}

it("accepts a TS leg only when the missing records are exactly the named ones", async () => {
  const exact = proofOf("ts", ["test/m1.test.ts", "test/m2.test.ts"]);
  expect(await exact.run()).toBe("proof");
  expect(exact.lost()).toEqual(["test/m1.test.ts", "test/m2.test.ts"]);
  const complete = proofOf("ts", []);
  expect(await complete.run()).toBe("proof");
  expect(complete.lost()).toBeUndefined();
  const unexplained = proofOf("ts", ["test/m1.test.ts", "test/m2.test.ts", "test/m7.test.ts"]);
  await expect(unexplained.run()).rejects.toThrow("missing coverage");
  expect(unexplained.lost()).toBeUndefined();
  await expect(proofOf("rust", ["test/m1.test.ts", "test/m2.test.ts"]).run()).rejects.toThrow(
    "missing coverage",
  );
});

/** The paired fixture as a used-store pair in which `backend` lost one of its two records. */
function lossy(backend: string, change: object = {}) {
  const dir = scratch();
  pair(dir);
  for (const c of meta.cells) {
    const file = join(dir, "cells", c.name, "cell.json");
    const cell = JSON.parse(readFileSync(file, "utf8"));
    cell.used = {};
    if (c.backend === backend) {
      cell.lostCoverage = { w: ["test/m1.test.ts"] };
      Object.assign(cell.final[0], { id: "w", lostCoverage: 1, manifests: 1, parts: 4 });
      Object.assign(cell.final[0], { crap: 2, uncovered: 2 }, change);
    }
    writeFileSync(file, JSON.stringify(cell));
  }
  const written = JSON.parse(readFileSync(join(dir, "meta.json"), "utf8"));
  for (const c of written.cells) c.used = "full";
  writeFileSync(join(dir, "meta.json"), JSON.stringify(written));
  return summarize(dir);
}

it("labels a pass that lost records and fails each other loss", () => {
  const label = "pass, with 1 coverage records lost by stable";
  const result = lossy("ts");
  expect(result.gateFails).toEqual({ "ref@ts-abc": [], "ref@rust-def": [] });
  expect(result.correctness).toBe(label);
  expect(result.scorecard).toContain(`**Correctness: ${label.replace("pass", "PASS")}**`);
  expect(result.scorecard).toContain(`| Leg | **${label}** | correct |`);
  expect(result.used["ref@ts-abc"].lostCoverage).toEqual({ wt0: 1 });
  expect(result.used["ref@rust-def"].lostCoverage).toEqual({ wt0: 0 });
  expect(trend([{ ...result, dir: "pair" }])).toContain(`| ${label} |`);
  // One more missing than the daemon named, and a Rust leg that lost one.
  for (const failed of [lossy("ts", { lostCoverage: 2, manifests: 0 }), lossy("rust")]) {
    expect(failed.correctness).toBe("failed");
    expect(failed.scorecard).not.toContain("lost by stable");
  }
});

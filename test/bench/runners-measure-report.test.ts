import { spawnSync } from "node:child_process";
// Row 032-723: a `run --all` without a verdict gives no speed, however soon the files pass.
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, onTestFinished, test } from "vitest";

const RESULTS = "bench/results/2026-12-25-runners-0.1.812-vs-0.2.0-beta.99";
const report = (dir: string, setup: string) =>
  spawnSync(process.execPath, ["bench/runners/measure-report.mjs", dir, "3", setup], {
    encoding: "utf8",
  });

test("a catch-up whose run --all had no verdict has no rate, and the report is incomplete", () => {
  const { status, stdout } = report(RESULTS, "jest");
  expect(status).toBe(2);
  expect(stdout).toContain(
    "| first full pass, files/s | 5.2, 7.5, 7.0 | -, -, - | too few valid runs |",
  );
  expect(stdout).toContain("every file passed after 36.6 s");
});

test("the same record with a verdict has a rate and exits 0", () => {
  const dir = mkdtempSync(join(tmpdir(), "runners-report-"));
  onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
  cpSync(RESULTS, dir, { recursive: true });
  for (const run of [1, 2, 3]) {
    const path = join(dir, `jest-beta-r${run}.json`);
    writeFileSync(path, readFileSync(path, "utf8").replaceAll('"exit":3', '"exit":0'));
  }
  const { status, stdout } = report(dir, "jest");
  expect(status).toBe(0);
  expect(stdout).toContain("| 2.7, 3.3, 3.6 | -3.7 (0.47x) |");
});

test("files that went to a runner twice are shown, and an older record has no number", () => {
  const dir = mkdtempSync(join(tmpdir(), "runners-report-"));
  onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
  cpSync(RESULTS, dir, { recursive: true });
  const label = "| first full pass, files sent to a runner for each 100 to run |";
  expect(report(dir, "jest").stdout).toContain(`${label} -, -, - | -, -, - | too few valid runs |`);
  for (const run of [1, 2, 3]) {
    const path = join(dir, `jest-beta-r${run}.json`);
    const leg = JSON.parse(readFileSync(path, "utf8"));
    leg.steps[0].ran = leg.steps[0].count + 40 + run;
    writeFileSync(path, JSON.stringify(leg));
  }
  expect(report(dir, "jest").stdout).toContain(`${label} -, -, - | 141.0, 142.0, 143.0 |`);
});

test("the first session start of each run is in the report", () => {
  const { stdout } = report(RESULTS, "jest");
  expect(stdout).toContain(
    "| SessionStart, the first in the clone, no Squeal running, ms | 85.4, 60.7, 79.1 | 176.4, 223.9, 134.4 | ",
  );
});

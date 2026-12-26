import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { WorktreePaths } from "../../../src/core/fs/worktree-paths.js";
import { parsePytestEvents } from "../../../src/runners/pytest/run/events.js";
import { readBatch } from "../../../src/runners/pytest/run/report.js";

// Shared with Rust's read_batch. With --reruns the plugin buffers the ordinary
// reports, so subtests can arrive before their own setup (032-754, 032-756).
it("keeps every failed call of the last attempt and all attempts' time", () => {
  const events = parsePytestEvents(
    readFileSync(join(import.meta.dirname, "attempts.jsonl"), "utf8"),
  );
  const files = [
    { testFile: { project: "py", path: "b.py" }, real: "/repo/b.py" },
    { testFile: { project: "py", path: "c.py" }, real: "/repo/c.py" },
    { testFile: { project: "py", path: "d.py" }, real: "/repo/d.py" },
    { testFile: { project: "py", path: "e.py" }, real: "/repo/e.py" },
    { testFile: { project: "py", path: "f.py" }, real: "/repo/f.py" },
  ];
  const report = readBatch(events, files, "/repo", new WorktreePaths("/repo"));
  expect(report.files[0]?.results).toMatchObject(
    ["exhausted", "subtests", "buffered", "late-failure"].map((fullName) => ({
      check: { fullName },
      outcome: "fail",
      errors: [{ message: fullName === "late-failure" ? "no setup" : "last" }],
    })),
  );
  expect(report.files[0]?.durationMs).toBe(24);
  expect(report.files[1]?.results).toEqual([]);
  expect(report.files[2]?.results).toMatchObject([
    {
      outcome: "fail",
      errors: [{ message: "sub" }, { message: "own" }],
    },
  ]);
  expect(report.files[3]?.results).toEqual([]);
  expect(report.files[4]?.results).toEqual([]);
});

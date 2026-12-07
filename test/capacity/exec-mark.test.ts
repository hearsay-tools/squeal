import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, expect, test } from "vitest";
import {
  clearExecMark,
  execMarkId,
  readMarks,
  writeExecMark,
  writeMark,
} from "../../src/core/capacity/marks.js";

/*
 * Spec 030 D5.2, D6 (row 030-01): an external command's mark is a file of
 * its own whose `kind: "exec"` fields an older reader ignores, and a mark
 * without them reads as before.
 */

let dir: string;

beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "squeal-exec-mark-test-"));
});

afterEach(() => {
  rmSync(dir, { recursive: true, force: true });
});

const exec = { pid: 42, permitIndex: 3, worktreeId: "wt", command: "vitest run" };

test("an exec mark round-trips and its writer does not read its own", () => {
  const id = execMarkId("tok");
  writeExecMark(dir, "tok", { id, want: 1, grant: 1, since: null, cores: 2, exec });
  writeMark(dir, { id: "wt", want: 2, grant: 2, since: null });
  expect(readMarks(dir, "other", Date.now())).toEqual(
    expect.arrayContaining([
      { id, want: 1, grant: 1, since: null, cores: 2, exec },
      { id: "wt", want: 2, grant: 2, since: null },
    ]),
  );
  expect(readMarks(dir, id, Date.now()).map((m) => m.id)).toEqual(["wt"]);
  expect(readMarks(dir, "wt", Date.now()).map((m) => m.id)).toEqual([id]);
  clearExecMark(dir, "tok");
  expect(readMarks(dir, "other", Date.now()).map((m) => m.id)).toEqual(["wt"]);
});

test("a waiting command's mark states no permit index", () => {
  const id = execMarkId("tok");
  const waiting = { ...exec, permitIndex: null };
  writeExecMark(dir, "tok", { id, want: 1, grant: 0, since: 5, cores: 0, exec: waiting });
  expect(readMarks(dir, "other", Date.now())).toEqual([
    { id, want: 1, grant: 0, since: 5, cores: 0, exec: waiting },
  ]);
});

test("malformed exec fields leave the demand and drop the exec part", () => {
  mkdirSync(dir, { recursive: true });
  const base = { v: 1, id: "exec.x", want: 1, grant: 1, since: null, project: null };
  writeFileSync(join(dir, "pool.mark.exec.a"), JSON.stringify({ ...base, kind: "exec", pid: -1 }));
  writeFileSync(
    join(dir, "pool.mark.exec.b"),
    JSON.stringify({
      ...base,
      id: "exec.y",
      kind: "other",
      pid: 1,
      permitIndex: 0,
      worktreeId: "w",
      command: "c",
    }),
  );
  const marks = readMarks(dir, "other", Date.now());
  expect(marks).toHaveLength(2);
  for (const mark of marks) expect(mark.exec).toBeUndefined();
});

import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { RunReport } from "../../../src/core/types/runner.js";
import { REPORT } from "../fake-channel.js";
import { background, REF, type Setup, setup } from "./lane-fixture.js";

/*
 * Row 026-111 (research `011-core/research/high-fanout-unrun-and-remote-refusal.md`,
 * section 2, O2 and O1): a remote run's proof is judged against the tree the
 * run started on (the `expected` blobs the host checked), not against the
 * bytes here after it. A path whose remote bytes after the run still equal
 * the ones the run started on, while the bytes here moved, is a local edit
 * during the run: no resend, no refusal; the scheduler's supersede and D5
 * stability checks decide its files. A tree stays different only at a path
 * that differed again after a resend of it; a path that differs for the
 * first time on the last attempt is sent with the next run and its files
 * are withheld, queued again, never refused as a remote rewrite.
 */

const A = REF;
const B = { project: "", path: "test/b.test.ts" };
const C = { project: "", path: "test/c.test.ts" };
const TIER = [A, B, C];

/** Three test files: A and C read `src/a.ts`, B reads `src/b.ts`; C reads `src/c.ts` too. */
const tree = {
  files: {
    "test/b.test.ts": "import '../src/b';\n",
    "test/c.test.ts": "import '../src/a';\nimport '../src/c';\n",
    "src/b.ts": "export const b = 1;\n",
    "src/c.ts": "export const c = 1;\n",
  },
  closure: (file: TestFileRef) => [
    file.path,
    ...(file.path === B.path ? ["src/b.ts"] : ["src/a.ts"]),
    ...(file.path === C.path ? ["src/c.ts"] : []),
  ],
};

const paths = (report: RunReport) => report.completedFiles.map((f) => f.path).sort();
const resends = (logs: readonly string[]) => logs.filter((line) => line.includes("sending again"));
const stayed = (lines: readonly string[]) => lines.filter((line) => line.includes("stayed"));

/**
 * A lane over `tree` whose remote run calls `during(attempt, here, there)`
 * (attempt from 1; the local and remote roots), then reports the files it ran.
 */
async function lane(
  during: (attempt: number, here: string, there: string) => void,
  extra: Setup = {},
) {
  let root = "";
  let attempt = 0;
  let runs: () => readonly string[] = () => [];
  const s = await setup({
    ...tree,
    ...extra,
    remoteRun: async (remoteRoot) => {
      during(++attempt, root, remoteRoot);
      const files = (runs().at(-1) ?? "").split(",").map((path) => ({ project: "", path }));
      return { ...REPORT, completedFiles: files };
    },
  });
  root = s.root;
  runs = () => s.remoteRuns;
  return s;
}

const put = (at: string, path: string, text: string) => writeFileSync(join(at, path), text);

describe("a local edit during a remote run is not the remote's (row 026-111, O2)", () => {
  it.each(["local", "not-run"] as const)(
    "keeps the tier's results when a path changed here during attempt 1, under %s, with no resend",
    async (whenLost) => {
      const s = await lane(
        (attempt, here) => {
          if (attempt === 1) put(here, "src/b.ts", "export const b = 2; // edited here\n");
        },
        { whenLost },
      );
      const report = await s.lane.run(TIER, background());
      expect(s.remoteRuns).toEqual([TIER.map((f) => f.path).join(",")]);
      expect(resends(s.logs)).toEqual([]);
      expect(s.logs).toContain(
        "remote box: src/b.ts changed here during the run; the proof leaves it to the scheduler",
      );
      expect(stayed([...s.logs, ...s.statuses])).toEqual([]);
      expect(s.localRuns).toHaveLength(0);
      expect(report.failure).toBeNull();
      expect(report.notRun).toBeUndefined();
      expect(paths(report)).toEqual(TIER.map((f) => f.path).sort());
    },
  );

  it("refuses nothing when a new path changed here during the retry (the incident's shape)", async () => {
    // Attempt 1: the remote rewrote src/a.ts (A and C retry); attempt 2: C's test file edited here.
    const s = await lane(
      (attempt, here, there) => {
        if (attempt === 1) put(there, "src/a.ts", "rewritten there\n");
        if (attempt === 2) put(here, "test/c.test.ts", "import '../src/a'; // edited here\n");
      },
      { whenLost: "not-run" },
    );
    const report = await s.lane.run(TIER, background());
    expect(s.remoteRuns).toEqual([TIER.map((f) => f.path).join(","), `${A.path},${C.path}`]);
    expect(resends(s.logs)).toEqual(["remote box: tree differs at src/a.ts; sending again"]);
    expect(stayed([...s.logs, ...s.statuses])).toEqual([]);
    expect(report.failure).toBeNull();
    expect(report.notRun).toBeUndefined();
    expect(paths(report)).toEqual(TIER.map((f) => f.path).sort());
  });

  it("refuses nothing when the resent path itself changed here during the retry", async () => {
    const s = await lane(
      (attempt, here, there) => {
        if (attempt === 1) put(there, "src/a.ts", "rewritten there\n");
        if (attempt === 2) put(here, "src/a.ts", "export const a = 2; // edited here\n");
      },
      { whenLost: "not-run" },
    );
    const report = await s.lane.run(TIER, background());
    expect(s.remoteRuns).toHaveLength(2);
    expect(resends(s.logs)).toEqual(["remote box: tree differs at src/a.ts; sending again"]);
    expect(stayed([...s.logs, ...s.statuses])).toEqual([]);
    expect(report.failure).toBeNull();
    expect(paths(report)).toEqual(TIER.map((f) => f.path).sort());
  });

  it("passes a run whose proof equals the bytes here now, after a mid-run sync under remote planning", async () => {
    const edited = "export const b = 3; // synced during the run\n";
    const s = await lane(
      (attempt, here, there) => {
        if (attempt !== 1) return;
        // The edit here, and its invalidation's sync reaching the remote, both during the run.
        put(here, "src/b.ts", edited);
        put(there, "src/b.ts", edited);
      },
      { whenLost: "not-run", planning: "remote", lanes: ["edit", "background"] },
    );
    const report = await s.lane.run(TIER, background());
    expect(s.remoteRuns).toHaveLength(1);
    expect(resends(s.logs)).toEqual([]);
    expect(stayed([...s.logs, ...s.statuses])).toEqual([]);
    expect(report.failure).toBeNull();
    expect(paths(report)).toEqual(TIER.map((f) => f.path).sort());
  });
});

describe("a tree stays different only where a resend did not repair it (row 026-111, O1)", () => {
  it("still refuses a path the remote rewrites on both attempts, naming it alone", async () => {
    let moves = 0;
    const s = await lane(
      (_attempt, _here, there) => {
        put(there, "src/b.ts", `rewritten there ${++moves}\n`);
      },
      { whenLost: "not-run" },
    );
    const report = await s.lane.run(TIER, background());
    expect(s.remoteRuns).toEqual([TIER.map((f) => f.path).join(","), B.path]);
    // One resend; the limit's difference goes with the next run, not "again".
    expect(resends(s.logs)).toEqual(["remote box: tree differs at src/b.ts; sending again"]);
    expect(s.logs).toContain("remote box: tree differs at src/b.ts; the next run sends it");
    expect(paths(report)).toEqual([A.path, C.path]);
    expect(report.notRun).toStrictEqual({
      kind: "remote-refused",
      remote: "box",
      why: "its tree stayed different at src/b.ts",
    });
    expect(s.statuses.at(-1)).toBe(
      "remote box: refused a run whose tree stayed different at src/b.ts after one resend; something on the remote rewrites them: list the test files that read them in remote.alwaysLocal; not run",
    );
  });

  it("withholds, never refuses, a file a path taints for the first time on the last attempt", async () => {
    let moves = 0;
    const s = await lane(
      (attempt, _here, there) => {
        // Both attempts: src/b.ts (B). Attempt 1 alone: src/c.ts (C); attempt 2 alone: C's test file.
        put(there, "src/b.ts", `rewritten there ${++moves}\n`);
        if (attempt === 1) put(there, "src/c.ts", "rewritten there\n");
        if (attempt === 2) put(there, "test/c.test.ts", "rewritten there\n");
      },
      { whenLost: "not-run" },
    );
    const report = await s.lane.run(TIER, background());
    expect(s.remoteRuns).toEqual([TIER.map((f) => f.path).join(","), `${B.path},${C.path}`]);
    expect(resends(s.logs)).toHaveLength(1);
    // B stayed different at src/b.ts alone; C is queued again, never blamed on the remote.
    expect(report.notRun).toStrictEqual({
      kind: "remote-refused",
      remote: "box",
      why: "its tree stayed different at src/b.ts",
    });
    expect(paths(report)).toEqual([A.path]);
    expect(report.withheld?.map((f) => f.path)).toEqual([C.path]);
    expect(s.logs.filter((line) => line.includes("test/c.test.ts") && /stayed/.test(line))).toEqual(
      [],
    );
    // Both paths go with the next run, in whichever order the proof listed them.
    const limit = s.logs.filter((line) => line.endsWith("; the next run sends it"));
    expect(limit).toHaveLength(1);
    expect(limit[0]).toMatch(/tree differs at (?=[^;]*src\/b\.ts)(?=[^;]*test\/c\.test\.ts)/);
    expect(s.logs).toContain("remote box: test/c.test.ts run again later");
  });

  it("withholds the whole tier, refusing nothing, when only new paths differ on the last attempt", async () => {
    const s = await lane((attempt, _here, there) => {
      if (attempt === 1) put(there, "src/b.ts", "rewritten there\n");
      if (attempt === 2) put(there, "test/b.test.ts", "rewritten there\n");
    });
    const report = await s.lane.run(TIER, background());
    expect(s.remoteRuns).toHaveLength(2);
    // Under local too: nothing refused, so nothing runs here; B queues again.
    expect(s.localRuns).toHaveLength(0);
    expect(stayed([...s.logs, ...s.statuses])).toEqual([]);
    expect(report.notRun).toBeUndefined();
    expect(paths(report)).toEqual([A.path, C.path]);
    expect(report.withheld?.map((f) => f.path)).toEqual([B.path]);
  });
});

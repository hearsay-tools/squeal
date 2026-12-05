import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import type { WhenLost } from "../../../src/core/runner-host/remote/settings.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { CheckRunResult, RunReport } from "../../../src/core/types/runner.js";
import { REPORT } from "../fake-channel.js";
import { background, REF, setup } from "./lane-fixture.js";

/*
 * Row 026-107 (#308; spec 026 D8.5; the human, 2026-12-05): a test file
 * whose proof names a git-ignored path that exists here and is never synced
 * (021 D10) runs here, on the local bytes, under either `whenLost`; its
 * siblings keep the remote's result, and nothing is sent again. It is
 * placement, not loss fallback: a remote-only input (026-38) and a tree that
 * stayed different (026-40) are still refused under `not-run`.
 * `remote.ignoredInputs: "refuse"` keeps row 026-24's refusal, and the
 * status names the path and the ways out. The issue-308 probe's eight cases
 * (research/probes/issue-308/) are the first block.
 */

const A = REF;
const B = { project: "", path: "test/b.test.ts" };
const C = { project: "", path: "test/c.test.ts" };
const CLOSURE_INPUT = "packages/cezar/dist/hsq.js";
const OBSERVED_INPUT = "packages/cezar/web/dist/index.html";
const POLICIES: readonly WhenLost[] = ["not-run", "local"];
const LANES = ["background", "group:tests"] as const;

const put = (root: string, path: string, text: string) => {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), text);
};
const paths = (report: RunReport) => report.completedFiles.map((f) => f.path).sort();
const resends = (logs: readonly string[]) => logs.filter((line) => line.includes("sending again"));

/** One check of `file`, as the runner here reports it. */
const result = (file: TestFileRef, outcome: "pass" | "fail"): CheckRunResult => ({
  check: { kind: "test", project: "", testPath: file.path, fullName: "reads the build" },
  outcome,
  durationMs: 1,
  location: null,
  errors:
    outcome === "fail"
      ? [
          {
            name: "AssertionError",
            message: "expected built, got stale",
            stack: null,
            location: null,
            diff: null,
          },
        ]
      : [],
});

interface Reads {
  /** Each file's extra closure paths, here and on the remote. */
  readonly closure?: Readonly<Record<string, readonly string[]>>;
  /** What each file observed at run time, on the remote and here alike. */
  readonly observed?: Readonly<Record<string, readonly string[]>>;
  /** What each remote run writes there first. */
  readonly make?: Readonly<Record<string, string>>;
  /** A path each remote run rewrites, so its tree stays different. */
  readonly rewrite?: string;
}

/**
 * A lane over a tree that ignores `dist/`, with both inputs built here
 * only. The runner here reports `outcome` for each file it runs, and what
 * it observed; the remote reports what each file observed there.
 */
async function lane(
  whenLost: WhenLost,
  reads: Reads,
  extra: Partial<Parameters<typeof setup>[0]> & { outcome?: "pass" | "fail" } = {},
) {
  const observedBy = (files: readonly TestFileRef[]) =>
    files.map((testFile) => ({
      testFile,
      paths: [...(reads.observed?.[testFile.path] ?? [])],
      directories: [],
    }));
  let moves = 0;
  const s = await setup({
    whenLost,
    lanes: ["background", "group"],
    files: {
      ".gitignore": "dist/\n",
      "test/b.test.ts": "import '../src/a';\n",
      "test/c.test.ts": "import '../src/c';\n",
      "src/c.ts": "export const c = 1;\n",
    },
    before: (root) => {
      put(root, CLOSURE_INPUT, "built here\n");
      put(root, OBSERVED_INPUT, "<html>built here</html>\n");
    },
    closure: (file) => [file.path, "src/a.ts", ...(reads.closure?.[file.path] ?? [])],
    remoteRun: async (remoteRoot) => {
      for (const [path, text] of Object.entries(reads.make ?? {})) put(remoteRoot, path, text);
      if (reads.rewrite !== undefined) put(remoteRoot, reads.rewrite, `moved ${++moves}\n`);
      const files = (s.remoteRuns.at(-1) ?? "").split(",").map((path) => ({ project: "", path }));
      return { ...REPORT, completedFiles: files, observed: observedBy(files) };
    },
    localRun: async (files) => ({
      ...REPORT,
      completedFiles: [...files],
      results: files.map((file) => result(file, extra.outcome ?? "pass")),
      observed: observedBy(files),
    }),
    ...extra,
  });
  return s;
}

describe("a git-ignored local input runs its file here (row 026-107, D8.5)", () => {
  const cases = [
    ["closure", CLOSURE_INPUT, { closure: { [B.path]: [CLOSURE_INPUT] } }],
    ["observed", OBSERVED_INPUT, { observed: { [B.path]: [OBSERVED_INPUT] } }],
  ] as const;
  for (const [mode, input, reads] of cases) {
    for (const whenLost of POLICIES) {
      for (const tier of LANES) {
        it(`runs a ${mode} input's file here once under ${whenLost}, ${tier}; the sibling keeps the remote's result`, async () => {
          const outcome = mode === "closure" ? "fail" : "pass";
          const s = await lane(whenLost, reads, { outcome });
          const report = await s.lane.run([A, B], background({ lane: tier }));
          expect(existsSync(join(s.root, input))).toBe(true);
          expect(existsSync(join(s.remoteRoot, input))).toBe(false);
          // Sent once, never again; the dependent file ran here exactly once.
          expect(resends(s.logs)).toEqual([]);
          expect(s.remoteRuns).toHaveLength(1);
          expect(s.localFiles).toEqual([B.path]);
          expect(paths(report)).toEqual([A.path, B.path]);
          expect(report.failure).toBeNull();
          expect(report.notRun).toBeUndefined();
          // The real result here, a PASS or a FAIL, and none from the remote for it.
          expect(report.results.map((r) => [r.check.testPath, r.outcome])).toEqual([
            [B.path, outcome],
          ]);
        });
      }
    }
  }

  it("keys the local result on the local inputs: the file's observation is the one made here", async () => {
    const s = await lane("not-run", { observed: { [B.path]: [OBSERVED_INPUT] } });
    const report = await s.lane.run([A, B], background());
    expect(report.observed).toEqual([
      { testFile: A, paths: [], directories: [] },
      { testFile: B, paths: [OBSERVED_INPUT], directories: [] },
    ]);
    // Not the remote's: a later change to the input here makes the result stale like any input.
    expect(s.localFiles).toEqual([B.path]);
  });

  it("runs again here, never from the remote, after the ignored input changes", async () => {
    const s = await lane("not-run", { closure: { [B.path]: [CLOSURE_INPUT] } });
    await s.lane.run([A, B], background());
    put(s.root, CLOSURE_INPUT, "built again here\n");
    await s.lane.invalidate([{ path: CLOSURE_INPUT, kind: "change" }]);
    const report = await s.lane.run([A, B], background());
    expect(s.localFiles).toEqual([B.path, B.path]);
    expect(s.remoteRuns).toEqual([A.path, A.path]);
    expect(existsSync(join(s.remoteRoot, CLOSURE_INPUT))).toBe(false);
    expect(paths(report)).toEqual([A.path, B.path]);
  });

  it("returns the local result to a run over the dependent file alone, as a named wait asks", async () => {
    const s = await lane(
      "not-run",
      { closure: { [B.path]: [CLOSURE_INPUT] } },
      { outcome: "fail" },
    );
    const report = await s.lane.run([B], background({ lane: "group:tests" }));
    expect(s.localFiles).toEqual([B.path]);
    expect(paths(report)).toEqual([B.path]);
    expect(report.failure).toBeNull();
    expect(report.results.map((r) => r.outcome)).toEqual(["fail"]);
  });

  it("says once per run, in status, which files ran here and why, never once per file", async () => {
    const s = await lane("not-run", {
      closure: { [B.path]: [CLOSURE_INPUT] },
      observed: { [C.path]: [OBSERVED_INPUT] },
    });
    const before = s.statuses.length;
    await s.lane.run([A, B, C], background());
    // Besides the connection's first proven run, which status names once, one line.
    const said = s.statuses.slice(before).filter((line) => !line.includes("; proven at "));
    expect(said).toEqual([
      `remote box: ran 2 files here whose git-ignored inputs are not synced to remote: ${CLOSURE_INPUT}, ${OBSERVED_INPUT}`,
    ]);
    expect(s.localFiles).toEqual([`${B.path},${C.path}`]);
    expect(s.logs).toContain(
      `remote box: ran ${B.path}, ${C.path} here, whose git-ignored inputs are not synced to remote`,
    );
  });
  it("runs the whole tier here when no file of it holds the ignored path (the proof fails closed)", async () => {
    const s = await lane(
      "not-run",
      {},
      {
        // Observed by a file outside the tier: nothing attributes the path, so it taints all.
        remoteRun: async () => ({
          ...REPORT,
          completedFiles: [A, B],
          observed: [
            {
              testFile: { project: "", path: "test/z.test.ts" },
              paths: [OBSERVED_INPUT],
              directories: [],
            },
          ],
        }),
      },
    );
    const report = await s.lane.run([A, B], background());
    expect(s.remoteRuns).toHaveLength(1);
    expect(s.localFiles).toEqual([`${A.path},${B.path}`]);
    expect(paths(report)).toEqual([A.path, B.path]);
    expect(report.failure).toBeNull();
  });
});

describe("what still stays refused under whenLost not-run (row 026-107, D8.5)", () => {
  it("refuses a file whose input exists only on the remote (026-38), and still runs the ignored one here", async () => {
    const s = await lane("not-run", {
      make: { "made.json": "{}\n" },
      observed: { [B.path]: [OBSERVED_INPUT], [C.path]: ["made.json", OBSERVED_INPUT] },
    });
    const report = await s.lane.run([A, B, C], background());
    expect(s.remoteRuns).toHaveLength(1);
    expect(resends(s.logs)).toEqual([]);
    // C reads both: the remote-only input alone refuses it, so it does not run here.
    expect(s.localFiles).toEqual([B.path]);
    expect(paths(report)).toEqual([A.path, B.path]);
    expect(report.failure).toBe(
      'remote box refused (input made.json exists only on the remote, where no sync wrote it, so a resend cannot remove it; declare it in runtimeFiles when it is runtime state, or list its test files in remote.alwaysLocal); not run here (whenLost "not-run")',
    );
    expect(s.statuses.at(-1)).toBe(
      `remote box: refused 1 files whose inputs exist only on the remote; not run; ran 1 files here whose git-ignored inputs are not synced to remote: ${OBSERVED_INPUT}`,
    );
  });

  it("refuses a file whose tree stayed different after one resend (026-40), and still runs the ignored one here", async () => {
    const s = await lane("not-run", {
      closure: { [B.path]: [CLOSURE_INPUT], [C.path]: ["src/c.ts"] },
      rewrite: "src/c.ts",
    });
    const report = await s.lane.run([A, B, C], background());
    expect(s.remoteRuns).toEqual([`${A.path},${C.path}`, C.path]);
    expect(s.localFiles).toEqual([B.path]);
    expect(paths(report)).toEqual([A.path, B.path]);
    expect(report.failure).toBe(
      'remote box refused (its tree stayed different at src/c.ts); not run here (whenLost "not-run")',
    );
  });
});

describe('remote.ignoredInputs "refuse" (row 026-107, D8.5)', () => {
  it("runs nothing here under not-run, and status names the path and the ways out", async () => {
    const s = await lane(
      "not-run",
      { closure: { [B.path]: [CLOSURE_INPUT] } },
      { ignoredInputs: "refuse" },
    );
    const report = await s.lane.run([A, B], background());
    expect(s.localRuns).toHaveLength(0);
    expect(paths(report)).toEqual([A.path]);
    expect(report.failure).toBe(
      `remote box refused (git-ignored input ${CLOSURE_INPUT} exists locally and is not synced to remote); not run here (whenLost "not-run")`,
    );
    expect(s.statuses.at(-1)).toBe(
      `remote box: refused 1 files whose git-ignored inputs are not synced to remote: ${CLOSURE_INPUT}; not run; to run them: delete those outputs, list the test files in remote.alwaysLocal, set remote.ignoredInputs to "here", or set whenLost to "local"`,
    );
  });

  it("leaves the file to whenLost local, which runs it here once", async () => {
    const s = await lane(
      "local",
      { observed: { [B.path]: [OBSERVED_INPUT] } },
      { ignoredInputs: "refuse" },
    );
    const report = await s.lane.run([A, B], background());
    expect(s.localFiles).toEqual([B.path]);
    expect(s.remoteRuns).toHaveLength(1);
    expect(paths(report)).toEqual([A.path, B.path]);
    expect(report.failure).toBeNull();
    expect(s.statuses.at(-1)).toBe(
      `remote box: refused 1 files whose git-ignored inputs are not synced to remote: ${OBSERVED_INPUT}; ran it here`,
    );
  });
});

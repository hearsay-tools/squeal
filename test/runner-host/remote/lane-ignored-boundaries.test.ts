import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import type { WhenLost } from "../../../src/core/runner-host/remote/settings.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { LocalPermits, RunOptions, RunReport } from "../../../src/core/types/runner.js";
import { REPORT } from "../fake-channel.js";
import { background, REF, setup } from "./lane-fixture.js";

/*
 * Review 0.1.760 (row 026-107, spec 026 D8.5) B1 and B2: the boundaries of
 * placing a git-ignored-input file here. B1: a cancelled tier (`run.signal`
 * or `run.stop`) starts no run here, neither the placement nor the
 * `whenLost: "local"` loss fallback, with or without local permits, also
 * when the cancel comes during the permit wait; its proven siblings stand
 * and the cancelled files stay uncompleted, so the scheduler queues them
 * again. B2: a file whose tracked tree still differs at the retry limit
 * stays refused as a stayed tree under `not-run`, though it also observes
 * an ignored local input.
 */

const A = REF;
const B = { project: "", path: "test/b.test.ts" };
const C = { project: "", path: "test/c.test.ts" };
const IGNORED = "dist/build.js";
const POLICIES: readonly WhenLost[] = ["not-run", "local"];
const FILES = {
  ".gitignore": "dist/\n",
  "test/b.test.ts": "import '../src/a';\n",
  "test/c.test.ts": "import '../src/a';\n",
};

const put = (root: string, path: string, text: string) => {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), text);
};
const prepare = (root: string) => put(root, IGNORED, "built here\n");
const paths = (report: RunReport) => report.completedFiles.map((f) => f.path).sort();
const seen = (testFile: TestFileRef, observed: readonly string[]) => ({
  testFile,
  paths: [...observed],
  directories: [],
});

/** Local permits given back for the remote run; `back` answers what `grant` says. */
const permitsOf = (grant: (signal?: AbortSignal) => Promise<number | null>): LocalPermits => ({
  away: () => {},
  back: grant,
});

type Signal = "signal" | "stop";
const SIGNALS: readonly Signal[] = ["signal", "stop"];
const cancelled = (which: Signal, cancel: AbortController, extra: Partial<RunOptions> = {}) =>
  background({ ...extra, [which]: cancel.signal });

describe("a cancelled tier starts no run here (review 0.1.760 B1)", () => {
  /** A remote run of A and B where B observes the ignored input, `cancel` aborted as its proof ends. */
  const lane = (whenLost: WhenLost, cancel: AbortController, also: readonly TestFileRef[] = []) =>
    setup({
      whenLost,
      files: FILES,
      before: prepare,
      closure: (file) => [file.path],
      remoteRun: async () => ({
        ...REPORT,
        completedFiles: [A, B, ...also],
        observed: [seen(B, [IGNORED]), ...also.map((file) => seen(file, ["made.json"]))],
      }),
      provenObserved: async (o) => {
        // An edit arrives while the asynchronous proof finishes, after the remote's reply.
        cancel.abort("new edit");
        return o.paths;
      },
    });

  for (const which of SIGNALS) {
    for (const whenLost of POLICIES) {
      for (const permits of [false, true]) {
        it(`by ${which} under ${whenLost}, ${permits ? "with" : "without"} local permits: B stays uncompleted, A's remote result stands`, async () => {
          const cancel = new AbortController();
          const s = await lane(whenLost, cancel);
          const extra = permits ? { permits: permitsOf(async () => 2) } : {};
          const report = await s.lane.run([A, B], cancelled(which, cancel, extra));
          expect(s.localFiles).toEqual([]);
          expect(s.remoteRuns).toEqual([`${A.path},${B.path}`]);
          expect(paths(report)).toEqual([A.path]);
          expect(report.end).toBe("completed");
          expect(report.failure).toBeNull();
          expect(report.notRun).toBeUndefined();
          expect(s.logs).toContain(`remote box: cancelled; ${B.path} not run here`);
        });
      }

      it(`by ${which} under ${whenLost}, over B alone: a cancelled run, nothing here`, async () => {
        const cancel = new AbortController();
        const s = await setup({
          whenLost,
          files: FILES,
          before: prepare,
          closure: (file) => [file.path],
          remoteRun: async () => ({
            ...REPORT,
            completedFiles: [B],
            observed: [seen(B, [IGNORED])],
          }),
          provenObserved: async (o) => {
            cancel.abort("new edit");
            return o.paths;
          },
        });
        const report = await s.lane.run([B], cancelled(which, cancel));
        expect(s.localFiles).toEqual([]);
        expect(report.completedFiles).toEqual([]);
        expect(report.end).toBe("completed");
        expect(report.notRun).toEqual({ kind: "cancelled" });
      });
    }
  }

  for (const whenLost of POLICIES) {
    for (const [how, grant] of [
      ["the grant arrives with the cancel", async () => 2],
      ["the wait ends on the cancel", async (signal?: AbortSignal) => (signal?.aborted ? null : 2)],
    ] as const) {
      it(`by a cancel during the permit wait under ${whenLost} (${how})`, async () => {
        const cancel = new AbortController();
        const s = await setup({
          whenLost,
          files: FILES,
          before: prepare,
          closure: (file) => [file.path],
          remoteRun: async () => ({
            ...REPORT,
            completedFiles: [A, B],
            observed: [seen(B, [IGNORED])],
          }),
        });
        const permits = permitsOf(async (signal) => {
          cancel.abort("new edit");
          return grant(signal);
        });
        const report = await s.lane.run([A, B], background({ signal: cancel.signal, permits }));
        expect(s.localFiles).toEqual([]);
        expect(paths(report)).toEqual([A.path]);
        expect(report.failure).toBeNull();
      });
    }
  }

  it("leaves a remote-only refusal uncompleted too under local: no loss fallback after the cancel", async () => {
    const cancel = new AbortController();
    const s = await setup({
      whenLost: "local",
      files: FILES,
      before: prepare,
      closure: (file) => [file.path],
      remoteRun: async (root) => {
        put(root, "made.json", "{}\n");
        return {
          ...REPORT,
          completedFiles: [A, B, C],
          observed: [seen(B, [IGNORED]), seen(C, ["made.json"])],
        };
      },
      provenObserved: async (o) => {
        cancel.abort("new edit");
        return o.paths;
      },
    });
    const report = await s.lane.run([A, B, C], background({ signal: cancel.signal }));
    expect(s.localFiles).toEqual([]);
    expect(paths(report)).toEqual([A.path]);
    expect(report.failure).toBeNull();
    expect(s.logs).toContain(`remote box: cancelled; ${B.path}, ${C.path} not run here`);
  });
});

describe("a stayed tree wins over an ignored input on the same file (review 0.1.760 B2)", () => {
  /**
   * A and B, B's closure holding `src/a.ts`, which each remote run rewrites;
   * B observes the ignored input from run `from` on.
   */
  const lane = async (whenLost: WhenLost, from: number) => {
    let runs = 0;
    const s = await setup({
      whenLost,
      files: FILES,
      before: prepare,
      closure: (file) => (file.path === B.path ? [B.path, "src/a.ts"] : [file.path]),
      remoteRun: async (remoteRoot) => {
        put(remoteRoot, "src/a.ts", `rewritten ${++runs}\n`);
        const sent = (s.remoteRuns.at(-1) ?? "").split(",").map((path) => ({ project: "", path }));
        return {
          ...REPORT,
          completedFiles: sent,
          observed: runs >= from && sent.some((f) => f.path === B.path) ? [seen(B, [IGNORED])] : [],
        };
      },
    });
    return { s, runs: () => runs };
  };

  it("refuses B under not-run when its retry observes the ignored input; A's result stands", async () => {
    const { s, runs } = await lane("not-run", 2);
    const report = await s.lane.run([A, B], background());
    expect(runs()).toBe(2);
    expect(s.localFiles).toEqual([]);
    expect(paths(report)).toEqual([A.path]);
    expect(report.failure).toBe(
      'remote box refused (its tree stayed different at src/a.ts); not run here (whenLost "not-run")',
    );
  });

  it("refuses B alone under not-run, the review's reproducer", async () => {
    const { s, runs } = await lane("not-run", 2);
    const report = await s.lane.run([B], background());
    expect(runs()).toBe(2);
    expect(s.localFiles).toEqual([]);
    expect(report.failure).toContain("tree stayed different");
  });

  it("runs B here once under local, as the stayed tree's fallback, not as ignored-input placement", async () => {
    const { s, runs } = await lane("local", 2);
    const report = await s.lane.run([A, B], background());
    expect(runs()).toBe(2);
    expect(s.localFiles).toEqual([B.path]);
    expect(paths(report)).toEqual([A.path, B.path]);
    expect(report.failure).toBeNull();
    expect(s.logs.some((line) => line.includes("whose git-ignored inputs"))).toBe(false);
    expect(s.statuses.at(-1)).toMatch(
      /^remote box: refused a run whose tree stayed different at src\/a\.ts after one resend; .*; ran it here$/,
    );
  });

  it("still places B here on the first attempt, before any resend, when both taint it at once", async () => {
    const { s, runs } = await lane("not-run", 1);
    const report = await s.lane.run([A, B], background());
    // The ignored input wins before the limit: B is not resent, and runs here on the local bytes.
    expect(runs()).toBe(1);
    expect(s.localFiles).toEqual([B.path]);
    expect(paths(report)).toEqual([A.path, B.path]);
    expect(report.failure).toBeNull();
  });
});

import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { describe, expect, it } from "vitest";
import { readStatus } from "../../src/core/status/snapshot.js";
import type { StatusSnapshot } from "../../src/core/types/status.js";
import { CI_RECORD_VARIABLE, ciHook } from "../../src/runners/vitest/ci-record.js";
import { runMissingConfig } from "../helpers/baseline.js";
import { daemonSuite, SLOW, waitFor, waitReady } from "./helpers.js";

/*
 * Row 018-107 (a), cause group G2: a daemon that runs inside `squeal ci
 * record` (a test of Squeal's own starting one) serves and runs its checks,
 * as unrecorded. The CI hook takes evidence in the daemon and in every
 * process it starts; reading the store's own files must not open and close
 * them, which would drop the daemon's SQLite locks (`disk I/O error`,
 * `database disk image is malformed` when another process writes then).
 *
 * This fixture passes on main too: its daemon reads the store through `fs`
 * only before SQLite holds it. It pins that a recorded daemon serves; the
 * lock itself is checked by test/runners/vitest/ci-evidence-held.test.ts,
 * which fails on main.
 */

const suite = daemonSuite();

const PASSING = 'import { expect, it } from "vitest";\nit("adds", () => expect(1 + 1).toBe(2));\n';

describe("a daemon under ci record's hook (row 018-107)", SLOW, () => {
  it("serves and keeps its checks' results", async () => {
    const repo = suite.fixture({
      "test/a.test.ts": PASSING,
      "test/b.test.ts": PASSING,
      "squeal.config.json": runMissingConfig(),
    });
    const evidence = mkdtempSync(join(tmpdir(), "squeal-recorded-daemon-"));
    suite.cleanup(() => rmSync(evidence, { recursive: true, force: true }));
    const hook = ciHook() as string;
    const settings = {
      hooks: [hook],
      // As in Squeal's own suite: the fixture, its store included, lies below the recorded checkout.
      evidence: { out: evidence, root: dirname(repo.root), skip: [], format: "sha1" },
    };
    const env = {
      ...repo.env,
      NODE_OPTIONS: `--import ${JSON.stringify(pathToFileURL(hook).href)}`,
      [CI_RECORD_VARIABLE]: JSON.stringify(settings),
    };
    const recorded = { ...repo, env };
    const daemon = suite.daemon(recorded);
    await waitReady(recorded);
    const status = await waitFor(
      () => {
        const result = readStatus(repo.root);
        if (!result.available) return null;
        const done = result.counts.pending + result.testFilesWithoutChecks.pending === 0;
        return done && result.counts.current >= 2 ? (result as StatusSnapshot) : null;
      },
      120_000,
      "both test files current",
    );
    expect(status.knownFailures, daemon.stderr()).toEqual([]);
    expect(daemon.stderr()).not.toMatch(/disk I\/O error|malformed/);
    // Its own evidence was taken: the hook ran in the daemon, not only in its children.
    expect(readdirSync(evidence).some((name) => name.startsWith(`${daemon.child.pid}-`))).toBe(
      true,
    );
  });
});

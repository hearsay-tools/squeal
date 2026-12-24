import { randomUUID } from "node:crypto";
import { cpSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import {
  createDormantListing,
  DORMANT_LISTING_BOUNDS,
  type DormantListingClock,
} from "../../src/core/daemon/dormant-listing.js";
import { currentUid, preparePrivateDir } from "../../src/core/daemon/paths.js";
import { squealVersion } from "../../src/core/daemon/version.js";
import { createHostedVitest } from "../../src/core/runner-host/vitest-host.js";
import { takePermit } from "../../src/core/slow/slot.js";
import { DORMANT_LISTING_LOCK_FILE } from "../../src/core/slow/slot-files.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import { hostsOf, SOURCE_LAUNCH } from "../runner-host/process-helpers.js";
import { ALL_TEST_FILES, SLOW } from "../runners/vitest/helpers.js";
import { withoutDeadline } from "./dormant-listing-clock.js";
import { permitDir, policyOf } from "./dormant-listing-fixture.js";

/*
 * Spec 026 D27.1, D27.4 (row 026-66 and its repair after review 0.1.680):
 * the dormant listing with a real Vitest adapter in a runner host of its
 * own, started from the sources as a daemon from the sources starts one.
 * It lists a small fixture's test files and leaves no host process behind;
 * a host whose config never loads is ended at the deadline and at an abort,
 * before its adapter ever exists, and the permit is free after.
 */

const FIXTURES = resolve(import.meta.dirname, "../fixtures/vitest");

/** A config whose load never ends: the host's `start` never answers. */
const HUNG_CONFIG = "await new Promise(() => setInterval(() => {}, 1_000));\nexport default {};\n";

/** A copy of the `basic` fixture, with `config` as its Vitest config when given. */
function fixture(config?: string): string {
  const root = join(FIXTURES, ".tmp", `dormant-listing-${randomUUID()}`);
  mkdirSync(join(FIXTURES, ".tmp"), { recursive: true });
  cpSync(join(FIXTURES, "basic"), root, { recursive: true });
  if (config !== undefined) writeFileSync(join(root, "vitest.config.ts"), config);
  onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  return root;
}

function listingOver(root: string, dir: string, log: string[], clock?: DormantListingClock) {
  return createDormantListing({
    policy: () => policyOf(),
    vitest: (signal) => createHostedVitest(SOURCE_LAUNCH, squealVersion(), { root }, {}, signal),
    nodeTest: () => Promise.reject(new Error("no node:test project")),
    permitDir: dir,
    owner: { pid: process.pid, worktreeId: "wt-host" as WorktreeId },
    log: (line) => log.push(line),
    ...(clock === undefined ? {} : { clock }),
  });
}

/** Whether the listing's permit in `dir` is free: taken and let go at once. */
function permitFree(dir: string): boolean {
  preparePrivateDir(dir, currentUid(), "slow slot directory");
  const db = takePermit(join(dir, DORMANT_LISTING_LOCK_FILE), {
    pid: process.pid,
    worktreeId: "probe" as WorktreeId,
  });
  db?.close();
  return db !== null;
}

/** Until `hostsOf("vitest")` is `before` again, at most 5 s: the host's exit is reaped. */
async function hostsBack(before: readonly number[]): Promise<number[]> {
  const until = Date.now() + 5_000;
  while (Date.now() < until && hostsOf("vitest").length > before.length) {
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  return hostsOf("vitest");
}

describe("the dormant listing with a real hosted Vitest", SLOW, () => {
  it("lists the fixture's files and leaves no runner host", async () => {
    const root = fixture();
    const before = hostsOf("vitest");
    const log: string[] = [];
    const clock = withoutDeadline(DORMANT_LISTING_BOUNDS.deadlineMs);
    const list = listingOver(root, permitDir(), log, clock);
    const answer = await list(new AbortController().signal);
    expect(answer?.testFiles.map((file) => file.path).sort(), log.join("\n")).toEqual(
      ALL_TEST_FILES,
    );
    expect(answer?.environments.length).toBeGreaterThan(0);
    expect(hostsOf("vitest"), "the listing's host is gone").toEqual(before);
  });

  it("ends a host whose config never loads at the deadline, and frees the permit", async () => {
    const root = fixture(HUNG_CONFIG);
    const dir = permitDir();
    const before = hostsOf("vitest");
    const log: string[] = [];
    const began = Date.now();
    expect(await listingOver(root, dir, log)(new AbortController().signal)).toBeNull();
    const took = Date.now() - began;
    expect(took).toBeLessThan(
      DORMANT_LISTING_BOUNDS.deadlineMs + DORMANT_LISTING_BOUNDS.closeMs + 500,
    );
    expect(log.join("\n")).toContain("deadline");
    expect(permitFree(dir), "the permit is free").toBe(true);
    expect(await hostsBack(before), "no runner host is left").toEqual(before);
  });

  it("ends a host whose config never loads at an abort during its start", async () => {
    const root = fixture(HUNG_CONFIG);
    const dir = permitDir();
    const before = hostsOf("vitest");
    const log: string[] = [];
    const abort = new AbortController();
    const answer = listingOver(root, dir, log)(abort.signal);
    // Until the host runs: its config load is under way and hangs.
    const until = Date.now() + 5_000;
    while (Date.now() < until && hostsOf("vitest").length === before.length) {
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    expect(hostsOf("vitest").length, "the host started").toBeGreaterThan(before.length);
    await new Promise((resolve) => setTimeout(resolve, 1_000));
    const aborted = Date.now();
    abort.abort();
    expect(await answer).toBeNull();
    expect(Date.now() - aborted).toBeLessThan(DORMANT_LISTING_BOUNDS.closeMs + 500);
    expect(permitFree(dir), "the permit is free").toBe(true);
    expect(await hostsBack(before), "no runner host is left").toEqual(before);
  });
});

import { randomUUID } from "node:crypto";
import { cpSync, mkdirSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { createDormantListing } from "../../src/core/daemon/dormant-listing.js";
import { squealVersion } from "../../src/core/daemon/version.js";
import { createHostedVitest } from "../../src/core/runner-host/vitest-host.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import { hostsOf, SOURCE_LAUNCH } from "../runner-host/process-helpers.js";
import { ALL_TEST_FILES, SLOW } from "../runners/vitest/helpers.js";
import { permitDir, policyOf } from "./dormant-listing-fixture.js";

/*
 * Spec 026 D27.1 (row 026-66): the dormant listing with a real Vitest
 * adapter in a runner host of its own, started from the sources as a
 * daemon from the sources starts one, lists a small fixture's test files
 * and leaves no host process behind.
 */

const FIXTURES = resolve(import.meta.dirname, "../fixtures/vitest");

describe("the dormant listing with a real hosted Vitest", SLOW, () => {
  it("lists the fixture's files and leaves no runner host", async () => {
    const root = join(FIXTURES, ".tmp", `dormant-listing-${randomUUID()}`);
    mkdirSync(join(FIXTURES, ".tmp"), { recursive: true });
    cpSync(join(FIXTURES, "basic"), root, { recursive: true });
    onTestFinished(() => rmSync(root, { recursive: true, force: true }));
    const before = hostsOf("vitest");
    const log: string[] = [];
    const call = createDormantListing({
      policy: () => policyOf(),
      vitest: () => createHostedVitest(SOURCE_LAUNCH, squealVersion(), { root }),
      nodeTest: () => Promise.reject(new Error("no node:test project")),
      permitDir: permitDir(),
      owner: { pid: process.pid, worktreeId: "wt-host" as WorktreeId },
      log: (line) => log.push(line),
    });
    const answer = await call(new AbortController().signal);
    expect(answer?.testFiles.map((file) => file.path).sort(), log.join("\n")).toEqual(
      ALL_TEST_FILES,
    );
    expect(answer?.environments.length).toBeGreaterThan(0);
    expect(hostsOf("vitest"), "the listing's host is gone").toEqual(before);
  });
});

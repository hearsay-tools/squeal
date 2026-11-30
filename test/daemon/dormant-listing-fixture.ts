import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { onTestFinished } from "vitest";
import {
  createDormantListing,
  type DormantListingOptions,
} from "../../src/core/daemon/dormant-listing.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import type { DormantListingCall } from "../../src/core/types/dormant-listing.js";
import { DEFAULT_POLICY, type NodeTestProject, type Policy } from "../../src/core/types/policy.js";
import type { RunnerAdapter, RunnerEnvironment } from "../../src/core/types/runner.js";
import { declareTraits } from "../../src/core/types/runner-traits.js";

/*
 * Spec 026 D27 (row 026-66): fake adapters and a permit directory for the
 * dormant listing call's tests. A fake records every call made on it, so a
 * test reads that only `environment`, `testFiles`, `traits.omittedTestFiles`
 * and `close` were made.
 */

export interface FakeAdapter extends RunnerAdapter {
  readonly calls: string[];
  readonly closed: () => boolean;
}

export interface FakeBehaviour {
  readonly files?: readonly string[];
  readonly omitted?: number;
  /** Delays or fails a call: the value it awaits before answering. */
  readonly environment?: () => Promise<void>;
  readonly testFiles?: () => Promise<void>;
  readonly close?: () => Promise<void>;
}

export function fakeAdapter(
  name: string,
  projects: readonly string[],
  behaviour: FakeBehaviour = {},
): FakeAdapter {
  const calls: string[] = [];
  let closed = false;
  const refused = (call: string) => async () => {
    calls.push(call);
    throw new Error(`${call} is not a listing call`);
  };
  return {
    name,
    adapterVersion: "1",
    calls,
    closed: () => closed,
    traits: declareTraits({
      omittedTestFiles: () => {
        calls.push("omittedTestFiles");
        return behaviour.omitted ?? 0;
      },
    }),
    invalidate: refused("invalidate"),
    affected: refused("affected"),
    closure: refused("closure"),
    enumerate: refused("enumerate"),
    run: refused("run"),
    async environment() {
      calls.push("environment");
      await behaviour.environment?.();
      return projects.map((project) => environmentOf(name, project));
    },
    async testFiles() {
      calls.push("testFiles");
      await behaviour.testFiles?.();
      return projects.flatMap((project) =>
        (behaviour.files ?? [`test/${project}.test.ts`]).map((path) => ({ project, path })),
      );
    },
    async close() {
      calls.push("close");
      await behaviour.close?.();
      closed = true;
    },
  };
}

function environmentOf(runner: string, project: string): RunnerEnvironment {
  return {
    project,
    runnerName: runner,
    runnerVersion: "1",
    adapterVersion: "1",
    resolvedConfig: "{}",
    files: [],
  } as unknown as RunnerEnvironment;
}

export function nodeTestProject(
  name: string,
  extra: Partial<NodeTestProject> = {},
): NodeTestProject {
  return { name, argv: [], env: {}, include: ["test/**/*.test.js"], ...extra } as NodeTestProject;
}

/** A policy keyed at edit (the default tests group) with `extra` over it. */
export function policyOf(extra: Partial<Policy> = {}): Policy {
  return { ...DEFAULT_POLICY, ...extra };
}

/** Every Vitest and node:test group at `manual`: the keying is deferred (D1). */
export const DEFERRED_CHECKS: readonly CheckGroup[] = [
  { name: "unit", runner: "vitest", at: "manual" },
  { name: "node", runner: "nodeTest", at: "manual" },
];

/** A fresh permit directory, removed after the test; it does not exist yet, as a first daemon's. */
export function permitDir(): string {
  const base = mkdtempSync(join(tmpdir(), "squeal-dormant-listing-"));
  onTestFinished(() => rmSync(base, { recursive: true, force: true }));
  return join(base, "slot");
}

export interface Listed {
  readonly call: DormantListingCall;
  readonly log: string[];
}

/** The call over `options`, its log lines collected. */
export function listing(
  options: Partial<DormantListingOptions> & Pick<DormantListingOptions, "permitDir">,
): Listed {
  const log: string[] = [];
  const call = createDormantListing({
    policy: () => policyOf(),
    nodeTest: async (project) => fakeAdapter("node-test", [project.name]),
    owner: { pid: process.pid, worktreeId: "wt-test" as WorktreeId },
    log: (line) => log.push(line),
    ...options,
  });
  return { call, log };
}

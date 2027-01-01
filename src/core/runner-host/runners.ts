import { lstatSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { SITECUSTOMIZE, SQUEAL_PYTEST } from "../../runners/pytest/embedded.js";
import { coverageProvider, PROVIDER_MISSING_NOTE } from "../code/coverage/runtime.js";
import type { AbsolutePath } from "../types/common.js";
import type { NodeTestProject, PytestProject } from "../types/policy.js";
import type { JestProject } from "../types/policy-jest.js";
import type { RunnerKind } from "../types/runner-kinds.js";
import type { AdapterHooks, HostedAdapter } from "./host.js";
import type { HostStart, ProcessHostOptions } from "./protocol.js";
import { HOST_PROVIDER } from "./remote/tree-wire.js";

/*
 * Spec 021 D6 to D8 (rows 021-11, 021-12): per runner, how the host builds
 * the project's own adapter from `start`. The daemon's proxy answers its
 * runner kind's traits from the values the host sends (`proxy.ts`, row
 * 011-329).
 *
 * Spec 026 D9 (row 026-13): a remote host's Vitest loads the coverage
 * provider beside its own bundle (`HOST_PROVIDER`): the daemon's path is
 * of another machine. With none there, its runs take no coverage, noted.
 */

type AdapterBuilder = (
  root: AbsolutePath,
  start: HostStart,
  hooks: AdapterHooks,
) => Promise<HostedAdapter>;

/** Per-kind adapter builders, each keeping its own lazy import. */
const BUILD: Record<RunnerKind, AdapterBuilder> = {
  vitest: async (root, start, hooks) => {
    const { VitestAdapter } = await import("../../runners/vitest/adapter.js");
    // A preload may have read a setting before the first project import.
    const args = [process.env.NODE_OPTIONS, ...process.execArgv].join(" ");
    const preload = /--(?:import|require|(?:experimental-)?loader)|-r\b/.test(args);
    const host = VitestAdapter.host(preload ? performance.timeOrigin : Date.now());
    const { createVitestAdapter } = await import("../../runners/vitest/index.js");
    const { before, childEnv, maxWorkers } = start.options;
    const coverage = vitestCoverage(start, hooks);
    return createVitestAdapter({
      host,
      root,
      note: hooks.note,
      optimizer: hooks.optimizer,
      observe: () => hooks.policy().observe,
      excludeProjects: () => hooks.policy().excludeProjects,
      exclude: () => hooks.policy().exclude,
      childEnv,
      ...(coverage === undefined
        ? {}
        : {
            coverage: {
              enabled: () => hooks.policy().coverage,
              children: () => hooks.policy().coverageChildren,
              provider: coverage.provider,
              tempDir: coverage.tempDir,
              collected: hooks.coverage,
            },
          }),
      ...(maxWorkers === undefined ? {} : { maxWorkers }),
      ...(before === undefined ? {} : { before }),
    });
  },
  "node-test": async (root, start, hooks) => {
    const { createNodeTestAdapter } = await import("../../runners/node-test/adapter.js");
    const data = processOptions(start);
    return createNodeTestAdapter(data.project as NodeTestProject, {
      root,
      note: hooks.note,
      childEnv: start.options.childEnv,
      ...perRun(start, hooks),
      ...(start.policy.inputs === undefined ? {} : { inputs: () => hooks.policy().inputs ?? [] }),
      ...(data.tempDir === undefined ? {} : { tempDir: data.tempDir as AbsolutePath }),
      ...(data.coverage === true
        ? {
            coverage: {
              enabled: () => hooks.policy().coverage,
              children: () => hooks.policy().coverageChildren,
              collected: hooks.coverage,
            },
          }
        : {}),
    });
  },
  pytest: async (root, start, hooks) => {
    const { createPytestAdapter } = await import("../../runners/pytest/adapter.js");
    const data = processOptions(start);
    const project = data.project as PytestProject;
    const { batchSize } = project;
    // The store's latest note of each topic, as the daemon's `latestNote` reads it: what
    // the daemon sent, then each note sent on the topic, which the daemon stores.
    const latest = new Map(Object.entries(data.latestNotes ?? {}));
    const runtimeDir = materializePytestRuntime(data.tempDir as AbsolutePath | undefined);
    try {
      const adapter = await createPytestAdapter(project, {
        root,
        note: (text, topic) => {
          if (topic !== undefined) latest.set(topic, text);
          hooks.note(text, topic);
        },
        latestNote: (topic) => latest.get(topic),
        childEnv: start.options.childEnv,
        ...perRun(start, hooks),
        ...(batchSize === undefined ? {} : { batchSize: () => batchSize }),
        ...(data.tempDir === undefined ? {} : { tempDir: data.tempDir as AbsolutePath }),
        ...(data.cacheDir === undefined ? {} : { cacheDir: data.cacheDir as AbsolutePath }),
        ...(runtimeDir === undefined ? {} : { runtimeDir }),
      });
      if (runtimeDir === undefined) return adapter;
      const close = adapter.close.bind(adapter);
      Object.defineProperty(adapter, "close", {
        configurable: true,
        value: async () => {
          try {
            await close();
          } finally {
            removePytestRuntime(runtimeDir);
          }
        },
        writable: true,
      });
      return adapter;
    } catch (error) {
      if (runtimeDir !== undefined) removePytestRuntime(runtimeDir);
      throw error;
    }
  },
  jest: async (root, start, hooks) => {
    const { createJestAdapter } = await import("../../runners/jest/index.js");
    const data = processOptions(start);
    const project = data.project as JestProject;
    const { batchSize } = project;
    return createJestAdapter(project, {
      root,
      note: hooks.note,
      childEnv: start.options.childEnv,
      observe: () => hooks.policy().observe,
      ...perRun(start, hooks),
      ...(batchSize === undefined ? {} : { batchSize: () => batchSize }),
      ...(data.tempDir === undefined ? {} : { tempDir: data.tempDir as AbsolutePath }),
      ...(data.cacheDir === undefined ? {} : { cacheDir: data.cacheDir as AbsolutePath }),
      ...(data.coverage === true
        ? { coverage: { enabled: () => hooks.policy().coverage, collected: hooks.coverage } }
        : {}),
    });
  },
};

/**
 * The project's adapter for `start.runner` over `root`, its function options
 * reading the policy the daemon sent last, its callbacks the host's events.
 */
export async function buildAdapter(
  root: AbsolutePath,
  start: HostStart,
  hooks: AdapterHooks,
): Promise<HostedAdapter> {
  const build = Object.hasOwn(BUILD, start.runner) ? BUILD[start.runner] : undefined;
  if (build === undefined) throw new Error(`runner host: no runner ${String(start.runner)}`);
  return build(root, start, hooks);
}

/** Vitest's coverage options of `start`, its provider the host's own under `HOST_PROVIDER`. */
export function vitestCoverage(
  start: HostStart,
  hooks: AdapterHooks,
): { readonly provider: string; readonly tempDir: string } | undefined {
  const { coverage } = start.options;
  if (coverage === undefined || coverage.provider !== HOST_PROVIDER) return coverage;
  const provider = coverageProvider();
  if (provider === null) {
    hooks.note(PROVIDER_MISSING_NOTE);
    return undefined;
  }
  return { provider, tempDir: coverage.tempDir };
}

/** node:test's, pytest's or Jest's data from `start`. */
function processOptions(start: HostStart): ProcessHostOptions {
  const data = start.options.process;
  if (data === undefined) throw new Error(`runner host: no project for ${start.runner}`);
  return data;
}

/** `concurrency`, read per run from the policy, when the daemon gives one at `start`. */
function perRun(start: HostStart, hooks: AdapterHooks): { concurrency?: () => number } {
  const first = start.policy.tierSize;
  if (first === undefined) return {};
  return { concurrency: () => hooks.policy().tierSize ?? first };
}

/**
 * Packaged runner hosts carry the Python startup helpers in memory. Put them in a
 * private, per-host directory only after the host starts, so key computation never
 * writes into the bundle or changes its validity inputs. Stale directories from a
 * killed host are removed by the next host using the same temp root.
 */
const PYTEST_RUNTIME_PREFIX = "squeal-pytest-runtime-";

export function reapStalePytestRuntime(parent: string): void {
  const uid = process.getuid?.();
  try {
    for (const name of readdirSync(parent)) {
      const match = new RegExp(`^${PYTEST_RUNTIME_PREFIX}(\\d+)-`).exec(name);
      if (match === null) continue;
      try {
        const path = join(parent, name);
        const info = lstatSync(path);
        if (!info.isDirectory() || (uid !== undefined && info.uid !== uid)) continue;
        if (!processAlive(Number(match[1]))) rmSync(path, { recursive: true, force: true });
      } catch {
        // A stale folder may belong to another user or be disappearing; keep starting.
      }
    }
  } catch {
    // The temp root may be concurrently removed; creation below remains authoritative.
  }
}

function materializePytestRuntime(tempDir: AbsolutePath | undefined): AbsolutePath | undefined {
  if (SQUEAL_PYTEST === undefined || SITECUSTOMIZE === undefined) return undefined;
  const parent = tempDir ?? tmpdir();
  mkdirSync(parent, { recursive: true });
  reapStalePytestRuntime(parent);
  const dir = mkdtempSync(join(parent, `${PYTEST_RUNTIME_PREFIX}${process.pid}-`)) as AbsolutePath;
  writeFileSync(join(dir, "squeal_pytest.py"), SQUEAL_PYTEST);
  writeFileSync(join(dir, "sitecustomize.py"), SITECUSTOMIZE);
  return dir;
}

function removePytestRuntime(path: AbsolutePath): void {
  try {
    rmSync(path, { recursive: true, force: true });
  } catch {
    // Cleanup is best effort; a close or start failure remains the useful error.
  }
}

function processAlive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return (error as NodeJS.ErrnoException).code === "EPERM";
  }
}

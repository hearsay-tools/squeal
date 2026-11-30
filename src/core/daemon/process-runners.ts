import { createHash } from "node:crypto";
import { join } from "node:path";
import type { ContainerWiring } from "../runner-host/container/index.js";
import type { ProcessHost } from "../runner-host/process-host.js";
import type { HostPolicy, ProcessHostOptions } from "../runner-host/protocol.js";
import { runnerHostGone } from "../runner-host/proxy.js";
import type { LaneSpec } from "../runner-host/remote/daemon-lane.js";
import type { AbsolutePath, ProjectName } from "../types/common.js";
import type { Policy } from "../types/policy.js";
import type { RunnerAdapter } from "../types/runner.js";
import { KINDS, type ListedKind, type ListedProject, projectsOf } from "../types/runner-kinds.js";
import type { RunnerTraits } from "../types/runner-traits.js";
import { createContainerGuardRunner } from "./container-guard.js";
import { createRecoveringRunner, type RecoveringRunner } from "./runner.js";
import { createRunnerSet, type RunnerSet } from "./runner-set.js";

/** `DaemonRemote.wrap`: a runner with its remote tiers on the shared machine (spec 026 D8). */
export type RemoteWrap = <R extends RunnerAdapter>(spec: LaneSpec<R>) => R;
/** Policy values only Vitest reads, off in a listed kind's host. */
export const NO_VITEST_POLICY: HostPolicy = {
  observe: false,
  exclude: [],
  excludeProjects: [],
  coverage: false,
  coverageChildren: false,
};
/** Per-worktree cache directory factory under Squeal's state directory for a listed kind. */
export const cacheDirFor =
  (kind: ListedKind) =>
  (stateDir: AbsolutePath, root: AbsolutePath, project: ProjectName): AbsolutePath => {
    const id = createHash("sha256").update(`${root}\0${project}`).digest("hex").slice(0, 16);
    return join(stateDir, kind, id) as AbsolutePath;
  };
export const baseAdapterOptions = (o: ProcessRunnersOptions) => ({
  root: o.root,
  note: o.note,
  concurrency: o.tierSize,
  tempDir: o.tempDir,
  ...(o.childEnv === undefined ? {} : { childEnv: o.childEnv }),
});
export const batchOf = (n: number | undefined) => (n === undefined ? {} : { batchSize: () => n });

export interface ProcessRunnersOptions {
  readonly root: AbsolutePath;
  readonly tempDir: AbsolutePath;
  readonly stateDir?: AbsolutePath;
  readonly childEnv?: Readonly<Record<string, string>>;
  readonly tierSize: () => number;
  readonly note: (text: string, topic?: string) => void;
  readonly host?: ProcessHost | undefined;
  readonly idleMs?: () => number;
  readonly remote?: RemoteWrap;
  readonly containers?: ContainerWiring;
}

type Live<K extends ListedKind> = () => readonly ListedProject<K>[];
type Base = ReturnType<typeof baseAdapterOptions>;
type StartCtx = { readonly cacheDir: string; readonly remote: boolean };
type StartExtra = { process?: Partial<ProcessHostOptions>; policy?: () => Partial<HostPolicy> };

/** Per-kind parts supplied to the shared daemon runner-set builder (row 011-451). */
export interface ProcessRunnerPart<K extends ListedKind, O extends ProcessRunnersOptions> {
  readonly kind: K;
  readonly adapterVersion: string;
  readonly filter?: (projects: Live<K>, note: (text: string) => void) => Live<K>;
  readonly traits: (p: ListedProject<K>, o: O) => RunnerTraits;
  readonly create: (p: ListedProject<K>, o: O, base: Base) => Promise<RunnerAdapter>;
  readonly hostStart?: (p: ListedProject<K>, o: O, ctx: StartCtx) => StartExtra;
}

/** Builds a listed kind's `create*Runners` and `create*RunnerSet` pair from its part. */
export function defineProcessRunners<K extends ListedKind, O extends ProcessRunnersOptions>(
  part: ProcessRunnerPart<K, O>,
) {
  const { kind, adapterVersion } = part;
  const cacheOf = cacheDirFor(kind);
  const start = (p: ListedProject<K>, o: O, tempDir: string, cacheDir: string, remote: boolean) => {
    const extra = part.hostStart?.(p, o, { cacheDir, remote });
    return {
      options: { childEnv: o.childEnv ?? {}, process: { project: p, tempDir, ...extra?.process } },
      policy: () => ({ ...NO_VITEST_POLICY, ...extra?.policy?.(), tierSize: o.tierSize() }),
    };
  };
  const build = (p: ListedProject<K>, o: O): RecoveringRunner => {
    const { root, note, containers, host, idleMs, remote } = o;
    const traits = part.traits(p, o);
    // Spec 027 D4.2 (review 0.1.643 B1): a container project never runs here or remotely.
    if (p.container !== undefined) {
      return createContainerGuardRunner({
        runner: kind,
        adapterVersion,
        root,
        project: { name: p.name, container: p.container },
        traits,
        note,
        ...(containers ? { containers } : {}),
        start: ({ tempDir, cacheDir }) => start(p, o, tempDir, cacheDir, false),
      });
    }
    const runner = createRecoveringRunner({
      name: kind,
      adapterVersion,
      create: () => part.create(p, o, baseAdapterOptions(o)),
      ...(host ? { gone: runnerHostGone, ...(idleMs ? { idleMs } : {}) } : {}),
      traits,
      onFailure: (text) => note(`${text} (${kind} project ${JSON.stringify(p.name)})`),
      onRecovered: () => note(`${kind} project ${JSON.stringify(p.name)} started`),
    });
    if (!remote) return runner;
    const cacheDir = o.stateDir ? cacheOf(o.stateDir, root, p.name) : "";
    return remote({
      runner: kind,
      name: `${kind} ${p.name}`,
      local: runner,
      start: { ...start(p, o, o.tempDir, cacheDir, true), note },
    });
  };
  const live = (projects: Live<K>, o: O) =>
    part.filter ? part.filter(projects, o.note) : projects;
  return {
    runners: (projects: readonly ListedProject<K>[], o: O) =>
      live(() => projects, o)().map((p) => build(p, o)),
    set: (projects: Live<K>, o: O) => createRunnerSet(live(projects, o), (p) => build(p, o)),
  };
}

type ListedSets = { readonly [K in ListedKind]: (p: Live<K>) => RunnerSet<RecoveringRunner> };
const buildKind = <K extends ListedKind>(k: K, policy: () => Policy, build: ListedSets) =>
  build[k](() => projectsOf(policy(), k));
/** One live runner set per listed kind in `KINDS` order, reading live projects from `policy`. */
export const createListedRunnerSets = (policy: () => Policy, build: ListedSets) =>
  KINDS.filter((k): k is ListedKind => k !== "vitest").map((k) => buildKind(k, policy, build));

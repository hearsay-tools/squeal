// pnpm exec tsx test/contracts/wire/generate.ts --write
import { realpathSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { encodeCoverageRun } from "../../../src/core/runner-host/coverage-wire.js";
import {
  encodeLine,
  errorOf,
  HostEnds,
  type HostEvent,
  type HostMethod,
  type HostNotice,
  type HostPolicy,
  type HostReply,
  type HostRequest,
  type HostStart,
  type HostStarted,
  RUNNER_HOST_PROTOCOL,
  type WireRunOptions,
} from "../../../src/core/runner-host/protocol.js";
import type { AdmitAsk } from "../../../src/core/runner-host/remote/admission.js";
import type { TreeOwner } from "../../../src/core/runner-host/remote/tree-owner.js";
import type {
  RemoteRunOptions,
  TreeEntry,
  TreeWrite,
} from "../../../src/core/runner-host/remote/tree-wire.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { RunnerAdapter, RunReport } from "../../../src/core/types/runner.js";

// A pinned example, not the current release: both peers must name the same build.
const protocol = RUNNER_HOST_PROTOCOL;
const version = "0.1.801";
const policy: HostPolicy = {
  observe: true,
  exclude: ["dist/**"],
  excludeProjects: [],
  coverage: true,
  coverageChildren: false,
  tierSize: 2,
};
const start: HostStart = {
  protocol,
  version,
  runner: "node-test",
  options: {
    childEnv: { SQUEAL_LANE: "unit" },
    maxWorkers: 2,
    process: {
      project: { name: "unit", argv: [], env: {}, include: ["test/*.mjs"] },
      tempDir: "/tmp/unit",
      coverage: true,
    },
  },
  policy,
};
const started: HostStarted = {
  protocol,
  version,
  host: { pid: 123, nodeVersion: "v22.19.0", platform: "linux", arch: "arm64" },
  adapter: { name: "node:test", adapterVersion: "1", focuses: false, members: ["recheck"] },
  values: { omittedTestFiles: 0, widths: null },
  rootStat: { dev: 42, ino: 90210 },
};
const file: TestFileRef = { project: "unit", path: "test/🐷.mjs" };
const source = "src/a.js";
const entry: TreeEntry = {
  path: source,
  blob: "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391",
  mode: "x",
};
const run = 10;

// HostRequest.a is unknown[]. Pin the tuples from proxy.ts and remote/connect.ts
// to the adapter and tree types too, including methods with no arguments.
type Args = {
  start: [HostStart];
  invalidate: Parameters<RunnerAdapter["invalidate"]>;
  recheck: Parameters<NonNullable<RunnerAdapter["recheck"]>>;
  affected: Parameters<RunnerAdapter["affected"]>;
  closure: Parameters<RunnerAdapter["closure"]>;
  enumerate: Parameters<RunnerAdapter["enumerate"]>;
  testFiles: Parameters<RunnerAdapter["testFiles"]>;
  globalSetups: Parameters<NonNullable<RunnerAdapter["globalSetups"]>>;
  environment: Parameters<RunnerAdapter["environment"]>;
  run: [TestFileRef[], WireRunOptions & RemoteRunOptions];
  cancel: [number, "signal" | "stop", string?];
  close: [];
  tree: [TreeEntry[], TreeOwner];
  write: [TreeWrite];
  blobs: [string[]];
  install: [];
  setup: [string];
  coreEnvironment: [string[]];
  admit: [AdmitAsk];
  markDirty: [];
  sweepDirty: [];
  envPath: [];
};
function request<M extends HostMethod>(id: number, m: M, a: Args[M]): HostRequest & { m: M } {
  return { id, m, a };
}
const requests = {
  start: request(1, "start", [start]),
  invalidate: request(2, "invalidate", [[{ path: source, kind: "change" }]]),
  recheck: request(3, "recheck", []),
  affected: request(4, "affected", [[source]]),
  closure: request(5, "closure", [file]),
  enumerate: request(6, "enumerate", [file]),
  testFiles: request(7, "testFiles", []),
  globalSetups: request(8, "globalSetups", []),
  environment: request(9, "environment", []),
  run: request(run, "run", [
    [file],
    { runId: "r1", logDir: "/tmp/r1", timeoutMs: null, beforeForce: true, alive: 2500 },
  ]),
  cancel: request(11, "cancel", [run, "signal", "edit"]),
  close: request(12, "close", []),
  tree: request(13, "tree", [[entry], { worktreeId: "0123456789abcdef", sole: true }]),
  write: request(14, "write", [
    { files: [{ ...entry, size: 0 }], gzip: "H4sIAAAAAAAAAwMAAAAAAAAAAAA=", removed: ["old"] },
  ]),
  blobs: request(15, "blobs", [[source]]),
  install: request(16, "install", []),
  setup: request(17, "setup", ["scripts/setup.sh"]),
  coreEnvironment: request(18, "coreEnvironment", [["LANG", "CI"]]),
  admit: request(19, "admit", [{ want: 2, least: 1, token: "r1", kind: "checkpoint" }]),
  markDirty: request(20, "markDirty", []),
  sweepDirty: request(21, "sweepDirty", []),
  envPath: request(22, "envPath", []),
} satisfies { [M in HostMethod]: HostRequest & { m: M } };

const notices = {
  policy: { m: "policy", a: [{ ...policy, observe: false }] },
  forced: { m: "forced", a: [run] },
} satisfies { [M in HostNotice["m"]]: Extract<HostNotice, { m: M }> };
const report: RunReport = {
  end: "completed",
  durationMs: 0.0000015,
  completedFiles: [file],
  results: [],
  fileErrors: [],
  failure: null,
};
const replies: HostReply[] = [
  { id: 1, r: started },
  { id: run, r: report },
  { id: 14, r: null },
  { id: 5, e: errorOf(new Error("load \ud800", { cause: new Error("missing\nstack") })) },
  { id: 13, e: errorOf(new HostEnds("tree taken")) },
];
const events = {
  note: { ev: "note", text: "a\nb 🐷 \u0001squeal-runner-host \udfff", topic: "setup" },
  optimizer: { ev: "optimizer", projects: ["unit"] },
  values: {
    ev: "values",
    values: {
      omittedTestFiles: 2,
      leftOut: { excluded: 1, typecheck: 1 },
      widths: { z: 1, a: 2 },
      restartHost: true,
      readAs: { a: "b1", no: null },
      settled: ["a"],
      loads: { config: "c1", files: { "/w/a": { left: { bytes: "b2" }, times: 2 } } },
    },
  },
  fileEnded: { ev: "fileEnded", run, testFile: file },
  beforeForce: { ev: "beforeForce", run, env: { Z: "z", 10: 10, 2: 2, A: "\ud800" } },
  coverage: {
    ev: "coverage",
    run: encodeCoverageRun({
      runId: "r1",
      files: [
        {
          testFile: file,
          payload: "/tmp/p.json",
          sources: new Map([
            ["/w/src/a.js", { path: source, code: "x", map: null, sha1: undefined }],
          ]),
        },
      ],
    }),
  },
  alive: { ev: "alive", run },
} satisfies { [E in HostEvent["ev"]]: Extract<HostEvent, { ev: E }> };

export function frames(): string {
  return [
    ...Object.values(requests),
    ...Object.values(notices),
    ...replies,
    ...Object.values(events),
  ]
    .map(encodeLine)
    .join("");
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.includes("--write"))
    writeFileSync(new URL("frames.txt", import.meta.url), frames());
  else process.stdout.write(frames());
}

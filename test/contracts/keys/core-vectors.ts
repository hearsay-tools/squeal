import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { compare } from "../../../src/core/fs/compare.js";
import { worktreeIdOfRealPath } from "../../../src/core/fs/git-layout.js";
import { blobHash } from "../../../src/core/hash/blob.js";
import { checkKey, encodeSegment, keyFromSegments } from "../../../src/core/keys/check-key.js";
import { environmentHash, environmentRecord } from "../../../src/core/keys/environment-hash.js";
import { KEY_FORMAT_VERSION } from "../../../src/core/keys/key-format.js";
import { ABSENT_LISTING, gitEntryByKind, namesHash } from "../../../src/core/keys/observed.js";
import { runtimeIdentity } from "../../../src/core/keys/runtime-files.js";
import { cloneIdOf } from "../../../src/core/store-process/paths.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import type { CoreEnvironmentInputs } from "../../../src/core/types/keys.js";
import type { RunnerEnvironment } from "../../../src/core/types/runner.js";
import type { KeyInput } from "../../keys/validity/case.js";
import { GOLDEN_KEYS } from "../../keys/validity/cases/key/golden.js";
import { ASTRAL, FULLWIDTH, fakeHash, hashTable, hex, PRIVATE, type Vector } from "./vector.js";

/*
 * Spec 032 D4: the environment hash, the check key and its parts, file and
 * listing hashes, ids and orders, over the validity corpus's golden input and
 * D4's edge inputs.
 */

const [golden] = GOLDEN_KEYS;
if (golden?.kind !== "key") throw new Error("golden key case missing");
const GOLDEN: KeyInput = golden.input;

/** Paths whose UTF-16 and UTF-8 orders differ, out of order, one twice, one absent. */
const EDGE_FILES = [`cfg/${FULLWIDTH}.ts`, `cfg/${ASTRAL}.ts`, `cfg/${PRIVATE}.ts`, "cfg/a.ts"];
const EDGE_HASHES: Record<string, string | null> = {
  ...Object.fromEntries(EDGE_FILES.map((p) => [p, fakeHash(p)])),
  "cfg/a.ts": null,
};

/** An empty environment: no variable, no install, no config, no runner file. */
const EMPTY_CORE: CoreEnvironmentInputs = {
  ...GOLDEN.core,
  installedDependencies: "none",
  env: {},
};
const EMPTY_RUNNER: RunnerEnvironment = { ...GOLDEN.runner, resolvedConfig: "{}", files: [] };

/** Names out of order, an astral one, an empty value, and a value JSON must escape. */
const EDGE_CORE: CoreEnvironmentInputs = {
  ...GOLDEN.core,
  env: {
    [`Z${ASTRAL}`]: "astral name",
    [`Z${FULLWIDTH}`]: "",
    A: 'q"\\\n\t\u0001\u007f  é\u{1F600}/',
  },
};
const EDGE_RUNNER: RunnerEnvironment = {
  ...GOLDEN.runner,
  resolvedConfig: '{"browser":{"enabled":true},"root":"."}\u0000',
  files: [...EDGE_FILES, EDGE_FILES[0] as string],
};

interface EnvCase {
  readonly name: string;
  readonly core: CoreEnvironmentInputs;
  readonly runner: RunnerEnvironment;
  readonly hashes: Readonly<Record<string, string | null>>;
  readonly format?: number;
}

const ENV_CASES: readonly EnvCase[] = [
  { name: "golden", core: GOLDEN.core, runner: GOLDEN.runner, hashes: GOLDEN.hashes },
  { name: "empty environment", core: EMPTY_CORE, runner: EMPTY_RUNNER, hashes: {} },
  {
    name: "edge names, values and files",
    core: EDGE_CORE,
    runner: EDGE_RUNNER,
    hashes: EDGE_HASHES,
  },
  {
    name: "golden at format 20",
    ...{ core: GOLDEN.core, runner: GOLDEN.runner },
    hashes: GOLDEN.hashes,
    format: 20,
  },
];

function environmentVectors(): Vector[] {
  return ENV_CASES.flatMap(({ name, core, runner, hashes, format }) => {
    const input = { core, runner, hashes, format: format ?? KEY_FORMAT_VERSION };
    const hashOf = hashTable(hashes);
    return [
      {
        kind: "environmentHash",
        name,
        input,
        output: environmentHash(core, runner, hashOf, input.format),
      },
      {
        kind: "environmentRecord",
        name,
        input: { ...input, ci: name !== "golden" },
        output: environmentRecord(core, runner, hashOf, name !== "golden", input.format),
      },
    ];
  });
}

/** 64-hex hashes, as a sha256 repository's blobs are. */
const SHA256_HASHES = Object.fromEntries(
  ["src/a.ts", "test/a.test.ts"].map((p) => [p, blobHash(Buffer.from(p), "sha256")]),
);

const CHECK_CASES = [
  { name: "golden", closure: GOLDEN.closure, hashes: GOLDEN.hashes, dependencies: "" },
  {
    name: "golden with dependencies",
    closure: GOLDEN.closure,
    hashes: GOLDEN.hashes,
    dependencies: "pkg@1.0.0",
  },
  {
    name: "listing paths and a null hash",
    closure: ["./", "data/", "src/a.ts", "src/missing.ts", "test/a.test.ts"],
    hashes: { ...GOLDEN.hashes, "data/": fakeHash("data/"), "./": fakeHash("./") },
    dependencies: "whole:deps-fingerprint",
  },
  {
    name: "astral and private-use paths",
    closure: [...EDGE_FILES].sort(compare),
    hashes: EDGE_HASHES,
    dependencies: "",
  },
  {
    name: "sha256 repository",
    closure: ["src/a.ts", "test/a.test.ts"],
    hashes: SHA256_HASHES,
    dependencies: "",
  },
  { name: "empty closure", closure: [], hashes: {}, dependencies: "" },
];

function checkKeyVectors(): Vector[] {
  const env = environmentHash(GOLDEN.core, GOLDEN.runner, hashTable(GOLDEN.hashes));
  return CHECK_CASES.map(({ name, closure, hashes, dependencies }) => {
    const paths = closure;
    const testFile = GOLDEN.testFile;
    const closureOf = {
      testFile,
      paths,
      complete: true,
      method: "static imports plus declared inputs" as const,
    };
    return {
      kind: "checkKey",
      name,
      input: { env, testFile, closure: paths, hashes, dependencies },
      output: checkKey(env, closureOf, hashTable(hashes), dependencies),
    };
  });
}

function segmentVectors(): Vector[] {
  const segments: [string, string | null][] = [
    ["src/a.ts", fakeHash("src/a.ts")],
    ["data/", fakeHash("data/")],
    ["./", fakeHash("./")],
    ["src/missing.ts", null],
    [`src/${ASTRAL}${PRIVATE}.ts`, fakeHash(ASTRAL)],
  ];
  const encoded: Vector[] = segments.map(([path, hash]) => ({
    kind: "encodeSegment",
    name: path,
    input: { path, hash },
    output: hex(encodeSegment(path, hash)),
  }));
  const env = environmentHash(GOLDEN.core, GOLDEN.runner, hashTable(GOLDEN.hashes));
  const parts = segments.map(([path, hash]) => encodeSegment(path, hash));
  const runtime = runtimeIdentity(["src/a.ts", "src/b.ts"], ["src/b.ts"]);
  const fromSegments = [
    { name: "segments and dependencies", segments: parts, dependencies: "pkg@1.0.0", runtime: "" },
    { name: "with a runtime identity", segments: parts, dependencies: "", runtime },
    { name: "no segment", segments: [], dependencies: "", runtime: "" },
  ].map(({ name, segments: s, dependencies, runtime: r }) => ({
    kind: "keyFromSegments",
    name,
    input: { env, testFile: GOLDEN.testFile, segments: s.map(hex), dependencies, runtime: r },
    output: keyFromSegments(env, GOLDEN.testFile, s, dependencies, r),
  }));
  const runtimes = [
    { name: "no path", paths: [], missing: [] },
    { name: "paths", paths: ["src/setup.ts", `src/${ASTRAL}.ts`], missing: [] },
    { name: "a missing path", paths: ["src/setup.ts", "src/gone.ts"], missing: ["src/gone.ts"] },
  ].map(({ name, paths, missing }) => ({
    kind: "runtimeIdentity",
    name,
    input: { paths, missing },
    output: runtimeIdentity(paths, missing),
  }));
  return [...encoded, ...fromSegments, ...runtimes];
}

function hashVectors(): Vector[] {
  const blobs: [string, Uint8Array, "sha1" | "sha256"][] = [
    ["empty file", new Uint8Array(), "sha1"],
    ["empty file, sha256 repository", new Uint8Array(), "sha256"],
    ["text, sha256 repository", Buffer.from("hi\n"), "sha256"],
    ["binary bytes", Uint8Array.from([0, 1, 0xfe, 0xff, 0x0a]), "sha1"],
    ["astral text", Buffer.from(`${ASTRAL}${PRIVATE}﻿\u0085\n`), "sha1"],
  ];
  const listings = [
    { name: "no name", names: [] },
    { name: "names out of order", names: ["b.ts", "a.ts", "sub"] },
    { name: "astral, private-use and fullwidth names", names: [FULLWIDTH, ASTRAL, PRIVATE, "a"] },
  ];
  return [
    ...blobs.map(([name, bytes, format]) => ({
      kind: "blobHash",
      name,
      input: { bytes: hex(bytes), format },
      output: blobHash(bytes, format),
    })),
    ...listings.map(({ name, names }) => ({
      kind: "namesHash",
      name,
      input: { names },
      output: namesHash([...names]),
    })),
    { kind: "constant", name: "ABSENT_LISTING", input: null, output: ABSENT_LISTING },
  ];
}

/** The worktree's `.git` by its kind, read from a written scratch root. */
function gitEntryVectors(scratch: string): Vector[] {
  const kinds = ["directory", "file", "absent"] as const;
  return kinds.map((kind) => {
    const root = join(scratch, `git-${kind}`);
    mkdirSync(root, { recursive: true });
    if (kind === "directory") mkdirSync(join(root, ".git"));
    if (kind === "file")
      writeFileSync(join(root, ".git"), "gitdir: /home/user/app/.git/worktrees/w\n");
    const hashOf = gitEntryByKind(root as AbsolutePath, (path) =>
      path === ".git" ? "unread" : undefined,
    );
    return { kind: "gitEntryByKind", name: kind, input: { kind }, output: hashOf(".git") ?? null };
  });
}

function idVectors(): Vector[] {
  const roots = ["/home/user/projects/app", `/home/user/projects/${ASTRAL} ąpp`];
  const names = ["a～", `a${ASTRAL}`, "a", `a${PRIVATE}`, "B", "b", "ä", "a/b", "a-b", ""];
  return [
    ...roots.map((root) => ({
      kind: "worktreeId",
      name: root,
      input: { realPath: root },
      output: worktreeIdOfRealPath(root),
    })),
    ...roots.map((root) => ({
      kind: "cloneId",
      name: `${root}/.git`,
      input: { commonDir: `${root}/.git` },
      output: cloneIdOf(`${root}/.git` as AbsolutePath),
    })),
    {
      kind: "compare",
      name: "UTF-16 code-unit order",
      input: { values: names },
      output: [...names].sort(compare),
    },
  ];
}

/**
 * D4's third trap: `file_hashes.mtime_ms` and `ctime_ms` are Node's stat
 * times, `sec * 1000 + nsec / 1e6` in f64 (Node's `msFromTimeSpec`,
 * `lib/internal/fs/utils.js`); `keys.test.ts` checks the formula against a real stat.
 */
export function statMs(sec: number, nsec: number): number {
  return sec * 1000 + nsec / 1e6;
}

function statVectors(): Vector[] {
  const times: [number, number][] = [
    [0, 0],
    [1_700_000_000, 123_456_789],
    [1_765_432_109, 999_999_999],
    [1_765_432_109, 1],
    [4_102_444_800, 500_000_001],
  ];
  return times.map(([sec, nsec]) => ({
    kind: "statMs",
    name: `${sec}s ${nsec}ns`,
    input: { sec, nsec },
    output: statMs(sec, nsec),
  }));
}

/** The vectors of this file; `scratch` is an empty directory they may write in. */
export function coreVectors(scratch: string): Vector[] {
  return [
    ...environmentVectors(),
    ...checkKeyVectors(),
    ...segmentVectors(),
    ...hashVectors(),
    ...gitEntryVectors(scratch),
    ...idVectors(),
    ...statVectors(),
  ];
}

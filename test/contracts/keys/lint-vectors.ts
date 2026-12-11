import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { bodyHash } from "../../../src/core/code/count/walk.js";
import { lineHash, lintFingerprint } from "../../../src/core/lint/fingerprint.js";
import {
  createLintKeyer,
  environmentOf,
  type KeyBasis,
  lintKey,
  programSegment,
} from "../../../src/core/lint/pass/keys.js";
import type { LintFileInputs } from "../../../src/core/lint/pass/provider.js";
import type { SchedulerContext } from "../../../src/core/scheduler/context.js";
import { walkViews } from "../../../src/core/scheduler/walk-view.js";
import { walkHash } from "../../../src/core/store/list-walks.js";
import type { LintFinding } from "../../../src/core/types/lint.js";
import type { Policy } from "../../../src/core/types/policy.js";
import {
  ASTRAL,
  BOM,
  FULLWIDTH,
  fakeHash,
  hashTable,
  hex,
  NEXT_LINE,
  PRIVATE,
  type Vector,
} from "./vector.js";

/*
 * Spec 032 D4: the lint key and its parts, the lint fingerprint, the line
 * and code body hashes over D4's whitespace edges, and the walk hash and view.
 */

const CONFIG_FILES = ["eslint.config.js", `cfg/${FULLWIDTH}.js`];
const CLOSURE = ["tsconfig.json", `cfg/${ASTRAL}.js`, "eslint.config.js"];

function basis(packages: readonly string[], env: Readonly<Record<string, string>>): KeyBasis {
  return {
    snapshot: {
      declaration: {
        tool: "eslint",
        toolVersion: "9.30.0",
        providerVersion: 6,
        configFiles: CONFIG_FILES,
      },
      closure: CLOSURE,
      packages,
      program: [],
      env,
    },
    installed: "installed-fingerprint",
    nodeMajor: 24,
  };
}

const BASES: readonly { readonly name: string; readonly basis: KeyBasis }[] = [
  {
    name: "packages and variables",
    basis: basis(["node_modules/typescript-eslint"], { TZ: "UTC", A: "1" }),
  },
  { name: "empty environment", basis: basis([], {}) },
];

const BLOBS: Record<string, string | null> = {
  ...Object.fromEntries(
    [...CONFIG_FILES, ...CLOSURE, "src/a.ts", `src/${PRIVATE}.ts`].map((p) => [p, fakeHash(p)]),
  ),
  "tsconfig.json": null,
};

const FILES: readonly { readonly path: string; readonly inputs: LintFileInputs }[] = [
  { path: "src/a.ts", inputs: { config: '{"rules":{"no-var":2}}', wholeProgram: false } },
  { path: `src/${PRIVATE}.ts`, inputs: { config: '{"rules":{"no-var":2}}', wholeProgram: true } },
  { path: "eslint.config.js", inputs: { config: "{}", wholeProgram: false } },
];

const LISTING = [
  { path: "src/a.ts", hash: fakeHash("src/a.ts") },
  { path: `src/${ASTRAL}.vue`, hash: fakeHash(ASTRAL) },
  { path: `src/${PRIVATE}.ts`, hash: fakeHash(PRIVATE) },
  { path: "README.md", hash: fakeHash("README.md") },
];
const PROGRAM = ["src/a.ts", "lib/outside.ts", "lib/gone.ts", "node_modules/x/index.d.ts"];
const OUTSIDE: Record<string, string | null> = { "lib/outside.ts": fakeHash("lib/outside.ts") };

function lintKeyVectors(): Vector[] {
  const segmentInput = {
    listing: LISTING,
    program: PROGRAM,
    extensions: [".vue"],
    installed: "installed-fingerprint",
    outside: OUTSIDE,
  };
  const segment = programSegment({
    ...segmentInput,
    extensions: new Set(segmentInput.extensions),
    outside: hashTable(OUTSIDE),
  });
  const lint: Policy["lint"] = {
    enabled: true,
    include: ["src/**"],
    exclude: ["src/gen/**"],
    blocking: false,
    tools: ["eslint"],
  };
  return [
    {
      kind: "programSegment",
      name: "listing, program and packages",
      input: segmentInput,
      output: segment,
    },
    ...BASES.flatMap(({ name, basis: b }) => {
      const input = { basis: b, blobs: BLOBS, segment };
      const keyer = createLintKeyer(b, hashTable(BLOBS));
      return [
        {
          kind: "lintEnvironment",
          name,
          input: { basis: b, blobs: BLOBS, lint: { include: lint.include, exclude: lint.exclude } },
          output: environmentOf(b, lint, hashTable(BLOBS)),
        },
        ...FILES.map(({ path, inputs }) => ({
          kind: "lintKey",
          name: `${name}: ${path}`,
          input: { ...input, path, inputs },
          output: lintKey(path, inputs, b, hashTable(BLOBS), segment),
        })),
        {
          kind: "createLintKeyer",
          name,
          input: { ...input, files: FILES },
          output: FILES.map(({ path, inputs }) => keyer(path, inputs, segment)),
        },
      ];
    }),
  ];
}

const finding = (rule: string | null, message: string): LintFinding => ({
  rule,
  message,
  severity: "error",
  line: 3,
  column: 1,
  lineHash: "",
});

const TEXTS: readonly [string, string][] = [
  ["plain", "const a = 1;"],
  ["reindented", "\t  const   a =\n 1;  "],
  ["U+FEFF, which JavaScript's \\s removes", `${BOM}const a = 1;`],
  ["U+0085, which JavaScript's \\s keeps", `const${NEXT_LINE}a = 1;`],
  ["U+00A0, U+2028 and U+3000", "const a =　1;"],
  ["astral text", `const ${ASTRAL} = "${PRIVATE}";`],
  ["empty", ""],
];

function textVectors(): Vector[] {
  const sets: readonly [string, LintFinding[]][] = [
    ["no finding", []],
    ["one finding", [finding("no-var", "Unexpected var, use let or const instead.")]],
    [
      "unsorted, a null rule, a pipe and a line template",
      [
        finding(
          "react-hooks/exhaustive-deps",
          "The deps of useCallback Hook (at line 136) change on every render.",
        ),
        finding(null, "Parsing error: Unexpected token |"),
        finding("no-var", `a|b ${ASTRAL}`),
        finding("no-var", `a|b ${ASTRAL}`),
      ],
    ],
  ];
  const ranges: readonly [string, string, number, number][] = [
    ...TEXTS.map(([name, text]): [string, string, number, number] => [name, text, 0, text.length]),
    ["a slice in UTF-16 code units", `x${ASTRAL} function f() { return 1; }`, 3, 31],
  ];
  return [
    ...TEXTS.map(([name, text]) => ({
      kind: "lineHash",
      name,
      input: { line: text },
      output: lineHash(text),
    })),
    ...ranges.map(([name, text, from, to]) => ({
      kind: "bodyHash",
      name,
      input: { text, from, to },
      output: bodyHash(text, from, to),
    })),
    ...sets.map(([name, findings]) => ({
      kind: "lintFingerprint",
      name,
      input: { findings: findings.map(({ rule, message }) => ({ rule, message })) },
      output: lintFingerprint(findings),
    })),
  ];
}

/**
 * Row 025-49's walk view over a scheduler context made of fixed tables. The
 * root is a scratch directory with a `.git` directory, so `.git` hashes by
 * its kind; a path no table hashes and no file holds is absent (`-`), and an
 * unhashed listing path gives no view (`null`).
 */
function walkVectors(scratch: string): Vector[] {
  const root = join(scratch, "walk-view");
  mkdirSync(join(root, ".git"), { recursive: true });
  const hashes: Record<string, string | null> = {
    "src/a.ts": fakeHash("src/a.ts"),
    "data/": fakeHash("data/"),
    "src/missing.ts": null,
    ".git": "unread",
  };
  const { ".git": _, ...tables } = hashes;
  const environment = fakeHash("environment");
  const installed = "whole-installed-fingerprint";
  const context = {
    root,
    keys: {
      cache: { hashOf: (path: string) => hashes[path] },
      index: { environment: () => environment },
      installedOf: () => installed,
    },
  } as unknown as Pick<SchedulerContext, "root" | "keys">;
  const view = walkViews(context);
  const ref = { project: "app", path: "test/a.test.ts" };
  const lists = [
    {
      name: "files, a listing, an absent file and .git",
      list: ["src/a.ts", "data/", "src/missing.ts", "src/unhashed.ts", ".git"],
    },
    { name: "an unhashed listing path", list: ["src/a.ts", "lib/"] },
    { name: "empty list", list: [] },
  ];
  const serialized = '["src/a.ts","src/b.ts"]';
  return [
    ...lists.map(({ name, list }) => ({
      kind: "walkView",
      name,
      input: { environment, installed, hashes: tables, gitEntry: "directory", list },
      output: view(ref, list) ?? null,
    })),
    {
      kind: "walkHash",
      name: "text",
      input: { bytes: hex(serialized) },
      output: walkHash(serialized),
    },
    {
      kind: "walkHash",
      name: "bytes",
      input: { bytes: hex(Uint8Array.from([0x78, 0x9c, 0, 0xff])) },
      output: walkHash(Uint8Array.from([0x78, 0x9c, 0, 0xff])),
    },
  ];
}

/** The vectors of this file; `scratch` is an empty directory they may write in. */
export function lintVectors(scratch: string): Vector[] {
  return [...lintKeyVectors(), ...textVectors(), ...walkVectors(scratch)];
}

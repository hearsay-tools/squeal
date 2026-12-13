import { json, type PolicyCase } from "./generate.js";

/*
 * Row 032-11: the keys whose value is a list or map of entries, each entry
 * kept or left out on its own, and what settles across keys once the file is
 * merged (Jest names, containers, check groups' projects, lint tools, `after`).
 */

const unit = { name: "unit", include: ["test/**/*.test.js"] };
const group = { name: "unit", at: "edit", runner: "vitest", tests: ["src/**"] };

/** A case per value of `key`: each a whole list. */
const LISTS: readonly (readonly [string, readonly unknown[]])[] = [
  [
    "nodeTest",
    [
      [unit],
      [
        {
          name: "full",
          cwd: "pkg",
          node: "/usr/bin/node",
          argv: ["--import", "tsx"],
          env: { A: "1" },
          include: ["**/*.test.ts"],
          exclude: ["**/skip/**"],
          slow: true,
          prepare: { command: ["npm", "run", "build"], timeoutSeconds: 60 },
        },
      ],
      "x",
      [5, null, [], unit],
      [{ ...unit, extra: 1 }, { name: "", include: ["a"] }, { include: ["a"] }, { name: "x" }],
      [
        { name: "x", include: [] },
        { name: "y", include: ["[b-a]"] },
        { name: "z", include: "a" },
      ],
      [
        { ...unit, cwd: "../x" },
        { ...unit, name: "b", cwd: "/abs" },
        { ...unit, name: "c", cwd: "a\\..\\.." },
      ],
      [
        { ...unit, cwd: "a/../b" },
        { ...unit, name: "e", env: { A: 1 } },
        { ...unit, name: "f", argv: "x" },
      ],
      [
        { ...unit, slow: "yes" },
        { ...unit, name: "g", node: "" },
        { ...unit, name: "h", exclude: [] },
      ],
      [
        { ...unit, prepare: "npm" },
        { ...unit, name: "p2", prepare: { command: ["x"], other: 1 } },
      ],
      [
        { ...unit, name: "p3", prepare: { command: [] } },
        { ...unit, name: "p4", prepare: { command: [""] } },
        { ...unit, name: "p5", prepare: { command: "npm" } },
        { ...unit, name: "p6", prepare: {} },
        { ...unit, name: "p7", prepare: { command: ["x"], timeoutSeconds: 0 } },
        { ...unit, name: "p8", prepare: { command: ["x"], timeoutSeconds: "5" } },
      ],
      [unit, { ...unit, include: ["other/**"] }, { ...unit, name: "unit2" }],
    ],
  ],
  [
    "pytest",
    [
      [{ name: "py", include: ["tests/**"], python: ".venv", args: ["--ds=s"], batchSize: 3 }],
      [
        {
          name: "abs",
          include: ["t/**"],
          python: "/usr/bin/python3",
          slots: { max: 2, toxParallelEnv: true },
        },
      ],
      [
        { name: "up", include: ["t/**"], cwd: "sub", python: "../venv" },
        { name: "out", include: ["t/**"], cwd: "sub", python: "../../venv" },
        { name: "back", include: ["t/**"], python: "..\\venv" },
      ],
      [
        { name: "b0", include: ["t/**"], batchSize: 0 },
        { name: "s0", include: ["t/**"], slots: { max: 0 } },
        { name: "s1", include: ["t/**"], slots: { other: 1 } },
        { name: "s2", include: ["t/**"], slots: "x" },
        { name: "s3", include: ["t/**"], slots: { toxParallelEnv: 1 } },
      ],
      [
        { name: "a", include: ["t/**"], args: "x" },
        { name: "a", include: ["t/**"] },
      ],
    ],
  ],
  [
    "jest",
    [
      [{ name: "j", config: "jest.config.ts" }],
      [
        {
          name: "pkg",
          config: "package.json",
          project: "web",
          warmMemoryLimitMb: 512,
          include: ["src/**"],
        },
        { name: "sub", config: "sub\\package.json", batchSize: 2, cwd: "sub" },
        { name: "mts", config: "a/jest.config.mts", env: { NODE_ENV: "test" }, slow: true },
      ],
      [
        { name: "yaml", config: "jest.config.yaml" },
        { name: "dot", config: ".ts" },
        { name: "out", config: "../jest.config.js" },
        { name: "none" },
        { name: "w0", config: "j.js", warmMemoryLimitMb: 0 },
        { name: "proj", config: "j.js", project: "" },
      ],
    ],
  ],
  [
    "containers",
    [
      {
        py: {
          image: "python:3.12",
          network: "net",
          workdir: "/app",
          keyMode: "image-id",
          dockerfileInputs: ["docker/Dockerfile"],
          dependencyServices: ["db"],
          env: { A: "1" },
        },
        min: { image: "node:22" },
      },
      [],
      {
        "-x": { image: "a" },
        "a b": { image: "a" },
        "a/b": { image: "a" },
        "a\\b": { image: "a" },
      },
      {
        a: "x",
        b: { image: "a", other: 1 },
        c: {},
        d: { image: "a b" },
        e: { image: "a", network: "-n" },
      },
      {
        f: { image: "a", workdir: "app" },
        g: { image: "a", keyMode: "x" },
        h: { image: "a", env: { A: 1 } },
      },
      {
        i: { image: "a", dockerfileInputs: ["../x"] },
        j: { image: "a", dockerfileInputs: ["\\x"] },
        k: { image: "a", dockerfileInputs: ["/abs", ""] },
        l: { image: "a", dependencyServices: ["a b"] },
        m: { image: "\u0007a" },
      },
      JSON.parse('{"__proto__": {"image": "a"}, "ok": {"image": "b"}}'),
    ],
  ],
  [
    "runtimeFiles",
    [
      [
        {
          project: "p",
          tests: ["./test/a.test.ts", "test\\b.test.ts", "././c.ts"],
          paths: ["./data/x.json", "data/x.json", "data/a.json", "data//b.json", "Data/z.json"],
          createdByRun: false,
        },
        { project: "", tests: ["t"], paths: ["out/x"], createdByRun: true },
      ],
      "x",
      [5, { project: "p", tests: ["t"], paths: ["p"], a: 1, b: 2 }, { tests: ["t"], paths: ["p"] }],
      [
        { project: "p", tests: ["t"], paths: ["p"], createdByRun: "yes" },
        { project: "p", tests: [], paths: ["p"] },
        { project: "p", tests: ["t"], paths: [""] },
        { project: "p", tests: ["!x"], paths: ["p"] },
        { project: "p", tests: ["[b-a]"], paths: ["p"] },
      ],
      [
        { project: "p", tests: ["t"], paths: ["../x"] },
        { project: "p", tests: ["t"], paths: ["data/*.json"] },
        { project: "p", tests: ["t"], paths: ["C:/x"] },
        { project: "p", tests: ["t"], paths: ["a/node_modules/x"] },
        { project: "p", tests: ["t"], paths: ["a/"] },
        { project: "p", tests: ["t"], paths: [".", "x"] },
        { project: "p", tests: ["t"], paths: ["/abs"] },
      ],
    ],
  ],
  [
    "requires.commands",
    [
      ["git", "python3"],
      ["git", "-x", "a b", "a/b", "a\\b", "", "\u0001x"],
      "git",
      {
        "*": ["git", { command: "chrome", version: "--version" }, { command: "node" }],
        "[b-a]": ["x"],
        "test/**": "git",
        "e2e/**": [
          { command: "x", extra: 1 },
          { command: "x", version: "" },
          5,
          { version: "-v" },
          "a b",
        ],
      },
      JSON.parse('{"__proto__": ["git"], "ok/**": ["git"]}'),
    ],
  ],
  ["remote.needsRepository", [["test/git/**", "[b-a]", "ok/**"], "x", [1]]],
  ["remote.alwaysLocal", [["test/host/**", "{a"], []]],
];

/** `{ a: { b: value } }` for the path `a.b`. */
function at(path: string, value: unknown): unknown {
  return path
    .split(".")
    .reverse()
    .reduce((inner, key) => ({ [key]: inner }), value);
}

/** Check groups and their settlement, each a whole file. */
const CHECKS: readonly (readonly [string, unknown])[] = [
  [
    "checks: a test group and a lint group",
    { checks: [group, { name: "lint", lint: true, at: "stop" }] },
  ],
  [
    "checks: every key of a test group",
    {
      checks: [
        {
          ...group,
          description: "Unit tests",
          after: ["tests"],
          quietMs: 100,
          limits: {
            maxParallel: 2,
            maxWorkers: 1,
            priority: "low",
            deferUnderLoad: { maxLoadPerCpu: 1.5, maxDeferMs: 0 },
          },
        },
      ],
    },
  ],
  ["checks: not a list", { checks: "x" }],
  [
    "checks: entries left out on their own",
    {
      checks: [
        5,
        { name: "a", at: "edit", runner: "vitest", lint: true },
        { name: "b", at: "edit" },
        { name: "c", at: "edit", lint: true, project: "p" },
        { name: "d", at: "edit", lint: true, after: ["tests"] },
        { at: "edit", runner: "vitest" },
        { name: "e", runner: "vitest" },
        { name: "a b", at: "edit", runner: "vitest" },
        { name: "f", at: "soon", runner: "vitest" },
        { name: "g", at: "edit", runner: "vitest", description: "x".repeat(201) },
        { name: "h", at: "edit", runner: "vitest", description: "two\nlines" },
        { name: "i", at: "edit", runner: "vitest", description: " \u3000 " },
        { name: "j", at: "edit", runner: "vitest", after: "x" },
        { name: "k", at: "edit", runner: "vitest", quietMs: -1 },
        { name: "l", at: "edit", runner: "vitest", limits: { other: 1 } },
        {
          name: "m",
          at: "edit",
          runner: "vitest",
          limits: { deferUnderLoad: { maxLoadPerCpu: 0 } },
        },
        { name: "n", at: "edit", runner: "jest" },
        { name: "o", at: "edit", runner: "vitest", project: "" },
        { name: "p", at: "edit", runner: "vitest", tests: [] },
        { name: "q", at: "edit", runner: "vitest", tests: ["[b-a]"] },
        { name: "r", at: "edit", lint: ["eslint", "tslint"] },
        { name: "s", at: "edit", lint: [] },
        { name: "tests", at: "edit", runner: "vitest" },
        { name: "t", at: "edit", runner: "vitest", foo: 1 },
        { name: "t", at: "edit", runner: "vitest" },
        { name: "t", at: "stop", runner: "vitest" },
        { name: "u", at: "edit", runner: "vitest", limits: 5 },
        { name: "v-1_x", at: "manual", lint: ["oxlint"], description: "ok" },
      ],
    },
  ],
  [
    // Row 005-174 (019 D6): only the exact runner "jest" points to the top-level `jest` list.
    "checks: a rejected jest runner beside valid siblings and other runners",
    {
      jest: [{ name: "j", config: "jest.config.js" }],
      checks: [
        group,
        { name: "jest-unit", at: "edit", runner: "jest", tests: ["jest/**"] },
        { name: "x-1", at: "edit", runner: "Jest" },
        { name: "x-2", at: "edit", runner: "jest " },
        { name: "x-3", at: "edit", runner: "mocha" },
        { name: "x-4", at: "edit", runner: ["jest"] },
        { name: "x-5", at: "soon", runner: "jest" },
        { name: "x 6", at: "edit", runner: "jest" },
        { name: "x-7", at: "edit", runner: "jest", lint: true },
        { name: "x-8", at: "edit", runner: "jest", other: 1 },
        { name: "lint", at: "stop", lint: true, after: ["jest-unit"] },
      ],
    },
  ],
  [
    "checks: projects and lint tools settle against the other keys",
    {
      nodeTest: [unit],
      pytest: [{ name: "py", include: ["t/**"] }],
      lint: { tools: ["eslint"] },
      checks: [
        { name: "a", at: "edit", runner: "nodeTest", project: "unit" },
        { name: "b", at: "edit", runner: "nodeTest", project: "py" },
        { name: "c", at: "edit", runner: "pytest", project: "py" },
        { name: "d", at: "edit", runner: "vitest", project: "anything" },
        { name: "e", at: "edit", lint: ["oxlint"] },
        { name: "f", at: "edit", lint: ["eslint"] },
      ],
    },
  ],
  [
    "checks: after settles to a fixed point",
    {
      slow: { trigger: "idle" },
      stop: { requireSlowSuite: true },
      checks: [
        { name: "a", at: "edit", runner: "vitest", after: ["b"] },
        { name: "b", at: "edit", runner: "vitest", after: ["a"] },
        { name: "c", at: "edit", runner: "vitest", after: ["a"] },
        { name: "d", at: "edit", runner: "vitest", after: ["nothing"] },
        { name: "e", at: "edit", runner: "vitest", after: ["late"] },
        { name: "late", at: "commit", runner: "vitest", after: ["tests", "slow"] },
        { name: "f", at: "edit", runner: "vitest", after: ["slow"] },
        { name: "g", at: "edit", runner: "vitest", after: ["lint"] },
        { name: "lint", at: "edit", lint: true },
        { name: "h", at: "pause", runner: "vitest", after: ["h"] },
        { name: "i", at: "stop", runner: "vitest", after: ["j", "k"] },
        { name: "j", at: "stop", runner: "vitest", after: ["k"] },
        { name: "k", at: "stop", runner: "vitest", after: ["i"] },
      ],
    },
  ],
  [
    "checks: slow at pause without requireSlowSuite",
    { slow: { trigger: "idle" }, checks: [{ ...group, after: ["slow"] }] },
  ],
  [
    "settle: Jest names and undeclared containers",
    {
      nodeTest: [unit, { name: "boxed", include: ["b/**"], container: "box" }],
      pytest: [{ name: "py", include: ["t/**"], container: "nowhere" }],
      jest: [
        { name: "unit", config: "jest.config.js" },
        { name: "py", config: "j.js" },
        { name: "web", config: "j.js", container: "__proto__" },
      ],
      containers: { box: { image: "node:22" } },
      checks: [{ name: "a", at: "edit", runner: "pytest", project: "py" }],
    },
  ],
];

export function listCases(): PolicyCase[] {
  return [
    ...LISTS.flatMap(([path, values]) =>
      values.map((value, index) => ({
        kind: "load" as const,
        name: `${path} #${index + 1}`,
        file: json(at(path, value)),
      })),
    ),
    ...CHECKS.map(([name, value]) => ({ kind: "load" as const, name, file: json(value) })),
  ];
}

import { join, relative, resolve } from "node:path";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import { recognizeTestCommand } from "../../../src/harness/shared/test-command.js";
import { resolveTestFiles } from "../../../src/harness/shared/test-command-files.js";
import { testCommandReason } from "../../../src/harness/shared/test-command-reason.js";
import type { CommandContext } from "../../../src/runners/descriptions.js";
import { check, fileCheck, state } from "../../status/helpers.js";

const ROOT = "/repo";
const files = [
  ["", "src/math.test.ts"],
  ["", "src/more/MATH.test.ts"],
  ["", "src/Ünicode.test.ts"],
  ["unit", "a.js"],
  ["unit", "b.js"],
  ["svc", "svc/test_a.py"],
  ["svc", "svc/test_b.py"],
  ["web", "web/a.ts"],
  ["web", "web/src/a.ts"],
  ["web", "web/src/b.ts"],
  ["web", "web/src/b+.ts"],
  ["web", "web/src/[ac].ts"],
  ["web", "web/src/b(.ts"],
] as const;
const listing: TestFileRef[] = files.map(([project, path]) => ({ project, path }));
const configured = new Set(["unit", "svc", "web"]);
const contexts: Record<string, CommandContext> = {
  root: {
    scripts: {
      test: "npx vitest run",
      fast: "vitest run math",
      bad: "vitest run",
      prebad: "echo",
      both: "vitest run && test",
    },
    nodeTest: [{ name: "unit", argv: ["--import", "tsx"], env: {}, include: ["*.js"] }],
  },
  svc: {
    atRoot: false,
    scripts: {},
    nodeTest: [],
    pytest: [
      {
        project: { name: "svc", args: ["-p", "plug"], env: {}, include: ["*.py"] },
        dir: "/repo/svc",
        env: "/repo/svc/.venv",
      },
    ],
  },
  web: {
    atRoot: false,
    scripts: {},
    nodeTest: [],
    jest: [
      {
        project: {
          name: "web",
          config: "web/jest.config.ts",
          include: [],
          exclude: [],
          args: [],
          env: {},
        },
        dir: "/repo/web",
        scripts: { test: "jest --ci" },
      },
    ],
  },
};

// External matching facts only. Never preselect files for the native side.
function pattern(pattern: string, path: string) {
  try {
    return new RegExp(pattern, "i").test(path);
  } catch {
    return null;
  }
}
function grammar(here: string, text: string, omitted: number | null = 0) {
  const command = recognizeTestCommand(text, contexts[here] as CommandContext);
  const selected = command && resolveTestFiles(command, listing, ROOT, configured, omitted);
  const lower =
    command?.runner === "vitest"
      ? command.filters.flatMap((filter) => {
          const rel = relative(ROOT, resolve(ROOT, filter));
          const second = filter.endsWith("/") ? join(rel, "/") : rel;
          return [filter, second].map((s) => [s, s.toLocaleLowerCase()]);
        })
      : undefined;
  const regex =
    command?.runner === "jest"
      ? command.paths?.flatMap((p) =>
          listing
            .filter((f) => f.project === "web")
            .map((f) => {
              const path = join(ROOT, f.path);
              return [p, path, pattern(p, path)];
            }),
        )
      : undefined;
  return {
    here,
    text,
    omitted,
    regex,
    lower,
    command,
    selected: selected?.map((f) => listing.indexOf(f)) ?? null,
  };
}

function reason() {
  const files = Array.from({ length: 11 }, (_, i) => ({
    project: "",
    path: i === 0 ? "top.ts" : `dir/${i}.ts`,
  }));
  const states = files.map(({ path }, i) =>
    state("here", i === 0 ? fileCheck(path) : check(path, `math > π\ud800 ${i}`), {
      outcome: i === 0 || i === 3 ? "fail" : i === 1 ? "skip" : "pass",
      origin:
        i < 3
          ? { kind: "inherited", worktreeId: "other", commit: "123456789abc" }
          : { kind: "inherited", worktreeId: "gone", commit: null },
      ...(i === 3
        ? { summary: "expected \udfff", location: { path: "a.ts", line: 42, column: 5 } }
        : {}),
    }),
  );
  const reason = testCommandReason({
    revision: 17,
    files,
    states,
    rootOf: (id) => (id === "other" ? "/other" : null),
  });
  return { files, states, reason };
}

export function vectors() {
  return [
    {
      listing,
      lower: listing.filter((f) => !f.project).map((f) => [f.path, f.path.toLocaleLowerCase()]),
    },
    ...[
      "vitest run",
      "\tnpx vitest run 'M'\"ath\"",
      "vitest run ./src/more/",
      "vitest run /repo/src/more",
      "vitest run .",
      "vitest run ./",
      "vitest run math src/../src/Ünicode.test.ts",
      "vitest run math missing",
      "vitest run --silent true src",
      "vitest run --silent=passed-only --reporter=dot",
      "vitest run --reporter verbose --silent",
      "vitest run --silent math",
      "vitest run --silent=maybe",
      "vitest run --reporter",
      "vitest run --reporter=",
      "vitest run --reporter --silent",
      "vitest run -t adds",
      "vitest run x.ts:4-8",
      "vitest run x:1",
      "vitest run ''",
      'vitest run "$x"',
      "vitest run '$x'",
      "vitest run 'x",
      "vitest run && true",
      "CI=1 vitest run",
      "",
      "npx --yes vitest run",
      "pnpm vitest run",
      "npm test",
      "npm run fast",
      "npm run bad",
      "npm run both",
      "npm test -- math",
      ...Array.from("|&;()<>$`\\#*?[]{}~!\n\r", (char) => `vitest run m${char}ath`),
      "node --import tsx --test '*.js'",
      "node --import tsx --test b.js ./b.js a.js",
      "node --import tsx --test a.js missing.js",
      "node --import tsx --test ../a.js",
      "node --import tsx --test 'a*.js'",
      "node --import tsx --test --test-only a.js",
      "node --test a.js",
      "pytest",
      "jest",
    ].map((c) => grammar("root", c)),
    grammar("root", "vitest run math", null),
    grammar("root", "vitest run math", 1),
    grammar("root", "node --import tsx --test '*.js'", null),
    ...[
      "vitest run",
      "pytest",
      "pytest -p plug",
      "pytest -p plug .",
      "pytest -p plug test_b.py test_a.py::one",
      "python -m pytest -p plug -qsv -rfE --tb=no test_b.py",
      "uv run pytest -p plug test_b.py",
      ".venv/bin/pytest -p plug test_a.py",
      "./.venv/bin/python -m pytest -p plug 'test_a.py::x[1]'",
      "pytest -p plug ::one",
      "pytest -p plug -k one",
      "pytest -p plug --tb=bogus",
      "pytest -p plug ../a.js",
    ].map((c) => grammar("svc", c, 2)),
    ...[
      "jest",
      "npm test",
      "pnpm test",
      "npx jest src/b.ts",
      "jest a.ts",
      "jest ./src/a.ts",
      "jest src/a.ts a.ts",
      "jest src/b+.ts",
      "jest src/b+.ts src/b.ts",
      "jest 'src/[ac].ts'",
      "jest 'src/b(.ts'",
      "pnpm exec jest --verbose --silent --ci --no-color --colors --runInBand src/a.ts",
      "./node_modules/.bin/jest src/b.ts",
      "jest --coverage",
      "nx test web",
    ].map((c) => grammar("web", c)),
    reason(),
  ];
}

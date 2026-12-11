import { readdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { type CiExport, ciExport } from "../../src/core/ci/export.js";
import { type Part, readPart } from "../../src/core/ci/parts.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { compileTestPatterns } from "../../src/core/keys/test-patterns.js";
import {
  absolutePathIn,
  decodeBundle,
  type ExportedTestPatterns,
  encodeBundle,
  type ResultsBundle,
} from "../../src/core/store/transfer-bundle.js";
import type { RelativePath } from "../../src/core/types/common.js";
import { DEFAULT_POLICY, type NodeTestProject } from "../../src/core/types/policy.js";
import { createNodeTestAdapter } from "../../src/runners/node-test/adapter.js";
import { openRepoStore } from "../scheduler/repo.js";
import { headerOf, partsExport, SQUEAL } from "./export-harness.js";
import { cloneOf, committed, recordVitest, scratch } from "./fixture.js";
import { recordNodeTest } from "./node-test-parts.js";

/*
 * Spec 018 D36 (row 018-89): `ci record` keeps each Vitest project's
 * test-file patterns and the root's `projects` globs in the part, and `ci
 * export` writes them onto each project's environment and the bundle's
 * `projectDiscovery`; node:test's come from the checkout's `nodeTest`
 * entry. Both survive `encodeBundle`/`decodeBundle`, and a part without
 * them still exports, with none.
 */

const TEST = (name: string) =>
  `import { expect, it } from "vitest";\nit("${name}", () => expect(1).toBe(1));\n`;

/** Root `projects`: a package directory glob and an inline project with typecheck on. */
function vitestFixture(dir: string): string {
  const inline = `{ test: { name: "inline", include: ["inline/**/*.test.ts"], typecheck: { enabled: true, include: ["inline/**/*.test-d.ts"] } } }`;
  return committed(dir, {
    "package.json": JSON.stringify({ name: "ci-patterns", private: true, type: "module" }),
    "vitest.config.ts": `import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { projects: ["packages/*", ${inline}] } });\n`,
    "packages/a/vitest.config.ts": `import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { name: "a", include: ["test/**/*.test.ts"], includeSource: ["src/**/*.ts"], exclude: ["**/node_modules/**", "test/skip"] } });\n`,
    "packages/a/src/upper.ts":
      "export const upper = (text: string): string => text.toUpperCase();\n",
    "packages/a/test/a.test.ts": TEST("a"),
    "packages/a/test/skip/s.test.ts": TEST("skipped"),
    "inline/i.test.ts": TEST("i"),
  });
}

async function vitestParts(origin: string): Promise<{ out: string; parts: Part[] }> {
  const out = join(dirname(origin), "parts");
  const recorded = await recordVitest(cloneOf(origin, "ci"), out);
  expect(recorded.code, recorded.said).toBe(0);
  const parts = readdirSync(out).map((name) => {
    const part = readPart(join(out, name));
    if (typeof part === "string") throw new Error(part);
    return part;
  });
  return { out, parts };
}

const bundleOf = (job: CiExport): ResultsBundle => {
  if (!("bundle" in job)) throw new Error(job.refused.text);
  return job.bundle;
};

const patternsOf = (bundle: ResultsBundle) =>
  Object.fromEntries(bundle.environments.map((e) => [e.project, e.testPatterns]));

/** Vitest's default exclude as the part writes it (`vitestExcludes`). */
const DEFAULT_EXCLUDE = ["**/node_modules/**", "**/.git/**"];

describe("Vitest test-file patterns in parts and exports (spec 018 D36)", () => {
  it("records each project's patterns and the root's projects globs, and exports them", {
    timeout: 300_000,
  }, async () => {
    const origin = vitestFixture(scratch("ci-patterns"));
    const { out, parts } = await vitestParts(origin);
    expect(parts).toHaveLength(1);
    const projects = Object.fromEntries(
      (parts[0] as Part).projects.map((p) => [p.descriptor.project, p]),
    );
    const a = {
      cwd: "packages/a",
      // `includeSource` folded in after `include`.
      include: ["test/**/*.test.ts", "src/**/*.ts"],
      exclude: ["**/node_modules/**", "test/skip", "test/skip/**"],
      dot: true,
    };
    const inline = {
      // `typecheck.include` folded in: `typecheck.enabled` is on, with Vitest's own exclude.
      include: ["inline/**/*.test.ts", "inline/**/*.test-d.ts"],
      exclude: DEFAULT_EXCLUDE,
      dot: true,
    };
    expect(projects.a?.testPatterns).toEqual(a);
    expect(projects.inline?.testPatterns).toEqual(inline);
    for (const project of Object.values(projects)) {
      expect(project.projectDiscovery).toEqual(["packages/*"]);
    }

    const job = await partsExport(origin, out);
    const bundle = bundleOf(job);
    expect(bundle.testFiles.map((f) => f.path).sort()).toEqual([
      "inline/i.test.ts",
      "packages/a/test/a.test.ts",
    ]);
    expect(patternsOf(bundle)).toEqual({ a, inline });
    expect(bundle.projectDiscovery).toEqual({ vitest: ["packages/*"] });

    // The patterns name the files Vitest ran, and not the one its exclude dropped.
    const match = compileTestPatterns(a);
    if (typeof match !== "function") throw new Error(match.unsupported);
    expect(match("packages/a/test/a.test.ts" as RelativePath)).toBe(true);
    expect(match("packages/a/test/skip/s.test.ts" as RelativePath)).toBe(false);
    expect(match("packages/a/test/new.test.ts" as RelativePath)).toBe(true);

    // They survive the file's encoding.
    const decoded = decodeBundle(encodeBundle(bundle));
    if (typeof decoded === "string") throw new Error(decoded);
    expect(patternsOf(decoded)).toEqual(patternsOf(bundle));
    expect(decoded.projectDiscovery).toEqual(bundle.projectDiscovery);

    // A part of an older release, without the fields, still exports: the same files, no patterns.
    for (const name of readdirSync(out)) {
      const file = join(out, name);
      const part = JSON.parse(readFileSync(file, "utf8")) as Part;
      const projects = part.projects.map(
        ({ testPatterns: _t, projectDiscovery: _d, ...project }) => project,
      );
      writeFileSync(file, JSON.stringify({ ...part, projects }));
    }
    renameSync(job.root, `${job.root}-first`); // `partsExport` clones into `export`.
    const olderJob = await partsExport(origin, out);
    const older = bundleOf(olderJob);
    expect(older.testFiles.map((f) => f.key)).toEqual(bundle.testFiles.map((f) => f.key));
    expect(older.environments.map((e) => e.testPatterns)).toEqual([undefined, undefined]);
    expect(older.projectDiscovery).toBeUndefined();
    expect("projectDiscovery" in older).toBe(false);

    // Review 0.1.786 B2: parts holding globs with an absolute operand export without them.
    const secret = join(dirname(origin), "private-secret");
    for (const name of readdirSync(out)) {
      const file = join(out, name);
      const part = JSON.parse(readFileSync(file, "utf8")) as Part;
      const projects = part.projects.map((project) => ({
        ...project,
        testPatterns: {
          include: [`{${secret}/*.test.ts,**/*.test.ts}`, "inline/**/*.test.ts"],
          exclude: [`!${secret}/x`],
          dot: true,
        },
        projectDiscovery: ["packages/*", `{apps/*,${secret}}`],
      }));
      writeFileSync(file, JSON.stringify({ ...part, projects }));
    }
    renameSync(olderJob.root, `${olderJob.root}-older`);
    const unsafe = await partsExport(origin, out);
    const cleaned = bundleOf(unsafe);
    expect(cleaned.testFiles.map((f) => f.key)).toEqual(bundle.testFiles.map((f) => f.key));
    expect(cleaned.environments.map((e) => e.testPatterns)).toEqual([
      { include: ["inline/**/*.test.ts"], exclude: [], dot: true, unsupported: true },
      { include: ["inline/**/*.test.ts"], exclude: [], dot: true, unsupported: true },
    ]);
    expect("projectDiscovery" in cleaned).toBe(false);
    expect(absolutePathIn(cleaned)).toBeNull();
    expect(encodeBundle(cleaned).length).toBeGreaterThan(0);
    expect(JSON.stringify(cleaned)).not.toContain(secret);

    // The bundle check refuses such a glob, operand by operand, should a builder let one through.
    const leaked = (testPatterns: ExportedTestPatterns, projectDiscovery?: string[]) =>
      absolutePathIn({
        ...cleaned,
        environments: cleaned.environments.map((e) => ({ ...e, testPatterns })),
        ...(projectDiscovery === undefined
          ? {}
          : { projectDiscovery: { vitest: projectDiscovery } }),
      });
    const brace = `{${secret}/*.test.ts,**/*.test.ts}`;
    expect(leaked({ include: [brace] })).toBe(brace);
    expect(leaked({ include: ["**/*.ts"], exclude: [`!${secret}`] })).toBe(`!${secret}`);
    expect(leaked({ include: ["**/*.ts"] }, [`!${secret}`])).toBe(`!${secret}`);
    expect(leaked({ include: ["**/*.ts"] }, ["packages/*"])).toBeNull();
  });
});

const UNIT: NodeTestProject = {
  name: "unit",
  cwd: "./pkg/",
  argv: [],
  env: {},
  include: ["test/*.test.mjs"],
  exclude: ["test/slow.test.mjs"],
};

describe("node:test test-file patterns in exports (spec 018 D36)", () => {
  it("writes the entry's cwd, include and exclude, which name the files its adapter lists", {
    timeout: 120_000,
  }, async () => {
    const test = 'import { test } from "node:test";\ntest("ok", () => {});\n';
    const origin = committed(scratch("ci-patterns-node-test"), {
      "package.json": JSON.stringify({ name: "ci-patterns-nt", private: true, type: "module" }),
      "squeal.config.json": JSON.stringify({ nodeTest: [UNIT] }),
      "pkg/test/a.test.mjs": test,
      "pkg/test/.b.test.mjs": test,
      "pkg/test/slow.test.mjs": test,
    });
    const out = join(dirname(origin), "parts");
    await recordNodeTest(cloneOf(origin, "ci"), UNIT, out);
    const root = cloneOf(origin, "export");
    const parts = readdirSync(out).map((file) => {
      const part = readPart(join(out, file));
      if (typeof part === "string") throw new Error(part);
      return { file, part };
    });
    const bundle = bundleOf(
      await ciExport({
        root,
        worktreeId: worktreeIdFor(root),
        store: openRepoStore(join(scratch("ci-patterns-store"), "common")),
        runners: async () => [await createNodeTestAdapter(UNIT, { root })],
        policy: { ...DEFAULT_POLICY, observe: { runtimeInputs: true }, nodeTest: [UNIT] },
        squealVersion: SQUEAL,
        env: process.env,
        parts,
        header: await headerOf(root),
        now: Date.now,
      }),
    );
    const listed = bundle.testFiles.map((f) => f.path).sort();
    expect(listed).toEqual(["pkg/test/.b.test.mjs", "pkg/test/a.test.mjs"]);
    const patterns = {
      cwd: "pkg",
      include: ["test/*.test.mjs"],
      exclude: [
        "test/slow.test.mjs",
        "**/node_modules",
        "**/node_modules/**",
        "**/.git",
        "**/.git/**",
      ],
      dot: true,
    };
    expect(patternsOf(bundle)).toEqual({ unit: patterns });
    expect(bundle.projectDiscovery).toBeUndefined();

    const match = compileTestPatterns(patterns);
    if (typeof match !== "function") throw new Error(match.unsupported);
    for (const path of listed) expect(match(path as RelativePath), path).toBe(true);
    expect(match("pkg/test/slow.test.mjs" as RelativePath)).toBe(false);
    expect(match("pkg/test/node_modules/x.test.mjs" as RelativePath)).toBe(false);
    expect(match("test/a.test.mjs" as RelativePath)).toBe(false);

    const decoded = decodeBundle(encodeBundle(bundle));
    if (typeof decoded === "string") throw new Error(decoded);
    expect(patternsOf(decoded)).toEqual({ unit: patterns });
  });
});

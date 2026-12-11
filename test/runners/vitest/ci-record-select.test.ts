import { execFileSync } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { ciCommand } from "../../../src/cli/ci.js";
import { type NamedPart, partsRefusal } from "../../../src/core/ci/export-check.js";
import { readPart } from "../../../src/core/ci/parts.js";
import { SELECT_FORMAT, type SelectPlan } from "../../../src/core/ci/select-types.js";
import { SLOW } from "./helpers.js";

/*
 * Spec 018 D39 (row 018-92), Testing D39: `squeal ci record --select
 * <manifest> --shard i/n` around a real Vitest run. Squeal's filter leaves
 * out the manifest's proven-kept specs by `(project, path)` (so `a.test.ts`
 * never takes `xa.test.ts` with it, as Vitest's substring filters would),
 * never drops a spec the manifest does not know or a project it lacks,
 * passes an empty shard, and writes its own `i/n` in the part header. The
 * command runs as in CI (`CI=true`), where Vitest writes no snapshot.
 */

const REPOSITORY = resolve(import.meta.dirname, "../../..");

/**
 * Spec 018 Open question 1: the hook on Vitest 4.1 as well as the
 * repository's 5.0. `SQUEAL_TEST_VITEST41` names a directory whose
 * `node_modules/vitest` is a real 4.1 install (the repository's 4.1
 * fixture is a stub); without it, those cases are left out.
 */
const VERSIONS: readonly (readonly [string, string])[] = [
  ["the repository's Vitest", REPOSITORY],
  ...(process.env.SQUEAL_TEST_VITEST41
    ? [["SQUEAL_TEST_VITEST41's Vitest", process.env.SQUEAL_TEST_VITEST41] as const]
    : []),
];

/** The install the cases of the running `describe` use: a directory holding `node_modules/vitest`. */
let install = REPOSITORY;
const vitestDir = () => join(install, "node_modules/vitest");
const SCRATCH = resolve(import.meta.dirname, "../../fixtures/vitest/.tmp");

const ALPHA = ["test/a.test.ts", "test/b.test.ts", "test/c.test.ts", "test/xa.test.ts"];
const BETA = ["beta/d.test.ts"];

const CONFIG = `import { defineConfig } from "vitest/config";
export default defineConfig({
  test: {
    projects: [
      { test: { name: "alpha", include: ["test/**/*.test.ts"] } },
      { test: { name: "beta", include: ["beta/**/*.test.ts"] } },
    ],
  },
});
`;

const temps: string[] = [];
afterEach(() => {
  for (const dir of temps.splice(0)) rmSync(dir, { recursive: true, force: true });
});

/** Two Vitest projects, `alpha` and `beta`, one passing test per file, committed. */
function project(): string {
  mkdirSync(SCRATCH, { recursive: true });
  const root = mkdtempSync(join(SCRATCH, "select-"));
  temps.push(root);
  const write = (path: string, text: string) => {
    mkdirSync(join(root, path, ".."), { recursive: true });
    writeFileSync(join(root, path), text);
  };
  write("package.json", `{"name":"select","private":true,"type":"module"}\n`);
  write(".gitignore", "node_modules\n");
  if (install !== REPOSITORY) {
    mkdirSync(join(root, "node_modules"));
    symlinkSync(vitestDir(), join(root, "node_modules/vitest"));
  }
  write("vitest.config.ts", CONFIG);
  for (const file of [...ALPHA, ...BETA]) {
    write(file, `import { it } from "vitest";\nit("runs", () => {});\n`);
  }
  execFileSync("git", ["init", "-q"], { cwd: root });
  execFileSync("git", ["add", "."], { cwd: root });
  execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "f"], {
    cwd: root,
  });
  return root;
}

type Shards = readonly (readonly string[])[];

/** A plan over `alpha` alone (`beta` is a project it lacks), its shards' alpha files as given. */
function plan(alpha: { full: boolean; kept: readonly string[] }, shards: Shards): SelectPlan {
  const placed = shards.flat();
  return {
    format: SELECT_FORMAT,
    to: { commit: null },
    exports: [],
    full: alpha.full,
    reasons: [],
    projects: [
      {
        project: "alpha",
        runner: "vitest",
        full: alpha.full,
        reasons: [],
        selected: placed.map((path) => ({ path, reason: "closure" as const, estimatedMs: 10 })),
        kept: [...alpha.kept],
        keptCount: alpha.kept.length,
        unknownDurations: 0,
      },
    ],
    shards: shards.map((files, i) => ({
      index: i + 1,
      count: shards.length,
      estimatedMs: 10 * files.length,
      files: files.map((path) => ({ project: "alpha", path })),
    })),
  };
}

interface Recorded {
  readonly exit: number;
  readonly text: string;
  readonly parts: NamedPart[];
  /** `project:path` of every file the parts hold, sorted. */
  readonly ran: string[];
}

async function record(
  root: string,
  manifest: SelectPlan | string | null,
  flags: readonly string[],
  vitestArgs: readonly string[] = [],
): Promise<Recorded> {
  const out = mkdtempSync(join(root, "parts-"));
  const select: string[] = [];
  if (manifest !== null) {
    const file = join(out, "..", `manifest-${readdirSync(root).length}.json`);
    writeFileSync(file, typeof manifest === "string" ? manifest : JSON.stringify(manifest));
    select.push("--select", file);
  }
  let text = "";
  const add = (chunk: string) => {
    text += chunk;
  };
  const command = [process.execPath, join(root, "node_modules/vitest/vitest.mjs"), "run"];
  if (install === REPOSITORY) command[1] = join(vitestDir(), "vitest.mjs");
  command.push(...vitestArgs);
  const exit = await ciCommand(["record", "--out", out, ...select, ...flags, "--", ...command], {
    stdout: add,
    stderr: add,
    cwd: root,
    env: { ...process.env, CI: "true" },
  });
  const parts = readdirSync(out).map((name) => {
    const part = readPart(join(out, name));
    if (typeof part === "string") throw new Error(part);
    return { file: name, part };
  });
  const ran = parts
    .flatMap(({ part }) => part.testFiles.map((f) => `${f.project}:${f.path}`))
    .sort();
  return { exit, text, parts, ran };
}

const named = (files: readonly string[], project = "alpha") => files.map((f) => `${project}:${f}`);
const ALL = [...named(ALPHA), ...named(BETA, "beta")].sort();

/** Runs shards 1 to n of `manifest`; checks each ran exit 0 and no file ran twice. */
async function shards(root: string, manifest: SelectPlan | string, count: number) {
  const runs: Recorded[] = [];
  for (let i = 1; i <= count; i++)
    runs.push(await record(root, manifest, ["--shard", `${i}/${count}`]));
  for (const run of runs) expect(run.exit, run.text).toBe(0);
  const all = runs.flatMap((r) => r.ran);
  expect(new Set(all).size).toBe(all.length);
  return runs;
}

describe.each(VERSIONS)("squeal ci record --select on %s (spec 018 D39)", (_name, dir) => {
  beforeAll(() => {
    install = dir;
    // A variable naming no install would read as a run Squeal did not record.
    if (!existsSync(join(vitestDir(), "package.json"))) {
      throw new Error(`${vitestDir()} holds no Vitest install`);
    }
  });

  it(
    "leaves out kept specs only, keeps unknown specs and new projects, one shard each",
    SLOW,
    async () => {
      const root = project();
      const manifest = plan({ full: false, kept: ["test/a.test.ts"] }, [
        ["test/xa.test.ts"],
        ["test/b.test.ts"],
      ]);
      const [one, two] = (await shards(root, manifest, 2)) as [Recorded, Recorded];

      expect(one.ran).toContain("alpha:test/xa.test.ts");
      expect(two.ran).toContain("alpha:test/b.test.ts");
      // `c.test.ts` (unknown to the plan) and `beta` (a project it lacks) run in one shard each.
      expect([...one.ran, ...two.ran].sort()).toEqual(
        ALL.filter((f) => f !== "alpha:test/a.test.ts"),
      );
      const version = JSON.parse(readFileSync(join(vitestDir(), "package.json"), "utf8")).version;
      for (const [i, run] of [one, two].entries()) {
        expect(run.parts).toHaveLength(1);
        expect(run.parts[0]?.part.header.runnerVersion).toBe(version);
        expect(run.parts[0]?.part.header.shard).toEqual({ index: i + 1, count: 2, kept: 1 });
      }
      // A plain export refuses the filtered set; one naming the manifest takes it.
      const parts = [...one.parts, ...two.parts];
      const head = parts[0]?.part.header.commit ?? null;
      expect(partsRefusal(parts, head)?.text).toContain("left out kept test files");
      expect(partsRefusal(parts, head, { selected: true })).toBeNull();
    },
  );

  it("passes a shard its filter empties, and records its i/n", SLOW, async () => {
    const root = project();
    const kept = ["test/a.test.ts", "test/b.test.ts", "test/c.test.ts"];
    const manifest = plan({ full: false, kept }, [["test/xa.test.ts"], []]);
    const alpha = ["--project", "alpha"];
    const one = await record(root, manifest, ["--shard", "1/2"], alpha);
    const two = await record(root, manifest, ["--shard", "2/2"], alpha);
    expect(one.exit, one.text).toBe(0);
    expect(one.ran).toEqual(["alpha:test/xa.test.ts"]);
    expect(two.exit, two.text).toBe(0);
    expect(two.ran).toEqual([]);
    expect(two.parts[0]?.part.header).toMatchObject({
      end: "completed",
      shard: { index: 2, count: 2, kept: 3 },
    });
  });

  it("an empty run of every kept spec exits 0", SLOW, async () => {
    const root = project();
    const manifest = plan({ full: false, kept: ALPHA }, []);
    const run = await record(root, manifest, ["--project", "alpha"], ["--project", "alpha"]);
    expect(run.exit, run.text).toBe(0);
    expect(run.ran).toEqual([]);
    expect(run.parts[0]?.part.header.shard).toEqual({ index: 1, count: 1, kept: 4 });
  });

  it(
    "splits an export-less full plan by hash and a balanced one by its shards; both export as full runs",
    SLOW,
    async () => {
      const root = project();
      const bare = await shards(root, plan({ full: true, kept: [] }, [[], []]), 2);
      expect(bare.flatMap((r) => r.ran).sort()).toEqual(ALL);
      const balanced = plan({ full: true, kept: [] }, [
        ["test/a.test.ts", "test/b.test.ts"],
        ["test/c.test.ts", "test/xa.test.ts"],
      ]);
      const [one, two] = (await shards(root, balanced, 2)) as [Recorded, Recorded];
      expect(one.ran.filter((f) => f.startsWith("alpha:"))).toEqual(
        named(["test/a.test.ts", "test/b.test.ts"]),
      );
      expect(two.ran.filter((f) => f.startsWith("alpha:"))).toEqual(
        named(["test/c.test.ts", "test/xa.test.ts"]),
      );
      for (const runs of [bare, [one, two]]) {
        const parts = runs.flatMap((r) => r.parts);
        expect(parts.map((p) => p.part.header.shard)).toEqual([
          { index: 1, count: 2 },
          { index: 2, count: 2 },
        ]);
        expect(partsRefusal(parts, parts[0]?.part.header.commit ?? null)).toBeNull();
      }
      // A corrupt manifest runs everything, split by the same hash, with a warning.
      const corrupt = await shards(root, "{ not json", 2);
      expect(corrupt[0]?.text).toContain("every spec runs, split by hash for shard 1/2");
      expect(corrupt.map((r) => r.ran)).toEqual(bare.map((r) => r.ran));
    },
  );

  it("exits 2 when --shard's count is not the manifest's", SLOW, async () => {
    const root = project();
    const run = await record(root, plan({ full: false, kept: [] }, [["test/a.test.ts"], []]), [
      "--shard",
      "1/3",
    ]);
    expect(run.exit).toBe(2);
    expect(run.text).toContain("--shard 1/3 disagrees with the manifest's 2 shards");
    expect(run.parts).toEqual([]);
  });

  it.each([
    ["file filters", ["test/"], { index: 1, count: 1 }],
    ["Vitest's own --shard", ["--shard", "2/2"], { index: 2, count: 2 }],
  ])("runs Vitest unmodified under %s", SLOW, async (_name, vitestArgs, shard) => {
    const root = project();
    const manifest = plan({ full: false, kept: ["test/a.test.ts"] }, [["test/xa.test.ts"], []]);
    const run = await record(root, manifest, ["--shard", "1/2"], vitestArgs);
    expect(run.exit, run.text).toBe(0);
    // Nothing kept was left out, and the header is Vitest's own shard.
    expect(run.parts[0]?.part.header.shard).toEqual(shard);
    if (vitestArgs[0] === "test/") expect(run.ran).toEqual(named(ALPHA));
  });
});

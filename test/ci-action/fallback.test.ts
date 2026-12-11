import { readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { ciSelectCommand } from "../../src/cli/ci-select.js";
import { readSelectManifest } from "../../src/core/ci/select-read.js";
import { SELECT_FORMAT, type SelectPlan } from "../../src/core/ci/select-types.js";
import { type Checkout, checkout, type Ran, scratch, step } from "./checkout.js";

/*
 * Spec 018 D42 (row 018-94): when Squeal cannot run, or `squeal ci select`
 * or `squeal ci proof` crashes, the action's `squeal` still gives the
 * workflow what it reads. `select` writes every D38 `$GITHUB_OUTPUT` key of
 * a full plan with a shard count of at least 1 and a `squeal-select/1` full
 * manifest to `--out`; `proof` writes `proven=false`. Both exit 0 (`proof
 * --exit-code` 1); a usage error stays exit 2. `ci record --select` runs the
 * wrapped command unmodified.
 */

const squeal = (at: Checkout, args: readonly string[], env?: Record<string, string>) =>
  step(at, join(at.action, "bin/squeal"), args, env);

/** Checkouts where Squeal cannot run: an old Node, no node, no CLI. */
const UNABLE: readonly [string, () => Checkout, () => Record<string, string>][] = [
  ["Node below the floor", () => checkout({ floor: "999.0" }), () => ({})],
  ["no node on the PATH", () => checkout(), () => ({ PATH: scratch("empty") })],
  ["no bundled CLI", () => checkout({ cli: null }), () => ({})],
];

/** D38's keys for a full plan of `n` shards. */
const fullOutputs = (n: number) =>
  [
    "full=true",
    "selected_count=0",
    `shard_count=${n}`,
    `matrix={"shard":[${Array.from({ length: n }, (_, i) => i + 1).join(",")}]}`,
    "export_commits=",
    "",
  ].join("\n");

const NOT_PROVEN = "proven=false\nmatched_commit=\ndiff_count=0\n";

/** The manifest as a `SelectPlan`, checked field by field. */
function asPlan(text: string): SelectPlan {
  const plan = JSON.parse(text) as SelectPlan;
  expect(plan.format).toBe(SELECT_FORMAT);
  expect(plan.to).toEqual({ commit: null });
  expect(plan.exports).toEqual([]);
  expect(plan.full).toBe(true);
  expect(plan.reasons.length).toBeGreaterThan(0);
  for (const reason of plan.reasons) expect(typeof reason).toBe("string");
  expect(plan.projects).toEqual([]);
  for (const shard of plan.shards) {
    expect(Object.keys(shard).sort()).toEqual(["count", "estimatedMs", "files", "index"]);
    expect(Number.isInteger(shard.index) && shard.index >= 1).toBe(true);
    expect(shard.index).toBeLessThanOrEqual(shard.count);
    expect(shard).toMatchObject({ estimatedMs: 0, files: [] });
  }
  expect(Object.keys(plan).sort()).toEqual(
    ["exports", "format", "full", "projects", "reasons", "shards", "to"].sort(),
  );
  return plan;
}

/** What the real `squeal ci select` writes to `--out` outside a git worktree: its own full plan. */
async function cliFullPlan(args: readonly string[]): Promise<SelectPlan> {
  const dir = scratch("cli-plan");
  const code = await ciSelectCommand([...args, "--out", "plan.json"], {
    stdout: () => {},
    stderr: () => {},
    cwd: dir,
    env: {},
  });
  expect(code).toBe(0);
  return JSON.parse(readFileSync(join(dir, "plan.json"), "utf8")) as SelectPlan;
}

/** The shard counts D38 resolves, by sharding flags. */
const SHARDINGS: readonly [readonly string[], number][] = [
  [[], 1],
  [["--shards", "4"], 4],
  [["--shards=2"], 2],
  [["--target-seconds", "300"], 8],
  [["--target-seconds=300", "--max-shards", "3"], 3],
  [["--shard", "2/5"], 5],
];

/** Runs `select` with `--out` and `--github-output`; the output, manifest and the run. */
function selectFull(at: Checkout, flags: readonly string[], env: Record<string, string> = {}) {
  const dir = scratch("select-out");
  const out = join(dir, "plan.json");
  const ran = squeal(at, ["ci", "select", ...flags, "--out", out, "--github-output"], env);
  return { ran, manifest: readFileSync(out, "utf8") };
}

const warned = (ran: Ran, text: string) => {
  expect(ran.stderr).toContain("::warning title=Squeal::");
  expect(ran.stderr).toContain(text);
  expect(ran.summary).toContain(text);
};

describe("squeal ci select when Squeal cannot run", () => {
  for (const [why, make, envOf] of UNABLE) {
    it(`writes a full plan: ${why}`, async () => {
      const at = make();
      const env = envOf();
      for (const [flags, n] of SHARDINGS) {
        const { ran, manifest } = selectFull(at, flags, env);
        expect({ flags, code: ran.code, output: ran.output }).toEqual({
          flags,
          code: 0,
          output: fullOutputs(n),
        });
        expect(ran.stdout).toBe("");
        expect(ran.calls).toEqual([]);
        warned(ran, "The plan is full: run the runner's full command");
        const plan = asPlan(manifest);
        expect(plan.reasons).toEqual(["squeal-unavailable"]);
        // `ci record --select` reads the whole plan; one `--shard` filtered to
        // a single shard it refuses, and then runs every spec split by hash.
        const filtered = flags.some((flag) => flag === "--shard" || flag.startsWith("--shard="));
        const read = readSelectManifest(manifest);
        if (filtered) expect(read).toMatch(/names itself/);
        else expect(read).toEqual(plan);
        // Byte for byte what the CLI writes for a plan it could not make, but for the reason.
        const cli = await cliFullPlan(flags);
        expect(manifest).toBe(
          `${JSON.stringify({ ...cli, reasons: ["squeal-unavailable"] }, null, 2)}\n`,
        );
      }
    });
  }

  it("prints the manifest without --out, and no path with --format list", () => {
    const at = checkout({ floor: "999.0" });
    const json = squeal(at, ["ci", "select", "--shards", "2"]);
    expect(json.code).toBe(0);
    expect(asPlan(json.stdout).shards.map((s) => [s.index, s.count])).toEqual([
      [1, 2],
      [2, 2],
    ]);
    expect(json.output).toBe("");
    const list = squeal(at, ["ci", "select", "--format", "list", "-z", "--runner", "node-test"]);
    expect(list).toMatchObject({ code: 0, stdout: "" });
    const dir = scratch("list-out");
    const out = join(dir, "files");
    const listed = squeal(at, ["ci", "select", "--format=list", "--out", out]);
    expect(listed.code).toBe(0);
    expect(readFileSync(out, "utf8")).toBe("");
    // Like the CLI (row 018-97), `--out` into a directory that does not exist creates it.
    const nested = join(dir, "new", "plan.json");
    const planned = squeal(at, ["ci", "select", "--out", nested]);
    expect(planned.code).toBe(0);
    expect(asPlan(readFileSync(nested, "utf8")).full).toBe(true);
  });

  it("folds --out as the CLI resolves it before creating its directory (review 0.1.790 S1)", () => {
    const at = checkout({ floor: "999.0" });
    const dir = scratch("out-fold");
    // A trailing slash names the file, not a directory.
    const trailing = squeal(at, ["ci", "select", "--out", `${dir}/trailing/plan.json/`]);
    expect(trailing.code).toBe(0);
    expect(statSync(join(dir, "trailing", "plan.json")).isFile()).toBe(true);
    // `..` folds away: only the resolved path's directories are created.
    const folded = squeal(at, ["ci", "select", "--out", `${dir}/relative/../normalized/plan.json`]);
    expect(folded.code).toBe(0);
    expect(asPlan(readFileSync(join(dir, "normalized", "plan.json"), "utf8")).full).toBe(true);
    expect(readdirSync(dir).sort()).toEqual(["normalized", "trailing"]);
    // A filename's trailing newline is kept: the plan never lands on a sibling (review 0.1.790-r2).
    writeFileSync(join(dir, "plan.json"), "sentinel");
    for (const format of [[], ["--format", "list"]]) {
      const odd = squeal(at, ["ci", "select", ...format, "--out", `${dir}/plan.json\n`]);
      expect(odd.code).toBe(0);
      expect(readFileSync(join(dir, "plan.json"), "utf8")).toBe("sentinel");
      expect(statSync(join(dir, "plan.json\n")).isFile()).toBe(true);
    }
  });

  it("warns and exits 0 when a list or args file cannot be written (review 0.1.790 N1)", () => {
    const at = checkout({ floor: "999.0" });
    const dir = scratch("out-unwritable");
    const file = join(dir, "file");
    writeFileSync(file, "");
    for (const format of [
      ["--format", "list"],
      ["--runner", "node-test", "--format", "args"],
    ]) {
      // A parent that is a regular file; with no `mkdir` on the PATH, also a missing one.
      for (const [env, outs] of [
        [{}, [join(file, "plan")]],
        [{ PATH: scratch("empty") }, [join(file, "plan"), join(dir, "missing", "plan")]],
      ] as const) {
        for (const out of outs) {
          const ran = squeal(at, ["ci", "select", ...format, "--out", out], env);
          expect({ format, env, out, code: ran.code }).toEqual({ format, env, out, code: 0 });
          expect(ran.stderr).toContain(`squeal ci select: cannot write ${out}`);
        }
      }
    }
  });

  it("has every key without GITHUB_OUTPUT's file failing the step", () => {
    const at = checkout({ floor: "999.0" });
    const unset = squeal(at, ["ci", "select", "--github-output"], { GITHUB_OUTPUT: "" });
    expect(unset.code).toBe(0);
    expect(unset.stderr).toContain("GITHUB_OUTPUT is not set; wrote no outputs");
    const dir = scratch("no-output");
    const bad = squeal(at, ["ci", "select", "--github-output"], {
      GITHUB_OUTPUT: join(dir, "missing/dir/output"),
    });
    expect(bad.code).toBe(0);
    expect(bad.stderr).toContain("cannot append to");
  });
});

describe("squeal ci select when Squeal runs", () => {
  it("passes the CLI's plan, outputs and exit code through", () => {
    const at = checkout();
    const ran = squeal(at, ["ci", "select", "--github-output"], {
      STUB_OUT: "{}\n",
      STUB_GITHUB_OUTPUT: "full=false\nshard_count=0\n",
    });
    expect(ran).toMatchObject({ code: 0, stdout: "{}\n", stderr: "", summary: "" });
    expect(ran.output).toBe("full=false\nshard_count=0\n");
    const usage = squeal(at, ["ci", "select", "--bogus", "--github-output"], {
      STUB_EXIT: "2",
      STUB_ERR: "usage: squeal ci select\n",
    });
    expect(usage).toMatchObject({ code: 2, output: "", summary: "" });
  });

  it("after a crash, writes the full plan over what the CLI left", () => {
    const at = checkout();
    for (const env of [{ STUB_THROW: "boom" }, { STUB_EXIT: "1" }, { STUB_SIGNAL: "SIGKILL" }]) {
      const { ran, manifest } = selectFull(at, ["--target-seconds", "60", "--max-shards", "4"], {
        ...env,
        RUNNER_TEMP: scratch("runner-temp"),
        STUB_GITHUB_OUTPUT: "full=false\n",
      });
      expect(ran.code).toBe(0);
      // GitHub keeps the last value of a key: the fallback's.
      expect(ran.output).toBe(`full=false\n${fullOutputs(4)}`);
      warned(ran, "squeal ci select failed (exit ");
      expect(asPlan(manifest).reasons[0]).toMatch(/^squeal-failed: exit \d+$/);
      expect(asPlan(manifest).shards).toHaveLength(4);
    }
  });
});

describe("squeal ci proof without a proof from Squeal", () => {
  for (const [why, make, envOf] of UNABLE) {
    it(`writes proven=false: ${why}`, () => {
      const at = make();
      const env = envOf();
      const ran = squeal(at, ["ci", "proof", "--against", "abc", "--github-output"], env);
      expect(ran).toMatchObject({ code: 0, stdout: "", output: NOT_PROVEN, calls: [] });
      warned(ran, "Nothing is proven: run the full suite.");
      const strict = squeal(
        at,
        ["ci", "proof", "--against", "abc", "--github-output", "--exit-code"],
        env,
      );
      expect(strict).toMatchObject({ code: 1, output: NOT_PROVEN });
    });
  }

  it("after a crash, says not proven; exit 1 only with --exit-code", () => {
    const at = checkout();
    const env = { STUB_THROW: "boom", RUNNER_TEMP: scratch("runner-temp") };
    const crashed = squeal(at, ["ci", "proof", "--against", "a", "--github-output"], env);
    expect(crashed).toMatchObject({ code: 0, output: NOT_PROVEN });
    warned(crashed, "squeal ci proof failed (exit 1): Error: boom.");
    const strict = squeal(
      at,
      ["ci", "proof", "--against", "a", "--github-output", "--exit-code"],
      env,
    );
    expect(strict).toMatchObject({ code: 1, output: NOT_PROVEN });
    warned(strict, "squeal ci proof failed (exit 1)");
  });

  it("keeps the CLI's own --exit-code answer: no warning, no second outputs", () => {
    const at = checkout();
    const own = "proven=false\nmatched_commit=\ndiff_count=3\n";
    const ran = squeal(at, ["ci", "proof", "--against", "a", "--github-output", "--exit-code"], {
      STUB_EXIT: "1",
      STUB_GITHUB_OUTPUT: own,
      STUB_OUT: "Not proven: 3 paths differ.\n",
    });
    expect(ran).toMatchObject({ code: 1, output: own, stderr: "", summary: "" });
    const plain = squeal(at, ["ci", "proof", "--against", "a", "--exit-code"], { STUB_EXIT: "1" });
    expect(plain).toMatchObject({ code: 1, stderr: "", summary: "" });
    const proven = "proven=true\nmatched_commit=abc\ndiff_count=0\n";
    const ok = squeal(at, ["ci", "proof", "--against", "a", "--github-output"], {
      STUB_GITHUB_OUTPUT: proven,
    });
    expect(ok).toMatchObject({ code: 0, output: proven, stderr: "" });
  });
});

describe("squeal ci record --select when Squeal cannot run", () => {
  it("runs the wrapped command unmodified in every shard", () => {
    const at = checkout({ floor: "999.0" });
    const echo = ["/bin/sh", "-c", 'printf "%s|" "$@"; exit 5', "sh", "a b", "--shard=9/9"];
    for (const shard of ["1/3", "2/3", "3/3"]) {
      const ran = squeal(at, [
        "ci",
        "record",
        "--select",
        "plan.json",
        "--shard",
        shard,
        "--out",
        "parts",
        "--",
        ...echo,
      ]);
      expect(ran).toMatchObject({ code: 5, stdout: "a b|--shard=9/9|", calls: [] });
      expect(ran.stderr).toContain("The command runs without recording");
    }
  });
});

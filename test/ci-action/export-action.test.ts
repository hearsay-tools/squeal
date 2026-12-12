import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { describe, expect, it } from "vitest";
import { type Checkout, checkout, NODE_PATH, REPO, scratch } from "./checkout.js";
import { parseYaml, type Yaml } from "./workflow-yaml.js";

/*
 * Spec 018 D47 (row 018-114): `hearsay-tools/squeal/export@v0` downloads this
 * run attempt's full-run parts into a fresh directory, runs `squeal ci export`
 * on them through this commit's `ci/bin/squeal`, and uploads only an export
 * this invocation wrote, as `squeal-results-<attempt>`. Its real
 * `export/action.yml` runs here step by step: `run:` steps in bash as GitHub
 * runs them, the two artifact actions as fakes over a map of artifacts, and
 * a stub in place of the bundled CLI.
 */

const DOWNLOAD = "actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333";
const UPLOAD = "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9";

type Map = { [key: string]: Yaml };
const action = parseYaml(readFileSync(join(REPO, "export/action.yml"), "utf8")) as Map;
const steps = (action.runs as Map).steps as Map[];

/**
 * A CLI stub for `ci export`: it logs its arguments, writes the names of the
 * parts it was given to `--out`, and with `STUB_REFUSE` writes a partial
 * `--out` and refuses as `ci export` does.
 */
const EXPORT_CLI = `import { appendFileSync, readdirSync, writeFileSync } from "node:fs";
const args = process.argv.slice(2);
if (process.env.STUB_LOG) appendFileSync(process.env.STUB_LOG, JSON.stringify(args) + "\\n");
if (args[0] === "--version") { process.stdout.write("9.9.9\\n"); process.exit(0); }
const at = (flag) => args[args.indexOf(flag) + 1];
if (process.env.STUB_REFUSE) {
  writeFileSync(at("--out"), "partial");
  process.stderr.write("squeal ci export: shard 2/2 left no part; wrote nothing\\n");
  process.exit(1);
}
writeFileSync(at("--out"), readdirSync(at("--parts")).sort().join(","));
`;

interface Artifact {
  readonly name: string;
  readonly files: Readonly<Record<string, string>>;
}

interface Uploaded {
  readonly name: string;
  readonly with: Map;
  /** The uploaded file's name and contents. */
  readonly file: string;
  readonly contents: string;
}

interface Result {
  readonly outcomes: Record<string, string>;
  readonly outputs: Record<string, Record<string, string>>;
  readonly uploads: readonly Uploaded[];
  readonly calls: readonly (readonly string[])[];
  readonly stderr: string;
}

interface Job {
  readonly at: Checkout;
  readonly temp: string;
  run(options?: {
    attempt?: number;
    artifacts?: readonly Artifact[];
    downloadFails?: boolean;
    env?: Record<string, string>;
  }): Result;
}

/** A job whose checkout holds this repository's `ci/` and `export/`, with `cli` as the bundled CLI. */
function job(cli: string | null = EXPORT_CLI): Job {
  const at = checkout({ cli });
  cpSync(join(REPO, "export"), join(at.root, "export"), { recursive: true });
  const temp = scratch("runner-temp");
  return {
    at,
    temp,
    run: ({ attempt = 1, artifacts = [], downloadFails = false, env = {} } = {}) => {
      writeFileSync(join(at.files, "log"), "");
      const outcomes: Record<string, string> = {};
      const outputs: Record<string, Record<string, string>> = {};
      const uploads: Uploaded[] = [];
      let stderr = "";
      const value = (expr: string): string => {
        if (expr === "github.run_attempt") return String(attempt);
        const m = /^steps\.([\w-]+)\.(outcome|outputs\.([\w-]+))$/.exec(expr);
        if (m === null) throw new Error(`expression outside the runner: ${expr}`);
        const [, id = "", , key] = m;
        return key === undefined ? (outcomes[id] ?? "") : (outputs[id]?.[key] ?? "");
      };
      const expand = (text: string) =>
        text.replace(/\$\{\{\s*(.+?)\s*\}\}/g, (_, expr: string) => value(expr));
      const holds = (cond: string): boolean => {
        const m = /^(\S+)\s*(==|!=)\s*'([^']*)'$/.exec(cond);
        if (m === null) throw new Error(`condition outside the runner: ${cond}`);
        const [, left = "", op, right] = m;
        return (value(left) === right) === (op === "==");
      };
      let failed = false;
      steps.forEach((s, n) => {
        const id = typeof s.id === "string" ? s.id : `step${n}`;
        if (failed || (typeof s.if === "string" && !holds(s.if))) {
          outcomes[id] = "skipped";
          return;
        }
        const ok = (() => {
          const w = Object.fromEntries(
            Object.entries((s.with ?? {}) as Map).map(([k, v]) => [k, expand(String(v))]),
          );
          if (s.uses === DOWNLOAD) {
            if (downloadFails) return false;
            const glob = new RegExp(`^${(w.pattern ?? "").split("*").join(".*")}$`);
            mkdirSync(w.path ?? "", { recursive: true });
            for (const a of artifacts.filter((a) => glob.test(a.name)))
              for (const [file, text] of Object.entries(a.files))
                writeFileSync(join(w.path ?? "", file), text);
            return true;
          }
          if (s.uses === UPLOAD) {
            const path = w.path ?? "";
            if (!existsSync(path)) return false;
            uploads.push({
              name: w.name ?? "",
              with: w,
              file: basename(path),
              contents: readFileSync(path, "utf8"),
            });
            return true;
          }
          const output = join(at.files, `output-${id}`);
          writeFileSync(output, "");
          const stepEnv = Object.fromEntries(
            Object.entries((s.env ?? {}) as Map).map(([k, v]) => [k, expand(String(v))]),
          );
          const ran = spawnSync(
            "bash",
            ["--noprofile", "--norc", "-eo", "pipefail", "-c", s.run as string],
            {
              encoding: "utf8",
              env: {
                PATH: NODE_PATH,
                RUNNER_TEMP: temp,
                GITHUB_RUN_ATTEMPT: String(attempt),
                GITHUB_ACTION_PATH: join(at.root, "export"),
                GITHUB_OUTPUT: output,
                GITHUB_STEP_SUMMARY: join(at.files, "summary.md"),
                GITHUB_PATH: join(at.files, "path"),
                GITHUB_ENV: join(at.files, "env"),
                STUB_LOG: join(at.files, "log"),
                ...env,
                ...stepEnv,
              },
            },
          );
          stderr += ran.stderr;
          outputs[id] = Object.fromEntries(
            readFileSync(output, "utf8")
              .split("\n")
              .filter((line) => line !== "")
              .map((line) => [line.slice(0, line.indexOf("=")), line.slice(line.indexOf("=") + 1)]),
          );
          return ran.status === 0;
        })();
        outcomes[id] = ok ? "success" : "failure";
        if (!ok && s["continue-on-error"] !== "true") failed = true;
      });
      const calls = readFileSync(join(at.files, "log"), "utf8")
        .split("\n")
        .filter((line) => line !== "")
        .map((line) => JSON.parse(line) as string[])
        .filter((args) => args[0] === "ci");
      return { outcomes, outputs, uploads, calls, stderr };
    },
  };
}

const parts = (name: string, file: string): Artifact => ({ name, files: { [file]: name } });

/** No step failed the job: each ran, or was skipped, or may fail. */
function jobPasses(result: Result): void {
  steps.forEach((s, n) => {
    const outcome = result.outcomes[typeof s.id === "string" ? s.id : `step${n}`];
    if (s["continue-on-error"] !== "true") expect(outcome).not.toBe("failure");
  });
}

describe("export@v0's metadata (D45, D47)", () => {
  it("pins both artifact actions by SHA, scopes names by the run attempt and keeps one day", () => {
    const uses = steps.flatMap((s) => (typeof s.uses === "string" ? [s.uses] : []));
    expect(uses).toEqual([DOWNLOAD, UPLOAD]);
    const download = steps.find((s) => s.uses === DOWNLOAD)?.with as Map;
    expect(download).toMatchObject({
      pattern: `squeal-parts-\${{ github.run_attempt }}-*`,
      "merge-multiple": "true",
    });
    const upload = steps.find((s) => s.uses === UPLOAD)?.with as Map;
    expect(upload).toMatchObject({
      name: `squeal-results-\${{ github.run_attempt }}`,
      "retention-days": "1",
    });
  });

  it("takes no inputs, asks for no permission and passes values to scripts only through env", () => {
    expect(action.inputs).toBeUndefined();
    expect(action.runs).toMatchObject({ using: "composite" });
    for (const s of steps) if (typeof s.run === "string") expect(s.run).not.toContain("${{");
    const helper = readFileSync(join(REPO, "export/export.sh"), "utf8");
    expect(helper).toContain('sh "$squeal_ci_root/ci/setup.sh"');
    expect(helper).toContain('"$squeal_ci_root/ci/bin/squeal" ci export');
  });
});

describe("export@v0 (D47)", () => {
  it("exports this attempt's merged full-run parts from a fresh directory and uploads squeal-results.json.gz", () => {
    const at = job();
    const result = at.run({
      attempt: 2,
      artifacts: [
        parts("squeal-parts-2-1", "a.part"),
        parts("squeal-parts-2-2", "b.part"),
        parts("squeal-parts-1-1", "stale.part"),
        parts("squeal-parts-12-1", "other-attempt.part"),
        parts("squeal-selected-2-1", "selected.part"),
      ],
    });
    jobPasses(result);
    const dir = result.outputs.prepare?.dir ?? "";
    expect(dir.startsWith(`${at.temp}/squeal-export.`)).toBe(true);
    expect(result.calls).toEqual([
      ["ci", "export", "--parts", `${dir}/parts`, "--out", `${dir}/out/squeal-results.json.gz`],
    ]);
    expect(readdirSync(join(dir, "parts")).sort()).toEqual(["a.part", "b.part"]);
    expect(result.uploads).toEqual([
      expect.objectContaining({
        name: "squeal-results-2",
        file: "squeal-results.json.gz",
        contents: "a.part,b.part",
      }),
    ]);
    // A second invocation gets a directory of its own.
    expect(
      at.run({ attempt: 2, artifacts: [parts("squeal-parts-2-1", "a.part")] }).outputs.prepare?.dir,
    ).not.toBe(dir);
  });

  it("uploads nothing and runs no export when the attempt has no parts", () => {
    const result = job().run({ attempt: 3, artifacts: [parts("squeal-parts-2-1", "a.part")] });
    jobPasses(result);
    expect(result.calls).toEqual([]);
    expect(result.uploads).toEqual([]);
    expect(result.stderr).toContain(
      "::warning title=Squeal::This run attempt has no squeal-parts-3-*",
    );
  });

  it("uploads nothing and runs no export when the download fails", () => {
    const result = job().run({
      artifacts: [parts("squeal-parts-1-1", "a.part")],
      downloadFails: true,
    });
    jobPasses(result);
    expect(result.outcomes.download).toBe("failure");
    expect(result.calls).toEqual([]);
    expect(result.uploads).toEqual([]);
    expect(result.stderr).toContain("did not succeed (failure)");
  });

  it("warns and uploads nothing on a refusal, also when the refusal left a file", () => {
    const at = job();
    const good = at.run({ artifacts: [parts("squeal-parts-1-1", "a.part")] });
    expect(good.uploads).toHaveLength(1);
    const refused = at.run({
      artifacts: [parts("squeal-parts-1-1", "a.part")],
      env: { STUB_REFUSE: "1" },
    });
    jobPasses(refused);
    expect(refused.calls).toHaveLength(1);
    expect(refused.outputs.export).toEqual({});
    expect(refused.outcomes).toMatchObject({ export: "success", step3: "skipped" });
    expect(refused.uploads).toEqual([]);
    expect(refused.stderr).toContain("shard 2/2 left no part; wrote nothing");
    expect(refused.stderr).toContain(
      "squeal ci export wrote no export of this run. Nothing is uploaded.",
    );
  });

  it("warns and uploads nothing when Squeal cannot run", () => {
    const result = job(null).run({ artifacts: [parts("squeal-parts-1-1", "a.part")] });
    jobPasses(result);
    expect(result.uploads).toEqual([]);
    expect(result.stderr).toContain("Squeal cannot run here");
  });
});

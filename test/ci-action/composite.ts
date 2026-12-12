import { spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { basename, join } from "node:path";
import { expect } from "vitest";
import { type Checkout, checkout, NODE_PATH, REPO, scratch } from "./checkout.js";
import { list, map, type Map as YamlMap } from "./recipes-kit.js";
import { parseYaml, type Yaml } from "./workflow-yaml.js";

/*
 * Spec 018 D45-D48 (rows 018-112 to 018-116): one runner for the composite
 * actions `select/`, `record/`, `export/` and `publish/`, as GitHub runs
 * them. It reads the action's own action.yml, resolves the `${{ }}`
 * expressions and `if:` conditions the actions use (any other throws, so a
 * test cannot pass over an expression it does not read), runs each `run:`
 * under `bash --noprofile --norc -eo pipefail` with the workflow files, and
 * replaces the two artifact actions with a store of named file sets that
 * jobs of one workflow run share. The CLI is ACTION_CLI unless a test names
 * another, so nothing records, exports or publishes for real.
 */

export const DOWNLOAD = "actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333";
export const UPLOAD = "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9";

export type ActionName = "select" | "record" | "export" | "publish";

/** An action's parsed action.yml and its steps. */
export function metadata(name: ActionName): { action: YamlMap; steps: YamlMap[] } {
  const action = map(parseYaml(readFileSync(join(REPO, name, "action.yml"), "utf8")));
  return { action, steps: list(map(action.runs).steps).map(map) };
}

/**
 * A stub CLI for the four `ci` commands. It logs each call but `--version` to
 * `STUB_LOG` and writes `STUB_ERR` to stderr. `select` appends
 * `STUB_GITHUB_OUTPUT` and writes `STUB_PLAN` to `--out=`; `record` writes
 * `part-<i>.json` (`i` of `--shard i/N`, else 1) holding its arguments into
 * `--out` and runs the command after `--`; `export` writes the sorted part
 * names of `--parts` to `--out`, or with `STUB_REFUSE` a partial `--out` and a
 * refusal. Then it exits with `STUB_EXIT` (default 0).
 */
export const ACTION_CLI = `import { spawnSync } from "node:child_process";
import { appendFileSync, mkdirSync, readdirSync, writeFileSync } from "node:fs";
const args = process.argv.slice(2);
const env = process.env;
if (args[0] === "--version") { console.log("9.9.9"); process.exit(0); }
appendFileSync(env.STUB_LOG, JSON.stringify(args) + "\\n");
const flag = (name) => {
  const eq = args.find((a) => a.startsWith(name + "="));
  return eq === undefined ? args[args.indexOf(name) + 1] : eq.slice(name.length + 1);
};
if (env.STUB_ERR) process.stderr.write(env.STUB_ERR);
if (args[1] === "select") {
  if (env.STUB_GITHUB_OUTPUT) appendFileSync(env.GITHUB_OUTPUT, env.STUB_GITHUB_OUTPUT);
  if (env.STUB_PLAN !== undefined) writeFileSync(flag("--out"), env.STUB_PLAN);
}
if (args[1] === "record") {
  const shard = args.includes("--shard") ? flag("--shard").split("/")[0] : "1";
  mkdirSync(flag("--out"), { recursive: true });
  writeFileSync(flag("--out") + "/part-" + shard + ".json", JSON.stringify(args));
  const at = args.indexOf("--");
  process.exit(spawnSync(args[at + 1], args.slice(at + 2), { stdio: "inherit" }).status ?? 1);
}
if (args[1] === "export" && env.STUB_REFUSE) {
  writeFileSync(flag("--out"), "partial");
  process.stderr.write("squeal ci export: shard 2/2 left no part; wrote nothing\\n");
  process.exit(1);
}
if (args[1] === "export") writeFileSync(flag("--out"), readdirSync(flag("--parts")).sort().join(","));
process.exit(Number(env.STUB_EXIT ?? "0"));
`;

/** A checkout of Squeal with this repository's `ci/` and the named action's folder. */
export function actionCheckout(
  name: ActionName,
  options: { readonly cli?: string | null; readonly floor?: string } = {},
): Checkout {
  const at = checkout({ cli: ACTION_CLI, ...options });
  cpSync(join(REPO, name), join(at.root, name), { recursive: true });
  return at;
}

/** This repository as the action's checkout: the real `ci/` and the built CLI. */
export const REPOSITORY: Pick<Checkout, "root"> = { root: REPO };

/** The workflow run's artifacts, by name: file name to contents. Uploads add to it. */
export type Artifacts = Record<string, Record<string, string>>;

export interface Event {
  readonly name?: string;
  readonly ref?: string;
  readonly sha?: string;
  readonly defaultBranch?: string;
  readonly mergeGroupHead?: string;
  readonly attempt?: string;
}

export interface StepRun {
  readonly outcome: "success" | "failure" | "skipped";
  /** What the step appended to `$GITHUB_OUTPUT`, as written. */
  readonly written: string;
  readonly outputs: Readonly<Record<string, string>>;
  readonly stdout: string;
}

export interface ActionRun {
  /** The exit code of the step that failed the job, else 0. */
  readonly code: number;
  /** Each step, by its `id`, else its `name`. */
  readonly steps: Readonly<Record<string, StepRun>>;
  /** The names of the steps that ran. */
  readonly ran: readonly string[];
  /** The action's own `outputs:`, resolved. */
  readonly outputs: Readonly<Record<string, string>>;
  readonly stderr: string;
  readonly summary: string;
  /** The stub CLI's calls, one argument list each. */
  readonly calls: readonly (readonly string[])[];
  readonly uploads: readonly {
    readonly name: string;
    readonly with: Readonly<Record<string, string>>;
    readonly files: Readonly<Record<string, string>>;
  }[];
  /** Each download asked for: its `name`, or its `pattern`, and its `path`. */
  readonly downloads: readonly { readonly name: string; readonly path: string }[];
  /** `$RUNNER_TEMP`. */
  readonly temp: string;
}

export interface RunOptions {
  /** The action's checkout; default a fresh `actionCheckout(name)`. */
  readonly at?: Pick<Checkout, "root">;
  readonly inputs?: Readonly<Record<string, string>>;
  readonly event?: Event;
  /** The job's working directory; default a fresh empty directory. */
  readonly workspace?: string;
  /** The run's artifacts; uploads are added to it. */
  readonly artifacts?: Artifacts;
  /** `fail`: the download fails; `partial`: it writes its files, then fails. */
  readonly download?: "fail" | "partial";
  readonly uploadFails?: boolean;
  /** Extra environment for every `run:` step, under the step's own `env:`. */
  readonly env?: Readonly<Record<string, string>>;
}

/** `k=v` lines. */
export function pairs(text: string): Record<string, string> {
  return Object.fromEntries(
    text
      .split("\n")
      .filter((line) => line.includes("="))
      .map((line) => [line.slice(0, line.indexOf("=")), line.slice(line.indexOf("=") + 1)]),
  );
}

/** The files of `path`, a file or a flat directory. */
function filesOf(path: string): Record<string, string> {
  if (!statSync(path).isDirectory()) return { [basename(path)]: readFileSync(path, "utf8") };
  return Object.fromEntries(
    readdirSync(path).map((file) => [file, readFileSync(join(path, file), "utf8")]),
  );
}

/** Runs action `name` as one step of a job of a workflow run. */
export function runAction(name: ActionName, options: RunOptions = {}): ActionRun {
  const { action, steps } = metadata(name);
  const at = options.at ?? actionCheckout(name);
  const event = options.event ?? {};
  const inputs = options.inputs ?? {};
  const store = options.artifacts ?? {};
  const workspace = options.workspace ?? scratch("workspace");
  const temp = scratch("runner-temp");
  const files = scratch("workflow-files");
  const file = (n: string) => join(files, n);
  for (const n of ["summary.md", "path", "env", "log"]) writeFileSync(file(n), "");
  const done: Record<string, StepRun> = {};
  const ran: string[] = [];
  const uploads: ActionRun["uploads"][number][] = [];
  const downloads: { name: string; path: string }[] = [];
  let code = 0;
  let stderr = "";

  const context = (path: string): string => {
    const [head = "", a = "", b, c] = path.split(".");
    if (head === "inputs") {
      const declared = map(action.inputs)[a];
      if (declared === undefined) throw new Error(`undeclared input ${a}`);
      return inputs[a] ?? String(map(declared).default ?? "");
    }
    if (head === "steps" && b === "outputs" && c !== undefined) return done[a]?.outputs[c] ?? "";
    if (head === "steps" && b === "outcome" && c === undefined) return done[a]?.outcome ?? "";
    const github: Record<string, string | undefined> = {
      "github.run_attempt": event.attempt ?? "1",
      "github.sha": event.sha,
      "github.event.repository.default_branch": event.defaultBranch,
      "github.event.merge_group.head_sha": event.mergeGroupHead,
    };
    if (path in github) return github[path] ?? "";
    throw new Error(`expression outside the tested subset: ${path}`);
  };
  const expr = (text: string) =>
    text
      .split(" || ")
      .map((part) => context(part.trim()))
      .find((value) => value !== "") ?? "";
  const resolve = (text: Yaml) =>
    String(text).replace(/\$\{\{\s*(.+?)\s*\}\}/g, (_, inner: string) => expr(inner));
  const resolved = (value: Yaml | undefined) =>
    Object.fromEntries(
      Object.entries(value == null ? {} : map(value)).map(([k, v]) => [k, resolve(v)]),
    );
  // `if:` with GitHub's implicit `success()`, as `&&` of `success()`, `x == 'v'` and `x != 'v'`.
  const runs = (condition: Yaml | undefined) =>
    String(condition ?? "success()")
      .split(" && ")
      .concat("success()")
      .every((part) => {
        if (part === "success()") return code === 0;
        const [, left = "", op, right = ""] = /^(\S+) (==|!=) '([^']*)'$/.exec(part) ?? [];
        if (op === undefined) throw new Error(`condition outside the tested subset: ${part}`);
        return (context(left) === right) === (op === "==");
      });

  const download = (w: Record<string, string>): boolean => {
    const path = w.path ?? "";
    downloads.push({ name: w.name ?? w.pattern ?? "", path });
    if (options.download === "fail") return false;
    let names = [w.name ?? ""];
    if (w.pattern !== undefined) {
      if (w["merge-multiple"] !== "true") throw new Error("a pattern without merge-multiple");
      const glob = new RegExp(`^${w.pattern.split("*").map(literal).join(".*")}$`);
      names = Object.keys(store).filter((n) => glob.test(n));
    } else if (store[names[0] ?? ""] === undefined) return false;
    mkdirSync(path, { recursive: true });
    for (const n of names)
      for (const [f, text] of Object.entries(store[n] ?? {})) writeFileSync(join(path, f), text);
    return options.download !== "partial";
  };

  // upload-artifact v4 and later refuses a name the run already has.
  const upload = (w: Record<string, string>): boolean => {
    const path = w.path ?? "";
    if (options.uploadFails || (w.name ?? "") in store) return false;
    if (path === "" || !existsSync(path)) return w["if-no-files-found"] !== "error";
    const made = { name: w.name ?? "", with: w, files: filesOf(path) };
    uploads.push(made);
    store[made.name] = { ...made.files };
    return true;
  };

  const artifact = (step: YamlMap): boolean => {
    if (step.uses === DOWNLOAD) return download(resolved(step.with));
    if (step.uses === UPLOAD) return upload(resolved(step.with));
    throw new Error(`unknown action ${String(step.uses)}`);
  };

  const shell = (
    step: YamlMap,
  ): { ok: boolean; status: number; written: string; stdout: string } => {
    expect(step.shell).toBe("bash");
    writeFileSync(file("output"), "");
    const added = readFileSync(file("path"), "utf8").split("\n").filter(Boolean).reverse();
    const result = spawnSync(
      "bash",
      ["--noprofile", "--norc", "-eo", "pipefail", "-c", String(step.run)],
      {
        cwd: workspace,
        encoding: "utf8",
        env: {
          PATH: [...added, NODE_PATH].join(":"),
          HOME: temp,
          GITHUB_ACTION_PATH: join(at.root, name),
          GITHUB_EVENT_NAME: event.name ?? "push",
          GITHUB_REF: event.ref ?? "",
          GITHUB_SHA: event.sha ?? "",
          GITHUB_RUN_ATTEMPT: event.attempt ?? "1",
          RUNNER_TEMP: temp,
          GITHUB_STEP_SUMMARY: file("summary.md"),
          GITHUB_PATH: file("path"),
          GITHUB_ENV: file("env"),
          GITHUB_OUTPUT: file("output"),
          STUB_LOG: file("log"),
          ...pairs(readFileSync(file("env"), "utf8")),
          ...options.env,
          ...resolved(step.env),
        },
      },
    );
    stderr += result.stderr;
    const status = result.status ?? 1;
    const written = readFileSync(file("output"), "utf8");
    return { ok: status === 0, status, written, stdout: result.stdout };
  };

  for (const step of steps) {
    const key = typeof step.id === "string" ? step.id : String(step.name);
    if (!runs(step.if)) {
      done[key] = { outcome: "skipped", written: "", outputs: {}, stdout: "" };
      continue;
    }
    ran.push(String(step.name));
    const ranStep =
      step.uses === undefined
        ? shell(step)
        : { ok: artifact(step), status: 1, written: "", stdout: "" };
    const { ok, status, written, stdout } = ranStep;
    done[key] = { outcome: ok ? "success" : "failure", written, outputs: pairs(written), stdout };
    if (!ok && step["continue-on-error"] !== "true") code = status;
  }

  const calls = readFileSync(file("log"), "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line) as string[]);
  const outputs = Object.fromEntries(
    Object.entries(action.outputs == null ? {} : map(action.outputs)).map(([k, v]) => [
      k,
      resolve(map(v).value ?? ""),
    ]),
  );
  const summary = readFileSync(file("summary.md"), "utf8");
  return { code, steps: done, ran, outputs, stderr, summary, calls, uploads, downloads, temp };
}

const literal = (text: string) => text.replace(/[.+?^${}()|[\]\\]/g, "\\$&");

/** A git repository with one commit, as a job's checkout of the event's commit. */
export function repository(message = "head"): { dir: string; head: string } {
  const dir = scratch("git-workspace");
  const git = (...args: string[]) =>
    spawnSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...args], {
      cwd: dir,
      encoding: "utf8",
      env: { PATH: NODE_PATH, HOME: dir },
    }).stdout.trim();
  git("init", "-q");
  git("commit", "-q", "--allow-empty", "-m", message);
  return { dir, head: git("rev-parse", "HEAD") };
}

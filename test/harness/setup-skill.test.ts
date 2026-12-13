import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { SETUP_USAGE } from "../../src/cli/setup/command.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import { ANTIGRAVITY_PLUGIN_DIR } from "../../src/harness/antigravity/build.js";
import { PLUGIN_DIR } from "../../src/harness/claude-code/build.js";
import { CODEX_RUNTIME_DIR } from "../../src/harness/codex/build.js";

/*
 * Spec 005 D3 "The skill", as amended 2026-12-04 (row 005-148):
 * `/squeal:setup` and `$squeal:setup` author the setup. The skill reads
 * `squeal setup --plan --json`, the policy reference and the repository, asks
 * the user the judgment calls, wires the harnesses through `squeal setup`,
 * writes a minimal `squeal.config.json` itself and verifies it with
 * `squeal setup --check` and `squeal checks`. One text serves every harness:
 * the Codex runtime's and the Antigravity plugin's builds copy it unchanged.
 */

const SKILL = join(PLUGIN_DIR, "skills/setup");
const COPIES = {
  codex: join(CODEX_RUNTIME_DIR, "skills/setup"),
  antigravity: join(ANTIGRAVITY_PLUGIN_DIR, "skills/setup"),
};
const body = readFileSync(join(SKILL, "SKILL.md"), "utf8");
const policy = readFileSync(join(PLUGIN_DIR, "skills/squeal/references/policy.md"), "utf8");

/** Each key path of `DEFAULT_POLICY`, down to a value that is not a plain object with keys. */
function keyPaths(value: object, prefix = ""): string[] {
  return Object.entries(value).flatMap(([key, v]) => {
    const path = `${prefix}${key}`;
    const nested =
      typeof v === "object" && v !== null && !Array.isArray(v) && Object.keys(v).length > 0;
    return nested ? keyPaths(v as object, `${path}.`) : [path];
  });
}

const files = (dir: string) => readdirSync(dir, { recursive: true, encoding: "utf8" }).sort();

/** Each `--flag` in a code span that runs `squeal setup`. */
function setupFlags(text: string): string[] {
  const spans = [...text.matchAll(/`([^`]*)`/g)].map((m) => m[1] as string);
  const commands = spans.filter((s) => s.startsWith("squeal setup") || s.startsWith("--"));
  return [...new Set(commands.flatMap((s) => [...s.matchAll(/--[a-z][a-z-]*/g)].map((m) => m[0])))];
}

describe("the setup skill", () => {
  it.each(Object.entries(COPIES))("is the same files in the %s plugin", (_, dir) => {
    expect(files(dir)).toEqual(files(SKILL));
    for (const f of files(SKILL)) {
      expect(readFileSync(join(dir, f), "utf8"), f).toBe(readFileSync(join(SKILL, f), "utf8"));
    }
  });

  it("is named setup, so the harnesses list it as squeal:setup", () => {
    expect(body).toMatch(/^---\nname: setup\ndescription: Use when [^\n]+\n---\n/);
    expect(body).toContain("/squeal:setup");
    expect(body).toContain("$squeal:setup");
  });

  it("names only flags `squeal setup` takes", () => {
    const usage = new Set(SETUP_USAGE.match(/--[a-z][a-z-]*/g));
    const named = setupFlags(body);
    expect(named.filter((f) => !usage.has(f))).toEqual([]);
    for (const flag of ["--plan", "--json", "--check", "--yes", "--no-warmup", "--no-trust"]) {
      expect(named).toContain(flag);
    }
  });

  it("finds the CLI in each harness", () => {
    expect(body).toContain(`\`"\${CLAUDE_PLUGIN_ROOT}/bin/squeal"\``);
    expect(body).toContain(
      '`node --disable-warning=ExperimentalWarning "<plugin root>/dist/cli/squeal.mjs"`, the plugin root being the directory that holds `skills/setup/`',
    );
    expect(body).toContain("Antigravity: the command the SQUEAL messages name");
  });

  it("inspects the plan, the policy reference and the repository's own configs", () => {
    expect(body).toContain("`squeal setup --plan --json`");
    expect(body).toContain("`../squeal/references/policy.md`");
    for (const source of ["vitest.config.*", "package.json", "CI workflows", "AGENTS.md"]) {
      expect(body).toContain(source);
    }
    expect(body).toContain("test a real build output, or build a temp fixture of its own");
  });

  it("asks the judgment calls through AskUserQuestion, and otherwise writes nothing", () => {
    expect(body).toContain("`AskUserQuestion`");
    expect(body).toContain("at most 4 questions a round");
    expect(body).toMatch(/`claude -p`, `codex exec`/);
    expect(body).toContain("end the turn without writing anything");
    for (const choice of ["`checks`", '`at: "manual"`', "`slow.include`", "`vitest.exclude`"]) {
      expect(body).toContain(choice);
    }
    expect(body).toContain("`vitest.excludeProjects`");
    expect(body).toContain("`oxlint`");
    expect(body).toContain("`eslint`");
  });

  // Rows 005-47, 005-79, 005-80: Squeal lines outside the block, and what the config leaves out.
  it("shows the plan's existing Squeal lines and what it leaves out or runs twice", () => {
    expect(body).toContain("when `squealMentions` names a line, show it");
    // Row 005-151: the JSON names the gaps in fields, the text in lines.
    expect(body).toContain("Show each gap with its fix");
    for (const field of ["vitestBelowRoot", "nodeTestLeftOut", "pytestOverlaps", "jestNotes"]) {
      expect(body).toContain(`\`runners.${field}\``);
    }
    expect(body).toContain("`not run:` and `run twice:` lines");
  });

  it("wires every harness through squeal setup, none included", () => {
    expect(body).toContain(
      "`squeal setup --yes --no-trust --no-warmup --block none --slow none --harness <chosen>`",
    );
    for (const harness of ["claude-code", "codex", "antigravity", "none"]) {
      expect(body).toContain(`\`--harness ${harness}\``);
    }
  });

  // Row 005-41, from cezar: `.ai/qa/test-env.json` is rewritten on each boot, so never an input.
  it("writes a minimal config, and a bootstrap-rewritten file goes in runtimeFiles", () => {
    expect(body).toContain(
      "only the keys that differ from their defaults, never a dump of defaults",
    );
    expect(body).toContain("never goes in `inputs`");
    expect(body).toContain("`runtimeFiles`");
  });

  it("verifies with squeal setup --check and squeal checks, and never commits", () => {
    expect(body).toContain("Run `squeal setup --check` and `squeal checks`");
    expect(body).toContain("`git diff --stat`");
    expect(body).toContain("Never commit or stage.");
  });

  // Row 005-151, from the greenfield trials: a new config file is untracked, and the
  // CLI without a daemon never counts what `inputs` or `coverage.exclude` globs match.
  it("reads a greenfield --check right and shows the untracked config", () => {
    expect(body).toContain(
      "creating it or editing it in place, keeping every key you did not discuss",
    );
    expect(body).toContain(
      "A new untracked `squeal.config.json` makes `--check` exit 1 only for `squeal.config.json is not tracked by git`",
    );
    expect(body).toContain("`config.problems` is empty and no other `Outdated:` line remains");
    expect(body).toContain("`inputs` or `coverage.exclude` globs match: check them");
    expect(body).toContain("Show `git status --short`, `git diff --stat`");
  });

  // Row 005-154, from the saas-boilerplate trial: `git ls-files <glob>` misreads `**/`
  // (zero directories), and a static --check said clean while containers were blocked.
  it("checks every authored glob with :(glob) and ends with a live smoke test", () => {
    expect(body).toContain("`git ls-files -- ':(glob)<pattern>'`");
    for (const key of ["`lint.include`", "`checks`", "`complexity.exclude`", "`remote.*`"]) {
      expect(body).toContain(key);
    }
    for (const command of ["`squeal start`", "`squeal status`", "`squeal stop`"]) {
      expect(body).toContain(command);
    }
    expect(body).toContain("one test file per runner and project");
    expect(body).toContain("`squeal run <group> --wait 60000`");
    expect(body).toContain("not clean from `--check` alone");
  });

  // Row 005-154: Docker and Compose, pytest and Jest suites, and CI gates Squeal never runs.
  it("inspects containers and asks about pytest, Jest and container suites", () => {
    for (const source of ["Dockerfiles and Compose files", "`docker compose config --images`"]) {
      expect(body).toContain(source);
    }
    for (const fact of ["`WORKDIR`", "`COPY` inputs", "`depends_on`", "DB bootstraps"]) {
      expect(body).toContain(fact);
    }
    expect(body).toContain("prune 0-file Jest configs");
    expect(body).toContain("`~/.config/squeal/containers.json`");
  });

  // Row 005-157, from the blind saas-boilerplate trial on 0.1.747: a DB bootstrap in a
  // test wrapper script, a Compose project name only in `.env.test`, a broad `COPY`, a
  // Stripe mock in `depends_on` that `docker run` never starts, and `lint:css` in `lint`.
  it("inspects wrapper scripts, env files, broad COPYs, every depends_on service and lint scripts", () => {
    for (const source of [
      "`project.json` targets",
      "test wrapper scripts",
      "pre-test DB bootstraps",
    ]) {
      expect(body).toContain(source);
    }
    expect(body).toContain("`docker compose --env-file <file> config --images` without `.env`");
    expect(body).toContain(
      'list a broad `COPY`\'s sources in `dockerfileInputs` or take `keyMode: "image-id"`',
    );
    expect(body).toContain("every `depends_on` service, mocks too: `docker run` starts none");
    expect(body).toContain("lint scripts (extra tools like `lint:css` stay gates)");
    expect(body).toContain(
      "name its env file, every `depends_on` service, pre-build steps and one-time DB bootstraps",
    );
  });

  it("keeps every check Squeal does not run in the instruction files", () => {
    for (const gate of ["type-check", "stylelint", "ruff/black", "migrations", "build"]) {
      expect(body).toContain(gate);
    }
    expect(body).toContain("Preserve every check Squeal does not run as a manual or CI command");
    expect(body).toContain("qualify a container suite not yet allowed");
  });

  it("looks for remote and CI clues", () => {
    for (const key of ["`remote.setup`", "`requires.commands`", "`shared.ref`"]) {
      expect(body).toContain(key);
    }
  });

  it("says where a warm-up from the skill runs, and gives the terminal command", () => {
    expect(body).toContain("this session's daemon, which exits 3 s after the last session ends");
    expect(body).toContain("`squeal warmup`");
  });

  it("offers the launcher as install.sh copies it", () => {
    expect(body).toContain("bin/squeal-launcher");
    expect(body).toContain(`\${SQUEAL_BIN_DIR:-$HOME/.local/bin}/squeal`);
    expect(body).toContain("# squeal-launcher format");
  });

  // Row 005-151: the skill sends the agent to policy.md for every key, so it lists them all.
  it("has its policy reference name every default policy key", () => {
    const missing = keyPaths(DEFAULT_POLICY).filter((path) => !policy.includes(`| \`${path}\` |`));
    expect(missing).toEqual([]);
    expect(policy).toContain("| `pytest[].slots` |");
    // A `container` row for the node:test entries and for the pytest entries.
    expect(policy.match(/^\| `\w+\[\]\.container` \|/gm)).toHaveLength(2);
    for (const key of ["warmMemoryLimitMb", "dockerfileInputs", "toxParallelEnv"]) {
      expect(policy).toContain(`\`${key}\``);
    }
  });

  // Row 005-154: each claim read off src/core/runner-host/container (manager, docker, consent).
  it("has its policy reference say how a container target runs", () => {
    for (const fact of [
      "bind-mounts the worktree root at its own host path",
      "its own bundle read-only",
      "Each project runs in `<worktree root>/<cwd>`",
      "Squeal passes no `--workdir`",
      "`{composeProject}` is filled in `network` and `image`",
      "`docker run --pull=never`",
      '"composeProject": "app"',
    ]) {
      expect(policy).toContain(fact);
    }
  });

  // Row 027-08: consent through setup's flag, after the user agrees; never by hand.
  it("asks the user before squeal setup --allow-container, and policy names the flag", () => {
    expect(body).toContain("(ask, then `squeal setup --allow-container <target>`)");
    expect(policy).toContain(
      "Write it with `squeal setup --allow-container <target>` (repeatable; `--compose-project <name>`",
    );
    expect(policy).toContain("not by hand, and only after the user agrees");
  });

  // Row 005-171 (research/agent-entry-routes.md, repair 3): `--yes` alone answers Codex
  // trust yes (src/cli/setup/questions.ts), so trust is its own question and the apply
  // step passes `--no-trust` unless the user approved it, as the site's Quick Start says.
  it("asks Codex trust as its own question and passes --no-trust unless it was approved", () => {
    const [, ask = "", apply = ""] = body.split(/\n\d\. \*\*(?:Ask|Apply\.)\*\*/);
    expect(ask).toContain(
      "Codex hook trust, its own question when Codex is chosen and the plan's `codexTrust.state` is not `trusted`",
    );
    expect(ask).toContain("trust is once per user, not per repository");
    expect(apply).toContain("omit `--no-trust` only with explicit approval (`--yes` alone trusts)");
    expect(body).not.toContain("`--no-trust` when the user declines");
  });

  // Row 005-171: an existing config keeps its unrelated keys; the options come from the catalog.
  it("edits an existing config in place and points at the options catalog", () => {
    expect(body).not.toContain("creating or replacing it");
    expect(body).toContain("`../squeal/references/catalog.md` for options");
    expect(body).toContain("preserve holds");
  });

  // Row 005-163's diagnostics stay: installed help before "unsupported", config.problems.
  it("keeps the installed-help and config.problems diagnostics", () => {
    expect(body).toContain("check `squeal --version` and `squeal <command> --help`");
    expect(body).toContain(
      "Read `squeal setup --check --json` for rejection reasons in `config.problems`",
    );
  });

  // Row 005-161, from the 0.1.751 trial: gates for lint-excluded paths, indirect fs reads.
  it("reminds to keep lint-excluded paths gated and to declare indirect fs-read inputs", () => {
    expect(body).toContain("a manual gate per `lint.exclude` path too");
    expect(body).toContain(
      "Indirect `fs` reads (a test reading `squeal.config.json` or `plugins/**`) go in `inputs`.",
    );
  });

  it("has its policy reference say what runtime observation and prepare cover", () => {
    expect(policy).toContain(
      "Only Node processes are observed: Vitest, node:test and Jest workers",
    );
    expect(policy).toContain(
      "A pytest run observes the modules it imports, not the files it opens",
    );
    expect(policy).toContain("`pytest` and `jest` entries have no `prepare`");
  });

  it("has its policy reference say what turning coverage off costs `squeal code --base`", () => {
    // Row 005-155: Jest runs take V8 coverage (spec 028 D5.3); only pytest runs take none.
    expect(policy).not.toContain("Jest runs take none");
    expect(policy).toContain(
      "Take V8 coverage in Squeal's Vitest, Jest and node:test runs and judge the checks below; pytest runs take none.",
    );
    expect(policy).toContain(
      "Switching it on or off runs each Vitest, Jest and node:test test file again once.",
    );
    expect(policy).toContain(
      "Vitest and node:test only: also take coverage in the processes and worker threads a test starts. Jest measures its own process only",
    );
    expect(policy).toContain("Switching it runs each Vitest and node:test test file again once.");
    expect(policy).toContain(
      "Off, or with `complexity.enabled` off, `squeal code --base` takes no stored result and runs every selected test file on this machine.",
    );
  });

  // Row 005-160 (S1): the bind mount does not cover files baked into the image by a broad COPY.
  it.each(["claude-code", "antigravity", "codex-runtime", "pi"])(
    "has the %s policy reference say a broad COPY needs image-id or listed inputs",
    (dir) => {
      const text = readFileSync(
        join(PLUGIN_DIR, "..", dir, "skills/squeal/references/policy.md"),
        "utf8",
      );
      expect(text).toContain(
        "Bind-mounting the checkout does not cover files baked into the image",
      );
      expect(text).toContain(
        'so when a Dockerfile uses a broad `COPY .` use `keyMode: "image-id"` unless every copied runtime ingredient is listed in `dockerfileInputs`.',
      );
    },
  );

  it.each(["antigravity", "codex-runtime", "pi"])("has the same policy reference in %s", (dir) => {
    const copy = join(PLUGIN_DIR, "..", dir, "skills/squeal/references/policy.md");
    expect(readFileSync(copy, "utf8")).toBe(policy);
  });

  // Row 005-163 raised it by its measured excess (4,998 to 5,220 characters): installed
  // help before a suite is called unsupported, and what a `config.problems` entry names.
  // Row 005-171 raised it by its measured excess (5,234 to 5,527 characters): the Codex
  // trust question, `--no-trust` unless approved, editing in place and the catalog pointer.
  it("stays shorter than the squeal skill's own budget", () => {
    expect(body.length).toBeLessThan(5_550);
  });
});

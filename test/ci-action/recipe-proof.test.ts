import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { readPolicy } from "../../src/core/daemon/policy.js";
import { NODE_PATH, REPO, scratch } from "./checkout.js";
import { bash, blocks, gh, jobsOf, map, stepWith, workflows } from "./recipes-kit.js";

/*
 * Spec 018 D41, D42 (row 018-94): the README's recipe that skips a
 * duplicate `main` run: a `ci.proof.ignore` Squeal reads, and the proof
 * job's script run against a scratch repository with a results ref, through
 * the action's `squeal` and this repository's bundled CLI.
 */

describe("the README's proof recipe", () => {
  it("sets a ci.proof.ignore Squeal reads, naming no path of this repository", () => {
    const [config] = blocks("json").filter((block) => block.includes('"proof"'));
    const dir = scratch("readme-proof-policy");
    writeFileSync(join(dir, "squeal.config.json"), config ?? "");
    expect(readPolicy(dir).ci.proof.ignore).toEqual(["docs/**", "**/*.md", "!docs/examples/**"]);
  });

  it("skips a main run's tests only when ci proof proves it, and runs them on pull requests", () => {
    const jobs = jobsOf(workflows().proof);
    expect(map(jobs.proof).if).toBe("github.event_name == 'push'");
    expect(map(jobs.proof).outputs).toEqual({ proven: gh("steps.proof.outputs.proven") });
    expect(map(jobs.test).needs).toBe("proof");
    expect(map(jobs.test).if).toBe(gh("!cancelled() && needs.proof.outputs.proven != 'true'"));
    const script = String(stepWith(map(jobs.proof), "id", "proof").run);

    // A repository whose first commit has a results ref; the action's squeal on the PATH.
    const dir = scratch("proof-recipe");
    const git = (cwd: string, ...args: string[]) =>
      execFileSync("git", args, {
        cwd,
        encoding: "utf8",
        env: {
          PATH: NODE_PATH,
          HOME: dir,
          GIT_CONFIG_NOSYSTEM: "1",
          GIT_AUTHOR_NAME: "t",
          GIT_AUTHOR_EMAIL: "t@t",
          GIT_COMMITTER_NAME: "t",
          GIT_COMMITTER_EMAIL: "t@t",
        },
      }).trim();
    const origin = join(dir, "origin.git");
    const work = join(dir, "work");
    git(dir, "init", "-q", "--bare", "-b", "main", origin);
    git(dir, "init", "-q", "-b", "main", work);
    mkdirSync(join(work, "src"));
    mkdirSync(join(work, "docs"));
    writeFileSync(join(work, "squeal.config.json"), config());
    writeFileSync(join(work, "src/a.ts"), "export const a = 1;\n");
    writeFileSync(join(work, "docs/guide.md"), "one\n");
    git(work, "add", "-A");
    git(work, "commit", "-q", "-m", "one");
    const first = git(work, "rev-parse", "HEAD");
    git(work, "remote", "add", "origin", origin);
    git(work, "push", "-q", "origin", "main", `main:refs/squeal/${first}`);
    const commit = (path: string, text: string) => {
      writeFileSync(join(work, path), text);
      git(work, "commit", "-q", "-am", path);
      git(work, "push", "-q", "origin", "main");
    };
    const prove = () => {
      const clone = scratch("proof-clone");
      git(clone, "clone", "-q", "--depth", "50", `file://${origin}`, ".");
      const output = join(clone, "..", `${clone.split("/").at(-1)}.output`);
      writeFileSync(output, "");
      const ran = bash(
        script,
        {
          PATH: `${join(REPO, "ci/bin")}:${NODE_PATH}`,
          HOME: dir,
          GITHUB_OUTPUT: output,
          GIT_CONFIG_NOSYSTEM: "1",
        },
        clone,
      );
      expect(ran.status, ran.stderr).toBe(0);
      return readFileSync(output, "utf8");
    };

    commit("docs/guide.md", "two\n");
    expect(prove()).toBe(`proven=true\nmatched_commit=${first}\ndiff_count=0\n`);
    commit("src/a.ts", "export const a = 2;\n");
    expect(prove()).toMatch(/^proven=false\nmatched_commit=\ndiff_count=1\n$/);
    // No commit with a results ref within reach: not proven, without running Squeal.
    git(work, "push", "-q", "origin", `:refs/squeal/${first}`);
    expect(prove()).toBe("proven=false\n");

    function config(): string {
      const [json] = blocks("json").filter((block) => block.includes('"proof"'));
      return json ?? "";
    }
  });
});

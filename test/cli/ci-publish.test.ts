import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { ciCommand } from "../../src/cli/ci.js";
import { type CliIo, main } from "../../src/cli/main.js";
import { hoursAgo, NOW, orphanRef } from "../ci/orphan-remote.js";
import {
  cloneWith,
  exportOf,
  git,
  remoteRefs,
  type Scratch,
  scratchRemote,
} from "../shared/remote.js";

/*
 * Spec 018 D13 (row 018-20): `squeal ci publish <export> [--keep <n>]`'s
 * usage, its prefix from `shared.ref`, and what it refuses: exit 1, the
 * reason named, nothing pushed; as amended 2026-12-10 (row 018-87), a pull
 * request run refused before the export is read. `test/ci/publish.test.ts`
 * and `test/ci/publish-orphans.test.ts` test the ref and the pruning.
 */

const scratches: Scratch[] = [];
afterEach(() => {
  for (const s of scratches.splice(0)) s.cleanup();
});

function capture(
  cwd: string,
  env: Readonly<Record<string, string | undefined>> = {
    ...process.env,
    GITHUB_EVENT_NAME: undefined,
  },
): { io: CliIo; text: () => string } {
  let text = "";
  const add = (chunk: string) => {
    text += chunk;
  };
  return { io: { stdout: add, stderr: add, cwd, env, now: () => NOW }, text: () => text };
}

function setup(files: Record<string, string> = {}) {
  const scratch = scratchRemote();
  scratches.push(scratch);
  return { scratch, ...cloneWith(scratch, "ci", 2, files) };
}

describe("squeal ci publish's usage (018 D13)", () => {
  it.each([
    [[], "names no export"],
    [["a", "b"], "takes one export"],
    [["a", "--keep", "0"], "--keep takes a whole number"],
    [["a", "--keep"], "--keep takes a whole number"],
    [["a", "--remote", "x"], 'unknown option "--remote"'],
  ])("exits 2 for %j", async (args, text) => {
    const { io, text: said } = capture("/");
    expect(await ciCommand(["publish", ...args], io)).toBe(2);
    expect(said()).toContain(text);
    expect(said()).toContain("usage: squeal ci publish <export> [--keep <n>]");
  });

  it("is in ci's own usage and in the CLI help", async () => {
    const { io, text } = capture("/");
    expect(await ciCommand([], io)).toBe(2);
    expect(text()).toContain("usage: squeal ci publish");
    const help = capture("/");
    expect(await main(["ci", "--help"], help.io)).toBe(0);
    expect(help.text()).toContain("squeal ci publish <export> [--keep <n>]");
  });
});

describe("squeal ci publish (018 D13)", () => {
  it("pushes under shared.ref and prunes beyond --keep", async () => {
    const config = { "squeal.config.json": JSON.stringify({ shared: { ref: "refs/ci/sq" } }) };
    const { scratch, root, commits } = setup(config);
    const [older, newer] = commits as [string, string];
    writeFileSync(join(root, "old.json.gz"), exportOf(older));
    writeFileSync(join(root, "new.json.gz"), exportOf(newer));
    expect(await ciCommand(["publish", "old.json.gz"], capture(root).io)).toBe(0);
    const { io, text } = capture(root);
    expect(await ciCommand(["publish", "new.json.gz", "--keep=1"], io)).toBe(0);
    expect(text()).toBe(
      `Published refs/ci/sq/${newer}; deleted 1 ref beyond the newest 1 main commits.\n`,
    );
    expect(remoteRefs(scratch, "refs/ci/sq")).toEqual([`refs/ci/sq/${newer}`]);
    expect(remoteRefs(scratch, "refs/squeal")).toEqual([]);
  });

  it("refuses a missing file and a file that is no export, and pushes nothing", async () => {
    const { scratch, root } = setup();
    writeFileSync(join(root, "junk.json.gz"), "{}");
    const missing = capture(root);
    expect(await ciCommand(["publish", "absent.json.gz"], missing.io)).toBe(1);
    expect(missing.text()).toContain("cannot read");
    expect(missing.text()).toContain("published nothing");
    const junk = capture(root);
    expect(await ciCommand(["publish", "junk.json.gz"], junk.io)).toBe(1);
    expect(junk.text()).toBe("squeal ci publish: not a gzipped JSON file; published nothing\n");
    expect(remoteRefs(scratch)).toEqual([]);
  });

  it("refuses outside a git worktree", async () => {
    const { io, text } = capture("/");
    expect(await ciCommand(["publish", "x.json.gz"], io)).toBe(1);
    expect(text()).toContain("is not inside a git worktree; published nothing");
  });
});

describe("squeal ci publish and the CI event (018 D13, 2026-12-10)", () => {
  it.each(["pull_request", "pull_request_target"])(
    "refuses a %s run before it reads the export, and pushes nothing",
    async (event) => {
      const { scratch, root } = setup();
      const { io, text } = capture(root, { ...process.env, GITHUB_EVENT_NAME: event });
      expect(await ciCommand(["publish", "absent.json.gz"], io)).toBe(1);
      expect(text()).toBe(
        `squeal ci publish: a ${event} run never publishes (GITHUB_EVENT_NAME=${event}): code a pull request brings must not write results refs; published nothing\n`,
      );
      expect(remoteRefs(scratch)).toEqual([]);
    },
  );

  it.each([["merge_group"], ["push"], [undefined]])("publishes from a %s run", async (event) => {
    const { scratch, root, commits } = setup();
    const sha = commits[1] as string;
    writeFileSync(join(root, "r.json.gz"), exportOf(sha));
    const { io } = capture(root, { ...process.env, GITHUB_EVENT_NAME: event });
    expect(await ciCommand(["publish", "r.json.gz"], io)).toBe(0);
    expect(remoteRefs(scratch)).toEqual([`refs/squeal/${sha}`]);
  });
});

describe("squeal ci publish's orphan lines (018 D13, 2026-12-10)", () => {
  it("names the orphans it deleted and why it kept the rest", async () => {
    const { scratch, root, commits } = setup();
    git(scratch.remote, ["config", "uploadpack.allowFilter", "true"]);
    orphanRef(scratch, "a".repeat(40), hoursAgo(30));
    orphanRef(scratch, "b".repeat(40), hoursAgo(25));
    orphanRef(scratch, "c".repeat(40), hoursAgo(2));
    writeFileSync(join(root, "r.json.gz"), exportOf(commits[1] as string));
    const { io, text } = capture(root);
    expect(await ciCommand(["publish", "r.json.gz"], io)).toBe(0);
    expect(text()).toBe(
      [
        `Published refs/squeal/${commits[1]}; deleted 0 refs beyond the newest 100 main commits.`,
        "Deleted 2 orphan refs: off this commit's first-parent line and older than 24 hours.",
        "Kept 1 ref it cannot place: their commits are not on this commit's first-parent line, and they are 24 hours old or younger, or undated.",
        "",
      ].join("\n"),
    );
  });

  it("says why no orphan could be dated", async () => {
    const { scratch, root, commits } = setup();
    orphanRef(scratch, "a".repeat(40), hoursAgo(30));
    writeFileSync(join(root, "r.json.gz"), exportOf(commits[1] as string));
    const { io, text } = capture(root);
    expect(await ciCommand(["publish", "r.json.gz"], io)).toBe(0);
    expect(text()).toContain(
      "Kept 1 ref it cannot place: their commits are not on this commit's first-parent line, and their age cannot be read: origin offers no blob-free fetch.",
    );
    expect(remoteRefs(scratch)).toContain(`refs/squeal/${"a".repeat(40)}`);
  });
});

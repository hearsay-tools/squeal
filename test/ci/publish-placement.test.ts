import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { publishExport } from "../../src/core/ci/publish.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import {
  cloneOf,
  cloneWith,
  exportOf,
  git,
  remoteRefs,
  type Scratch,
  scratchRemote,
} from "../shared/remote.js";
import { hoursAgo, NOW, orphanRef } from "./orphan-remote.js";

/*
 * Spec 018 D13 as amended 2026-12-10, review 0.1.784 B1 and B2 (row
 * 018-87): a ref is an orphan only when both first-parent lines are known
 * in full, the published commit's and the remote's default branch's as it
 * is now. A publisher that runs late keeps the refs of newer main commits;
 * one that cannot read or hold the remote's tip, or whose walk stopped at
 * its limit or failed, judges no orphan and keeps every ref it cannot place.
 */

const scratches: Scratch[] = [];
afterEach(() => {
  for (const s of scratches.splice(0)) s.cleanup();
});

function setup(commits: number) {
  const scratch = scratchRemote();
  scratches.push(scratch);
  git(scratch.remote, ["config", "uploadpack.allowFilter", "true"]);
  return { scratch, ...cloneWith(scratch, "ci", commits) };
}

const options = { remote: "origin", prefix: "refs/squeal", keep: 100, now: NOW };
const ORPHAN = "a".repeat(40);

describe("a late publisher keeps the refs of newer main commits (review 0.1.784 B1)", () => {
  it("keeps a newer main commit's ref older than 24 h when it publishes an older commit", async () => {
    const { scratch, root, commits } = setup(2);
    const [older, newer] = commits as [string, string];
    git(root, ["reset", "-q", "--hard", older]);
    orphanRef(scratch, newer, hoursAgo(48));
    orphanRef(scratch, ORPHAN, hoursAgo(48));
    const published = await publishExport({ root, bytes: exportOf(older), ...options });
    if ("refused" in published) throw new Error(published.refused);
    expect(published).toMatchObject({ deleted: [], orphans: [ORPHAN], unplaced: 0 });
    expect(remoteRefs(scratch)).toEqual([`refs/squeal/${newer}`, `refs/squeal/${older}`].sort());
  });

  it("judges no orphan when this checkout does not hold the remote's default branch tip", async () => {
    const { scratch, root, commits } = setup(2);
    const other = cloneOf(scratch, "other");
    writeFileSync(join(other, "n.txt"), "newer\n");
    git(other, ["commit", "-qam", "newer"]);
    git(other, ["push", "-q", "origin", "HEAD:main"]);
    const tip = git(other, ["rev-parse", "HEAD"]);
    orphanRef(scratch, ORPHAN, hoursAgo(48));
    const last = commits[1] as string;
    const published = await publishExport({ root, bytes: exportOf(last), ...options });
    if ("refused" in published) throw new Error(published.refused);
    expect(published).toMatchObject({ orphans: [], unplaced: 1 });
    expect(published.unjudged).toContain(`this checkout does not hold ${tip}`);
    expect(remoteRefs(scratch)).toContain(`refs/squeal/${ORPHAN}`);
  });

  it("judges no orphan when the remote's default branch cannot be read", async () => {
    const { scratch, root, commits } = setup(1);
    git(scratch.remote, ["symbolic-ref", "HEAD", "refs/heads/absent"]);
    orphanRef(scratch, ORPHAN, hoursAgo(48));
    const published = await publishExport({
      root,
      bytes: exportOf(commits[0] as string),
      ...options,
    });
    if ("refused" in published) throw new Error(published.refused);
    expect(published).toMatchObject({ orphans: [], unplaced: 1 });
    expect(published.unjudged).toBe("origin names no default branch");
    expect(remoteRefs(scratch)).toContain(`refs/squeal/${ORPHAN}`);
  });
});

describe("an incomplete walk judges no orphan (review 0.1.784 B2)", () => {
  it("keeps the ref of a retained ancestor the walk limit leaves out", async () => {
    const scratch = scratchRemote();
    scratches.push(scratch);
    git(scratch.remote, ["config", "uploadpack.allowFilter", "true"]);
    const root = join(scratch.dir, "long") as AbsolutePath;
    mkdirSync(root);
    git(root, ["init", "-q", "-b", "main"]);
    const count = 100_001;
    const stream: string[] = [];
    for (let i = 1; i <= count; i++) {
      const from = i > 1 ? `from :${i - 1}\n` : "";
      stream.push(
        `commit refs/heads/main\nmark :${i}\ncommitter t <t@t> ${1_700_000_000 + i} +0000\ndata 0\n${from}\n`,
      );
    }
    execFileSync("git", ["fast-import", "--quiet"], { cwd: root, input: stream.join("") });
    const tip = git(root, ["rev-parse", "main"]);
    const first = git(root, ["rev-list", "--max-parents=0", "main"]);
    // The remote shares the checkout's objects instead of receiving 100,001 commits.
    writeFileSync(
      join(scratch.remote, "objects", "info", "alternates"),
      `${join(root, ".git", "objects")}\n`,
    );
    git(scratch.remote, ["update-ref", "refs/heads/main", tip]);
    git(root, ["remote", "add", "origin", scratch.remote]);
    git(root, ["fetch", "-q", "origin"]);
    orphanRef(scratch, first, hoursAgo(48));
    const published = await publishExport({
      root,
      bytes: exportOf(tip),
      ...options,
      keep: count,
    });
    if ("refused" in published) throw new Error(published.refused);
    expect(published).toMatchObject({ deleted: [], orphans: [], unplaced: 1 });
    expect(published.unjudged).toBe(`walking ${tip}'s history stopped at 100000 commits`);
    expect(remoteRefs(scratch)).toContain(`refs/squeal/${first}`);
  }, 120_000);

  it("keeps every ref when the walk fails", async () => {
    const { scratch, root } = setup(1);
    const tree = git(root, ["mktree"]);
    const broken = execFileSync(
      "git",
      ["hash-object", "-t", "commit", "-w", "--literally", "--stdin"],
      {
        cwd: root,
        input: `tree ${tree}\nparent ${"1".repeat(40)}\nauthor t <t@t> 0 +0000\ncommitter t <t@t> 0 +0000\n\nbroken\n`,
        encoding: "utf8",
      },
    ).trim();
    orphanRef(scratch, ORPHAN, hoursAgo(48));
    const published = await publishExport({ root, bytes: exportOf(broken), ...options });
    if ("refused" in published) throw new Error(published.refused);
    expect(published).toMatchObject({ deleted: [], orphans: [], unplaced: 1 });
    expect(published.unjudged).toContain(`walking ${broken}'s history failed`);
    expect(remoteRefs(scratch)).toContain(`refs/squeal/${ORPHAN}`);
  });
});

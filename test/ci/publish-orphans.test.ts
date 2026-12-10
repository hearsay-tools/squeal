import { execFileSync } from "node:child_process";
import { chmodSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { publishExport } from "../../src/core/ci/publish.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import {
  cloneWith,
  exportOf,
  git,
  remoteRefs,
  type Scratch,
  scratchRemote,
} from "../shared/remote.js";
import { hoursAgo, NOW, orphanRef, recordRemote, undatedRef } from "./orphan-remote.js";

/*
 * Spec 018 D13 as amended 2026-12-10 (row 018-87): the push that prunes
 * beyond `--keep` also deletes each ref off the published commit's
 * first-parent line whose results commit is older than 24 hours. The age
 * comes from the results commits alone: no export blob crosses the wire.
 * A young ref, one without a readable date, and every ref of a shallow
 * checkout stay.
 */

const scratches: Scratch[] = [];
afterEach(() => {
  vi.unstubAllEnvs();
  for (const s of scratches.splice(0)) s.cleanup();
});

function setup(commits: number, { filter = true } = {}) {
  const scratch = scratchRemote();
  scratches.push(scratch);
  git(scratch.remote, ["config", "uploadpack.allowFilter", String(filter)]);
  return { scratch, ...cloneWith(scratch, "ci", commits) };
}

/** Starts recording after the setup's own fetches. */
function record(scratch: Scratch) {
  const recorder = recordRemote(scratch);
  for (const [name, value] of Object.entries(recorder.env)) vi.stubEnv(name, value);
  return recorder;
}

const options = { remote: "origin", prefix: "refs/squeal", now: NOW };
const OLD = "a".repeat(40);
const YOUNG = "b".repeat(40);
const UNDATED = "c".repeat(40);

describe("squeal ci publish prunes orphan refs (018 D13, 2026-12-10)", () => {
  it("deletes an orphan older than 24 h in the --keep push, keeps young, undated and kept main refs", async () => {
    const { scratch, root, commits } = setup(4);
    for (const sha of commits.slice(0, 3)) {
      const done = await publishExport({ root, bytes: exportOf(sha), keep: 100, ...options });
      expect(done).not.toHaveProperty("refused");
    }
    orphanRef(scratch, OLD, hoursAgo(25));
    orphanRef(scratch, YOUNG, hoursAgo(23));
    undatedRef(scratch, UNDATED);
    const recorder = record(scratch);
    const last = commits[3] as string;
    const published = await publishExport({ root, bytes: exportOf(last), keep: 2, ...options });
    if ("refused" in published) throw new Error(published.refused);

    expect(published.deleted).toEqual([commits[1], commits[0]]);
    expect(published.orphans).toEqual([OLD]);
    expect(published.failed).toEqual([]);
    expect(published.unplaced).toBe(2);
    expect(published.unjudged).toBeUndefined();
    expect(remoteRefs(scratch)).toEqual(
      [commits[2], last, YOUNG, UNDATED].map((sha) => `refs/squeal/${sha}`).sort(),
    );
    // One push: the new ref, the --keep deletions and the orphan's.
    expect(recorder.pushes()).toEqual([
      [
        `refs/squeal/${OLD} deleted`,
        `refs/squeal/${commits[0]} deleted`,
        `refs/squeal/${commits[1]} deleted`,
        `refs/squeal/${last} updated`,
      ].sort(),
    ]);
    // The orphans' results commits and trees came; no export blob did.
    const sent = recorder.sent();
    expect(sent.packs).toBe(1);
    expect(sent.blob).toBe(0);
    expect(sent.commit).toBe(2);
  });

  it("changes nothing in the checkout: no config, no ref, no object of the orphans", async () => {
    const { scratch, root, commits } = setup(1);
    const before = git(root, ["config", "--local", "--list"]);
    const result = orphanRef(scratch, OLD, hoursAgo(48));
    record(scratch);
    const published = await publishExport({
      root,
      bytes: exportOf(commits[0] as string),
      keep: 100,
      ...options,
    });
    expect(published).toMatchObject({ orphans: [OLD], unplaced: 0 });
    expect(git(root, ["config", "--local", "--list"])).toBe(before);
    expect(git(root, ["for-each-ref", "--format=%(refname)", "refs/squeal"])).toBe("");
    expect(() => git(root, ["cat-file", "-e", result])).toThrow();
  });

  it("deletes no orphan from a shallow checkout and fetches nothing to date them", async () => {
    const { scratch, commits } = setup(3);
    const root = join(scratch.dir, "shallow") as AbsolutePath;
    execFileSync("git", ["clone", "-q", "--depth", "1", `file://${scratch.remote}`, root]);
    orphanRef(scratch, OLD, hoursAgo(48));
    const recorder = record(scratch);
    const last = commits[2] as string;
    const published = await publishExport({ root, bytes: exportOf(last), keep: 1, ...options });
    if ("refused" in published) throw new Error(published.refused);
    expect(published).toMatchObject({ shallow: true, orphans: [], deleted: [], unplaced: 1 });
    expect(remoteRefs(scratch)).toContain(`refs/squeal/${OLD}`);
    expect(recorder.sent().packs).toBe(0);
  });

  it("keeps every orphan, and fetches nothing, when the remote offers no blob-free fetch", async () => {
    const { scratch, root, commits } = setup(1, { filter: false });
    orphanRef(scratch, OLD, hoursAgo(48));
    const recorder = record(scratch);
    const published = await publishExport({
      root,
      bytes: exportOf(commits[0] as string),
      keep: 100,
      ...options,
    });
    if ("refused" in published) throw new Error(published.refused);
    expect(published.orphans).toEqual([]);
    expect(published.unplaced).toBe(1);
    expect(published.unjudged).toContain("blob-free");
    expect(remoteRefs(scratch)).toContain(`refs/squeal/${OLD}`);
    expect(recorder.sent().packs).toBe(0);
  });

  it("does not count dates from a fetch whose own connection offered no filter (review 0.1.784 S1)", async () => {
    const { scratch, root, commits } = setup(1);
    orphanRef(scratch, OLD, hoursAgo(48));
    const recorder = record(scratch);
    // A git on the PATH that turns filtering off on the remote after the listing, as the fetch starts.
    const bin = join(scratch.dir, "bin");
    mkdirSync(bin);
    const real = execFileSync("sh", ["-c", "command -v git"], { encoding: "utf8" }).trim();
    writeFileSync(
      join(bin, "git"),
      `#!/bin/sh\ncase " $* " in *" fetch "*"--filter=blob:none"*) "${real}" -C "${scratch.remote}" config uploadpack.allowFilter false ;; esac\nexec "${real}" "$@"\n`,
    );
    chmodSync(join(bin, "git"), 0o755);
    vi.stubEnv("PATH", `${bin}:${process.env.PATH}`);
    const published = await publishExport({
      root,
      bytes: exportOf(commits[0] as string),
      keep: 100,
      ...options,
    });
    if ("refused" in published) throw new Error(published.refused);
    expect(published).toMatchObject({ orphans: [], unplaced: 1 });
    expect(published.unjudged).toBe(
      "their age cannot be read: origin stopped offering blob-free fetches during the fetch",
    );
    expect(remoteRefs(scratch)).toContain(`refs/squeal/${OLD}`);
    // git 2.43 cannot make the fetch fail instead: the blob came, and only its date went unused.
    expect(recorder.sent().blob).toBe(1);
  });

  it("keeps every orphan without a clock", async () => {
    const { scratch, root, commits } = setup(1);
    orphanRef(scratch, OLD, hoursAgo(48));
    const recorder = record(scratch);
    const { now: _, ...clockless } = options;
    const published = await publishExport({
      root,
      bytes: exportOf(commits[0] as string),
      keep: 100,
      ...clockless,
    });
    expect(published).toMatchObject({ orphans: [], unplaced: 1 });
    expect(recorder.sent().packs).toBe(0);
  });
});

describe("squeal ci publish refuses a pull request run (018 D13, 2026-12-10)", () => {
  it.each(["pull_request", "pull_request_target"])(
    "refuses %s before it reads the export",
    async (event) => {
      const { scratch, root, commits } = setup(1);
      const refused = await publishExport({
        root,
        bytes: exportOf(commits[0] as string),
        keep: 100,
        event,
        ...options,
      });
      expect(refused).toHaveProperty("refused");
      expect((refused as { refused: string }).refused).toContain(event);
      expect(remoteRefs(scratch)).toEqual([]);
    },
  );
});

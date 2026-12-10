import { execFileSync } from "node:child_process";
import {
  chmodSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { git, type Scratch } from "../shared/remote.js";

/*
 * Spec 018 D13 as amended 2026-12-10 (row 018-87): a scratch remote that
 * holds orphan results refs and records what it sends and receives. Every
 * pack its upload-pack sends is kept (`uploadpack.packObjectsHook`, which
 * git reads only from protected config; a local fetch clears `GIT_CONFIG_*`
 * for its upload-pack, so the hook comes from a global config file), and
 * every push's updates are logged by a `post-receive` hook.
 */

const HOUR_MS = 3_600_000;
export const NOW = 1_800_000_000_000;
export const hoursAgo = (hours: number) => NOW - hours * HOUR_MS;

/**
 * A results commit made inside the remote, so no checkout holds its blob:
 * a random blob standing for the export, dated `createdAt`, under
 * `refs/squeal/<sha>`. Its id.
 */
export function orphanRef(scratch: Scratch, sha: string, createdAt: number): string {
  const remote = scratch.remote;
  const bytes = Buffer.alloc(64 * 1024);
  for (let i = 0; i < bytes.length; i++) bytes[i] = (i * 7919 + sha.charCodeAt(i % 40)) & 0xff;
  const blob = execFileSync("git", ["hash-object", "-w", "--stdin"], { cwd: remote, input: bytes })
    .toString("utf8")
    .trim();
  const tree = execFileSync("git", ["mktree"], {
    cwd: remote,
    input: `100644 blob ${blob}\tsqueal-results.json.gz\n`,
  })
    .toString("utf8")
    .trim();
  const date = `${Math.floor(createdAt / 1000)} +0000`;
  const commit = execFileSync("git", ["commit-tree", tree, "-m", `Squeal results for ${sha}`], {
    cwd: remote,
    env: {
      ...process.env,
      GIT_AUTHOR_NAME: "Squeal",
      GIT_AUTHOR_EMAIL: "squeal@invalid",
      GIT_AUTHOR_DATE: date,
      GIT_COMMITTER_NAME: "Squeal",
      GIT_COMMITTER_EMAIL: "squeal@invalid",
      GIT_COMMITTER_DATE: date,
    },
  })
    .toString("utf8")
    .trim();
  git(remote, ["update-ref", `refs/squeal/${sha}`, commit]);
  return commit;
}

/** A ref whose target is a tree, not a commit: it has no date to read. */
export function undatedRef(scratch: Scratch, sha: string): void {
  const tree = execFileSync("git", ["mktree"], { cwd: scratch.remote, input: "" })
    .toString("utf8")
    .trim();
  git(scratch.remote, ["update-ref", `refs/squeal/${sha}`, tree]);
}

export interface Recorder {
  /** The environment that makes the remote keep each pack it sends. */
  readonly env: Readonly<Record<string, string>>;
  /** The pack hook, for a server that sets its own environment. */
  readonly hook: string;
  /** Objects of every pack sent so far, by type. */
  readonly sent: () => { packs: number; blob: number; commit: number; tree: number };
  /** Each push's updates as `<ref> <deleted|updated>` lines. */
  readonly pushes: () => string[][];
}

export function recordRemote(scratch: Scratch): Recorder {
  const packs = join(scratch.dir, "packs");
  mkdirSync(packs);
  const hook = join(scratch.dir, "keep-pack.sh");
  writeFileSync(hook, `#!/bin/sh\nout="${packs}/$$.pack"\n"$@" > "$out" && cat "$out"\n`);
  chmodSync(hook, 0o755);
  const log = join(scratch.dir, "pushes.log");
  const receive = join(scratch.remote, "hooks", "post-receive");
  writeFileSync(receive, `#!/bin/sh\n{ cat; echo "--"; } >> "${log}"\n`);
  chmodSync(receive, 0o755);
  const global = join(scratch.dir, "global.gitconfig");
  writeFileSync(global, `[uploadpack]\n\tpackObjectsHook = ${hook}\n`);
  return {
    env: { GIT_CONFIG_GLOBAL: global },
    hook,
    sent: () => {
      const counts = { packs: 0, blob: 0, commit: 0, tree: 0 };
      for (const name of readdirSync(packs).filter((n) => n.endsWith(".pack"))) {
        counts.packs += 1;
        const pack = join(packs, name);
        const idx = pack.replace(/pack$/, "idx");
        if (!existsSync(idx)) execFileSync("git", ["index-pack", pack], { cwd: packs });
        const listed = execFileSync("git", ["verify-pack", "-v", idx], {
          cwd: packs,
          encoding: "utf8",
        });
        for (const line of listed.split("\n")) {
          const type = line.split(" ")[1];
          if (type === "blob" || type === "commit" || type === "tree") counts[type] += 1;
        }
      }
      return counts;
    },
    pushes: () => {
      if (!existsSync(log)) return [];
      return readFileSync(log, "utf8")
        .split("--\n")
        .filter((block) => block.trim() !== "")
        .map((block) =>
          block
            .trim()
            .split("\n")
            .map((line) => {
              const [, to, ref] = line.split(" ");
              return `${ref} ${/^0+$/.test(to ?? "") ? "deleted" : "updated"}`;
            })
            .sort(),
        );
    },
  };
}

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import {
  RUNTIME_DESCRIPTOR_ASSET,
  type RuntimeReleaseDescriptor,
} from "../src/harness/codex/runtime-release/descriptor.js";
import { RELEASE_REPOSITORY as repo } from "../src/harness/codex/runtime-release/release.js";
import { prepareRelease } from "./prepare-release.js";

// 032-1170. Only the release owner calls this after the human, review, exact
// CI and tag gates (process 6a). A partial upload must never become latest.
type Options = Parameters<typeof prepareRelease>[0] & { notes: string };
type Asset = { name: string; state: string; digest: string };
export function publishRelease(options: Options, gh: (args: string[]) => string) {
  const { commit, notes } = options;
  if (!notes.trim()) throw Error("include the reviews in the release notes");
  const out = resolve(options.cwd ?? process.cwd(), options.out);
  const verified = prepareRelease({ ...options, verify: true });
  const { releaseTag: tag, version }: RuntimeReleaseDescriptor = JSON.parse(
    readFileSync(join(out, RUNTIME_DESCRIPTOR_ASSET), "utf8"),
  );
  const assets = Array.from(verified.matchAll(/^([0-9a-f]{64}) {2}(\S+)$/gm), ([, sha, name]) => ({
    name: String(name),
    digest: `sha256:${sha}`,
  }));
  if (assets.length !== 11) throw Error("expected the complete stable Rust release");
  function checkTag() {
    if (gh(["api", `repos/${repo}/commits/${tag}`, "--jq", ".sha"]).trim() !== commit)
      throw Error(`${tag} does not name ${commit} on GitHub`);
  }
  checkTag();
  gh([
    "release",
    "create",
    tag,
    "-R",
    repo,
    "--verify-tag",
    "--draft",
    "--title",
    `squeal ${version}`,
    "--notes",
    notes,
    ...assets.map((a) => join(out, a.name)),
  ]);
  const draft = JSON.parse(
    gh(["release", "view", tag, "-R", repo, "--json", "databaseId,isDraft,tagName"]),
  );
  if (draft.isDraft !== true || draft.tagName !== tag || !Number.isSafeInteger(draft.databaseId))
    throw Error(`expected a draft for ${tag}`);
  const uploaded: Asset[] = JSON.parse(
    gh(["api", `repos/${repo}/releases/${draft.databaseId}/assets`]),
  );
  if (
    uploaded.length !== assets.length ||
    !assets.every((a) =>
      uploaded.some((u) => u.name === a.name && u.state === "uploaded" && u.digest === a.digest),
    )
  )
    throw Error(`incomplete or changed assets; inspect draft ${tag}, nothing published`);
  checkTag();
  return gh(["release", "edit", tag, "-R", repo, "--draft=false", "--latest", "--verify-tag"]);
}

if (process.argv[1] !== undefined && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const string = { type: "string" } as const;
  const {
    values: { publish, commit, bundles, out, notes },
  } = parseArgs({
    options: {
      publish: { type: "boolean" },
      commit: string,
      bundles: string,
      out: string,
      notes: string,
    },
  });
  if (!publish || !commit || !bundles || !out || !notes)
    throw Error(
      "usage: publish-release --publish --commit <sha> --bundles <dir> --out <prepared dir> --notes <reviews>",
    );
  console.log(
    publishRelease({ commit, bundles, out, notes }, (args) =>
      execFileSync("gh", args, { encoding: "utf8" }),
    ),
  );
}

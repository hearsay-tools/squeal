import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { publishExport } from "../../src/core/ci/publish.js";
import {
  cloneWith,
  exportOf,
  git,
  remoteRefs,
  type Scratch,
  scratchRemote,
} from "../shared/remote.js";
import { type HttpRemote, httpRemote } from "./http-remote.js";
import { hoursAgo, NOW, orphanRef, recordRemote } from "./orphan-remote.js";

/*
 * Spec 018 D13 as amended 2026-12-10 (row 018-87): the orphans' dates are
 * read from a scratch repository, which must reach the remote with the
 * credentials the checkout has. An Actions checkout keeps its token in the
 * repository's config or in a file an `includeIf` names (`actions/checkout`
 * v6); a stricter job hands it only to the publish step as `GIT_CONFIG_*`
 * variables. The remote here answers only that token.
 */

const TOKEN = `AUTHORIZATION: basic ${Buffer.from("x-access-token:t0ken").toString("base64")}`;
const OLD = "a".repeat(40);

const scratches: Scratch[] = [];
const servers: HttpRemote[] = [];
afterEach(async () => {
  vi.unstubAllEnvs();
  for (const s of servers.splice(0)) await s.close();
  for (const s of scratches.splice(0)) s.cleanup();
});

async function setup() {
  const scratch = scratchRemote();
  scratches.push(scratch);
  git(scratch.remote, ["config", "uploadpack.allowFilter", "true"]);
  const made = cloneWith(scratch, "ci", 1);
  const server = await httpRemote(scratch.dir, TOKEN.slice("AUTHORIZATION: ".length));
  servers.push(server);
  git(made.root, ["remote", "set-url", "origin", `${server.url}remote.git`]);
  orphanRef(scratch, OLD, hoursAgo(48));
  const recorder = recordRemote(scratch);
  for (const [name, value] of Object.entries(recorder.env)) vi.stubEnv(name, value);
  return { scratch, server, recorder, ...made };
}

const options = { remote: "origin", prefix: "refs/squeal", keep: 100, now: NOW };

describe("orphan dates reach the remote with the checkout's credentials (018 D13, 2026-12-10)", () => {
  it("uses a token an includeIf file holds, as actions/checkout v6 keeps it", async () => {
    const { scratch, server, recorder, root, commits } = await setup();
    const credentials = join(scratch.dir, "credentials.gitconfig");
    writeFileSync(credentials, `[http "${server.url}"]\n\textraheader = ${TOKEN}\n`);
    git(root, ["config", `includeIf.gitdir:${join(root, ".git")}.path`, credentials]);
    const before = git(root, ["config", "--local", "--list"]);
    const published = await publishExport({
      root,
      bytes: exportOf(commits[0] as string),
      ...options,
    });
    expect(published).toMatchObject({ orphans: [OLD], unplaced: 0, failed: [] });
    expect(remoteRefs(scratch)).toEqual([`refs/squeal/${commits[0]}`]);
    expect(recorder.sent()).toMatchObject({ packs: 1, blob: 0, commit: 1 });
    expect(git(root, ["config", "--local", "--list"])).toBe(before);
  });

  it("uses a token handed to the step as GIT_CONFIG_* variables, after the ones it has", async () => {
    const { scratch, server, recorder, root, commits } = await setup();
    vi.stubEnv("GIT_CONFIG_COUNT", "2");
    vi.stubEnv("GIT_CONFIG_KEY_0", "squeal-test.unrelated");
    vi.stubEnv("GIT_CONFIG_VALUE_0", "x");
    vi.stubEnv("GIT_CONFIG_KEY_1", `http.${server.url}.extraheader`);
    vi.stubEnv("GIT_CONFIG_VALUE_1", TOKEN);
    const published = await publishExport({
      root,
      bytes: exportOf(commits[0] as string),
      ...options,
    });
    expect(published).toMatchObject({ orphans: [OLD], unplaced: 0, failed: [] });
    expect(remoteRefs(scratch)).toEqual([`refs/squeal/${commits[0]}`]);
    expect(recorder.sent()).toMatchObject({ packs: 1, blob: 0, commit: 1 });
  });

  it("uses the README's credential helper, handed to the publish step", async () => {
    const { scratch, recorder, root, commits } = await setup();
    vi.stubEnv("SQUEAL_TOKEN", "t0ken");
    vi.stubEnv("GIT_CONFIG_COUNT", "1");
    vi.stubEnv("GIT_CONFIG_KEY_0", "credential.helper");
    vi.stubEnv(
      "GIT_CONFIG_VALUE_0",
      '!f() { echo username=x-access-token; echo "password=$SQUEAL_TOKEN"; }; f',
    );
    const published = await publishExport({
      root,
      bytes: exportOf(commits[0] as string),
      ...options,
    });
    expect(published).toMatchObject({ orphans: [OLD], unplaced: 0, failed: [] });
    expect(remoteRefs(scratch)).toEqual([`refs/squeal/${commits[0]}`]);
    expect(recorder.sent()).toMatchObject({ packs: 1, blob: 0, commit: 1 });
  });

  it("lets a step's header override an empty local reset, as git's own order does (review 0.1.784 S2)", async () => {
    const { scratch, server, recorder, root, commits } = await setup();
    git(root, ["config", `http.${server.url}.extraheader`, ""]);
    vi.stubEnv("GIT_CONFIG_COUNT", "1");
    vi.stubEnv("GIT_CONFIG_KEY_0", `http.${server.url}.extraheader`);
    vi.stubEnv("GIT_CONFIG_VALUE_0", TOKEN);
    const published = await publishExport({
      root,
      bytes: exportOf(commits[0] as string),
      ...options,
    });
    expect(published).toMatchObject({ orphans: [OLD], unplaced: 0, failed: [] });
    expect(JSON.stringify(published)).not.toContain("t0ken");
    expect(remoteRefs(scratch)).toEqual([`refs/squeal/${commits[0]}`]);
    expect(recorder.sent()).toMatchObject({ packs: 1, blob: 0, commit: 1 });
  });
});

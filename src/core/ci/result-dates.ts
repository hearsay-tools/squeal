import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { isAbsolute, join, resolve } from "node:path";
import { failureOf, gitCall, textOf } from "../shared/git.js";
import { refOf } from "../shared/refs.js";
import type { AbsolutePath, EpochMs } from "../types/common.js";
import { ownMap } from "./own-map.js";

/*
 * Spec 018 D13 as amended 2026-12-10 (row 018-87): when the results commits
 * of refs `squeal ci publish` cannot place were made, read without their
 * export blobs (about 4 MB each) and without touching the checkout.
 *
 * The checkout is not a partial clone, and `git fetch --filter` would make
 * it one. So the commits are fetched into a scratch bare repository under
 * the temp directory, with `--filter=blob:none`: a results commit has no
 * parent and its tree one file, so the fetch brings one commit and one tree
 * per ref. The scratch repository reaches the remote with the checkout's
 * URL and the checkout's own `http.*` and `credential.*` settings, includes
 * followed (where `actions/checkout` leaves its token), handed over as
 * `GIT_CONFIG_*` variables before those the process already has, which are
 * given again after them: git reads a repository's config before the
 * command's, so a step's own header still overrides a local reset (review
 * 0.1.784 S2). No credential is written to disk.
 *
 * A server that does not offer `filter` sends the blobs anyway with only a
 * warning, and git 2.43 has no option that makes such a fetch fail. So the
 * capability is read first from a listing's packet trace, and nothing is
 * fetched without it; the fetch's own trace is read too, and when its
 * connection did not offer `filter` (review 0.1.784 S1), its dates are not
 * used. That second check cannot stop the download; it only keeps the refs.
 */

/** The remote's name inside the scratch repository. */
const SCRATCH_REMOTE = "squeal";
/** Where the scratch repository keeps the fetched refs. */
const DATED = "refs/dated";
/** Local git work in the scratch repository and the checkout. */
const LOCAL_TIMEOUT_MS = 30_000;
/** The checkout's settings the scratch repository needs to reach the remote. */
const CREDENTIAL_KEYS = "^(http|credential)\\.";

export interface DateRequest {
  readonly root: AbsolutePath;
  readonly remote: string;
  readonly prefix: string;
  /** By the commit its ref names, the results commit the remote listed. */
  readonly refs: ReadonlyMap<string, string>;
  readonly timeoutMs: number;
  /** The network environment (`networkEnv`). */
  readonly env: Readonly<Record<string, string>>;
}

/**
 * By the commit a ref names, its results commit's committer date. A ref is
 * left out when its date cannot be read: the target is not a commit, or it
 * changed since the listing. `{ unread }` names why none could be read.
 */
export type ResultDates = ReadonlyMap<string, EpochMs> | { readonly unread: string };

/** Never throws. */
export async function resultDates(request: DateRequest): Promise<ResultDates> {
  if (request.refs.size === 0) return new Map();
  let scratch: string;
  try {
    scratch = mkdtempSync(join(tmpdir(), "squeal-dates-"));
  } catch (error) {
    return { unread: `cannot make a scratch repository: ${(error as Error).message}` };
  }
  try {
    return await datesIn(scratch as AbsolutePath, request);
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

async function datesIn(scratch: AbsolutePath, request: DateRequest): Promise<ResultDates> {
  const { root, prefix, refs, timeoutMs } = request;
  const checkout = (args: readonly string[]) =>
    gitCall(root, args, { timeoutMs: LOCAL_TIMEOUT_MS });
  const url = textOf(await checkout(["ls-remote", "--get-url", request.remote]));
  if (url === null || url === "") return { unread: `cannot read ${request.remote}'s URL` };
  const format = textOf(await checkout(["rev-parse", "--show-object-format"])) ?? "sha1";
  const settings = await checkoutSettings(root);
  const repo = join(scratch, "repo.git") as AbsolutePath;
  const made = await gitCall(scratch, ["init", "-q", "--bare", `--object-format=${format}`, repo], {
    timeoutMs: LOCAL_TIMEOUT_MS,
  });
  if (made.code !== 0) return { unread: `cannot make a scratch repository: ${failureOf(made, 0)}` };

  const env = {
    ...request.env,
    ...configEnv([[`remote.${SCRATCH_REMOTE}.url`, remoteUrl(root, url)], ...settings]),
    GIT_NO_LAZY_FETCH: "1",
  };
  const shas = [...refs.keys()];
  const trace = join(scratch, "listing.trace");
  const listing = await gitCall(
    repo,
    ["ls-remote", SCRATCH_REMOTE, refOf(prefix, shas[0] as string)],
    { timeoutMs, env: { ...env, GIT_TRACE_PACKET: trace } },
  );
  if (listing.code !== 0) {
    return { unread: `cannot reach ${request.remote}: ${failureOf(listing, timeoutMs)}` };
  }
  if (!offersFilter(trace)) return { unread: `${request.remote} offers no blob-free fetch` };

  const fetchTrace = join(scratch, "fetch.trace");
  const fetched = await gitCall(
    repo,
    [
      "fetch",
      "--quiet",
      "--no-tags",
      "--filter=blob:none",
      SCRATCH_REMOTE,
      ...shas.map((sha) => `+${refOf(prefix, sha)}:${DATED}/${sha}`),
    ],
    { timeoutMs, env: { ...env, GIT_TRACE_PACKET: fetchTrace } },
  );
  if (fetched.code !== 0) {
    return { unread: `cannot fetch the results commits: ${failureOf(fetched, timeoutMs)}` };
  }
  if (!offersFilter(fetchTrace)) {
    return { unread: `${request.remote} stopped offering blob-free fetches during the fetch` };
  }
  const listed = textOf(
    await gitCall(
      repo,
      ["for-each-ref", "--format=%(objectname) %(refname) %(committerdate:unix)", DATED],
      { timeoutMs: LOCAL_TIMEOUT_MS, env },
    ),
  );
  if (listed === null) return { unread: "cannot read the results commits" };
  const dates = new Map<string, EpochMs>();
  for (const line of listed.split("\n")) {
    const [oid, ref, seconds] = line.split(" ");
    const sha = ref?.slice(DATED.length + 1);
    if (sha === undefined || oid !== refs.get(sha) || !/^\d+$/.test(seconds ?? "")) continue;
    dates.set(sha, (Number(seconds) * 1000) as EpochMs);
  }
  return dates;
}

/**
 * The checkout's own `http.*` and `credential.*` settings, includes
 * followed: `actions/checkout` puts its token there, either in the
 * repository's config or in a file an `includeIf` names.
 */
async function checkoutSettings(root: AbsolutePath): Promise<Array<[string, string]>> {
  const answer = await gitCall(
    root,
    ["config", "--local", "--includes", "--null", "--get-regexp", CREDENTIAL_KEYS],
    { timeoutMs: LOCAL_TIMEOUT_MS },
  );
  if (answer.code !== 0) return [];
  const settings: Array<[string, string]> = [];
  for (const entry of answer.stdout.toString("utf8").split("\0")) {
    const at = entry.indexOf("\n");
    if (at > 0) settings.push([entry.slice(0, at), entry.slice(at + 1)]);
  }
  return settings;
}

/**
 * `GIT_CONFIG_*` variables for `entries` followed by those the process
 * already has, so the process's own win where git keeps the last value.
 */
function configEnv(entries: ReadonlyArray<readonly [string, string]>): Record<string, string> {
  const all = [...entries, ...processConfig()];
  return ownMap([
    ["GIT_CONFIG_COUNT", String(all.length)],
    ...all.flatMap(([key, value], i) => [
      [`GIT_CONFIG_KEY_${i}`, key] as const,
      [`GIT_CONFIG_VALUE_${i}`, value] as const,
    ]),
  ]);
}

/** The process's own `GIT_CONFIG_COUNT` entries, in order. */
function processConfig(): Array<readonly [string, string]> {
  const count = Number(process.env.GIT_CONFIG_COUNT ?? "0");
  if (!Number.isInteger(count) || count <= 0) return [];
  const entries: Array<readonly [string, string]> = [];
  for (let i = 0; i < count; i++) {
    entries.push([
      process.env[`GIT_CONFIG_KEY_${i}`] ?? "",
      process.env[`GIT_CONFIG_VALUE_${i}`] ?? "",
    ]);
  }
  return entries;
}

/** A relative path names a directory from the checkout; anything else is used as it is. */
function remoteUrl(root: AbsolutePath, url: string): string {
  const local = !/^[a-z][a-z0-9+.-]*:\/\//i.test(url) && !/^[^/]+:/.test(url);
  return local && !isAbsolute(url) ? resolve(root, url) : url;
}

/** Whether the server's protocol v2 `fetch` capability names `filter`. */
function offersFilter(trace: string): boolean {
  let text: string;
  try {
    text = readFileSync(trace, "utf8");
  } catch {
    return false;
  }
  return /packet:\s+\S+< fetch=([^\n]*)/.exec(text)?.[1]?.split(" ").includes("filter") === true;
}

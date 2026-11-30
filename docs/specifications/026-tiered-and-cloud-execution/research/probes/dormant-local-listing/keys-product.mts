// Throwaway probe for row 026-63 follow-up (see README.md). Computes keys with
// Squeal's OWN modules (installedDependencies, dependencyKeys, encodeSegment,
// keyFromSegments, Listings, gitEntryByKind), loaded from SQUEAL_SRC (a Squeal
// checkout's `src`, run with that checkout's tsx). Opens a store COPY read-only.
//
// usage: SQUEAL_SRC=<squeal>/src tsx keys-product.mts <store-copy> <worktree-root>
//          <environments.json> <files.json> [<closures.json>]
//   environments.json: what the runner host's environment() answered (ENV_DUMP)
//   files.json: refs to key from their stored closure
//   closures.json: closure() answers (CLOSURE_DUMP) for some of them: their walked packages
//
// Per file: `stored` = key from the stored closure paths with `of(undefined)`
// (what bootstrap.ts keys a stored closure with); `walked` = the same paths with
// `of(closure.packages)` (what a walk gives); each compared with this worktree's
// `test_file_keys` key and looked up in `results`.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { readFileSync, realpathSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";

const src = process.env.SQUEAL_SRC;
if (src === undefined) throw new Error("SQUEAL_SRC is not set");
const { installedDependencies } = await import(join(src, "core/keys/environment.js"));
const { dependencyKeys } = await import(join(src, "core/keys/dependencies.js"));
const { encodeSegment, keyFromSegments } = await import(join(src, "core/keys/check-key.js"));
const { Listings, gitEntryByKind, listedDirectory } = await import(join(src, "core/keys/observed.js"));

const [store, root, envFile, filesFile, closuresFile] = process.argv.slice(2);
const db = new DatabaseSync(store, { readOnly: true });
const wt = createHash("sha256").update(realpathSync(root)).digest("hex").slice(0, 16);
const environments: any[] = JSON.parse(readFileSync(envFile, "utf8"));
const refs: { project: string; path: string }[] = JSON.parse(readFileSync(filesFile, "utf8"));
const closures: any[] = closuresFile === undefined ? [] : JSON.parse(readFileSync(closuresFile, "utf8"));
const closureOf = new Map(closures.map((c) => [`${c.testFile.project}\0${c.testFile.path}`, c]));

// The hash source: the index's blob ids, untracked files, then any other present file's bytes.
const git = (...a: string[]) => execFileSync("git", ["-C", root, ...a], { encoding: "utf8", maxBuffer: 1 << 28 });
const blobs = new Map<string, string | null>();
for (const line of git("ls-files", "-s", "-z").split("\0")) {
  const m = /^\d+ ([0-9a-f]+) \d\t(.*)$/s.exec(line);
  if (m) blobs.set(m[2], m[1]);
}
const others = git("ls-files", "--others", "--exclude-standard", "-z").split("\0").filter(Boolean);
const listed = [...blobs.keys(), ...others];
function blobOf(p: string): string | null {
  if (blobs.has(p)) return blobs.get(p) ?? null;
  let h: string | null = null;
  try {
    const bytes = readFileSync(join(root, p));
    h = createHash("sha1").update(`blob ${bytes.length}\0`).update(bytes).digest("hex");
  } catch {}
  blobs.set(p, h);
  return h;
}
const listings = new Listings(() => listed, root);
const hashOf = gitEntryByKind(root, (p: string) => {
  const dir = listedDirectory(p);
  return dir !== null ? listings.hashOf(dir) : (blobOf(p) ?? undefined);
});

const out: any = { worktreeId: wt, projects: {}, files: [] };
const deps = new Map<string, any>();
for (const env of environments) {
  const projectRoot = env.root ? join(root, env.root) : root;
  const installed = await installedDependencies(projectRoot, root);
  const keys = dependencyKeys(installed, env.packages);
  deps.set(env.project, keys);
  const storedEnv = db.prepare("SELECT hash FROM worktree_environment_hashes WHERE worktree_id = ? AND project = ?").get(wt, env.project) as any;
  const descriptor = storedEnv === undefined ? {} : JSON.parse((db.prepare("SELECT descriptor FROM environments WHERE hash = ?").get(storedEnv.hash) as any).descriptor);
  const opaqueEnv = (env.packages?.builtins ?? []).filter((b: string) => ["child_process", "worker_threads", "module", "cluster"].includes(b));
  out.projects[env.project] = {
    graph: installed.graph === null ? "none" : "present",
    note: installed.note,
    environmentPackages: env.packages === undefined ? "none" : { imports: env.packages.imports.length, opaqueBuiltins: opaqueEnv },
    branch: keys.environment === installed.fingerprint ? "whole fingerprint (no per-file segment)" : "scoped (per-file packages)",
    ofUndefined: keys.of(undefined) === "" ? '""' : keys.of(undefined).startsWith("whole:") ? "whole:<fingerprint>" : "other",
    environmentInputMatchesStore: keys.environment === descriptor.installedDependencies,
  };
}

const qPaths = db.prepare("SELECT closure_paths FROM test_files WHERE project = ? AND path = ?");
const qOwn = db.prepare("SELECT key FROM test_file_keys WHERE worktree_id = ? AND project = ? AND path = ?");
const qEnv = db.prepare("SELECT hash FROM worktree_environment_hashes WHERE worktree_id = ? AND project = ?");
const qRes = db.prepare("SELECT count(*) AS n FROM results WHERE key = ?");
const tally: any = {};
for (const ref of refs) {
  const row = qPaths.get(ref.project, ref.path) as any;
  const env = qEnv.get(wt, ref.project) as any;
  const keys = deps.get(ref.project);
  if (row === undefined || env === undefined || keys === undefined) continue;
  const paths: string[] = JSON.parse(row.closure_paths);
  const segments = paths.map((p) => encodeSegment(p, hashOf(p) ?? null));
  const own = (qOwn.get(wt, ref.project, ref.path) as any)?.key ?? null;
  const stored = keyFromSegments(env.hash, ref, segments, keys.of(undefined));
  const t = (tally[ref.project] ??= { keyed: 0, storedEqualsOwn: 0, storedHasResults: 0, hasListing: 0, listingStoredEqualsOwn: 0 });
  t.keyed++;
  const listing = paths.some((p) => p.endsWith("/"));
  if (listing) t.hasListing++;
  if (stored !== own) (out.mismatches ??= []).push(ref);
  if (stored === own) {
    t.storedEqualsOwn++;
    if (listing) t.listingStoredEqualsOwn++;
  }
  if ((qRes.get(stored) as any).n > 0) t.storedHasResults++;
  const closure = closureOf.get(`${ref.project}\0${ref.path}`);
  if (closure !== undefined) {
    const walked = keyFromSegments(env.hash, ref, segments, keys.of(closure.packages));
    const segOf = (s: string) => (s === "" ? '""' : s.startsWith("whole:") ? "whole:<fingerprint>" : "per-file packages hash");
    out.files.push({
      ...ref,
      listing,
      storedSegment: segOf(keys.of(undefined)),
      walkedSegment: segOf(keys.of(closure.packages)),
      opaqueBuiltins: (closure.packages?.builtins ?? []).filter((b: string) => ["child_process", "worker_threads", "module", "cluster"].includes(b)),
      storedEqualsOwn: stored === own,
      walkedEqualsOwn: walked === own,
      packagesJsonBytes: closure.packages === undefined ? 0 : Buffer.byteLength(JSON.stringify(closure.packages)),
    });
  }
}
out.tally = tally;
process.stdout.write(`${JSON.stringify(out, null, 1)}\n`);

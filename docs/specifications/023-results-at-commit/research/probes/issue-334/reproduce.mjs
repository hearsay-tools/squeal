import { strict as assert } from "node:assert";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { registerHooks } from "node:module";
import { cpus, loadavg, tmpdir } from "node:os";
import { join } from "node:path";

const load = loadavg()[0];
const cpuCount = cpus().length;
console.log(JSON.stringify({ node: process.version, load, cpuCount }));
if (load > cpuCount) {
  console.log("SKIPPED: one-minute load exceeds CPU count");
  process.exit(0);
}

// These replacements prohibit cleanup and avoid taking a real repository lock.
const stubs = new Map([
  ["/src/core/checkout/checkout.ts", `
    export async function withCheckoutLock(_dir, body) { return body(); }
    export function removeTree() { throw Error("unexpected removeTree"); }
    export function stopRecordedGroup() { throw Error("unexpected process stop"); }
  `],
  ["/src/core/checkout/left-under.ts", `
    export function endLeftUnder() { throw Error("unexpected process scan"); }
    export function leftUnderNote() { throw Error("unexpected process note"); }
  `],
]);
registerHooks({
  resolve(specifier, context, next) {
    if (specifier.startsWith(".") && specifier.endsWith(".js") && context.parentURL) {
      const candidate = new URL(specifier.slice(0, -3) + ".ts", context.parentURL);
      if (existsSync(candidate)) return next(candidate.href, context);
    }
    return next(specifier, context);
  },
  load(url, context, next) {
    for (const [suffix, source] of stubs) {
      if (url.endsWith(suffix)) return { format: "module", source, shortCircuit: true };
    }
    return next(url, context);
  },
});

const { sweepCheckouts } = await import("../../../../../../src/core/checkout/sweep.ts");
const { commitFolderName, commitIdentity } = await import("../../../../../../src/core/checkout/commit-identity.ts");
const { writeMarker } = await import("../../../../../../src/core/checkout/marker.ts");
const { cacheCheckoutsDir } = await import("../../../../../../src/core/checkout/location.ts");
const scratch = mkdtempSync(join(tmpdir(), "squeal-issue-334-"));
try {
  const commonDir = join(scratch, "repo", ".git");
  mkdirSync(commonDir, { recursive: true });
  const dir = cacheCheckoutsDir(join(scratch, "cache", "squeal", "checkouts"), commonDir);
  const commit = "a".repeat(40);
  const fingerprint = "b".repeat(16);
  const folder = join(dir, commitFolderName(commit, fingerprint));
  const tree = join(folder, "tree");
  mkdirSync(tree, { recursive: true });
  writeFileSync(join(tree, "left.txt"), "retained tree contents\n");
  writeFileSync(join(folder, "user-file.txt"), "mine\n");
  const marker = {
    v: 1, owner: { pid: 2147483647, startTime: null, pidNamespace: null },
    commit, fingerprint, commonDir, createdAt: 0,
  };
  writeMarker(folder, marker);
  const foreign = join(dir, "another-repository");
  mkdirSync(join(foreign, "tree"), { recursive: true });
  writeMarker(foreign, { ...marker, commonDir: join(scratch, "other", ".git") });
  assert.equal(commitIdentity(tree), null);
  const notes = [];
  const note = (text) => notes.push(text);
  const counts = [];
  for (let attempt = 0; attempt < 3; attempt++) {
    const before = notes.length;
    const removed = await sweepCheckouts({ commonDir, dirs: [dir], note });
    assert.equal(removed.length, 0);
    counts.push(notes.length - before);
  }
  assert.deepEqual(counts, [1, 1, 1]);
  assert.equal(new Set(notes).size, 1);
  assert.equal(readFileSync(join(folder, "user-file.txt"), "utf8"), "mine\n");
  assert.equal(readFileSync(join(tree, "left.txt"), "utf8"), "retained tree contents\n");
  console.log(JSON.stringify({ warningsPerSweep: counts, total: notes.length, unique: new Set(notes).size, foreignRepositoryWarnings: notes.filter((text) => text.includes(foreign)).length, retainedFilesUnchanged: true }));
  console.log(notes[0].replaceAll(scratch, "<fixture>"));
  console.log("REPRODUCED at the source seam: repeated unchanged warning in one process");
} finally {
  rmSync(scratch, { recursive: true, force: true });
}

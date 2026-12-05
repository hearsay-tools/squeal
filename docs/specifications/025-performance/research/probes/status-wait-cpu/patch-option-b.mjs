// Throwaway probe (row 025-47), option B: `unkeyedPath` reads the five
// listing facts it uses (testFilesListed, remoteState, runnerPartPending,
// refinedRevision, revision) as `headerWith` reads them, without the
// worktree's states. Usage: node patch-option-b.mjs <bundle> <out bundle>
import { readFileSync, writeFileSync } from "node:fs";

const [src, out] = process.argv.slice(2);
let text = readFileSync(src, "utf8");
// The same line is in \`listingOutage\` too: patch only the one after unkeyedPath's stat check.
const call = 'return { kind: "unlisted-name" };\n  const header2 = readHeader(store, worktreeId, void 0, keys);';
if (text.split(call).length !== 2) throw new Error("expected one readHeader call in unkeyedPath");
text = text.replace(call, 'return { kind: "unlisted-name" };\n  const header2 = listingFactsProbe(store, worktreeId, keys);');
const fn = `function listingFactsProbe(store, worktreeId, keys) {
  const latest = store.revisions.latest(worktreeId);
  const revision = latest?.number ?? 0;
  const refinedRevision = readRefined(store, worktreeId);
  const awaiting = readInstallWait(store, worktreeId) !== null;
  const last = store.checkpoints.lastCompletedFull(worktreeId);
  return {
    revision,
    refinedRevision,
    runnerPartPending: !covers(refinedRevision, revision),
    testFilesListed: keys.length > 0 || (!awaiting && last !== null),
    ...dormantField(store, worktreeId),
  };
}
function unkeyedPath(`;
text = text.replace("function unkeyedPath(", fn);
writeFileSync(out, text);
console.log(`wrote ${out}`);

// Throwaway probe (research high-fanout-unrun-and-remote-refusal). Read-only.
// For each commit an agent made in a worktree (a new HEAD between two watch
// revisions; its time from `git show`), how long today's lane-wide catch-up
// wait still held after the commit (120 s after the last revision before it,
// when no revision came in between), and how soon the next revision came:
// what ending the wait at the commit would gain, and whether an edit then
// came within 120 s (where a run started at the commit could be replaced).
// Usage: node commits.mjs <store> <since ISO> <git dir>
import { execFileSync } from "node:child_process";
import { DatabaseSync } from "node:sqlite";
const [store, sinceIso, gitDir] = process.argv.slice(2);
const db = new DatabaseSync(store, { readOnly: true });
const since = Date.parse(sinceIso);
const ws = db.prepare("select worktree_id w from revisions where trigger='watch' and created_at >= ? and worktree_id <> 'b7555ac0d0f19f40' group by 1 having count(*) >= 5").all(since).map((r) => r.w);
const rows = [];
for (const w of ws) {
  const revs = db.prepare("select number, created_at at, head from revisions where worktree_id=? and trigger='watch' and created_at >= ? order by number").all(w, since);
  for (let i = 1; i < revs.length; i++) {
    const a = revs[i - 1], b = revs[i];
    if (!a.head || !b.head || a.head === b.head) continue;
    let ct;
    try { ct = Number(execFileSync("git", ["--git-dir", gitDir, "show", "-s", "--format=%ct", b.head], { encoding: "utf8" }).trim()) * 1000; } catch { continue; }
    if (!(ct > a.at && ct <= b.at)) continue; // a commit made between the two revisions
    const held = Math.max(0, a.at + 120_000 - ct);
    rows.push({ w: w.slice(0, 8), held: Math.round(held / 1000), nextEdit: Math.round((b.at - ct) / 1000) });
  }
}
for (const r of rows) console.log(JSON.stringify(r));
const held = rows.filter((r) => r.held > 0);
console.log(JSON.stringify({ commits: rows.length, stillHeldAtCommit: held.length, heldSeconds: held.map((r) => r.held).sort((x, y) => x - y), editWithin120sOfCommit: rows.filter((r) => r.nextEdit < 120).length }));

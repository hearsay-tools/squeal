// Throwaway probe for row 026-63 follow-up (see README.md): splits the files whose stored-closure key differs
// from the worktree's own key by whether the stored list's writer holds the same key (same list) or not.
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
const [store, wt, keysFile] = process.argv.slice(2);
const db = new DatabaseSync(store, { readOnly: true });
const j = JSON.parse(readFileSync(keysFile, "utf8"));
const q = db.prepare("SELECT key FROM test_file_keys WHERE worktree_id=? AND project=? AND path=?");
const w = db.prepare("SELECT updated_by FROM test_files WHERE project=? AND path=?");
let sameList = 0, otherList = 0;
for (const r of j.mismatches ?? []) {
  const own = q.get(wt, r.project, r.path)?.key;
  const by = w.get(r.project, r.path).updated_by;
  if (by === wt || q.get(by, r.project, r.path)?.key === own) sameList++; else otherList++;
}
console.log(JSON.stringify({ tally: j.tally, mismatches: (j.mismatches ?? []).length, writerAtSameKey: sameList, writerAtOtherKey: otherList }));

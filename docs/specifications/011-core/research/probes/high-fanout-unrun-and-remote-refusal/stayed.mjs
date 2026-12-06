// Throwaway probe (research high-fanout-unrun-and-remote-refusal). Read-only.
// For each "refused a run whose tree stayed different at X after one resend"
// line in daemon logs, the "tree differs at Y; sending again" line of the
// attempt before (the last such line of the same remote before X's own,
// which is logged at X's millisecond). X within Y: the paths differed on both
// attempts. X apart from Y: the refusal names paths no earlier attempt sent.
// Logs interleave tiers of different lanes, so a pairing is a best guess.
// Usage: node stayed.mjs <log>...
import { readFileSync } from "node:fs";
import { basename } from "node:path";
import { DatabaseSync } from "node:sqlite";
// Optional: STORE=<store.sqlite> also asks whether a watch revision of the
// worktree changed a refused path between the attempt before and the refusal
// (+3 s for the watcher): a local edit during the retried attempt.
const db = process.env.STORE ? new DatabaseSync(process.env.STORE, { readOnly: true }) : null;
const editedIn = (w, from, to, paths) => {
  if (!db) return null;
  const rows = db.prepare("select changes from revisions where worktree_id=? and created_at between ? and ?").all(w, from, to);
  if (rows.length === 0 && db.prepare("select count(*) n from revisions where worktree_id=?").get(w).n === 0) return "no revisions kept";
  const changed = new Set(rows.flatMap((r) => JSON.parse(r.changes).map((c) => c.path)));
  return paths.some((p) => changed.has(p)) ? "edited" : "not edited";
};
const listOf = (s) => s.replace(/ and \d+ more$/, "").split(", ").map((x) => x.trim());
const out = { edits: {}, refusals: 0, noEarlierResend: 0, allNew: 0, someNew: 0, allSeen: 0, versions: {} };
for (const file of process.argv.slice(2)) {
  const lines = readFileSync(file, "utf8").split("\n");
  const w = basename(file).replace(/^daemon-|\.log$/g, "");
  let version = "?";
  const resends = []; // [ms, remote, paths]
  for (const line of lines) {
    const v = line.match(/squeal daemon: .*?\b(0\.1\.\d+)\b/);
    if (v && /started|version|stack/.test(line)) version = v[1];
    const at = line.slice(0, 24);
    let m = line.match(/remote (\S+): tree differs at (.*); sending again$/);
    if (m) { resends.push([at, m[1], listOf(m[2])]); continue; }
    m = line.match(/remote (\S+): refused a run whose tree stayed different at (.*) after one resend/);
    if (!m) continue;
    out.refusals++;
    out.versions[version] = (out.versions[version] ?? 0) + 1;
    const x = listOf(m[2]);
    // Its own "sending again" at the same ms names X; the attempt before is the one earlier.
    const earlier = resends.filter(([t, r, ps]) => r === m[1] && !(t === at && ps.join() === x.join()));
    const prev = earlier.at(-1);
    if (!prev) { out.noEarlierResend++; continue; }
    const seen = new Set(prev[2]);
    const fresh = x.filter((p) => !seen.has(p));
    const kind = fresh.length === x.length ? "allNew" : fresh.length > 0 ? "someNew" : "allSeen";
    out[kind]++;
    const e = editedIn(w, Date.parse(prev[0]), Date.parse(at) + 3000, x);
    if (e !== null) out.edits[`${kind} ${e}`] = (out.edits[`${kind} ${e}`] ?? 0) + 1;
  }
}
console.log(JSON.stringify(out));

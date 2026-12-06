// Throwaway probe (research high-fanout-unrun-and-remote-refusal). Read-only.
// Files per minute of a worktree's runs before T, by run size: summed run wall,
// and the union of the runs' intervals (overlapping runs counted once), and the
// first-to-last span. Usage: node throughput.mjs <store> <worktree> <T ISO>
import { DatabaseSync } from "node:sqlite";
const [store, w, tIso] = process.argv.slice(2);
const db = new DatabaseSync(store, { readOnly: true });
const T = Date.parse(tIso);
const runs = db.prepare("select started_at s, ended_at e, json_array_length(test_files) n, test_files f from runs where worktree_id=? and ended_at is not null").all(w);
const group = (label, rs) => {
  if (rs.length === 0) return;
  const files = rs.reduce((a, r) => a + r.n, 0);
  const wall = rs.reduce((a, r) => a + (r.e - r.s), 0) / 1000;
  const iv = rs.map((r) => [r.s, r.e]).sort((a, b) => a[0] - b[0]);
  let union = 0, cs = iv[0][0], ce = iv[0][1];
  for (const [s, e] of iv.slice(1)) { if (s > ce) { union += ce - cs; cs = s; ce = e; } else ce = Math.max(ce, e); }
  union = (union + ce - cs) / 1000;
  const span = (Math.max(...rs.map((r) => r.e)) - Math.min(...rs.map((r) => r.s))) / 1000;
  console.log(`${label}: ${rs.length} runs, ${files} files; summed wall ${wall.toFixed(0)} s (${(files / wall * 60).toFixed(0)}/min); union ${union.toFixed(0)} s (${(files / union * 60).toFixed(0)}/min); span ${span.toFixed(0)} s (${(files / span * 60).toFixed(0)}/min)`);
};
const vitest = (r) => !/"(root:test:unit|test:unit)"/.test(r.f);
group("vitest runs of 4 files before T", runs.filter((r) => r.s < T && r.n === 4 && vitest(r)));
group("vitest runs of any size before T", runs.filter((r) => r.s < T && vitest(r)));
group("vitest runs of 100+ files after T", runs.filter((r) => r.s >= T && r.n >= 100 && vitest(r)));

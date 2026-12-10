// Build per-PR push table: each distinct head SHA, its runs, Vitest/browser job outcomes.
import fs from 'node:fs';
const dir = process.argv[2];
const runs = fs.readFileSync(`${dir}/pr-runs.jsonl`, 'utf8').trim().split('\n').map(JSON.parse);
const prs = fs.readFileSync(`${dir}/prs.jsonl`, 'utf8').trim().split('\n').map(JSON.parse);
const prOf = new Map(prs.map((p) => [p.branch, p]));
const jobsOf = (id) => { const f = `${dir}/jobs/${id}.jsonl`; return fs.existsSync(f) ? fs.readFileSync(f, 'utf8').trim().split('\n').filter(Boolean).map(JSON.parse) : []; };
const secs = (j) => (j.started_at && j.completed_at) ? (Date.parse(j.completed_at) - Date.parse(j.started_at)) / 1000 : 0;
const out = [];
const byBranch = Object.groupBy(runs, (r) => r.head_branch);
for (const [branch, rs] of Object.entries(byBranch)) {
  rs.sort((a, b) => Date.parse(a.created_at) - Date.parse(b.created_at));
  const pushes = [];
  for (const r of rs) {
    let p = pushes.find((x) => x.head === r.head_sha);
    if (!p) { p = { head: r.head_sha, runs: [] }; pushes.push(p); }
    const jobs = jobsOf(r.id);
    const attempts = [...new Set(jobs.map((j) => j.attempt))].sort();
    if (!attempts.length) p.runs.push({ id: r.id, attempt: r.run_attempt, created: r.created_at, conclusion: r.conclusion, vitest: 'none:0', browser: 'none:0', vitestMin: 0, browserMin: 0, vitestWallMax: 0, allMin: 0 });
    for (const a of attempts) {
      const js = jobs.filter((j) => j.attempt === a);
      const v = js.filter((j) => /^Vitest shard \d/.test(j.name));
      const b = js.filter((j) => /^Cockpit browser E2E shard \d/.test(j.name));
      const c = (xs) => Object.entries(Object.groupBy(xs, (j) => j.conclusion ?? 'none')).map(([k, l]) => `${k}:${l.length}`).join(',');
      p.runs.push({ id: r.id, attempt: a, created: r.created_at, conclusion: r.conclusion, vitest: c(v), browser: c(b),
        vitestMin: +(v.reduce((s, j) => s + secs(j), 0) / 60).toFixed(1), browserMin: +(b.reduce((s, j) => s + secs(j), 0) / 60).toFixed(1),
        vitestWallMax: Math.max(0, ...v.map(secs)), allMin: +(js.reduce((s, j) => s + secs(j), 0) / 60).toFixed(1) });
    }
  }
  const pr = prOf.get(branch);
  out.push({ branch, pr: pr?.number ?? null, state: pr?.state, merged: pr?.merged_at ?? null, base: pr?.base, firstRun: rs[0].created_at, pushes });
}
fs.writeFileSync(`${dir}/pushes.json`, JSON.stringify(out, null, 1));
const multi = out.filter((b) => b.pushes.length >= 2);
console.log('branches', out.length, 'multi-push', multi.length);
for (const b of multi.sort((a, b) => b.pushes.length - a.pushes.length).slice(0, 80)) {
  console.log(`#${b.pr} ${b.branch.slice(0, 40)} pushes=${b.pushes.length} first=${b.firstRun.slice(5, 16)} merged=${b.merged ? 'y' : 'n'} | ` + b.pushes.map((p) => p.runs.map((r) => `${r.conclusion?.[0] ?? '?'}${r.attempt > 1 ? 'a' + r.attempt : ''}[v ${r.vitest}]`).join('/')).join(' | ').slice(0, 300));
}

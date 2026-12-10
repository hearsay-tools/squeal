// Throwaway probe (ci-runner-savings): job and step categories shared by the probes.
export function jobCategory(n) {
  if (/^Vitest shard/.test(n)) return "vitest";
  if (/Cockpit browser E2E/.test(n)) return "e2e-browser";
  if (/^Unit tests \(/.test(n)) return "node-test";
  if (/Squeal|squeal/.test(n)) return "squeal-record-export";
  if (/^Build and package/.test(n)) return "build";
  if (/^(Typecheck|Check function complexity|Check new code clones|Check baseline growth)/.test(n)) return "typecheck-lint-gates";
  if (/^(Merge Vitest coverage|Report CRAP)/.test(n)) return "coverage-crap";
  if (/^Node 22 \(/.test(n)) return "node22-shards";
  if (/^Node 2[46] \((lint|version)/.test(n)) return "node24-26-lint-typecheck-version";
  if (/nightly/.test(n)) return "nightly";
  return "control-other";
}
export function stepCategory(s) {
  const n = s.name;
  if (/^(Post |Complete job)/.test(n)) return "post";
  if (/upload|download/i.test(n)) return "artifacts";
  if (/^(Set up job|Run actions\/checkout|Check out|Set up |Retry |Install |Run pnpm\/action-setup|Run actions\/setup-node|Run astral-sh|Cache |Fill |Pythons |Fetch PR selection base|Run \.\/\.github\/actions\/node-dist|Resolve|Run \/\.\/)/i.test(n)) return "setup";
  if (/^Run pnpm install|^Install pnpm dependencies|^Install dependencies/.test(n)) return "setup";
  if (/^Rerun |e2e-rerun/i.test(n)) return "in-job-rerun";
  return "work";
}

// The jobs API with filter=all lists, for attempt n > 1, a copy of every job that was not re-run,
// with the earlier attempt's timestamps. Keep only jobs that actually ran in their attempt.
export function dropCopies(jobs) {
  const seen = new Set();
  const out = [];
  for (const j of [...jobs].sort((a, b) => a.run_attempt - b.run_attempt)) {
    const k = `${j.name}\0${j.started_at}\0${j.completed_at}`;
    if (j.run_attempt > 1 && seen.has(k)) continue;
    seen.add(k);
    out.push(j);
  }
  return out;
}

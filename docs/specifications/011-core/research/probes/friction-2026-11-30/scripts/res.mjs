import { DatabaseSync } from 'node:sqlite';
const db = new DatabaseSync('copy/store.sqlite');
const [wt, needle] = process.argv.slice(2);
const checks = db.prepare("select id, kind, project, full_name from checks where test_path like ?").all('%' + needle);
console.log('checks', checks.length);
const ids = checks.map(c => c.id);
const q = db.prepare(`select check_id, outcome, revision, commit_sha, dirty, run_id, recorded_at from results where worktree_id=? and check_id in (${ids.map(()=>'?').join(',')}) order by recorded_at`);
const seen = new Map();
for (const r of q.all(wt, ...ids)) { const k = `${r.revision}|${r.run_id}|${r.outcome}`; seen.set(k, (seen.get(k) ?? { ...r, n: 0 })); seen.get(k).n++; }
for (const r of seen.values()) console.log(new Date(r.recorded_at).toISOString(), 'rev', r.revision, r.outcome, 'x' + r.n, 'commit', r.commit_sha?.slice(0,9), 'dirty', r.dirty, 'run', r.run_id.slice(0,8));
const ks = db.prepare(`select check_id, outcome, validity, pending_phase, observed_at, commit_sha, origin_kind, origin_worktree from known_states where worktree_id=? and check_id in (${ids.map(()=>'?').join(',')})`).all(wt, ...ids);
for (const k of ks) console.log('known', k.check_id, k.outcome, k.validity, k.pending_phase, k.observed_at && new Date(k.observed_at).toISOString(), k.commit_sha?.slice(0,9), k.origin_kind, k.origin_worktree);
const tfk = db.prepare("select * from test_file_keys where worktree_id=? and path like ?").all(wt, '%' + needle);
for (const t of tfk) console.log('key', t.project, t.revision, t.key?.slice(0,12), t.pending);
const tr = db.prepare(`select check_id, kind, from_outcome, to_outcome, revision, at from transitions where worktree_id=? and check_id in (${ids.map(()=>'?').join(',')}) order by at`).all(wt, ...ids);
for (const t of tr) console.log('transition', t.check_id, t.kind, t.from_outcome, '->', t.to_outcome, 'rev', t.revision, new Date(t.at).toISOString());

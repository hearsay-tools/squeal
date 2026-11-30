import { DatabaseSync } from 'node:sqlite';
const db = new DatabaseSync('copy/store.sqlite');
const [wt, from, to, needle] = process.argv.slice(2);
const rows = db.prepare('select id, revision, test_files, checkpoint_id, log_dir, started_at, ended_at, end_state from runs where worktree_id=? and started_at between ? and ? order by started_at').all(wt, Date.parse(from), Date.parse(to));
for (const r of rows) {
  let files; try { files = JSON.parse(r.test_files); } catch { files = r.test_files; }
  const list = Array.isArray(files) ? files.map(f => typeof f === 'string' ? f : (f.path ?? JSON.stringify(f))) : [];
  const idx = needle ? list.findIndex(f => f.includes(needle)) : -1;
  console.log(new Date(r.started_at).toISOString().slice(11,23), r.ended_at ? new Date(r.ended_at).toISOString().slice(11,23) : 'open', 'rev', r.revision, r.end_state, 'files', list.length, needle ? `named@${idx}` : '', r.id.slice(0,12), r.log_dir.replace(/.*\/runs\//,'runs/'), list.length <= 3 ? list.join(',') : list.slice(0,2).join(',') + ',...');
}

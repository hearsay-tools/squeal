import { DatabaseSync } from 'node:sqlite';
const db = new DatabaseSync('copy/store.sqlite');
const [wt, from, to] = process.argv.slice(2);
for (const r of db.prepare('select number, created_at, head, dirty, trigger, substr(changes,1,600) c from revisions where worktree_id=? and number between ? and ? order by number').all(wt, Number(from), Number(to)))
  console.log(r.number, new Date(r.created_at).toISOString(), r.head?.slice(0,10), 'dirty', r.dirty, r.trigger, r.c);

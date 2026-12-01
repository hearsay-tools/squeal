with live as (select id from worktrees where daemon_heartbeat_at > (strftime('%s','now')-600)*1000),
k as (select t.worktree_id, t.project, t.path, t.key from test_file_keys t join live on live.id = t.worktree_id where t.key is not null and t.pending is null limit 300)
select count(*) files,
 sum(exists(select 1 from results r where r.key = k.key)) with_results,
 (select count(*) from live) live_worktrees
from k

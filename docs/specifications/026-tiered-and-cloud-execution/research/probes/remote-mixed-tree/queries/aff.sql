select r.worktree_id, w.root, count(*) n, min(r.recorded_at) first, max(r.recorded_at) last, group_concat(distinct c.test_path) paths
from results r join failure_texts f on f.id=r.failure_id join checks c on c.id=r.check_id left join worktrees w on w.id=r.worktree_id
where r.recorded_at > 1796083200000 and r.outcome='fail' and (f.errors like '%session-rows%' or f.summary like '%session-rows%')
group by r.worktree_id

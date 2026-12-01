select c.id, c.project, c.test_path, c.kind, substr(c.full_name,1,90) name, r.outcome, r.revision, r.commit_sha, r.dirty, r.run_id, r.recorded_at, r.runner, r.key, substr(f.summary,1,200) summary
from checks c join results r on r.check_id=c.id left join failure_texts f on f.id=r.failure_id
where r.worktree_id='ecf0370e7e0d8c36' and (c.test_path in ('test/harness/codex/packaging/stability.test.ts','test/runner-host/remote/connect-process.test.ts','test/version-sensitive.test.ts','test/helpers/build-inputs.test.ts')) and r.outcome='fail'
order by r.recorded_at

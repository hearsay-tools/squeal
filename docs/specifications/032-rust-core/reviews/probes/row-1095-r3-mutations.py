"""The same four witnesses and removal of the new identity check. GitHub only."""
import json, os, pathlib, subprocess

root = pathlib.Path(os.environ['GITHUB_WORKSPACE'])
proc = root / 'rust/crates/squeal-ps/src/proc.rs'
model = root / 'rust/crates/squeal-ps/src/model/worktrees.rs'
original_proc = proc.read_text()
original_model = model.read_text()
results = []
try:
    for label, test in [
        ('always-held', 'worktrees::no_open_worktree_is_none'),
        ('always-free', 'worktrees::one_worktree_is_named_with_its_work'),
        ('unknown-held', 'worktrees::a_lock_that_cannot_be_told_gives_no_sum'),
        ('unknown-free', 'worktrees::a_lock_that_cannot_be_told_gives_no_sum'),
        ('identity-removed', 'worktrees::a_lock_of_another_file_is_not_this_worktrees'),
    ]:
        proc.write_text(original_proc)
        model.write_text(original_model)
        if label.startswith('always-'):
            start = original_proc.index('            let held = info')
            end = original_proc.index('            found.push((path, held));', start)
            value = 'true' if label == 'always-held' else 'false'
            proc.write_text(original_proc[:start] + f'            let held = Some({value});\n' + original_proc[end:])
        elif label.startswith('unknown-'):
            value = 'true' if label == 'unknown-held' else 'false'
            assert original_model.count('if held? {') == 1
            model.write_text(original_model.replace('if held? {', f'if held.unwrap_or({value}) {{'))
        else:
            check = 'let own = locks.iter().all(|l| inode_of(&l.file) == inode_of(&key));'
            assert original_proc.count(check) == 1
            proc.write_text(original_proc.replace(check, 'let own = true;'))
        command = ['nice', '-n', '10', 'cargo', 'test', '--locked', '-j', '4', '-p', 'squeal-ps', '--test', 'native', test, '--', '--exact', '--nocapture']
        with open(f'/tmp/review-r2/{label}.log', 'w') as log:
            run = subprocess.run(command, cwd=root/'rust', stdout=log, stderr=subprocess.STDOUT, timeout=180)
        result = {'mutation': label, 'test': test, 'exit': run.returncode}
        print(json.dumps(result), flush=True)
        results.append(result)
finally:
    proc.write_text(original_proc)
    model.write_text(original_model)
    pathlib.Path('/tmp/review-r2/mutations.json').write_text(json.dumps(results, indent=2))
assert len(results) == 5 and all(row['exit'] == 101 for row in results), results

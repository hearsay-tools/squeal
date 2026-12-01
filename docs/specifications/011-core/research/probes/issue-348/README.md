# Throwaway issue 348 probes

These scripts create tiny Git repositories and exercise a shipped Squeal runtime.
Run them only in a dedicated boat.dev sandbox. They are research, not product tests.
No dependency directory is committed.

Copy a retained Squeal runtime into the sandbox, then run:

```sh
bash probe.sh /path/to/runtime ordinary
python3 capture.py /tmp/issue-348.XXXXXX/.git/squeal/store.sqlite
bash probe.sh /path/to/runtime linked
python3 capture.py /tmp/issue-348.YYYYYY/.git/squeal/store.sqlite
```

The script prints the fixture directory. Collect each case before running the next:
`/tmp/issue-348-{before,after,old,why}.json` are overwritten. Each script invocation
stops its own daemon. Delete the sandbox after collecting evidence.

`ordinary.json` and `linked-clean.json` hold status snapshots and SQLite counts/run
lists. `linked-clean.txt` holds the clean linked run's stdout and stderr.
`linked-dirty-setup.txt` is excluded as clean-merge evidence: the first linked setup
used `node_modules/` in its ignore file, which did not ignore the dependency symlink.
The final script's `node_modules` pattern fixes that fixture mistake.

# Issue 381 throwaway probe

`probe.py` creates an independent temporary Git repository and store, with one
passing node:test file, a root `vite.config.ts`, and no installed dependencies.
It runs the installed Squeal 0.1.812 CLI, records the setup and validation output,
then removes the Vite config and repeats validation. Its `finally` block stops
only that repository's daemon and deletes the temporary repository.

Run from the Squeal checkout:

```sh
python3 docs/specifications/003-node-test-runner/research/probes/issue-381/probe.py
```

The default CLI is under `~/.codex/plugins/data/squeal-hearsay/versions/0.1.812/`.
Set `SQUEAL_CLI` to a different installed bundle if needed. No dependency install
or product-source edit is needed. The script skips if load1 exceeds CPU count.
This is a reproduction fixture, not a maintained regression test.

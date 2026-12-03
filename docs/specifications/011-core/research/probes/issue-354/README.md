# Issue 354 throwaway probe

This is a research fixture, not a product test. Run from the repository root:

```sh
python3 docs/specifications/011-core/research/probes/issue-354/probe.py
```

It uses the installed Codex Squeal launcher, makes a temporary Git repository
under this directory, commits only its fixture configuration, starts one local
daemon, and adds then edits one untracked node:test file four times. Each write
is followed by a named `status --wait 60000`. Finally it asks the `tests` group
for that path, stops its daemon, and removes its fixture. No dependencies are
installed. The ignored `local-results.txt` holds command output, with home paths
abbreviated. Recheck host load before running; do not run it above the CPU count.

The 2026-12-03 run used Squeal 0.1.741 and Node 26.13.0. Its result and boundaries
are in `docs/specifications/011-core/research/issue-354.md`. The recorded run used
a fixed `fixture/` directory, removed after its daemon stopped; the script now
creates a unique directory so reruns cannot reuse its results.

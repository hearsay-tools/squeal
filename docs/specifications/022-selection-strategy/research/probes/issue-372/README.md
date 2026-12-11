# Issue 372 throwaway replay

Run `python3 docs/specifications/022-selection-strategy/research/probes/issue-372/replay.py`
from the repository root. Read the host-load and resource rules first.

This is a Git-only fixture, not a browser or test run. It needs the existing
Squawk checkout at `~/projects/cezar`, its historical commit and export ref,
and the session's Squeal 0.1.795 command. It installs nothing. The nested Git
repository borrows read-only objects through alternates, writes its own index,
blobs and commits, and never modifies the source checkout. Each independent
child commit appends a comment to one reported file. No application checkout
or runtime environment is created.

`results.json` preserves the compact results of 2026-12-11. The generated
fixture and full selection manifests are ignored. The script's first attempt
completed selection but its summary reader used `name` instead of `project`;
the corrected script completed both cases. This was a probe error.

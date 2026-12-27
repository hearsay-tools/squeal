# Row 032-1066 review probes

These review-only probes run on disposable GitHub runners. `review.py` owns the
honesty matrix and records exact edit, hook and run end times. `packages.py`
mutates a real installed package between Stops and during one, then compares
stored key/outcome rows with a plain node:test run. `seccomp_openat2.c` denies
openat2 and prints a direct `EPERM` proof before exec, so the fallback path is
visible. `stop_cost.py` measures ordinary, post-edit and beside-running-pass
Stops.

The pilot is two rounds per version before the full matrix. Every FAIL/PASS
block is parsed independently (path, diagnostic value and confirmation marker).
Codex uses `PostToolUse`; linked `node_modules` installs are private per
version. Rest samples wait for no queued or running run. Raw rows are uploaded
before any summary.

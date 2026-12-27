# Issue 388 reproduction

- **Squeal version:** `/home/agent/.codex/plugins/data/squeal-hearsay/bin/squeal --version` returned `0.1.812`.
- **Host load:** `uptime` reported load average `17.43, 18.39, 14.32` at triage start (a later check was `20.26, 18.99, 14.72`); `nproc` reported `16` CPUs.
- **Exact commands:**
  - `/home/agent/.codex/plugins/data/squeal-hearsay/bin/squeal --version`
  - `uptime`
  - `nproc`
- **Verdict:** not reproduced, because the one-minute load average (17.43) exceeded the host CPU count (16), so the requested live reproduction was skipped.

No throwaway probe was run under `docs/specifications/011-core/research/probes/issue-388/` due to the load guard.

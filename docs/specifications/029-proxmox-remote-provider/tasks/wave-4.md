# Spec 029 Wave 4: row 029-10, the SSH wait's timing tests

Use /worker. Shape: repair, test-only. Standing model for this row: `antigravity` / `gemini-4-neon` / `high` (orchestrator 8e9f68fe, 2026-12-01).

**Outcome.** `test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts` stops failing on loaded CI runners: no real waiting decides an attempt count or the "late readiness" moment.

**Why it fails.** "consumes its full budget …" (deadline 350 ms) and "observes readiness late …" (600 ms) count attempts of `waitForSsh` against the real `Date.now()`. A runner that stalls ~350 ms gets one attempt where the test expects two (`expected 1 to be greater than 1`, CI 46665727218, 46673127629, 46664137543).

**Read.** The row 029-10 in `docs/board/active/029-proxmox-remote-provider.md`; `src/core/runner-host/remote/providers/bootstrap/ssh-ready.ts` (40 lines); `test/runner-host/remote/providers/bootstrap-ssh-ready-deadline.test.ts`, which already drives the same function on a test clock with `vi.mock` and `vi.spyOn(Date, "now")`.

**Owned file:** only `test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts`, plus your notes `docs/specifications/029-proxmox-remote-provider/tasks/029-10/notes.md`. Do not edit `src/`, the sibling test files, `docs/board/`, `package.json`, `plugins/*/dist`, `squeal.config.json` or `~/.config/squeal/remote.json`. Never run `pnpm run build`.

**Lead (coordinator's chosen shape: test-side virtual clock, no product change).** First edit: at the top of the file, `vi.mock` `ssh.js` so `sshRun` calls the real `sshRun` (the fake ssh process still runs) and then a per-test hook `afterProbe(result, options)` that advances a virtual clock; and `vi.mock` `bootstrap/timing.js` so `pause` calls a per-test hook that defaults to the real `pause`. In the converted tests, `vi.spyOn(Date, "now")` returns the virtual clock; a probe advances it by a cost the test picks (by `options.deadlineMs` when the probe timed out), a pause by its `ms`; restore mocks in `afterEach`. "Late readiness" writes `up` when the virtual clock crosses a moment inside the first pause.

Convert "rejects naming the destination …", "observes readiness late …", "consumes its full budget …" and "preserves the last real SSH error …". Pick numbers so every probe whose result matters gets a real kill window (`left`) of at least 5 s, except the hang test's deliberate timeout (≤ 1 s against a stub sleeping ≥ 30 s). Keep each B3 test's condition (first pause longer than the deadline) and keep or tighten every assertion: elapsed ≥ deadline now reads the virtual clock; never "at least 1 attempt". The first test and the abort test may stay on real time; say why in the notes.

**Done when:**
1. `timeout 300 pnpm exec vitest run test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts test/runner-host/remote/providers/bootstrap-ssh-ready-deadline.test.ts --maxWorkers=2` passes on the default Node and with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` prefixed.
2. B3 proof: replace `Math.min(wait, Math.floor(remaining / 2))` in `ssh-ready.ts` with `wait`; the two B3 tests fail; restore it (`git diff src` empty). Paste both outputs into the notes.
3. 20 runs in a row: `for i in $(seq 20); do timeout 300 pnpm exec vitest run <the file> --maxWorkers=2 || echo FAIL $i; done`, the count in the notes. No artificial CPU load.
4. `pnpm exec biome check <the file>` and `pnpm run typecheck` clean; `squeal status --wait 60000 <the file>` read.
5. One commit for the test, one for the notes. Every direct `vitest` run has a `timeout`.

If you find `waitForSsh` itself can make one attempt where its deadline allows two (a product defect), stop and tell the coordinator; do not fix `src/`.

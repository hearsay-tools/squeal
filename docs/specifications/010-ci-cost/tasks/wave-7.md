# Wave 7: delivery reliability

Read 010 D14 and status. Each row owns only its named files, plus `research/<row>.md` here for evidence. Test first. Leave product, board, version values, bundles and CI unchanged. Test-only work does not trigger a product benchmark. Heavy/repeated work on boat.dev only; no routine full suite. Preserve real assertions, test count, product budgets and fail on genuine regressions. Report a suspected product defect with evidence instead of hiding it. No pushes.

## 010-42 (repair, use /worker)

`test/runner-host/remote/providers/agent37-git-sync.test.ts`. Read ci-48808019481 in archived triage. Time operations, capture a slow case. Bound actual fixture work, preserve Git semantics. Twenty consecutive runs alongside representative suite load on boat including Node 22.19. Record load, times and test scope honestly, not a full-suite claim.

## 011-304 (repair, use /worker)

`test/daemon/handover-tier.test.ts` only. Read active 011-304. Instrument the one-successor case and check the claim/start assumptions before changing it. Preserve the race under test. Repeat on boat with Node 22.19 and 26. If the race is real, send the minimal reproduction and proposed product seam immediately. No product edit.

## 010-43 (repair, use /worker)

`test/harness/{,antigravity/,pi/,codex/}latency.test.ts` and a shared test helper if needed. Read hook-latency-fresh-worktree under archived triage. Compare first vs later on three quiet fresh boat worktrees. Only warm what a real session has warm, preserve cold coverage. Verify 20 fresh runs. If a slow first call is real, quantify and report it, no test workaround.

## 010-44 (repair, use /worker)

`test/daemon/commit-cap.test.ts` only. Inspect CI 48791283693 attempt 1 and probe the synchronization seam on boat. Replace nondeterministic setup only where warranted. Repeat with representative load on Node 22.19 and 26. Preserve all cap assertions.

## 010-45 (slice, use /worker)

Start at `scripts/check-version-bump.ts`; own it, `scripts/prepare-version*` and corresponding tests under `test/`. Add a repo-only command (no package script) preparing an explicit next patch version idempotently and checking it without mutation. Discover actual copies, integrate existing generation and check:version, catch stale install.sh and missing/malformed/mismatched copies. Reject accidental downgrade or dirty overwrite. Test on scratch trees, including fixed adapter exclusion. No git staging, push or publication. Report invocation early.

## 010-46 (survey, use /researcher)

Use `gh` read-only and `.github/workflows/ci.yml`. Measure recent main/candidate CI time, reruns, redundant work and proof reuse before/after 0.1.807. Include run IDs, selection and reproducible commands, no private data. Own only `research/010-46.md`.

## 010-47 (survey, use /researcher)

Challenge this plan against process 6/6a, real git and release scripts: local clone FIFO using atomic git refs or locked state under the git common dir; owner-bound advance/withdraw/recover, no expiry takeover, exact SHA gates, interop with live old coordinators. Release prep packages and verifies all three assets locally before publication, leaving external writes gated. Probe races in scratch repos. Recommend minimal design and decisive tests in `research/010-47.md` only. No remote writes.

010-42 scope clarification: also owns `test/runner-host/remote/providers/fake-ssh.ts`, suppress unused argument logging for that case only. Default stays on.

## 010-48 (slice, use /worker)

Own `scripts/landing-queue*.ts`, `test/landing-queue*.test.ts`. Implement the D14 clone-local CLI, not a push helper. Use a single atomic durable FIFO shared by linked worktrees (prefer a git private ref, compare-and-swap a validated blob with fresh generation, no replacement objects). Bind to actual Squawk session and unique ticket plus full candidate SHA. Idempotent join; show position, head owner, predecessor and next on handoff. Require matching owner, ticket and SHA for head check and withdrawal. Reject stale recovery: explicitly named ticket/owner/SHA only after operator confirmation, never timeout. Malformed state or ambiguous reads fail closed. Keep CLI small. Prove races with scratch linked worktrees, retries, stale ticket after rejoining and cancellation. No real queue changes. Send interface early.

## 010-49 (slice, use /worker)

Own `scripts/prepare-release*.ts`, `test/harness/prepare-release*.test.ts` (isolated: runtime fixture loads bundle hooks) and `scripts/package-codex-runtime.ts` for git replacement protection and checking complete, lossless paths before extraction (including names with tabs). Reuse packageCodexRuntime. Automate offline preparation and verification of install.sh, runtime and descriptor for one full SHA, matching root version and installer pin. Guard git replacements throughout. Verify again against the expected commit, not mutable manifest claims. Refuse existing outputs and unsafe paths. Print tag, asset names and digests for comparing with publication. No tags, hub changes, network or CI/review claim. Test wrong SHA, stale pin, symlinks, replace refs, partial output and tampering in scratch. Report interface early. 010-45 owns version logic; coordinate reuse through parent.

## 010-50 (repair, use /worker)

Own only `test/ci-shard.test.ts` and evidence. CI 49044213689, 49050313135, 49054429498, 49082121302, 49084844548 timed out at line 284. Probe Vitest list startup under real contention. Separate its bounded setup from comparison and report failure or timeout clearly. Keep real Vitest discovery, exact file equality and all guards, no blanket timeout. Verify under representative load on boat, 22.19 and 26.

## Independent review

Use /reviewer. Check the named candidate against 010 D14, process 5 to 6c and 032 D15. Try to break queue order, idempotency, exact version and asset verification, test isolation and guardrails. No publishing or live queue writes. 011-304 has evidence and a separate repair brief here, not the repair itself. Commit only `reviews/wave-7.md` in this spec.

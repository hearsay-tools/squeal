# Beta.4 fixes, round 2: FAIL 0d8f92500fdf69876c7fb5f65e4dff57943c66a0

**1 proven blocker, 2 notes, 0 nits.** R1 B1 resolved. B2 no longer aborts the writer, but a preserved TS child can still prevent a healthy sibling from starting the same session. Sent to the coordinator during review.

## Verification on the clean candidate

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD origin/main
0d8f92500fdf69876c7fb5f65e4dff57943c66a0
b967790f0619165882a27c3f27e88b806a2dbdd2
git diff --shortstat 19b0cea07603787cbecc88fecc360b60809f3913..HEAD: 3 files changed, 134 insertions(+), 23 deletions(-)
git diff --check origin/main..HEAD: exit 0
node -p 'require("./package.json").version': 0.1.812
sed -n '49p' install.sh: SQUEAL_VERSION=0.1.812
sh -n install.sh: exit 0
pnpm install --frozen-lockfile: Done in 153ms using pnpm v12.15.0
pnpm run lint: Checked 5528 files. No fixes applied. Found 3 warnings. Found 2 infos.
pnpm run typecheck; pnpm run build: both exit 0
git status --porcelain: empty before install, after build and after probes
squeal status --wait 60000 $(git diff --name-only origin/main..HEAD): revision 0, no daemon, no verdict
SQUEAL_BIN=<extracted bin/squeal> pnpm exec vitest run test/cli/update-cutover.test.ts -t 'keeps a real node:test pass'
Node 26.13.0: 1 passed, 5 skipped (9.03s); Node 22.19.0: 1 passed, 5 skipped (8.83s)
```

`gh run download 50664634190 -n squeal-linux-x64` (artifact `17382165814`), `pnpm exec tsx scripts/package-rust-bundle.ts --extract` and `sha256sum`: descriptor commit matched HEAD, archive `a105e94fd9676e62a4485a77eabb6d7b0e699d65445e8de4d568b0cd4d41baf8`, binary `a0b61f79f9661f82891dc3e07dedeabd65529ad8a83740d886a3b1d99ea64747`, `--version` `0.1.812`.

`gh run list --commit <HEAD>`: Rust release bundles `50664634190` and Private material `50664634205` passed. Rust `50664634204` and Rust parity `50664634171` in progress. No TS CI listed for the Rust-only push. No local full suite. Step 6c unverified: beta.3 `54bc41cd043ce9c21824f6bcbd0bb8b7f5e09855` vs HEAD, `@hooks` and `@contention` per R1. No job, owner or score in the board or brief.

## Blocker: B2 (proven), healthy main cannot resume with a preserved TS child

`rust/crates/squeal-daemon/src/consumers/departure.rs:40-55,127-144`: startup skips unrepresentable keys, but `session_keys` still collects every `Key::new` error across roots. Main startup/resume calls it in `lifecycle/open.rs:242` via `lifecycle/departure.rs:109`, then again for the sweep. The preserved row blocks a valid sibling's registration (032 goal 5, D15). `tests/consumers/legacy.rs:262` varies only the session ID and stops at the post-open snapshot.

Reproduced with the exact binary in a fresh Git repo with a node:test config and `git worktree add --detach` for A. Use TS `openStore` and `registerNow` at 10 with `squealVersion: "0.1.812"` on the real IDs: `same/main` on B and `same/line\nbreak` on A (literal LF in **agent_id**, accepted by `parseCodexInput`). Close TS. From B, run `SQUEAL_HOOK_DEBUG=1 bin/squeal hook codex session-start` with `{"cwd":"<absolute B root>","session_id":"same","hook_event_name":"SessionStart","source":"resume"}`.

- Exit 0, empty stdout, `squeal codex session-start hook: registration unavailable`. No B consumer. A's invalid child remains. Same failure on `startup` with LF, and `resume` with NUL in the agent ID.
- Changing only the agent ID to `line-break` or requesting session `control` on B produced `SQUEAL · registered at revision 0` and a B consumer. Also reproduced after an explicit `--serve-live` restart with R1's second ID.

**Next repair:** share the persisted-key filter with `session_keys` so both harness checks and sweep skip only unrepresentable identities. Keep strict native input, pin checks, transaction boundaries and SQL errors. Test linked same-session child plus valid main on startup and resume. Assert fresh generation within the 2 s hook budget and unchanged child, view and slot evidence. Re-review the new SHA with CI.

## What fits

Replayed `c42d09a76e:docs/specifications/032-rust-core/reviews/beta-4-fixes-r1.md` with `node --import tsx`, isolated HOME/runtime, real root B and A `0000000000000000`. Ran `bin/squeal --serve-live <repo>/.git` to the 480 ms limit, then reopened with TS. Counts are `[B,A]`.

- **B1:** `edits=[`, `view-mark=null`, `revision-registered=[`, `registered-keys=[` each gave `[0,0]`. Bad bytes matched by SQL hex, readable version slots and views cleared. B resumed in all four cases. On damaged A itself, the ordinary native writer still refused registration rather than replacing unknown evidence.
- **B2 writer:** LF, `same\0suffix` and empty sessions gave `[0,1]`. Adding a valid `same/main` on A and repeating startup preserved the invalid identity bytes, timestamps, view, version, edits and referenced snapshot by value. The valid rows retired. B resumed for all three.
- Private turn slot `null`, malformed turn map, non-object generation and harness maps each gave `[0,1]`. A held `BEGIN IMMEDIATE` caused exit 1, `database is locked`, `[1,1]`. SQL and I/O errors propagate by inspection; no disk fault injected.

## Should-fix notes

- **Proven, R1 S1:** `consumers/slots.rs:50-54` still fails decoding `CAST(x'ff' AS TEXT)` before JSON parsing. Both public edits and private turn gave exit 1, `[1,1]`. Not TS-produced JSON. Handle invalid text locally without hiding database errors.
- **Proven scan failure, plausible downstream impact:** `consumers/departure.rs:214-225` still constructs every expiry key strictly. An invalid preserved row makes `service/hooks/expiry.rs:47-51` abandon that pass. Apply the same persisted-key filter there and test expiry of a valid sibling. No expiry timing claim.

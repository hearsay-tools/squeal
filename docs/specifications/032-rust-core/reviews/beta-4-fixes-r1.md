# Beta.4 fixes, round 1: FAIL

**2 proven blockers, 2 should-fix notes, 0 nits.** Reviewed `b967790f0619165882a27c3f27e88b806a2dbdd2..19b0cea07603787cbecc88fecc360b60809f3913`. Both blockers went to the coordinator during review. Either can prevent every worktree in the clone from starting.

## Verification on the clean candidate

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD origin/main
19b0cea07603787cbecc88fecc360b60809f3913
b967790f0619165882a27c3f27e88b806a2dbdd2
git log --oneline origin/main..HEAD
19b0cea076 fix(update): default --prerelease to 0.2.0-beta.4
af51369022 fix(daemon): resume TypeScript worktrees after native cutover
git diff --stat origin/main..HEAD: 23 files changed, 459 insertions(+), 69 deletions(-)
git diff --check origin/main..HEAD: exit 0, no output
node -p 'require("./package.json").version': 0.1.812
sed -n '49p' install.sh: SQUEAL_VERSION=0.1.812
sh -n install.sh: exit 0
pnpm install --frozen-lockfile: resolved 325, reused 325, downloaded 0, added 325, done
pnpm run lint: Checked 5529 files in 1761ms. No fixes applied. Found 3 warnings. Found 2 infos.
pnpm run typecheck: tsrs --fast --noEmit, exit 0
pnpm run build: tsrs --fast -p tsconfig.build.json && pnpm run build:plugin, exit 0
git status --porcelain: empty before install, after build and after probes
squeal status --wait 60000 $(git diff --name-only origin/main..HEAD)
Revision: 0. Named test files have no verdict: no daemon is running.
```

Direct fallback with `SQUEAL_BIN` set to the extracted Linux x64 CLI from `gh run download 50663351749 -n squeal-linux-x64` (artifact `17381825084`). Descriptor commit matched HEAD. `sha256sum` matched archive `d673db7f025b1ca735c811f13574de60e7cbbf62cae56653a220037deae3c340` and binary `3718a9f9fe6c832d79c394091beeea758ad3b6c24e953ddb44185d2c925d12db`. `--version` printed `0.1.812`, not a release-stamped beta.

```text
pnpm exec vitest run test/cli/install-sh-rust.test.ts test/cli/install-sh.test.ts test/cli/install-sh-codex.test.ts test/cli/update-cutover.test.ts
Node v26.13.0: Test Files 4 passed (4), Tests 119 passed (119), 77.97s
PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH, same command:
Node v22.19.0: Test Files 4 passed (4), Tests 119 passed (119), 82.30s
```

`gh run list --commit 19b0cea07603787cbecc88fecc360b60809f3913`: Private material `50663351750`, Rust release bundles `50663351749` and Rust parity `50663355652` passed. CI `50663351795` and Rust `50663351702` in progress at inspection. Both Linux Cargo jobs passed. `gh api repos/{owner}/{repo}/actions/jobs/156330866362/logs` showed `ok` for the four `legacy_cleanup_*` cases, legacy metadata/history, expiry/resume and both prerelease asset tests. No local full suite.

Step 6c **unverified**: base `squeal--v0.2.0-beta.3` (`54bc41cd043ce9c21824f6bcbd0bb8b7f5e09855`) vs `19b0cea07603787cbecc88fecc360b60809f3913`, `@hooks` and `@contention` (ref, wt-3, wt-6, stress, store-7g-wt3). No beta.4 job, owner or score recorded in the supplied board/brief. Coordinator to record the actual boat.dev comparison and repeat on changed paths. Not a timing gate.

## Blockers

### B1 (proven): one unreadable public map aborts clone startup

`rust/crates/squeal-daemon/src/consumers/departure.rs:82-94`, `consumers/snapshots.rs:87`, `writer/database.rs:205-208`. `slots::all` returns `InvalidQuery` for malformed or non-object JSON. The private-map scan handles that locally. The public-map and snapshot passes propagate it after `delete_rows`. The immediate transaction rolls back, `Writers::open` fails and `service/mod.rs:350` never reaches Ready. Retrying repeats the failure. TS treats these maps as empty (`src/core/delivery/slots.ts:19-28`, `src/core/state/before-edits.ts:61-76`). This breaks 032 goal 5 and D15 even for a healthy sibling.

Reproduction for both blockers: `node --import tsx` with TS `openStore` in a fresh Git repo, `registerNow` at 10 for `same/main` on the real root ID and a second ID `0000000000000000`, `squealVersion: "0.1.812"`. Change only the second root as below, close TS, run `bin/squeal --serve-live <absolute-repo>/.git` with isolated HOME and runtime. Reopen with TS and count consumers by root. The 480 ms limit stopped the long-lived controls after commit. Each error exited on its own.

```text
variant on second root                         exit   remaining [real,second]
edits:... = [                                    1     [1,1]
view-mark:... = null                             1     [1,1]
revision-registered:... = [                      1     [1,1]
registered-keys:... = [                          1     [1,1]
LF in session ID only (B2)                       1     [1,1]
normal                                          limit  [0,0]
dev.consumer-turn:... = {"same\nmain":null}     limit  [0,1]
dev.consumer-turn:... = [                       limit  [0,1]
All five exits: squeal daemon: store.sqlite: Query is not read-only
```

Fix: isolate unreadable public rows in the migration. Preserve unknown bytes and unrelated evidence. Do not silently relax the normal native CAS reader or suppress SQL/I/O failures. Test all four families with a healthy sibling, repeat startup and confirm the sibling can register. Check resumption on the damaged root separately: skipping the bad row at startup does not make the normal slot reader tolerant.

### B2 (proven): a TS-accepted identity aborts the global scan

`consumers/departure.rs:40-49` collects every registration through `Key::new` before processing any worktree. `consumers/mod.rs:43-48` correctly forbids LF in native keys. But TS `parseCodexInput` (`src/harness/codex/input.ts:56`) and `registerNow` accepted and persisted `session_id = "line\nbreak"` with a literal LF. The observed `consumer-version` map was `{"line\nbreak\nmain":"0.1.812"}`. No malformed JSON or SQL edits required. That row alone causes the fifth failure above. A dormant worktree must not disable validation for the clone (032 goal 5, D15).

Fix: keep native identity validation strict. Isolate unrepresentable IDs during enumeration, without splitting, normalizing or deleting ambiguous slots. Propagate database failures. Add a TS-shaped mixed-root case and assert startup, healthy retirement and preservation of the rejected identity and its evidence.

## Should-fix

- **S1 (proven, hardening).** `consumers/departure.rs:60-63`, `consumers/slots.rs:51-53`: corrupt TEXT is not a JSON parse error. Setting a private turn map to `CAST(x'ff' AS TEXT)` in a mixed store gave exit 1, `invalid utf-8 sequence`, rather than the private-map skip. Not a normal TS encoding. Distinguish undecodable local evidence from an actual database failure and test byte preservation during B1.
- **S2 (proven ordering, plausible impact).** `writer/database.rs:205-208` commits retirement before `service/preflight.rs:92` decides launch eligibility. A real Codex resume with a fresh TS beat returned `registration unavailable` and no stdout, but the prior consumer was already gone. An empty socket similarly refused after cleanup. The fence protects launch, not TS registrations. The supported installers drain TS first, so this does not prove a live-writer overlap on confirmed cutover. Document that prerequisite and test it explicitly before allowing any undrained startup path.

## What fits and next inputs

- Only an initialized, existing, validated live Main writer retires rows. No changes to schema, keys, result records, snapshot reads or isolated scratch initialization. The three specified private maps protect a slot on presence, even null. Generation resolution, harness and turn checks stay separate. This is not a repair for loss of all three: a probe with only `dev.consumer-leave:` plus `leaving:` still retired the consumer under the stated three-map rule.
- A mixed-store probe retained native and parked snapshots by value: indices 1 and 2 with reversed property order both became 0. Another reference to legacy index 0 became 1. With an invalid retained index 9 the original array and all surviving indices stayed intact. TS reopened schema 1 and registered again. The dual-Node cutover checks cover launcher rollback and zero reruns, not restoration of discarded TS views or registration baselines.
- `hook codex session-start` with `source: resume`, all six notice keys and a stale TS socket produced registration text and a new generation. `untilStart` survived and the output named the stop. Freshness still uses the inclusive grace boundary. File identity, stop digest and Main rechecks remain in place. History never connects to the persisted path.
- Shell and Rust default to beta.4 for opt-in. Explicit versions still win, as does a valid prerelease installer stamp over the shell fallback. The stable TS reference (`reference/commands.json:726-730`) contains no prerelease default or generated beta example to update. `install.sh:39` is an explicit older pin, not a default.
- Repair B1 and B2 in startup enumeration/cleanup, keeping validation before mutation, one immediate transaction, no external waits and the 2 s session-start budget. Re-run the mixed-root and real resume probes, then independent delta review and exact-SHA CI. No installer change required for these blockers.

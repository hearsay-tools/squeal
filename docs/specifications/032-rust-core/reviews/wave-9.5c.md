# FAIL dfdcf2edba72f05f68e5c07a5864306bba471775

Wave 9.5c, `cand/032w9.5c`, `bfab4156ef..dfdcf2edba`, rows 032-297 through 032-300. **6 proven blockers, 0 should-fix, 0 nits.** The most serious failure is a successful reach on a machine another worktree has already claimed. Three exit paths, Git refresh diagnostics and macOS trust selection also need fixes.

## Verification

Clean candidate, `GIT_NO_REPLACE_OBJECTS=1`. Independent Linux checks on an isolated boat.dev checkout of the same commit, with the full-history checks in the review worktree. Output excerpts:

```text
git rev-parse HEAD                         dfdcf2edba72f05f68e5c07a5864306bba471775
git diff --stat bfab4156ef..HEAD           104 files changed, 14609 insertions(+), 17 deletions(-)
git diff --check bfab4156ef..HEAD          exit 0
git diff --name-only bfab4156ef..HEAD -- src plugins   (empty)
pnpm install --frozen-lockfile             exit 0, pnpm 12.15.0
pnpm run lint                              5490 files, no fixes, 3 warnings, 2 infos, exit 0
pnpm run typecheck                         exit 0
pnpm run build                             exit 0
git status --short                         (empty)
pnpm run check:board                       161 files, 330 open and Triage rows, ok
pnpm run check:private                     14609 added lines in 104 files over bfab4156ef12a59525eda597e0850f4b59d75440, ok
cd rust
~/.cargo/bin/cargo fmt --check             exit 0
~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings    exit 0
~/.cargo/bin/cargo tree --locked -p squeal-remote    host: 239 lines
  --target x86_64-unknown-linux-musl       239 lines
  --target aarch64-unknown-linux-musl      241 lines
  --target aarch64-apple-darwin            255 lines
grep -E 'openssl|native-tls|aws-lc-rs|tokio|reqwest|hyper' on each tree: no matches
~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote
Linux x64 Node 26.13.0  real TMPDIR        309 passed; 0 failed; 0 ignored; 23.26s
Linux x64 Node 26.13.0  symlink            309 passed; 0 failed; 0 ignored; 18.40s
Linux x64 Node 22.19.0  real TMPDIR        309 passed; 0 failed; 0 ignored; 15.30s
Linux x64 Node 22.19.0  symlink            309 passed; 0 failed; 0 ignored; 12.94s
```

- Fresh scratch `HOME` and temp directory per cell. The shallow copy had no merge-base for `check:private`. Both the default command and `pnpm run check:private bfab4156ef` passed locally. The local denylist was empty. Private material CI passed.
- `squeal status --wait 60000 $(git diff --name-only bfab4156ef..HEAD)` initially timed out. Repeat at revision 0: `test/policy/board-layout.test.ts` current, no known failures. No closure for Rust or the task brief. Worktree overall: 1 unknown of 2892. No full local Vitest suite. No benchmark: unshipped remote crate, no change to the running daemon, store, scheduler, harness hooks or delivery.
- `node node_modules/vitest/vitest.mjs run test/runner-host/remote/providers/{proxy,trust-cache,proxmox-tls,proxmox-inspecting-proxy,agent37-tunnel-close,agent37-proxy,agent37-git-sync}.test.ts test/runner-host/remote/machine-share.test.ts`: 8 files, 116 passed on Node 26.13.0. Separate scratch probes used `rustc --edition 2024` against the test build's rlibs and Node 26.13.0 against built `dist/core/runner-host/remote`. Loopback peers, placeholder credentials, temporary hooks and registries only. No live provider operations or user store.
- `gh run view <id> --json name,headSha,status,conclusion,attempt,jobs` on the exact SHA, attempt 1: Rust `49566731419` passed Ubuntu x64, Ubuntu ARM and macOS 26. Private material `49566731133` passed. **Rust parity `49566731247` failed.** `gh run view 49566731247 --log-failed`: `live::proof::linked_worktrees_survive_owner_loss` failed `!children::process(host).try_exists().unwrap()` at `rust/crates/squeal-daemon/tests/live/proof.rs:104` after observing zero hosts. Exit 101. This is the unchanged daemon `hook_protocol` test, not the remote binary. No causal link to this delta established. Resolve or rerun that gate separately. No independent macOS runtime matrix or musl link claimed.

## Blockers

Rust paths below are relative to `rust/crates/squeal-remote/src/`. TS paths are relative to `src/core/runner-host/remote/` unless stated otherwise.

### B1 · proven · 032-300: a delayed provider return overwrites a newer lease

`machine_share/acquire.rs:81-84,111-148`, `machine_share/loss.rs:30-33`. A claim starts the heartbeat before provider I/O. While `acquire` wakes the claimed machine, the owner cannot consume `Lost`. On return it calls `recording_acquired` even for the same ID. That helper replaces the row by ID, not by current owner. `hold` then starts a new heartbeat, so the pending loss looks obsolete.

Probe: acquire and detach a `command` machine with `sleepOnIdle:true`. Share `b` claims it with a 25 ms heartbeat. Its wake hook writes a marker then waits 600 ms. At the marker simulate a suspended holder by advancing the clock `LEASE_TTL_MS + 1`. Use `Registry::claim_lease` with the same group, a second root, worktree `other` and another scope. Observe the registry again 160 ms later and after reach:

```text
before b
claimed cmd:box by other
during other
reached true
after b awake true
```

A paired probe transferring the lease under the registry lock during wake also ended with `b` in **both** implementations. This is not a TS difference to copy. Spec 026 D15.4: “A fresh foreign-scope lease is never taken.” Two daemons can now use one repository tree.

**Fix:** for a reused ID, in the same locked edit as publication, require the original claimant and scope, and a non-deleting row. Fail the reach on loss or inability to confirm ownership. Do not re-hold, mutate or release the successor's machine. Guard the retained-machine wake/retarget path too. Test the handoff with a gated wake, including exit after loss. Keep fresh replacement of a genuinely gone ID separate.

### B2 · proven · 032-297/300: deleting the worktree prevents its release hook

`providers/hook/mod.rs:21-26`, `machine_share/exit.rs:88-115`. Every hook starts in `env.root()`. Acquire a private command machine from `w` with answer `{"v":1,"id":"box","destination":"box"}`. Rename `w` away before `release()`. Use an absolute `/bin/sh` release hook appending `SQUEAL_RELEASE_REASON` to a file in a surviving scratch home. The hook needs nothing in `w`.

- TS: `created,worktree-removed`, registry empty.
- Rust: `created` only, `the release hook (/bin/sh) could not start: No such file or directory (os error 2)`, one retained row.

The presence decision is right, but cleanup never starts. See `test/runner-host/remote/machine-share.test.ts:283-305`. **Fix:** allow release to start in a surviving, explicitly supplied directory when the worktree cannot serve as cwd. Keep the original root, ID, state and reason in the hook environment. Do not inherit daemon cwd or retry an already executed hook. Cover gone and inaccessible roots separately: unknown presence means `daemon-exit`, not removal.

### B3 · proven · 032-297/300: exit can orphan an already provisioned machine

`providers/command/mod.rs:146`, `providers/hook/process.rs:114-117,156-179`, `machine_share/acquire.rs:116-122`. Use B2's hook, but after writing `created` wait 600 ms before printing the valid JSON answer. Start `reach` and call `release` as soon as the marker exists. Both refuse the reach. TS records the returned machine, runs `daemon-exit` once and leaves one detached record. Rust aborts the running hook, sees no ID, runs no release and leaves **zero** records. Prune cannot recover the allocation.

`providers/command.ts:225-242` passes the signal to reuse/wake, not fresh acquire. `machine-share.ts:651-666` explicitly records an acquisition completed during exit. **Fix:** reject before spawning if already cancelled. Once fresh provisioning starts, drain its answer under the configured hook deadline and let exit record and release it exactly once. Preserve cancellation of other cancellable operations. Add a post-start gate, not just a pre-cancelled call.

### B4 · proven · 032-300: a queued exec opens after exit starts

`machine_share/mod.rs:170-195,238-240` implements the earlier `exec_host/lanes.rs:90-108` contract with a bare mutex. `serial_work` checks exit after locking, but `ExecLanes::place` gets the bare guard and checks only its hold generation. Exit does not change that generation.

After reach, hold `share.serial()`, start `ExecLanes::begin`, observe the busy token and let placement queue. Start release, observe `ending()`, then drop the guard. Rust invoked the open sentinel (`OPEN CALLED`). TS never opened: `remote lane cannot take the command: the daemon's exit released the remote machine` (`exec-host.ts:193`, `machine-share.ts:694-705`). A queued start can touch a tree being released.

**Fix:** give exec placement a checked serial entry or check the share's exit state under the guard before open. Keep teardown's own lock usable. Test with barriers after reach and before entry, plus an already-running open that release must drain.

### B5 · proven · 032-298/299: acquired machines discard Git refresh warnings

`providers/agent37/machine.rs:139-150` and `providers/proxmox/machine.rs:176-185` always give `GitKeeper::sync` a no-op logger, including on wake. After a local commit changes, a failed SSH refresh clears `found` and calls `log` at `providers/bootstrap/git_keeper.rs:77-79`. `machine_share/git.rs:123-128` republishes freshness, not the reason. The caller gets stale Git without the diagnostic. This is a source-proven lost warning, not a claim that stale Git is reported current.

TS passes `request.log` at `providers/agent37/index.ts:289` and `providers/proxmox/acquire.ts:246`. `test/runner-host/remote/providers/agent37-git-sync.test.ts:222-238` checks the failure message and recovery. Spec 032 D15 explicitly protects warnings. **Fix:** carry an owned logger or forward keeper events to the share for acquired machines. Keep silent prune reattachment distinct. Test both providers through a failed refresh and retry, asserting the safe diagnostic and `git_current` false then true, not just the standalone keeper.

### B6 · proven by source · 032-297: daemon variables disable macOS system trust

`providers/proxy/roots.rs:14-35,40-53`. On macOS, if the daemon inherited either `SSL_CERT_FILE` or `SSL_CERT_DIR` (even empty), the only native-root load is skipped. The process-wide `SYSTEM` then has just bundled roots. Adding files from the registration cannot restore a corporate CA present only in Keychain. The same registration and Keychain therefore get different trust sets depending on how the daemon started. This follows directly from the macOS branch, not from a failed macOS run.

The row requires bundled **plus OS** roots plus the registration's two content-keyed files. TS's bundled-plus-files context alone is not the whole Rust requirement. **Fix:** obtain native macOS trust independently of process certificate overrides, without changing global environment or importing unrelated daemon files. Keep the hashed registration additions. Test native-only trust with and without launcher overrides in isolated child processes, using a distinct registration file.

## Should-fix and nits

None beyond the blockers. The parity CI failure above is unresolved evidence, not a seventh finding against these rows.

## What fits and notes

- **Transport:** `rustls` with ring; no prohibited dependency in any of the four resolved trees. The leaf verifier checks the DER SHA-256 pin before the request write and verifies handshake signatures. Against the same loopback inspecting HTTP CONNECT proxy, a wrong pin produced **0 inner HTTP bytes** in both clients. A matching pin produced 160 bytes and next ID `109` in each. A proxied 500 retained the `already exists` classification, not the raw reason phrase. The outer CONNECT is distinct from the inner API call. The candidate tests also cover HTTPS proxy transport, CA name checks, trust-file rotation and fail-closed `proxyEnv`.
- **Routing difference:** for `NO_PROXY=[::1]:8006,.corp:9090`, the paired `bypassesProxy`/`bypasses_proxy` results for `[::1]:8006`, `srv.corp:9090`, `srv.corp:9091` were TS `false,true,false`, Rust `true,true,false`. TS strips brackets only from the host. Rust honors the bracketed exclusion required by the wave brief and tested in `tests/remote/providers_core/proxy.rs:18-30`. Keep that explicit behavior. It changes the default environment route, not explicit proxy choices. No synthetic URL, encoding or huge-number case used to block.
- **WebSocket:** through that proxy with a scratch extra CA, send the 101 response, binary `SSH` and ping together, then close 1000. Both delivered `SSH`, sent masked pong and close, reported code 1000 and completed successfully. Rust used `open_tunnel`, a loopback TCP client and `wait`; TS used `runTunnel` with streams. This exercises upgrade remainder handling and teardown, not a live SSH service.
- **Share and routing:** normal private exit ran `daemon-exit` once and left one detached row on each side. With three callers, two ordered local pools capped at one each and `wait`, both bound one then two, reported `stack dormant: waiting for lease: one 1/1, two 1/1`, then bound the waiter to one after release. Candidate coverage includes changed wake IP, `MachineGone`, disk replacement and removal fencing, slot trees, live pool caps and prune, Proxmox task/guest/IP/disk cleanup and Agent37 bootstrap. These passes do not exercise B1 through B6 together with their callers.
- **Boundaries:** four Spec 029 D1 boundary tests in the single remote integration binary. No added unsafe code or lint relaxation. Registry and prune share the four built-ins. The legacy PATH marker is for 029 D2.3 compatibility, not vendor dispatch in bootstrap. No new public command or launcher in this range.

## Inputs for the next wave

1. Fix and re-review the six cuts before daemon wiring. Feed `RouterOptions` real eligibility, runner policy, logging, summary and bind callbacks. Use `PoolContext::share_options` with the exact host Node identity, registration and repository inputs. Claim the slot before the machine. Unlocked room checks are hints only. Default retries: 5 s full, 60 s unavailable. Heartbeat 60 s, expiry 10 min subject to liveness.
2. Supply `PoolRemote::exec_lanes`, join the shared sleep chain and retain registrations. Reach, refresh Git, serialize tree opening, hold the Git read lease during use, then release it and report activity. Begin exit, drain work and channels, then release the share. Keep `claim_removal -> remove -> forget_claim`, the 20 s exit eviction budget and `prune_pools`' live pool lookup.
3. Wire the generated `remote-tunnel agent37` invocation to nonblocking stdio. Keep the 30 s open/upgrade and 5 s close budgets, failure before open (255) versus completed stream (0), and diagnostics off stdout. Preserve the HTTP 64 KiB head and 16 MiB body limits. Proxmox defaults: 30 s calls, 10 min tasks, 120 s QEMU / 60 s LXC IP discovery. Library probes are not an end-to-end CLI or release proof.

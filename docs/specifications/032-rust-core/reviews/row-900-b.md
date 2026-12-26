FAIL b76ac3eacb448867eb43dc4f733304b51ee52724

One proven blocker: a subagent whose shell writes while it is parked can leave on resume despite a known failure. Both findings from `row-900.md` are fixed. The remaining case affects both 900 builds, not just the repair `4e8030cd3f..b76ac3eacb`.

Not tested: interactive sessions, other harnesses, every timing interleaving, a full suite, release packaging or a benchmark. These were real hook processes with supplied event payloads, real daemons and node:test in isolated Git repositories.

## Verification

Clean review HEAD at the SHA above. Checked the exported Rust, source, plugin and test trees against Git. `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck` and `pnpm run build` exited 0. Build regenerated five plugin CLIs and Codex runtime.json; restored tracked artifacts before compiling. No clean build proof. `cargo build --release --locked -p squeal-cli` succeeded for both 900 builds. No CI run listed for this SHA; `squeal status --wait 60000` for `context/edits.rs` and `drive/reader.rs` returned no affected-test verdict. The remote remained dormant (selection unknown, exit 3 on status).

`cargo test --locked -p squeal-daemon --features dev-harness` with `--lib` and `--test hook_process`, each with `-- --ignored --test-threads=1 readers::`, passed 7 and 4 tests (Node 26.13.0 and 22.19.0). The paired `only_the_second_same_ms_leave` test passed under `--features daemon-allocator,dev-harness --test daemon_service` (1 test; initially used nonexistent target `service`).

SHA-256 of the live daemon executable checked against the selected build at launch and replacement:

| Build | SHA-256 |
| --- | --- |
| Candidate | `acbb6332674ff463c871a7b210325ab30f741718b7c09f6cdcf4b372bd3e1d04` |
| First 900 build | `52e1213914359b9bbd5d5f66dc99d91d129d3b437d9bac731e3dde0d12000f23` |
| Published beta.134 | `e43933fdb1f29346e363d064926ea0ef72dfd3bb7ffe8dfc348c70f58dd9f258` |
| Stable 0.1.812 (Node) | `0adde40d1b7dfa57c8bc83cbc319758c3ec6ebba21363bb2fa752ea6b267ad1b` |

Stable CLI SHA-256 `a5922d525ecf968eb4dae2c34046779412aaec7badf22dfe9eab51bc83dadbb5`. Both 900 builds used committed runner host `cffa16576a7ad4df26c15f38ed786edef3f6d596472bc2656ff01ec20795211c`.

## Blocker: a parked writer resumes as a reader

1. Set `stop.blockOnKnownFailures: true`, start green with `edit.test.mjs > probe-edit`, main and an editing peer registered. Start a child on the same daemon. Send Bash PreToolUse, launch `sleep 1.1 && sed -i 's/if(false)/if(true)/' edit.test.mjs` in the background to enable a throw, then send PostToolUse (Codex) or PostToolBatch (Claude Code) while the process still runs.
2. Immediately send SubagentStop. Verify the child is parked and the file still passes. Let the shell finish. Wait for revision 1, trigger `watch`, current failure. Resume the same child with SubagentStart. The registration reports the failure and the child's view says fail.
3. Send two read pairs and SubagentStop. **Stop returns no output and removes the child.** The daemon saw the change inside the shell's two-second window. Main and the editing peer each heard failure and recovery once. Beta.134 held the resumed child and delivered the recovery. The candidate held the child with the identical delayed write if it stayed active.

Times in ms from the stored shell `ended` time, measured from the revision and hook logs:

| Harness | First Stop returned | Revision recorded | Resume began | Second Stop returned |
| --- | ---: | ---: | ---: | ---: |
| Codex | 22 | 1194 | 1469 | 1613 |
| Claude Code | 31 | 1191 | 1466 | 1606 |

`rust/crates/squeal-daemon/src/consumers/evidence.rs:129` records the gap and line 179 restores the old reader. `rust/crates/squeal-daemon/src/context/edits.rs:217` still excludes `paths::away` for the reader decision. The revision is therefore invisible to `service/hooks/drive/reader.rs:88` even though this daemon saw it in time. Count nonignored revisions in that window across a park for the reader decision only. Keep the ordinary own-edit query separate. Test the hold and recovery with a delayed shell and a same-daemon resume, plus a no-write control.

## What held on both harnesses

- **First blocker:** opened Bash before a daemon SIGKILL (Codex) or clean shutdown (Claude Code), changed the file with `sed` while down and restarted. Revision 1 had trigger `start` and different hashes. The first 900 build lost the failure and hold. The repair gave the child one failure, a hold that retained it and one recovery. Main heard both once. Concurrent shell and kill/start launches also passed.
- **Second blocker:** began on beta.134 or stable, switched to the candidate, started the child, switched back for its first edit and returned to the candidate, keeping store, session and child identity. All eight combinations passed. A green edit under the other version followed by main breaking the test produced one failure and a hold. A red edit reported there produced one recovery here and the next break said `PASS -> FAIL`. Main and an editing peer received the same transitions once. Repeated reads were silent.
- With validation stopped, the reader received recorded failure news; a child going straight to Stop was held. On restart, the fix was delivered once. An editor parked and resumed before a failure stayed an editor. A reader resumed across a daemon restart heard the failure and was held.
- Under one daemon, two readers, including parallel calls, stayed silent after registration, took no failure receipt and left freely. Main and editors heard failure and recovery once. A reader trying an edit got the missed failure at denial. This matched the first 900 build.
- A 3.3 s foreground command and a shell writing about 0.7 s after the post hook both promoted the active writer. A write 3.3 s after the hook across a restart also reached it. Without a restart that last write fell outside the two-second rule on both 900 builds: only main and the editing peer heard it. The blocker above is inside the rule.

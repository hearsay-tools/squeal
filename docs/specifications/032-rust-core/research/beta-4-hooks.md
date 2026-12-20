# Beta.4: a setup command can silence agent hooks

2026-12-20. Linux x64, native `0.2.0-beta.4`,
[tag source](https://github.com/hearsay-tools/squeal/tree/1165aa50e6/rust/crates).
This is separate from [remote discovery](beta-4-validation.md).

| Question | Finding on beta.4 |
| --- | --- |
| Did the harnesses invoke Squeal? | Verified by observation: yes, including two new sessions that never got a registration message. |
| Is remote execution necessary for the silence? | Verified by experiment: no. Adding one task variable after `squeal start` reproduced it locally. |
| Can the local engine deliver a failure? | Verified by experiment: both hooks delivered an automatic failure when the hook started validation. |
| Why can setup silence a hook? | Read in source code: the hook must match the engine's settings, including the environment, before opening a consumer. A conflict normally exits 0 without output. |

## Live evidence

**Verified by observation, beta.4.** Matched the harness session to its
worktree using the session route digest and the worktree identity, including
inode checks (`squeal-daemon/src/session_roots/files.rs:29-51`, `mod.rs:75-98`).
The route is written *before* admission (`squeal-hooks/src/shell/roots.rs:34-46`).
Compared the harness logs, worktree setup events, read-only store and live
clone Stats. A missing consumer by itself cannot prove a hook never ran.

- A new Claude Code 2.1.346 session and a new Antigravity worker both had
  `squeal start` finish during worktree setup, before the runner session.
  Both wrote matching routes at startup. Neither had a consumer or recorded
  registration keys at inspection. Claude's Stop summary listed Squeal's
  `stop` (12 ms), `stop-slow` (15 ms) and waiter, with no error or output.
  Claude was at revision 0 with a dormant remote. The worker had 25 watch
  revisions and one interval revision. Its remote was awake but Stats showed
  `problem=true`, `lastLoss=true`, zero files and no ready inventory. The
  store contained zero test runs. Fixing notification alone cannot supply
  those missing results.
- The resumed Antigravity parent had an older route. Its current ACP log
  recorded five Squeal Stop timeouts at 2 s. The remote was dormant at
  inspection. The host gives Stop 2 s and the native hook also budgets 2 s
  (`squeal-cli/src/hook/mod.rs:44-49`). The logs do not identify what used
  the budget. This is not evidence of the fast conflict below.

## Local-only controls

**Verified by experiment, beta.4.** On boat.dev with the installed bundle,
use a fresh committed Git repository per harness, one passing `x.test.mjs`
and `{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}`.
No remote configuration. From the same persistent parent, run `squeal start`,
then invoke `squeal hook <harness> session-start` with a fresh session ID for
each row. Use `cwd` and either `conversationId` and `hookEventName: SessionStart`
(Antigravity) or `session_id`, `source: startup` and `hook_event_name: SessionStart`
(Claude Code). Inspect `consumers` after each call.

| Extra hook environment relative to setup | Both adapters (exit 0) | Consumers |
| --- | --- | ---: |
| `HSQ_HANDOFF_FILE=fixture` | No stdout or stderr | 0 |
| Same plus `SQUEAL_HOOK_DEBUG=1` | `hook unavailable` on stderr | 0 |
| Only `SQUEAL_HOOK_DEBUG=1` | Registration on stdout | 1 |

In separate fresh repositories with `baseline.onStart: lookup-only` and
`stop.waitMs: 0`, omit `squeal start`. Keep both variables throughout.
SessionStart registered. After the watcher started, change the test to throw
`Error('intentional')`. Read the store until revision 1 completes; do not
request a run or call status. Antigravity `pre-invocation` and Claude
`post-tool-use` each delivered `FAIL` and the intentional error.

## Cause and limits

**Read in source code, beta.4.** `squeal-cli/src/daemon/settings.rs:68-135`
retains task variables even with an empty project environment allowlist.
`squeal-daemon/src/socket/mod.rs:74-84` compares the entire retained map.
`service/preflight.rs:108-117` refuses a mismatch with `Conflict`.
`squeal-cli/src/hook/provider.rs:33,88-95,158-168` maps that to `hook unavailable`
before opening the consumer. `squeal-hooks/src/shell/mod.rs:180-194,224-235`
reports only in debug mode. Repeating `start` joins the existing registration
without replacing its settings (`squeal-cli/src/lifecycle/native.rs:329-355`).

**Inferred for the two new sessions.** Squawk `0.19.0-dev.11508` supplies
`TASK_ID` and `PROJECT_ROOT` to setup but adds `HANDOFF_FILE` to the agent
(`dist/worktree-setup.js:101`, `dist/workflows/run/launch-context.js:23-26`,
`HSQ_` prefix). This matches the control. The live hooks did not log their
refusal reason. No live environment values were collected, so the exact
mismatched keys are not established.

**Recommendation.** Test hook-first startup in a new worktree before changing
remote policy. Report settings conflicts without exposing environment values.
Separate notification access from replacing validation inputs; do not silently
reuse results under changed inputs. Investigate the resumed Stop timeout
independently.

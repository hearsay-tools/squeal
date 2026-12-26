# Beta.134 in real Antigravity and Codex sessions

2026-12-26, Antigravity 10:46 to 10:52, Codex 11:12 to 11:20, Warsaw time. Task code 6524.24, for coordinator 6524. Nothing was fixed. Follows `beta-22-codex-antigravity.md`, which used a scripted stand-in; here a real signed-in model ran.

## Answer

- **Antigravity: works on beta.134.** Every planned step passed with a real model. No fault found.
- **Codex: works on beta.134.** Start message, failure, fix, held turn, two sessions, subagents and Codex beside Antigravity behaved as on stable wherever both were run.
- **Codex hooks need approval again after every switch and every rollback**, as on beta.22. Until then Codex runs no Squeal hook.
- **One difference from stable:** a correct PASS sometimes says "workspace not confirmed" and "stale" (3 of 33 result messages on the beta, 0 of 19 on stable). Cause not traced.

## Setup

Published packages only: stable 0.1.812 and `squeal--v0.2.0-beta.134`, switched with `sh install.sh --prerelease --version 0.2.0-beta.134 --yes --antigravity`. Antigravity CLI 1.6.3, model `gemini-4-neon-low`, `agy -p`. Node 24.21.0, Vitest 5.1.2, a new clone per case of a repository with three small tests. Host load about 7 to 11. Codex CLI 0.179.0, model `gpt-6.3-astra` through the host's CLI proxy, `codex exec`. For Antigravity, twelve real prompts including the login check, about 15,000 to 28,000 tokens for each session.

## Antigravity results

| Step | Beta.134 | Stable 0.1.812 |
|---|---|---|
| Start message once | Yes, at the session's start | Yes; in a new repository it can come after the first tool call instead |
| Edit breaks a test: runs by itself, told once | Yes | Yes |
| Fix told once | Yes | Yes |
| Turn ended right after a breaking edit: held, with the failure | Yes, 3 s after the model's last answer | Yes, 13 s |
| Session that edits nothing, in a worktree with a failing test: not held | Yes. The start message names the failure | Yes |
| Two sessions in one worktree, each breaks and fixes its own file | Each is told of its own failure and fix once, and of the other's | The same |
| `squeal update --rollback --yes` | All of about 4,000 installed files are identical to before the switch | |
| Stable session after the way back, in a worktree the beta used | | Works |

One run each. The times are single observations, not a comparison of speed.

## Codex results

One run for each case; 17 sessions, 6 of them with a subagent. "Not run" means no stable comparison was made because the beta did what was expected.

| Step | Beta.134 | Stable 0.1.812 |
|---|---|---|
| Hooks after the install, before approval | 10 of 10 "modified", none runs | Same after the rollback |
| After `squeal init --harness codex --trust --yes` | 10 of 10 trusted, start message once | Same |
| Edit breaks a test, then the fix | FAIL once, PASS once | Not run alone; seen in the subagent case |
| Turn ended 3 s after a breaking edit | Held at once, with the failure | Held, with the failure |
| Turn ended with a failure that was there before | Not held; the start message names it | Not run |
| Two Codex sessions in one worktree | Each hears its own failure and fix once, and the other's while it is still running | Not run with Codex |
| Codex beside Antigravity in one worktree, both on the beta | Each hears its own failure and fix once, and the other's once | Not run |
| `squeal update --rollback --yes` | Only the time stamp of Codex's update check differs from the earlier stable install | |
| Switch to the beta a second time | Approval needed again, then start, FAIL and PASS once each | |

### Subagents: the "before" for beta.135

| Case | Subagent hears | Main agent hears | Stable |
|---|---|---|---|
| Subagent breaks a test, waits, fixes it | Its own start message, FAIL once, PASS once | Start message and "first results". Nothing about the break or the fix | The same for the subagent. The main agent also gets "your edit affects 1 test file" |
| Subagent only reads while the main agent breaks and fixes a test | Start message, and the main agent's FAIL once and PASS once, worded "changed files here since this session started: src/add.js", although it edited nothing | Its own FAIL once and PASS once | The same. The text even says "the 1 test file your edits affect has run" |
| Subagent breaks a test and ends at once | Nothing: neither held nor told | The FAIL once, after it has waited for the subagent. Its own turn then ends without being held, since it was told | The same |

So a reading subagent is told of failures that are not its own, and an editing subagent can end without hearing of its own. Neither is new in the beta.

### What "hook: UserPromptSubmit Failed" and "hook: Stop Failed" mean

The hooks were not approved. The earlier rollback had changed the plugin's files, so Codex listed all ten as "modified". In that state `codex exec` prints `hook: <event> Failed` for every hook and gives no reason. After approval the same prompt in the same folder printed "Completed" for each, and the prompt hook run by hand exits 0. It is not a crash in Squeal. A user sees only "Failed", with nothing that points to approval.

### The old "probe" marketplace warning

It was added on 2026-10-21 by the plugin-cache test of row 005-72. It points at a local git server that no longer runs, and holds one dummy skill and no hooks. The warning is harmless. It was there before this task, so it was left in place. To remove it: `codex plugin remove probe@probe`, then `codex plugin marketplace remove probe`.

## The "stale" PASS, new in the beta

The message reads "Recorded at revision N; workspace not confirmed" and calls the result "stale, observed at revision N". It came in 2 of 22 Codex and 1 of 11 Antigravity result messages on the beta, and in none of 8 and 11 on stable. These counts are small.

- In the Codex cases no edit was found close before it: the PASS came 8 s and 14 s after the last edit. The Antigravity case had another edit moments before.
- The store shows the runs as completed, with no later revision.
- The result was right each time and no later message confirmed it. An agent may read it as "not proven" and run the test itself.
- In one of the cases the daemon's log has "code.sqlite write lock held 603 ms" near that time. That is a lead, not a cause.

There is no reliable reproduction: the same steps did not show it in the other sessions.

## Seen, not faults

- In a repository new to Squeal, the beta sends one more message than stable did here: "first results in this worktree; complexity counted".
- Stable leaves its store process running for a while after `squeal stop`.

## Not covered

Codex interactive on beta.134 (beta.22 only, with a stand-in model). Antigravity interactive and its subagents. A repeat of any case.

## Evidence and leftovers

Evidence: the folders `beta134-antigravity` and `beta134-codex` in this task's notes directory, with each tool's own transcripts. Left for `squeal-e2e`: `~/b22` (the Codex and Claude Code CLIs and one test repository), `~/b134` (the installer, prompts and evidence), and Squeal on stable 0.1.812 with its Codex hooks approved. The clones are deleted and every process is stopped.

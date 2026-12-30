# S4b. How to move users to Rust, 30 December 2026

**Choose A: one explicit switch after the plugin update.** A version change alone left both the updater and a new install on TypeScript. A refreshed Claude plugin even started TypeScript on a beta machine. Unlike an automatic switch, a terminal prompt lists the affected repositories and lets the user decline without stopping anything or changing how plugins are distributed. The price is a second command and keeping the released TypeScript engine available until the user switches.

## What ran (experiment, Linux x64)

[Smoke](https://github.com/hearsay-tools/squeal/actions/runs/52677114016): the tagged installer started daemon 2901, 0.1.812, one of one node:test files current. [Six cases, raw logs](https://github.com/hearsay-tools/squeal/actions/runs/52678306317), [probe](https://github.com/hearsay-tools/squeal/blob/8fe86a87b5744e93ea944209962383a68fa3f770/.github/workflows/rust.yml). One private home per job. Node 26.13.0, Claude Code 2.1.295, Codex 0.180.0. No public pin changed.

- **Old:** `squeal--v0.1.812` (`ace84ed8f3`), including its real Codex release download. **Beta:** `cd67d09146` installer and published beta.255 archive, SHA-256 `dcb2e99334222151be859da99049716fbebddfbb3b1baeb7c45c7e85a6adfdce`.
- **New:** main `86ebc9798a`, change only root version and `SQUEAL_VERSION` to 0.2.0, `pnpm run build:plugin`, pack with `scripts/prepare-release.ts`. No Rust changes. Private Git hub and plugin repositories on disk, served over loopback. Move both `git-subdir` pins. Local installer and source archives. A Node fetch fixture returned the unpublished latest listing and actual packed Codex files for the official URLs. No dummy updater or daemon.
- Run the installed SessionStart and UserPromptSubmit commands with fixture input, not a model. Change one test to throw, then restore it. Read hook output, `/proc` and `squeal ps --repo`. A Node runner host is not a TypeScript daemon. For refresh only, run `claude plugin marketplace update hearsay`, `claude plugin update squeal@hearsay`, `codex plugin marketplace upgrade hearsay`, then invoke one harness’s installed hooks per job.

| Question | Observed after the change |
|---|---|
| Old user types `squeal update` | Exit 0. Claude, Codex runtime, Pi and OpenCode all reported 0.2.0. Pi removed its old registration, OpenCode relinked `current`. Launcher printed 0.2.0. Old Node PID 3905 gave way to **Node** 4755 from Claude's `0.2.0/dist/cli/squeal.mjs`. No `native/current`. Both hook streams gave one FAIL and one PASS. |
| Beta, Claude refresh | Before: native hook. After: new `hooks/run` invoked Node. The CLI still said beta.255. **Two processes, one serving:** native 4304 served, TS 5045 waited for the lock at ages 2 and 13 seconds. The hook said “A daemon is starting”, delivered FAIL, then PASS with “No daemon has validated since …”. No evidence of two writers or a lost transition. In a second, unopened repository **TS served alone** (5829). Old control after refresh: TS alone, 4753 warm and 5526 cold. |
| Beta, Codex refresh | Adapter **1.0.4**, seed **0.1.368**. SessionStart file inode changed 9437863 → 9438540. The selected 0.1.812 runtime in plugin data still forwarded to native. **One native daemon**, 4312 warm, 5856 cold. Failure and recovery in both. Old control: TS 0.1.812, 5370 and 6180. Cache refresh did not itself fetch a new runtime. |
| Fresh `curl -fsSL "$SQUEAL_INSTALL_SH" \| sh` | README command with the staged URL instead of public latest. Exit 0. Same four tools installed, Codex seed → 0.2.0 runtime. Launcher 0.2.0, **Node** 4091, no native selection. Codex reported first observed FAIL, then PASS. |
| Beta rollback after those refreshes | In **2/2** homes, `squeal update --rollback --yes` announced “target: TypeScript 0.1.x”, exited 0 and restored the old launcher. It warned of mixed versions and chose **TS 0.2.0** from Claude over Codex 0.1.812. `squeal start` served 6414 and 6516 respectively. Rollback restored files, not the promised version. |

**Why (source).** The tagged `src/cli/update.ts:53–140` asks each tool to update its own files. The plain installer (`install.sh:512–546,2908`) never takes the native branch. Only the old Claude cache was redirected (`install.sh:2634–2747`); Codex forwards from outside the replaced tree (`:2523–2603`). The restored `plugins/claude-code/bin/squeal-launcher` picks the newest eligible package.

**Limits.** The public latest response, redirects, automatic update timing, hook approval and screen rendering are not proved. Cold Claude gave no context on the sampled prompts in either refresh case. Noninteractive Claude registers on PostToolBatch if startup missed it (`src/harness/claude-code/hooks/user-prompt-submit.ts`); we did not send that event. Do not count this as lost delivery. We tested installation, not live turns, for Pi and OpenCode. Antigravity was built but not installed: `install.sh:402–470` also takes the source package. This is a private future-release conflict, not a new fault reproduced against today's public hub.

## Common rules for all three choices (design, not shipped)

- One choice per user installation, not per plugin. Check it **before** opening a store, running a hook, or starting a daemon. Use the same native home, XDG paths, `current`, ownership and interrupted-switch records as `install.sh:700–705,1857ff`. A verified beta or 0.2.x wins regardless of package version. Never replace a newer install or silently change channels. Missing executable, ambiguous paths, or interrupted switch: name the repair and refuse, never try TS. A mounted plugin needs the same selection visible in the container.
- No native selection: run the **released 0.1.812** engine from retained, verified files, not main's bundles ([032-1074](../../../board/active/032-rust-core.md)). Package the tagged engine separately under the new entry points. Keep its identity and keys at 0.1.812. Intercept update and rollback before handing off to old code. Show package and engine separately. On Windows or other unsupported CPUs retain a working old install without nagging. On first install explain the limit; offer TS only where it works. Linux x64 and arm64 have static musl packages. Node is still needed.
- Before switching, get every installed integration onto a forwarding entry or refuse with its name. Include disabled plugins, old loaded sessions, Codex pins, waiters and other worktrees. Block new starts, recheck, drain writers, flush, change one pointer, then reopen. Keep a verified return target beyond the marketplace cache. Recheck on every launch. Never replace user edits. Keep the Codex adapter and seed frozen: a newer seed can displace a beta forwarder (`src/harness/codex/adapter/store.ts`, [987c](../reviews/row-987-c.md)).
- Unchanged plugins and runtimes cannot initiate migration. Claude auto-update when enabled, or manual refresh and restart, brings the new plugin. Codex needs a due runtime download and a **new** session, not just a hub refresh. Pi, OpenCode and Antigravity need `squeal update` or installation. A user with no plugin updates and no runtime checks stays on the old version in every design.

## What the user does after the new package arrives

These commands and notices are proposals. In A, **switch** means close every harness, run `squeal migrate` once in a terminal, inspect the worktree list, confirm, restart.
A plugin-only install prints its absolute launcher command instead. No terminal means no switch. In B, **automatic** means no command. In C, **activate** means run `squeal activate` once to confirm use of the plugin's own files, not install another copy.

| Tool | A. Two steps | B. Automatic | C. Plugin owns Rust |
|---|---|---|---|
| Claude Code | Restart or `/reload-plugins`; session says “Still on TypeScript. Run squeal migrate.” Switch. | Session says “Preparing Rust”; next safe start says which engine won. | Reload, activate, restart. Hooks run the plugin's retained binary. |
| Codex | Next updated runtime gives the same notice. Switch outside Codex. | Runtime stages in background; pinned sessions stay put until all close. | New runtime supplies the binary. Activate outside Codex; keep old pins until exit. |
| Pi | `/reload` shows the notice. Switch. | `/reload` starts staging. Restart for the new shim. | `/reload`, activate, restart with the packaged shim. |
| OpenCode | Restart for notice. Switch. | Restart stages; next safe session uses Rust. | Restart, activate, restart. `current` selects a forwarding package. |
| Antigravity | Restart for notice. Switch. Disabled stays disabled. | Next enabled session stages; no change while disabled. | Activate after plugin install. Restart. Use retained plugin data, not the replaced directory. |

Estimates below count handwritten production lines only, not tests or generated bundles. They size the alternatives, not commitments.

### A. Keep working until confirmation

Show the offer at most once per day per user, outside test messages.
The old updater cannot learn a new flag. Its first call installs the forwarding plugin; the next session gives the command.
A new piped install prints it too. Decline or do nothing: TS keeps working. After confirmation `squeal update` always invokes native. Beta users already on native use `squeal update` when ready, not migration.

**Work:** 1,000–1,700 lines. Add shared selection and notices to `src/harness/shared`, guard Claude and Antigravity runners, `codex/runtime-entry.ts`, `pi/entries/extension.ts`, `opencode/entries/plugin.ts`, and the CLI. Update `plugins/claude-code/bin/squeal-launcher`, `src/cli/{main,update}.ts`, `install.sh`, `src/harness/build.ts` and Rust `update/{install,harness}.rs`. Have `migrate` run the bundled installer with `--native --version 0.2.0`, never implicit `--yes`. Separate shim paths from the TS package of the same version.

**Back:** `squeal update --rollback` restores the pinned TS selection, not “newest plugin”. Suppress repeat offers after refusal or rollback. **Risk/test:** prove mixed old caches cannot bypass the choice. Interrupt before and after the flip, decline, disconnect, then refresh both plugins again and roll back offline. Check actual engine, not exit 0.

### B. Switch without a second command

On first use, stage and verify outside the hook deadline. TS serves until a safe boundary before a new session registers. No action: switch then, or stay on TS indefinitely if busy. Say “Still on TypeScript” with the reason once when blocked. Never treat a download failure after activation as permission to start TS.

**Work:** 2,000–3,500 lines including A's forwarding paths. Add a background installer beside `src/harness/codex/runtime-update/schedule.ts`, a shared session register and start lock, and extend Rust `update/{active,loaded,stop,release}.rs`.
An empty process list is not proof that no session is open. If an old host cannot participate, require A instead. Automatic stopping needs new human policy under [ADR 0006 §6](../../../decisions/0006-rust-core-rewrite.md).

**Back:** `squeal update --rollback` as in A, plus a durable opt-out so the next start cannot undo it. **Risk/test:** race two starts with one idle or retried session, a container, corrupt download and a killed installer. Require no stop while uncertain, no network delay in the hook and only one activation.

### C. No separate installation

Fetch once per platform and version into persistent **plugin data**, shared by all five entry points. Do not execute out of a disposable cache. Bundling instead means carrying four targets even on one machine (Linux x64 alone is 20,207,114 bytes compressed). If ignored, existing users stay on TS.
A fresh supported install can use the verified payload directly. Adopt existing native installations in place, never start a parallel plugin copy.

**Work:** 2,500–4,500 lines. Change A's entry points, `scripts/package-{rust-bundle,codex-runtime}.ts`, `src/harness/{build,codex/build}.ts`, `install.sh`, Rust `update/{bundle,install,release}.rs` and all five package builds. Keep one selection record outside replaceable caches.
The launcher must still work when one plugin is removed. `squeal update` refreshes packages and selects one complete compatible set.

**Back:** `squeal update --rollback` pins the previous verified plugin payload for all tools. **Risk/test:** replace or delete the owning cache during a session, remove one tool, mix two plugin versions, go offline, roll back. Verify the last live version is never collected and no second engine opens the store.

## Smallest first slice before any hub move

Guard **Claude's shipped `hooks/run` and launcher first**, including the CLI entry called by old launchers. Route every event, including the idle waiter, to the verified existing native selection before Node can start TS. Follow `install.sh:2634–2660` for event mapping. Do not rely on editing the old cache. Leave Codex 1.0.4 and its 0.1.368 seed byte-identical. Test this first against the two beta.255 cases above. It needs no new download or migration command.
Before beta.217, Codex could replace the modified adapter itself: require those users to repair with the new installer first, or keep the hub closed ([987d](../reviews/row-987-d.md)).

**Acceptance for every design:** repeat the private matrix above on all four targets with real harness turns, before and after consent, a second hub commit, missing assets and rollback. Include beta.216, .217, .255, existing native 0.2.x, TS-only and unsupported hosts. Require one serving engine, zero rival starters, one failure and one recovery per session, truthful CLI and a checked return path. Keeping a TS payload past cutover needs an explicit exception to ADR 0006 §7 and a support end date. Approve any new TS entry logic under [032 D13](../spec.md) first.

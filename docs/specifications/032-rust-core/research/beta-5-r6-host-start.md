# R6: host refusal at registration (032-419)

Researcher, source only, at `5ec48fee6c` (410 through `05c3164878`, 369 `a900f347da`
and 393 `f017317036` are ancestors). Stable oracle: tag `squeal--v0.1.812` (`adaecd755`),
paths under `src/`. 403's `settings::resolve -> io::Result<HostSettings>` is taken as given.
I ran no tests, builds or live reads, and read no worker trees. Paths below are relative
to `rust/crates/` unless they start with `src/` (stable) or `docs/`.

## Questions answered

| # | Question | Answer |
|---|---|---|
| Q1 | When can a client infer success today? | `squeal start` infers success at the first publication (a pinned Status). Hooks, `hook bind`, `squeal run`, warmup and the deferred intent infer it at the registration id, which arrives before admission. |
| Q2 | Where does a hosted refusal's reason go? | Nowhere. The owner thread drops the `io::Error`. `Exit` keeps one bit and Stats a counter. |
| Q3 | Can a rejected setup lift a stop? | It cannot lift one in the daemon. `squeal start` lifts marks before it registers, as stable does. Two Rust-only paths lose or override a stop: B1 and B3 below. |
| Q4 | Can it discard a history binding? | Yes, as any start does: the binding is closed before admission. The next Preflight recreates it, so nothing durable is lost (inferred). |
| Q5 | Can it leak work? | No, by source. Nothing is submitted, temp is cleaned, the admission is released, and 410's tests assert `tracked == 0`. |
| Q6 | Can it trigger another launch? | Yes. `start` registers again every 50 ms for 30 s. Every eligible hook or bind registers again. The clone exits after 60 s with no roots, and the next hook relaunches it. |
| Q7 | How do we report the right attempt's reason? | Not on the wire. Persist one refusal note, then end `start` on its own vanished id. See the recommendation. |
| Q8 | Refusal vs note deduplication? | They need different store rules (R3). |

## Findings

**F1. Registration accepted is not success (read in source code).** `Service::start_reserved` returns `{"registration": id}` once `Owners::start` returns a handle (`squeal-daemon/src/service/registry.rs:310-339`). Resolution and submission happen later, on the owner thread (`registration/mod.rs:226-236`, `registration/hosted.rs:96-128`).

- **Explicit `squeal start`.** It registers only when Stats shows the root absent. It then loops until a pinned `Request::Status` succeeds (`squeal-cli/src/lifecycle/native.rs:339-384`). Compact status reads `last()`, which returns `WouldBlock` (mapped to `Busy`) until the first publication (`squeal-daemon/src/service/mod.rs:307-312`). `report::served` runs only after that (`lifecycle/start.rs:131-140`). So explicit success means served, not registered.
- **Implicit paths.** The hook provider registers once when Preflight is eligible and admits with that id, without waiting (`squeal-cli/src/hook/provider.rs:176-197, 279-286`). Pi and OpenCode `hook bind` return the id from `start_reserved` (`squeal-daemon/src/service/hooks/bind.rs:67`). `squeal run` and warmup register and take the id (`squeal-cli/src/run/live.rs:44-58`).
- **Deferred SessionStart intent.** One attempt, with its outcome ignored (`service/intake.rs:44-46, 215`).
- **Stable comparison.** Stable `squeal start` reports success when the store records the spawned daemon (`src/cli/start-ready.ts:61-81`). That is before the settings reads (`src/core/daemon/daemon.ts:524` vs `535-545`). So Rust explicit start is stricter than stable here.

**F2. The reason is dropped (read in source code).**
- A resolver `Err`, a wrong id, `Dropped` or `Closed` returns through `?`. The `_` arm then sets `failed = true` and drops the error (`registration/mod.rs:229, 258-265`).
- `Exit` has only `failed` and `cleanup_failed` (`registration/handle.rs:24-27`). `Registry::record` counts `failed` (`service/registry.rs:174-180`).
- The supervisor reaps a finished Active slot within one 25 ms tick plus a 1 s retire (`service/supervise.rs:83-110`).
- The wire carries closed codes only: "No error text on the wire" (`squeal-daemon/src/socket/mod.rs:267-278`). An old client rejects an unknown code as `InvalidData` (`socket/message/response.rs:10-44`). The detached clone's stderr goes to /dev/null (`launch/spawn.rs:123-124`).
- Stable never refuses on these settings. `loadUserConfig` never throws: a bad file means defaults plus a note (`src/core/daemon/config-file.ts:66-92`, `user-config.ts:98-119`). Stable also never puts a daemon's reason in hook text (`src/core/presence/facts.ts:81-101`).
- The refusal is therefore the approved D16 difference of decision 25924. Explaining it has no stable channel to copy.

**F3 (B1). A concurrent stop can be lost (read in source code; stable read for parity).**
- `Host::admit` runs the resolver and returns its `Err` before checking `owner.mail.stopped()` (`registration/hosted.rs:103-117`). So a stop during a slow resolution that ends in refusal exits with `failed: true`.
- `unregister` replies `"failed": true` (`service/registry.rs:380-382`).
- `squeal stop` turns that into `Err("daemon cleanup failed")` (`squeal-cli/src/lifecycle/native.rs:242-246, 581-584`). `stop::retire` then returns through `?` before `closed()`, so no stop mark is written, neither plain nor `--until-start` (`lifecycle/stop.rs:16-18, 52-62`).
- The same happens without hosting, for any engine whose exit is `failed` (pre-existing). The hosted resolver only makes it deterministic and widens the window.
- Stable writes the mark once the socket closes, whatever the exit reason (`src/cli/stop.ts:99-102`). Stable has no "cleanup failed" text.
- 410's test `stop_during_resolution_fences_without_starting_or_clearing_a_claim` uses a resolver that passes (`squeal-daemon/tests/registration/hosted/startup.rs:61-81`), so it does not cover this.

**F4 (B2, B3). Explicit start's retry loop (read in source code).** After a refusal the root disappears from Stats, and `native::start` registers again (`native.rs:360-377`). The `created` flag does not stop it.
- **B2 refusal.** One resolve and refusal every poll (50 ms, `lifecycle/mod.rs:22`) until 30 s (`start.rs:132`). The command then exits 1 with "no daemon could be reached or started for <root>: timed out", or "status: NotRegistered" when it catches the vanished id (`start.rs:153-157`).
- **B3 concurrent stop.** `squeal start` (A) registers. `squeal stop --until-start` (B) retires A's registration before A's first publication and writes the held mark. A then sees the root absent and registers again. `Service::register` checks no stop decision (`registry.rs:250-305`), so an engine serves under a held stop.
  - This is pre-existing. The window is longer with hosting: resolution comes before the journal and the first step.
  - Stable `start` never respawns after its daemon registered. A stop then ends that daemon, and start reports "exited without answering" or success (`src/cli/start-ready.ts:31-49`).

**F5. Stop lifting and C9 (read in source code and docs).**
- Rust `squeal start` clears the mark file, the legacy row and command holds before any ping or launch (`lifecycle/start.rs:20`, `lifecycle/marks.rs:102-121`). Stable does the same (`src/cli/start.ts:59`, `stopped-mark.ts:90-112`).
- Neither restores a mark on failure.
- 011 C9 is silent on a start that fails after clearing. It says only "`squeal start` clears the mark" and gives the exit 1 or 3 rules (`docs/specifications/011-core/spec.md`, C9).
- A hook or bind Preflight clears an ordinary stop when the tree print changed, before Register (`squeal-daemon/src/hook_presence/mod.rs:203-266`). Stable does the same (`src/core/delivery/stopped.ts:44-69`).
- The daemon's refused owner keeps its stop flag and lifts nothing (`registration/NOTES.md`, "Hosted registration"). So restoring a mark is neither parity nor safe: it could overwrite a later stop or start.

**F6. History, leaks, launches (read in source code; history consequence inferred).**
- `register` and the intent and bind reservations retire a History binding and fence it before `start_reserved` (`registry/history.rs:35-40, 96-114, 179-210`).
- After a refusal the root has no slot. The next Preflight "joins or creates" a History binding (`service/intake.rs:183-187`). A shim holding the old epoch gets `Conflict` and binds again (`registry/history.rs:73`).
- A refused owner never submits: no journal, ledger, serving time (393), claim clearing or runtime tracking. 410 asserts `tracked == 0` and `quarantined == 0` (`tests/registration/hosted/startup.rs:85-111`).
- Every eligible hook event re-registers and is refused again, silently (`MISS`, exit 0). Pi resolves on every bind and OpenCode at the next prepare.
- With no roots for 60 s the clone stops (`registry.rs:26`, `supervise.rs:48-52`), and the next hook relaunches it (`hook/provider.rs:101`).
- Stable also respawns at every boundary after a 10 s grace, with no backoff (`src/core/presence/marks.ts:129-141`; C9 "each boundary spawns again until a daemon marks its start"). The cadence matches; the cause is new.

**F7. Notes (read in source code).**
- Ordinary settings problems are `Ok(HostSettings{note})`. `note_after(last)` skips a note equal to the newest stored note whose text starts with the path (`squeal-daemon/src/host_pool/settings.rs:46-55`), like stable `capacityReader` and `lastPolicyNote` (`src/core/daemon/user-config.ts:113-114`, `policy.ts:309-316`).
- Rust has a notes reader (`squeal-sections/src/daemon_notes.rs`, key `notes.<worktree>`, last 20, latest per `topic`) but no writer. 410 leaves the note write to activation.
- Stable `exitOf` is compared with the TypeScript daemon's incarnation for presence (`squeal-presence/src/facts.rs:118-135`). It must not carry a Rust registration id.

## Recommendation for Squeal

Use no new wire code, request tag or field, and restore no mark. Split the work in this order.

**R1. Stop wins over refusal (owner: 410's registration owner; `registration/hosted.rs`, `registration/mod.rs`, `tests/registration/hosted/`).**
- After the resolver returns, `Ok` or `Err`, check `owner.mail.stopped()` first. Do the same after `Closed` or `Dropped`. If stopped, return `Admit::Stopped`: fence Main, `failed: false`, no note.
- **Test:** gate `Hold`, then `Fail`; stop while held. Expect `!exit.failed`, Main fenced, claim untouched, `tracked == 0`. Repeat with the runtime closed during the hold.

**R2. Stop records its mark on any fenced retirement (owner: CLI lifecycle, 369's area; `squeal-cli/src/lifecycle/{stop,native}.rs`, `native_stop_tests.rs`).**
- This is stable parity (F3), not policy. On an `Ok` unregister reply with `failed` or `cleanupFailed`, still call `closed()` and write the mark, then report the failure on stderr.
- **Tests:** scripted `failed: true` for plain and `--until-start`; the mark exists afterwards. Control: a socket that still serves writes no mark.
- **Old CLIs:** they keep the lost stop; R1 removes its main cause.

**R3. One refusal record per root, separate from ordinary notes (owner: the registration owner for the write, 355 activation for the ordinary note).**
- **Where it is written.** On the owner thread, while it still holds the 403 error and before the Main fence, write one note to `notes.<worktree>` in the existing shape: `at`, `revision: null`, `text`, and a fixed `topic` such as `host-settings-refused`.
- **What the text says.** What was refused, the path and the remedy, built only from 403's closed reason and the path. Never file contents or values. Do not start it with the path, so `lastPolicyNote` and `note_after` never match it.
- **Replace, never append.** Replace the newest note of that topic, so refusal on every hook cannot push the 20 kept notes out. Never put it through `note_after`: a skipped duplicate would leave no record of the new attempt's time.
- **What it is not.** It is not a journal, ledger, serving or exit write.
- **Ordinary notes.** Persist them on `Ok` with stable's skip rule only.
- **Tests:**
  - N refusals leave one topic note with the latest `at`.
  - An ordinary note before and after a refusal follows `note_after`.
  - Nothing is written on stop-wins.
  - No serving time, ledger row or claim change.
  - Stable and Rust status readers both show the note.

**R4. Explicit start ends on its own attempt (owner: CLI lifecycle; `lifecycle/native.rs` and `start.rs`).**
- **One registration per invocation.** Once `created` holds an id, a Stats without that id, or `NotRegistered` for it, ends the loop. Never register again.
- **Choosing the outcome.** In one store snapshot, still within the original 30 s deadline and with no lock held across waits:
  - A stop mark newer than this start's clear: report stopped.
  - A refusal note with `at` at or after this start's Register send: print its reason and remedy, exit 1.
  - Otherwise: "the registration for <root> ended before it served", exit 1.
- **Cost and privacy.** No second read of `config.json`. The path comes from the note the owner wrote, and Stats stays closed categories. This also fixes B3.
- **Tests:**
  - Scripted vanish gives exactly one Register.
  - A concurrent stop after Register leaves the mark respected and no engine.
  - The refusal text is shown.
  - Against an old daemon, the generic line.

**R5. Implicit paths: no new output.**
- Hooks, bind, run and the deferred intent stay silent, as in stable (F2). The header and `squeal status --full` show the note through the existing readers.
- **Tests:**
  - One eligible hook gives one attempt, silent, and the next hook gives one more.
  - Deferred intent gives one attempt and settles its stop evidence.
  - Pi and OpenCode bind refused twice keep the epoch and binding rules.

**Old-client limits.**
- An old `squeal start` against a new daemon still loops for 30 s and prints the generic timeout. Its user finds the reason in `squeal status --full`.
- Old stop CLIs keep F3 for engines that fail for other reasons.
- No old client can be made to understand a new code, and none is proposed.

## Policy choices for the human

1. **Implicit retry cadence.** (a) Keep one attempt per eligible hook. This matches stable's respawn cadence and costs one bounded config open, one thread and one note replacement per hook. (b) Suppress implicit attempts until the config file's identity changes. That needs new state and a stat on every hook. I recommend (a) and measuring later.
2. **Exact attempt identity.** R4 matches the note by time at or after its own send. A concurrent hook's later refusal of the same root can replace it with a newer, still current reason. Exact identity would need an extra JSON key in the note. Stable readers ignore extra keys, but it extends stored data under D3. Not recommended unless the time match is rejected.

## Open questions

- What the hook header shows after a refusal, once 393's 10 s grace ends with no serving time. I did not trace it through `context/mod.rs:110`.
- Which `io::ErrorKind` and message 403 returns for each refusal. R3 needs a closed reason list from 403, not its free text.
- `squeal daemon <root>` in the foreground exits 0 with nothing printed after a refused initial registration (`service/mod.rs:419-423, 464-466`). Should it report like R4?
- `squeal run` registers without a stop check (`run/live.rs:44-58`). This is outside this row, and I did not compare it with stable.

## Sources

- Rust at `5ec48fee6c`:
  - `squeal-daemon/src/registration/{mod,hosted,handle}.rs` and `NOTES.md`
  - `squeal-daemon/src/service/{mod,registry,supervise,intake}.rs`, `registry/history.rs`, `hooks/bind.rs`
  - `squeal-daemon/src/socket/{mod.rs,message.rs,message/response.rs}`
  - `squeal-daemon/src/host_pool/settings.rs`
  - `squeal-daemon/tests/registration/hosted/startup.rs`
  - `squeal-cli/src/lifecycle/{start,stop,native,marks,mod}.rs`, `start/report.rs`
  - `squeal-cli/src/hook/provider.rs`
  - `squeal-cli/src/run/live.rs`, `status_wait/live.rs`
  - `squeal-sections/src/daemon_notes.rs`, `squeal-presence/src/{facts,stored}.rs`
  - `squeal-hooks/src/header/changes.rs`
  - `rust/shims/{client,pi,opencode}`
- Stable `squeal--v0.1.812`:
  - `src/cli/{start,start-ready,stop,stopped-mark}.ts`
  - `src/core/daemon/{daemon,user-config,config-file,policy}.ts`
  - `src/core/presence/{facts,marks,heartbeat}.ts`
  - `src/core/delivery/stopped.ts`
- Docs: 032 `spec.md` D15/D16 and `status.md` (decisions 22294, 25924), `tasks/beta-5-r6-host.md` (355, 403, 410), 011 `spec.md` C9.
